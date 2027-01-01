use super::build_profile::BuildProfile;
use super::combat_fit::{CombatContext, Fight};
use super::items::{create_item_context, is_finished, score_item, ItemContext};
use super::learning::learned_augment_effect;
use super::threats::{active_player, champion_of, list_enemies};
use crate::data::augments::{augment_profile, card_item, shard_stats, AugmentProfile};
use crate::data::items::{find_item, ItemKind, StatKey};
use crate::data::opgg::{opgg_augment_effect, opgg_standing, OpggData, Standing};
use crate::js::{clamp, desc, num, round, unique};
use crate::types::*;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

fn need_label(need: &str) -> &str {
    match need {
        "attacks" => "düz vuruş",
        "abilities" => "yetenek kullanımı",
        "ultimate" => "ulti",
        "dash" => "atılma",
        "immobilize" => "sert kontrol",
        "ally_heal" => "iyileştirme / kalkan",
        "self_heal" => "iyileşme",
        "crit" => "kritik şansı",
        "mana" => "mana",
        "dot" => "yanma / zamana yayılan hasar",
        "ranged" => "menzil",
        "stealth" => "görünmezlik",
        "summons" => "çağrılan birim",
        "stacking" => "kalıcı yük biriktirme",
        "melee_hp" => "yüksek can",
        "ap" => "yetenek gücü",
        "spell_damage" => "büyü hasarı",
        other => other,
    }
}

fn stat_label(key: StatKey) -> &'static str {
    use StatKey::*;
    match key {
        Ad => "saldırı gücü",
        Ap => "yetenek gücü",
        As => "saldırı hızı",
        Crit => "kritik",
        Haste => "yetenek hızı",
        Hp => "can",
        Armor => "zırh",
        Mr => "büyü direnci",
        Lethality => "zırh deşme",
        ArmorPen => "zırh delme",
        MagicPen => "büyü nüfuzu",
        Omnivamp => "sömürü",
        HealPower => "iyileştirme gücü",
        Ms => "hareket hızı",
        Tenacity => "sıvışma",
        other => other.as_str(),
    }
}

/// Kitte yoksa eklenti gerçekten çalışmaz. Gerçek maçlarda bunları karşılamayan şampiyonlarda
/// tek bir seçim bile görülmedi. Diğer ihtiyaçlar eğilimdir: az yarar, yine de alınabilir.
const HARD_NEEDS: [&str; 8] = [
    "dash",
    "immobilize",
    "mana",
    "ally_heal",
    "self_heal",
    "summons",
    "stacking",
    "stealth",
];

/// Build bu ihtiyacı ne kadar karşılıyor? (0 = hiç, 1 = tamamen)
fn meets(need: &str, build: &BuildProfile, picked: &[Arc<AugmentProfile>]) -> f64 {
    let has = |t: &str| build.champ.has(t);
    let flag = |on: bool, off: f64| if on { 1.0 } else { off };
    match need {
        "attacks" => build.attack_reliance,
        "abilities" => build.ability_reliance,
        "ultimate" => 0.75,
        "dash" => flag(has("dash"), 0.05),
        "immobilize" => {
            if has("hard_cc") {
                1.0
            } else if build.owned.iter().any(|i| i.base_id == 3152) {
                0.2
            } else {
                0.05
            }
        }
        "ally_heal" => {
            if has("ally_support") {
                1.0
            } else if has("healing") || has("shielding") {
                0.3
            } else {
                0.0
            }
        }
        "self_heal" => flag(has("healing"), 0.2),
        "crit" => (build.totals[StatKey::Crit] / 60.0)
            .max(build.weights[StatKey::Crit] * 0.85)
            .min(1.0),
        "mana" => {
            if build.champ.uses_mana {
                0.5 + (build.totals[StatKey::Mana] / 1200.0).min(0.5)
            } else {
                0.0
            }
        }
        "dot" => flag(
            has("dot") || build.owned.iter().any(|i| i.has_passive("dot")) || picked.iter().any(|p| p.wants.contains(&"dot")),
            0.15,
        ),
        "ranged" => flag(build.champ.ranged, 0.1),
        "stealth" => flag(has("stealth"), 0.0),
        "summons" => flag(has("summons"), 0.0),
        "stacking" => flag(has("stacking"), 0.0),
        "ap" => build.weights[StatKey::Ap].min(1.0),
        "spell_damage" => build.weights[StatKey::Ap].max(if has("dot") { 0.8 } else { 0.35 }).min(1.0),
        "melee_hp" => build.weights[StatKey::Hp].min(1.0),
        _ => 0.0,
    }
}

fn effect_value(effect: &str, build: &BuildProfile, threats: &ThreatProfile) -> f64 {
    let damage_dealer = build.weights[StatKey::Ad].max(build.weights[StatKey::Ap]);
    match effect {
        "damage" => 0.35 + damage_dealer * 0.4,
        "survive" => 0.45 + (threats.scores.burst / 100.0) * 0.35,
        "sustain" => 0.35 + build.weights[StatKey::Omnivamp] * 0.4,
        "mobility" => 0.35 + build.weights[StatKey::Ms] * 0.3,
        "control" => 0.5,
        _ => 0.45, // random | economy
    }
}

fn counter_text(counter: &str) -> &'static str {
    match counter {
        "healing" => "iyileşmesini keser",
        "shielding" => "kalkanlarını kırar",
        "tankHp" => "can yığanları eritir",
        "resist" => "zırh / büyü direncini aşar",
        "fragile" => "kırılgan hedefte sabit delme tam işler",
        "burst" => "anlık hasardan korur",
        "hardCc" => "kontrol zincirine karşı güvence",
        "apDamage" => "AP hasarını azaltır",
        _ => "",
    }
}

fn threat_key(name: &str) -> Option<ThreatKey> {
    Some(match name {
        "healing" => ThreatKey::Healing,
        "shielding" => ThreatKey::Shielding,
        "tankHp" => ThreatKey::TankHp,
        "armorStack" => ThreatKey::ArmorStack,
        "mrStack" => ThreatKey::MrStack,
        "apDamage" => ThreatKey::ApDamage,
        "adDamage" => ThreatKey::AdDamage,
        "hardCc" => ThreatKey::HardCc,
        "burst" => ThreatKey::Burst,
        "autoAttack" => ThreatKey::AutoAttack,
        _ => return None,
    })
}

fn first_two(names: &[String]) -> String {
    names.iter().take(2).cloned().collect::<Vec<_>>().join(", ")
}

/// İlk iki rakip adı; yoksa `fallback`.
fn who(names: &[String], fallback: &str) -> String {
    let joined = first_two(names);
    if joined.is_empty() {
        fallback.into()
    } else {
        joined
    }
}

fn counter_score(profile: &AugmentProfile, build: &BuildProfile, threats: &ThreatProfile) -> (f64, Vec<String>) {
    let t = &threats.scores;
    let physical = build.weights[StatKey::Ad] >= build.weights[StatKey::Ap];
    let mut value = 0.0;
    let mut reasons = Vec::new();
    for &counter in &profile.counters {
        if counter == "fragile" {
            let share = threats.fragile.len() as f64 / (threats.enemy_count as f64).max(1.0);
            let pen = EITHER_OR[1]
                .iter()
                .map(|key| free_stat_weight(*key, build))
                .fold(f64::NEG_INFINITY, f64::max);
            if share < 0.4 || pen < 0.4 {
                continue;
            }
            value += share * 10.0;
            reasons.push(format!("{} karşısında: {}", first_two(&threats.fragile), counter_text("fragile")));
            continue;
        }
        let name = match counter {
            "resist" if physical => "armorStack",
            "resist" => "mrStack",
            other => other,
        };
        let Some(key) = threat_key(name) else { continue };
        let threshold = match counter {
            "resist" => 20.0,
            "apDamage" => 55.0,
            _ => 35.0,
        };
        let score = *t.get(key);
        let strength = clamp((score - threshold) / 40.0, 0.0, 1.0);
        if strength < 0.15 {
            continue;
        }
        value += strength * 12.0;
        reasons.push(format!(
            "{} karşısında: {} (%{})",
            who(threats.sources.get(key), "Rakip takım"),
            counter_text(counter),
            num(score)
        ));
    }
    // Zırhın değeri niteliğin ağırlığında zaten var; burada yalnızca nedeni söylenir.
    if reasons.is_empty() && profile.stats.contains(&StatKey::Armor) && t.ad_damage >= 55.0 {
        reasons.push(format!(
            "{} karşısında: zırh AD hasarını keser (%{})",
            who(&threats.sources.ad_damage, "Rakip takım"),
            num(t.ad_damage)
        ));
    }
    (value.min(16.0), reasons)
}

/// Gerekçeler içinden bir rakibi adıyla anan ilkini bulur.
fn versus_reason(reasons: &[String], threats: &ThreatProfile, own: &str) -> Option<String> {
    let names: Vec<&String> = ThreatKey::ALL
        .into_iter()
        .flat_map(|key| threats.sources.get(key))
        .chain(&threats.fragile)
        .filter(|name| name.as_str() != own)
        .collect();
    reasons.iter().find(|r| names.iter().any(|name| r.contains(name.as_str()))).cloned()
}

struct Picked<'a> {
    entry: &'a AugmentCatalogEntry,
    profile: Arc<AugmentProfile>,
}

/// Önceden alınmış eklentilerle kombo: biri diğerinin istediği şeyi veriyor mu?
fn combo_score<'a>(profile: &AugmentProfile, picked: &[Picked<'a>]) -> (f64, Vec<&'a str>) {
    let mut value = 0.0;
    let mut partners = Vec::new();
    let provides =
        |p: &AugmentProfile| -> HashSet<&'static str> { p.stats.iter().map(|s| s.as_str()).chain(p.wants.iter().copied()).collect() };
    for other in picked {
        let theirs = provides(&other.profile);
        let mine = provides(profile);
        let crit = profile.needs.contains(&"crit").then_some("crit");
        let shared = profile.wants.iter().copied().chain(crit).filter(|w| theirs.contains(w));
        let reverse = other.profile.wants.iter().copied().filter(|w| mine.contains(w));
        let links = unique(shared.chain(reverse)).len();
        if links == 0 {
            continue;
        }
        value += 5.0 + links as f64 * 2.0;
        partners.push(other.entry.name_tr.as_str());
    }
    (f64::min(16.0, value), partners)
}

fn grade_of(score: f64) -> &'static str {
    match score {
        s if s >= 85.0 => "S+",
        s if s >= 75.0 => "S",
        s if s >= 63.0 => "A",
        s if s >= 50.0 => "B",
        _ => "C",
    }
}

/// Build bunlardan yalnızca birini kullanır; eklenti ikisini de veriyorsa diğeri ceza sayılmaz.
const EITHER_OR: [&[StatKey]; 2] = [
    &[StatKey::Ad, StatKey::Ap],
    &[StatKey::Lethality, StatKey::ArmorPen, StatKey::MagicPen],
];

/// Zırh deşmenin ağırlığı eşya seçimi içindir: dövüşçü ona altın harcamaz. Eklentide ise
/// bedava gelir ve zırh delme kadar iş görür.
fn free_stat_weight(key: StatKey, build: &BuildProfile) -> f64 {
    if key == StatKey::Lethality {
        build.weights[StatKey::Lethality].max(build.weights[StatKey::ArmorPen])
    } else {
        build.weights[key]
    }
}

/// Tipik maç süresine göre kalan pay (1 = maç yeni başladı). Kesin değil, süre tahminidir.
fn match_left(snapshot: &LiveGameSnapshot) -> f64 {
    let length = if snapshot.game_mode == GameMode::Arena { 1500.0 } else { 1200.0 };
    (1.0 - snapshot.game_time / length).max(0.0)
}

fn tier_bonus(tier: &str) -> f64 {
    match tier {
        "Prismatic" => 6.0,
        "Gold" => 3.0,
        _ => 0.0,
    }
}

fn score_augment(entry: &AugmentCatalogEntry, ctx: &ItemContext) -> (f64, Vec<String>) {
    let (build, threats) = (&ctx.build, ctx.threats);
    let profile = augment_profile(entry);
    if !profile.known {
        let real = opgg_augment_effect(ctx.opgg, entry.id, &build.champ.name);
        let reason = real
            .reason
            .unwrap_or_else(|| "Bu eklentinin etkisi oyun verisinde yok; puan tarafsız verildi".into());
        return (50.0 + real.value, vec![reason]);
    }
    let picked: Vec<Picked> = ctx
        .picked
        .iter()
        .filter(|p| p.id != entry.id && p.item_id.is_none_or(|id| id == 0))
        .map(|p| Picked {
            entry: p,
            profile: augment_profile(p),
        })
        .collect();
    let picked_profiles: Vec<Arc<AugmentProfile>> = picked.iter().map(|p| p.profile.clone()).collect();
    let mut reasons: Vec<String> = Vec::new();
    let mut score = 48.0 + tier_bonus(&entry.tier);
    // Çalıştırılamayan eklentinin rakip/eşya katkısı da kâğıt üstünde kalır.
    let mut usable = 1.0;

    // 1) Şampiyon ve build bu eklentiyi çalıştırabiliyor mu?
    let standing = opgg_standing(ctx.opgg, entry.id);
    let mut impossible = false;
    if !profile.needs.is_empty() {
        let mut levels: Vec<(&str, f64)> = profile
            .needs
            .iter()
            .map(|need| (*need, meets(need, build, &picked_profiles)))
            .collect();
        levels.sort_by(|a, b| desc(b.1, a.1));
        // Biri yetiyorsa en iyi karşılanan, hepsi gerekiyorsa en zayıf olan belirler.
        let at = if profile.either { levels.len() - 1 } else { 0 };
        let (need, mut level) = levels[at];
        let hard = level < 0.35 && HARD_NEEDS.contains(&need);
        impossible = hard;
        // Eğilim uymasa da oyuncular bu şampiyonla alıyorsa kuralın değil verinin sözü geçer.
        if !hard {
            level = level.max(match standing {
                Standing::Top => 0.55,
                Standing::Fine => 0.45,
                _ => 0.2,
            });
            levels[at].1 = level;
        }
        let mean = if profile.either {
            level
        } else {
            levels.iter().fold(0.0, |s, l| s + l.1) / levels.len() as f64
        };
        score += (level * 0.7 + mean * 0.3 - 0.5) * 34.0;
        usable = (level / 0.5).min(1.0);
        let name = &build.champ.name;
        if hard {
            reasons.push(format!("{name} bunu çalıştıramaz: {} gerekiyor", need_label(need)));
        } else if level < 0.35 {
            reasons.push(format!(
                "{name} bundan az yararlanır: {} build'inin önceliği değil",
                need_label(need)
            ));
        } else if level >= 0.75 {
            let shown: &[(&str, f64)] = if profile.either { &levels[at..=at] } else { &levels };
            let labels: Vec<&str> = shown.iter().map(|l| need_label(l.0)).take(2).collect();
            reasons.push(format!("{name} kitiyle uyumlu: {}", labels.join(" + ")));
        } else if standing != Standing::Top {
            reasons.push(format!("{name} bundan kısmen yararlanır: {}", need_label(need)));
        }
    }

    // 2) Verdiği nitelikler build yönüne uyuyor mu?
    let stat_values: Vec<(StatKey, f64)> = profile
        .stats
        .iter()
        .map(|&key| {
            let capped = key == StatKey::Crit && build.totals[StatKey::Crit] >= 100.0;
            // AD/AP ya da fiziksel/büyü delmesini birlikte veren eklentide işe yarayan taraf sayılır.
            let pair = EITHER_OR.iter().find(|keys| keys.contains(&key));
            let value = match pair {
                Some(keys) => keys
                    .iter()
                    .filter(|k| profile.stats.contains(k))
                    .map(|k| free_stat_weight(*k, build))
                    .fold(f64::NEG_INFINITY, f64::max),
                None => free_stat_weight(key, build),
            };
            // Yeteneklere kritik açan eklenti, verdiği kritiği kendisi işe yarar kılar.
            let self_made = key == StatKey::Crit && profile.wants.contains(&"crit") && profile.needs.contains(&"abilities");
            let value = if capped {
                0.0
            } else if self_made {
                value.max(0.75 * build.weights[StatKey::Ad].max(build.weights[StatKey::Ap]))
            } else {
                value
            };
            (key, value)
        })
        .collect();
    if !stat_values.is_empty() {
        let mean = stat_values.iter().fold(0.0, |s, v| s + v.1) / stat_values.len() as f64;
        score += (mean.min(1.1) - 0.45) * 26.0;
        let useful: Vec<&str> = stat_values.iter().filter(|v| v.1 >= 0.6).map(|v| stat_label(v.0)).take(2).collect();
        if !useful.is_empty() {
            reasons.push(format!("{} build'ine {} katar", build.direction, useful.join(" + ")));
        } else if mean < 0.25 {
            reasons.push(format!("Verdiği nitelik {} build'inde boşa gider", build.direction));
        }
    }
    // Kalıcı biriken nitelik, verdiği nitelik işe yarıyorsa maç boyunca büyür.
    let permanent = entry.desc_en.as_deref().unwrap_or("").to_ascii_lowercase().contains("permanent");
    if permanent && stat_values.iter().any(|v| v.1 >= 0.4) {
        let left = match_left(ctx.snapshot);
        score += (3.0 + 10.0 * left) * usable;
        if usable > 0.6 {
            let text = if left >= 0.6 {
                "Erken alındı: kalıcı birikmesi için maç uzun"
            } else if left >= 0.25 {
                "Kalıcı birikir, maç uzadıkça güçlenir"
            } else {
                "Kalıcı birikir ama maçın sonu yakın"
            };
            reasons.push(text.into());
        }
    }
    if !profile.effects.is_empty() {
        let mean = profile.effects.iter().fold(0.0, |s, e| s + effect_value(e, build, threats)) / profile.effects.len() as f64;
        score += (mean - 0.45) * 18.0;
    }

    // 3) Eldeki eşyalarla bağ
    if !profile.item_ids.is_empty() {
        let held: Vec<&str> = build
            .owned
            .iter()
            .filter(|i| profile.item_ids.contains(&i.base_id))
            .map(|i| i.name_tr.as_str())
            .collect();
        if !held.is_empty() {
            score += 16.0;
            reasons.insert(0, format!("Elindeki {} ile doğrudan çalışır", held.join(" + ")));
        } else {
            let mut fit = best_linked_fit(&profile.item_ids, ctx);
            // Eşya kâğıt üstünde uysa da bu şampiyonla kimse almıyorsa eklenti büyük olasılıkla boşta kalır.
            let unused = !build.off_meta
                && ctx
                    .opgg
                    .is_some_and(|o| o.built.len() >= 4 && !profile.item_ids.iter().any(|id| o.built.contains(id)));
            if unused {
                fit = fit.min(0.35);
            }
            score += (fit - 0.55) * 40.0;
            if unused {
                reasons.push(format!(
                    "Gerektirdiği eşya {} oyuncularının öne çıkan eşyaları arasında yok (OP.GG)",
                    build.champ.name
                ));
            } else if fit >= 0.6 {
                reasons.push("Gerektirdiği eşya build'ine uyuyor".into());
            } else {
                reasons.push("Gerektirdiği eşya build'ine uymuyor".into());
            }
        }
    }
    if !profile.wants.is_empty() {
        let supporters: Vec<&str> = build
            .owned
            .iter()
            .filter(|i| {
                i.kind != ItemKind::Component
                    && profile
                        .wants
                        .iter()
                        .any(|w| i.has_passive(w) || StatKey::parse(w).is_some_and(|k| i.stats.val(k) > 0.0 && build.weights[k] > 0.4))
            })
            .map(|i| i.name_tr.as_str())
            .collect();
        if !supporters.is_empty() {
            score += f64::min(9.0, supporters.len() as f64 * 4.0) * usable;
            let names: Vec<&str> = supporters.into_iter().take(2).collect();
            reasons.push(format!("Eşyalarınla güçlenir: {}", names.join(", ")));
        }
    }

    // 4) Önceki eklentiler ve 5) rakipler
    let (combo, partners) = combo_score(&profile, &picked);
    score += combo * usable;
    if !partners.is_empty() {
        let names: Vec<&str> = partners.into_iter().take(2).collect();
        reasons.insert(0, format!("{} ile kombo", names.join(" + ")));
    }
    let (counter, counter_reasons) = counter_score(&profile, build, threats);
    score += counter * usable;
    if usable > 0.6 {
        reasons.extend(counter_reasons);
    }

    // 6) Gerçek maçlar
    // Çalışması imkânsız eklenti listede yoksa gözde değil, o şampiyonda hiç çıkmıyor demektir.
    if !(impossible && standing == Standing::Top) {
        let real = opgg_augment_effect(ctx.opgg, entry.id, &build.champ.name);
        score += real.value;
        if let Some(reason) = real.reason.filter(|r| !r.is_empty()) {
            reasons.insert(reasons.len().min(1), reason);
        }
    }

    if reasons.is_empty() {
        reasons.push("Genel amaçlı; build'ine veya rakibe özel bir katkısı yok".into());
    }
    (score, reasons)
}

fn best_linked_fit(ids: &[i64], ctx: &ItemContext) -> f64 {
    let bare = ItemContext {
        picked: Vec::new(),
        ..ctx.clone()
    };
    ids.iter()
        .map(|id| find_item(*id).map_or(0.0, |item| score_item(item, &bare).score / 75.0))
        .fold(0.0, f64::max)
        .min(1.0)
}

fn score_card(entry: &AugmentCatalogEntry, ctx: &ItemContext) -> (f64, Vec<String>) {
    if let Some(item) = card_item(entry) {
        let groups: HashSet<&str> = ctx
            .inventory
            .iter()
            .filter(|i| is_finished(i) && i.base_id != item.base_id)
            .flat_map(|i| i.groups.iter().map(String::as_str))
            .collect();
        let result = score_item(item, ctx);
        let clash = item.groups.iter().any(|g| groups.contains(g.as_str()));
        let mut reasons = result.reasons;
        if clash {
            reasons.insert(0, "Elindeki bir eşyayla aynı benzersiz pasif; etkisi boşa gider".into());
        }
        return (result.score + if clash { -25.0 } else { 6.0 }, reasons);
    }
    if let Some(shard) = shard_stats(entry.id) {
        let keys: Vec<StatKey> = shard.0.keys().filter_map(|k| StatKey::parse(k)).collect();
        let build = &ctx.build;
        let t = &ctx.threats.scores;
        let values: Vec<f64> = keys
            .iter()
            .map(|&k| {
                if k == StatKey::Crit && build.totals[StatKey::Crit] >= 100.0 && !entry.api_name.ends_with("CritDamage") {
                    0.0
                } else {
                    build.weights[k]
                }
            })
            .collect();
        let mean = if keys.len() == 2 {
            values[0].max(values[1]) * 0.6 + values[0].min(values[1]) * 0.4
        } else {
            values[0]
        };
        let mut score = 34.0 + mean * 42.0;
        let direction = &build.direction;
        let mut reasons = vec![if mean >= 0.6 {
            format!("{direction} build'inin öncelikli niteliği")
        } else if mean >= 0.3 {
            format!("{direction} build'ine orta düzeyde katkı")
        } else {
            format!("{direction} build'inde değeri düşük")
        }];
        let pen = if keys.contains(&StatKey::ArmorPen) {
            Some((t.armor_stack, &ctx.threats.sources.armor_stack))
        } else if keys.contains(&StatKey::MagicPen) {
            Some((t.mr_stack, &ctx.threats.sources.mr_stack))
        } else {
            None
        };
        if let Some((level, sources)) = pen {
            if mean > 0.3 && level >= 25.0 {
                score += f64::min(14.0, (level - 15.0) / 3.0);
                reasons.push(format!("{} direnç kasıyor (%{})", who(sources, "Rakipler"), num(level)));
            }
        }
        return (score, reasons);
    }
    let (score, mut reasons) = score_augment(entry, ctx);
    let learned = learned_augment_effect(ctx.snapshot.learned.as_ref(), ctx.snapshot.game_mode, &ctx.build.champ, entry.id);
    if let Some(reason) = learned.reason.filter(|r| !r.is_empty()) {
        reasons.truncate(3);
        reasons.push(reason);
    }
    (score + learned.value, reasons)
}

/// Şamata kartlarında puanı dövüş koşullarına göre yeniden ölçer.
fn combat_fit(snapshot: &LiveGameSnapshot, ctx: &ItemContext, id: i64, score: f64) -> Option<super::combat_fit::Fit> {
    let (native, totals) = (&ctx.build.native, &ctx.build.totals);
    let level = active_player(snapshot).map_or(1.0, |p| p.level);
    CombatContext::new(Fight {
        champ: native.clone(),
        enemies: list_enemies(snapshot).into_iter().map(champion_of).collect(),
        level,
        attack_speed: 0.75 * (1.0 + totals[StatKey::As] / 100.0),
        ability_haste: totals[StatKey::Haste],
        bonus_hp: totals[StatKey::Hp],
        armor: 35.0 + level * 4.0 + totals[StatKey::Armor],
        mr: 30.0 + totals[StatKey::Mr],
        crit_chance: totals[StatKey::Crit],
        owned: ctx.picked.iter().map(|a| a.id).collect(),
        items: ctx.inventory.iter().map(|i| i.id).collect(),
        minutes: snapshot.game_time / 60.0,
        allies: Vec::new(),
        sword: None,
        total_ad: None,
        max_hp: None,
        abilities: None,
        path: None,
        style: None,
        ap: None,
        attack_range: None,
        enemy_builds: None,
    })
    .evaluate(id, score, None)
}

pub fn recommend_augments(
    offered: &[i64],
    snapshot: &LiveGameSnapshot,
    picked: &[AugmentCatalogEntry],
    catalog: &[AugmentCatalogEntry],
    threats: &ThreatProfile,
    opgg: Option<&OpggData>,
) -> Vec<AugmentRecommendation> {
    if snapshot.players.is_empty() {
        return Vec::new();
    }
    let by_id: HashMap<i64, &AugmentCatalogEntry> = catalog.iter().map(|a| (a.id, a)).collect();
    let mut out: Vec<AugmentRecommendation> = unique(offered.iter().copied())
        .into_iter()
        .filter_map(|id| by_id.get(&id).copied())
        .map(|augment| {
            // Kart zaten alındıysa kendisiyle kombo yapmasın.
            let others: Vec<AugmentCatalogEntry> = picked.iter().filter(|p| p.id != augment.id).cloned().collect();
            let ctx = create_item_context(snapshot, &others, threats, opgg);
            let (score, mut reasons) = score_card(augment, &ctx);
            let total = clamp(round(score), 0.0, 100.0);
            let card = |score: f64, grade: &str, reasons: Vec<String>, versus: Option<String>| AugmentRecommendation {
                evidence: None,
                augment: augment.clone(),
                score,
                grade: grade.into(),
                reasons,
                versus,
                spell_warning: None,
                reroll_hint: None,
                resolved_slot: None,
            };
            if snapshot.game_mode == GameMode::AramMayhem && augment.mode.as_deref() == Some("aram") {
                if let Some(fit) = combat_fit(snapshot, &ctx, augment.id, total).filter(|f| f.score != total) {
                    let grade = if fit.score < 38.0 { "D" } else { grade_of(fit.score) };
                    let lines = std::iter::once(fit.summary)
                        .chain(fit.details)
                        .chain(reasons)
                        .filter(|r| !r.is_empty())
                        .collect();
                    return card(fit.score, grade, lines, None);
                }
            }
            let versus = versus_reason(&reasons, ctx.threats, &ctx.build.champ.name);
            reasons.truncate(4);
            card(total, grade_of(total), reasons, versus)
        })
        .collect();
    out.sort_by(|a, b| desc(a.score, b.score));
    out
}
