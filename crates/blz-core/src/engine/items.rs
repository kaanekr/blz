use super::build_profile::{build_profile, resolve_stats, BuildProfile};
use super::build_styles::BuildStyle;
use super::item_mechanics::{crit_grant, effective_stats, has_rule, item_profile, rule_adjustment};
use super::learning::learned_item_effect;
use super::threats::{champion_of, is_enemy, list_enemies, player_items};
use crate::data::augments::augment_profile;
use crate::data::champions::{ChampRole, Deals};
use crate::data::items::{find_item, shop_pool, CatalogItem, Item, ItemKind, StatKey, StatMap};
use crate::data::opgg::{opgg_item_effect, Effect, OpggData};
use crate::js::{clamp, desc, num, round, unique, unit};
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Default)]
pub struct PurchaseSignals {
    pub hp: f64,
    pub speed: f64,
    pub cast: usize,
    pub vamp: bool,
    pub hp_cards: bool,
    pub heal_cards: bool,
    pub attack_cards: bool,
    pub speed_conversion: bool,
    pub conversion: bool,
    pub healing_damage: bool,
    pub hp_growth: bool,
    pub durability: f64,
    pub crit: f64,
}

pub fn purchase_signals(build: &BuildProfile, picked: &[AugmentCatalogEntry]) -> PurchaseSignals {
    use StatKey::*;
    let gear: Vec<Item> = build.owned.iter().copied().filter(|i| is_finished(i)).collect();
    let hp = stat_sum(&gear, Hp);
    let profiles: Vec<_> = picked.iter().map(|a| item_profile(a, GameMode::AramMayhem)).collect();
    let has = |api: &str| {
        picked
            .iter()
            .any(|a| a.api_name.strip_prefix("ARAM_").unwrap_or(&a.api_name) == api)
    };
    PurchaseSignals {
        hp,
        speed: stat_sum(&gear, As),
        cast: gear
            .iter()
            .filter(|i| i.stats.val(Haste) != 0.0 && i.stats.val(As) == 0.0 && !i.has_passive("on_hit"))
            .count(),
        vamp: gear
            .iter()
            .any(|i| i.stats.val(Lifesteal) != 0.0 || i.stats.val(Omnivamp) != 0.0 || i.base_id == 4633),
        hp_cards: !picked.iter().any(|a| a.id == 3063) && (has("LichBrain") || has("PressureCooker")),
        heal_cards: has("SustainingStrike")
            || profiles
                .iter()
                .any(|p| p.needs.contains(&"self_heal") || p.effects.contains(&"sustain")),
        attack_cards: profiles
            .iter()
            .any(|p| p.needs.contains(&"attacks") && (p.wants.contains(&"as") || p.wants.contains(&"on_hit"))),
        speed_conversion: has("BigShot"),
        conversion: has("LichBrain"),
        healing_damage: has("CircleofDeath"),
        hp_growth: has("TankEngine"),
        durability: if gear.iter().filter(|i| i.stats.val(Hp) != 0.0).count() >= 2 {
            ((hp - 600.0) / 900.0).clamp(0.0, 1.0)
        } else {
            0.0
        },
        crit: stat_sum(&gear, Crit),
    }
}

#[derive(Debug, Clone)]
pub struct ItemContext<'a> {
    pub signals: Option<PurchaseSignals>,
    pub snapshot: &'a LiveGameSnapshot,
    pub threats: &'a ThreatProfile,
    pub build: BuildProfile,
    pub picked: Vec<AugmentCatalogEntry>,
    /// Eldekiler + bu listede daha önce önerilmiş eşyalar.
    pub inventory: Vec<Item>,
    /// Müttefiklerden biri zaten Ağır Yara uyguluyor mu?
    pub ally_anti_heal: bool,
    pub front_allies: usize,
    pub physical_allies: usize,
    /// Gerçek maç verisi; yalnızca ARAM ve Şamata'da vardır.
    pub opgg: Option<&'a OpggData>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ItemScore {
    pub score: f64,
    pub counter: f64,
    pub synergy: f64,
    pub defensive: bool,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OptionalBuy {
    pub item_id: i64,
    pub name: String,
    pub cost: f64,
    pub purpose: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct OptionalBuys {
    pub options: Vec<OptionalBuy>,
    pub note: String,
}

const INVENTORY_SLOTS: usize = 6;
/// Envanter dolduğunda bile takas için gösterilecek en az öneri.
const MIN_SUGGESTIONS: usize = 3;
/// Şamata dışında Ağır Yara için üçüncü alım eşiği.
const MUST_ANTI_HEAL: f64 = 55.0;

fn optional_only(item: &CatalogItem, mode: GameMode) -> bool {
    mode == GameMode::AramMayhem && item.has_passive("anti_heal")
}

/// OP.GG Arena için veri yayımlamıyor; ARAM verisi oraya taşınmaz.
pub fn uses_opgg(mode: GameMode) -> bool {
    mode.is_aram()
}
pub fn is_finished(i: &CatalogItem) -> bool {
    matches!(i.kind, ItemKind::Legendary | ItemKind::Prismatic) || i.base_id == 3040
}

pub fn create_item_context<'a>(
    snapshot: &'a LiveGameSnapshot,
    picked: &[AugmentCatalogEntry],
    threats: &'a ThreatProfile,
    opgg: Option<&'a OpggData>,
) -> ItemContext<'a> {
    let build = build_profile(snapshot, picked, threats);
    let enemies = list_enemies(snapshot);
    let allies: Vec<&LivePlayer> = snapshot
        .players
        .iter()
        .filter(|p| !p.is_active_player && !is_enemy(&enemies, p))
        .collect();
    let ally_anti_heal = allies
        .iter()
        .any(|p| player_items(Some(p)).iter().any(|i| i.has_passive("anti_heal")));
    let allies: Vec<_> = allies.into_iter().map(champion_of).collect();
    let front_allies = allies
        .iter()
        .filter(|a| !a.ranged && matches!(a.role, ChampRole::Bruiser | ChampRole::Tank | ChampRole::Skirmisher))
        .count();
    let physical_allies = allies
        .iter()
        .filter(|a| a.deals == Deals::Ad || a.role == ChampRole::Marksman)
        .count();
    ItemContext {
        signals: (snapshot.game_mode == GameMode::AramMayhem).then(|| purchase_signals(&build, picked)),
        snapshot,
        threats,
        picked: picked.to_vec(),
        inventory: build.owned.clone(),
        build,
        ally_anti_heal,
        front_allies,
        physical_allies,
        opgg: opgg.filter(|_| uses_opgg(snapshot.game_mode)),
    }
}

fn stat_name(key: StatKey) -> &'static str {
    use StatKey::*;
    match key {
        Ad => "saldırı gücü",
        Ap => "yetenek gücü",
        As => "saldırı hızı",
        Crit => "kritik",
        Haste => "yetenek hızı",
        Lethality => "zırh deşme",
        ArmorPen => "zırh delme",
        MagicPen | MagicPenPct => "büyü nüfuzu",
        Lifesteal => "can çalma",
        Omnivamp => "mutlak sömürü",
        HealPower => "iyileştirme gücü",
        Mr => "büyü direnci",
        Armor => "zırh",
        Hp => "can",
        Mana => "mana",
        Ms => "hareket hızı",
        Tenacity => "sıvışma",
    }
}

struct StatFit {
    fit: f64,
    purity: f64,
    top: Vec<StatKey>,
}

fn stat_sum<'a>(items: impl IntoIterator<Item = &'a Item>, key: StatKey) -> f64 {
    items.into_iter().fold(0.0, |s, i| s + i.stats.val(key))
}

/// Eşyanın niteliklerinin bu build'e uyumu (0-1). Kritik %100'ü aşan kısım boşa sayılır.
fn stat_fit(item: &CatalogItem, ctx: &ItemContext) -> StatFit {
    let build = &ctx.build;
    let inventory = &ctx.inventory;
    let weights: &StatMap = &build.weights;
    let held_crit = crit_grant(ctx) + stat_sum(inventory.iter().filter(|i| ctx.signals.is_none() || is_finished(i)), StatKey::Crit);
    let mut total = 0.0;
    let mut useful = 0.0;
    let armor = stat_sum(inventory, StatKey::Armor);
    let mr = stat_sum(inventory, StatKey::Mr);
    let hp = stat_sum(inventory, StatKey::Hp);
    // Aynı savunmayı yığmanın getirisi azalır; karışık hasara karşı eşyalar dengelenir.
    let saturation = |key: StatKey| match key {
        StatKey::Armor => 1.0 / (1.0 + armor / 350.0),
        StatKey::Mr => 1.0 / (1.0 + mr / 350.0),
        StatKey::Hp => 1.0 / (1.0 + hp / 6000.0),
        _ => 1.0,
    };
    let mut parts: Vec<(StatKey, f64)> = Vec::new();
    for (key, amount) in resolve_stats(&effective_stats(item, ctx), weights) {
        let gold = amount * key.gold();
        let usable = if key == StatKey::Crit {
            amount.min(f64::max(0.0, 100.0 - held_crit)) * StatKey::Crit.gold()
        } else {
            gold
        };
        total += gold;
        let value = usable * weights[key] * saturation(key);
        useful += value;
        parts.push((key, value));
    }
    if total == 0.0 {
        return StatFit {
            fit: 0.5,
            purity: 0.5,
            top: vec![],
        };
    }
    parts.sort_by(|a, b| desc(a.1, b.1));
    let purity: f64 = useful / total;
    // Destek eşyaları ucuzdur; tam güç eşiği ona göre daha düşük.
    let full_power = if build.champ.role == ChampRole::Enchanter { 2000.0 } else { 3000.0 };
    StatFit {
        purity,
        // Yarısı verim (boşa giden nitelik var mı), yarısı toplam güç.
        fit: f64::min(1.1, purity * 0.55 + f64::min(1.1, useful / full_power) * 0.45),
        top: parts.iter().filter(|p| p.1 > 0.0).take(2).map(|p| p.0).collect(),
    }
}

fn finished_count(items: &[Item]) -> usize {
    items.iter().filter(|i| is_finished(i)).count()
}

fn names(threats: &ThreatProfile, key: ThreatKey) -> String {
    let list = threats.sources.get(key);
    if list.is_empty() {
        "Rakip takım".into()
    } else {
        list.join(", ")
    }
}

/// Eşik altındaki tehdit karşı seçim gerektirmez; üstü 0-1'e ölçeklenir.
fn pressure(value: f64, from: f64, to: f64) -> f64 {
    unit((value - from) / (to - from))
}

struct CounterHit {
    value: f64,
    reason: String,
    defensive: bool,
}

fn counter_hits(item: &CatalogItem, ctx: &ItemContext) -> Vec<CounterHit> {
    use StatKey::{ArmorPen, MagicPenPct, Tenacity};
    let threats = ctx.threats;
    let build = &ctx.build;
    let inventory = &ctx.inventory;
    let t = &threats.scores;
    let s = &item.stats;
    let (armor, mr) = (s.val(StatKey::Armor), s.val(StatKey::Mr));
    let has = |p: &str| item.has_passive(p);
    let already = |p: &str| inventory.iter().any(|i| i.id != item.id && i.has_passive(p));
    let mut hits: Vec<CounterHit> = Vec::new();
    let mut add = |value: f64, reason: String, defensive: bool| {
        if value >= 2.0 {
            hits.push(CounterHit { value, reason, defensive });
        }
    };
    let squishy = !matches!(build.champ.role, ChampRole::Tank | ChampRole::Bruiser);
    let physical = build.weights[StatKey::Ad] >= build.weights[StatKey::Ap];
    let legendaries = finished_count(inventory);
    // Hasarcı ilk eşyada savunmaya dönmez; delme de ancak taban hasar varken değer kazanır.
    let guard = if squishy {
        [0.35, 0.6, 0.8].get(legendaries).copied().unwrap_or(0.9)
    } else {
        1.0
    };
    let pen_timing = [0.45, 0.8].get(legendaries).copied().unwrap_or(1.0);
    let others = || inventory.iter().filter(|i| i.id != item.id);
    let armor_held = stat_sum(others(), StatKey::Armor);
    let mr_held = stat_sum(others(), StatKey::Mr);

    if has("anti_heal") && !already("anti_heal") {
        let share = if ctx.ally_anti_heal { 0.45 } else { 1.0 };
        // Çivili Zırh yalnızca sana vuranlara Ağır Yara uygular.
        let reach = if armor != 0.0 { 0.7 } else { 1.0 };
        add(
            pressure(t.healing, 30.0, 75.0) * 28.0 * share * reach,
            format!(
                "Ağır Yara: {} çok iyileşiyor (%{})",
                names(threats, ThreatKey::Healing),
                num(t.healing)
            ),
            false,
        );
    }
    if has("anti_shield") {
        add(
            pressure(t.shielding, 30.0, 75.0) * 26.0,
            format!(
                "Kalkan kırar: {} kalkanlarına karşı (%{})",
                names(threats, ThreatKey::Shielding),
                num(t.shielding)
            ),
            false,
        );
    }
    if has("anti_tank") {
        add(
            pressure(t.tank_hp, 30.0, 80.0) * 16.0,
            format!("Can yığanı eritir: {} (%{})", names(threats, ThreatKey::TankHp), num(t.tank_hp)),
            false,
        );
    }
    if s.val(ArmorPen) != 0.0 || has("armor_shred") {
        add(
            pressure(t.armor_stack, 15.0, 60.0) * 20.0 * pen_timing,
            format!(
                "Zırhı deler: {} zırh kasıyor (%{})",
                names(threats, ThreatKey::ArmorStack),
                num(t.armor_stack)
            ),
            false,
        );
    }
    if s.val(MagicPenPct) != 0.0 || has("mr_shred") {
        add(
            pressure(t.mr_stack, 15.0, 60.0) * 20.0 * pen_timing,
            format!(
                "Büyü direncini deler: {} (%{})",
                names(threats, ThreatKey::MrStack),
                num(t.mr_stack)
            ),
            false,
        );
    }

    let danger = pressure(t.burst, 35.0, 80.0);
    if has("stasis") || has("anti_burst") || has("lifeline") {
        // Malmortius yalnızca büyü hasarına karşı kalkan verir.
        let magic_only = has("lifeline") && mr != 0.0;
        let share = if magic_only { t.ap_damage / 100.0 } else { 1.0 };
        add(
            danger * 13.0 * share * guard,
            format!(
                "Anlık hasara karşı hayatta tutar: {} (%{})",
                names(threats, ThreatKey::Burst),
                num(t.burst)
            ),
            true,
        );
    }
    // Şamata'da zincirleme kontrol tek kullanımlık savunmanın değerini artırmaz.
    let single_use_cc = ctx.snapshot.game_mode != GameMode::AramMayhem;
    if single_use_cc && has("spell_shield") {
        add(
            pressure(t.hard_cc, 40.0, 90.0) * 11.0 * guard,
            format!(
                "Büyü kalkanı kontrolü keser: {} (%{})",
                names(threats, ThreatKey::HardCc),
                num(t.hard_cc)
            ),
            true,
        );
    }
    if (single_use_cc && has("cleanse")) || s.val(Tenacity) != 0.0 {
        add(
            pressure(t.hard_cc, 45.0, 90.0) * if has("cleanse") { 14.0 } else { 8.0 } * guard,
            format!(
                "Kontrol etkilerini kısaltır/siler: {} (%{})",
                names(threats, ThreatKey::HardCc),
                num(t.hard_cc)
            ),
            true,
        );
    }
    if armor >= 20.0 {
        add(
            (pressure(t.ad_damage, 45.0, 85.0) * 16.0 * guard) / (1.0 + armor_held / 200.0),
            format!("AD tehdidi {}/100 · {}", num(t.ad_damage), names(threats, ThreatKey::AdDamage)),
            true,
        );
    }
    if mr >= 20.0 {
        add(
            (pressure(t.ap_damage, 45.0, 85.0) * 16.0 * guard) / (1.0 + mr_held / 200.0),
            format!("AP tehdidi {}/100 · {}", num(t.ap_damage), names(threats, ThreatKey::ApDamage)),
            true,
        );
    }
    if has("anti_crit") || has("as_slow") {
        add(
            pressure(t.auto_attack, 30.0, 75.0) * 10.0,
            format!("Düz vuruşçuları zayıflatır: {}", names(threats, ThreatKey::AutoAttack)),
            true,
        );
    }

    if let Some(fed) = threats.fed_threats.first() {
        use crate::data::champions::DamageClass;
        if (fed.damage_type != DamageClass::Ap && armor >= 20.0) || (fed.damage_type != DamageClass::Ad && mr >= 20.0) {
            add(
                5.0 * guard,
                format!("Öne geçen {} ({}) tehdidine karşı koruma", fed.champion_name, fed.kda),
                true,
            );
        }
    }
    // Yanlış delme türü kontra sayılmaz.
    if physical || s.val(ArmorPen) == 0.0 {
        hits.sort_by(|a, b| desc(a.value, b.value));
        hits
    } else {
        vec![]
    }
}

struct Synergy {
    value: f64,
    reasons: Vec<String>,
}

fn synergy(item: &CatalogItem, ctx: &ItemContext) -> Synergy {
    use StatKey::{Ad, Ap, Mana};
    let mut value = 0.0;
    let mut by: Vec<String> = Vec::new();
    let mut penalty = 0.0;
    let mut top_impact = 0.0;
    let mut explanation = String::new();
    if let Some(signals) = &ctx.signals {
        let s = &item.stats;
        if signals.hp_cards && s.val(StatKey::Hp) != 0.0 && ctx.build.weights[StatKey::Hp] >= 0.3 {
            value += (s.val(StatKey::Hp) / 50.0).min(12.0);
            by.push(
                if signals.conversion {
                    "Zombeyin için ilave can"
                } else {
                    "Canla güçlenen eklenti"
                }
                .into(),
            );
        }
        if signals.heal_cards && item.has_passive("heal_amp") {
            value += if signals.vamp { 13.0 } else { 8.0 };
            by.push("Eklentiden gelen iyileştirmeyi artırır".into());
        }
        if signals.healing_damage && (s.val(StatKey::Omnivamp) != 0.0 || s.val(StatKey::Lifesteal) != 0.0 || item.base_id == 4633) {
            value += 10.0;
            by.push("İyileşmeyi hasara dönüştürür".into());
        }
    }
    let weights = &ctx.build.weights;
    let parts = resolve_stats(&item.stats, weights);
    let total_gold = parts.iter().fold(0.0, |sum, (key, amount)| sum + amount * key.gold());
    // Eşyanın kıyısında duran birkaç puanlık nitelik sinerji sayılmaz.
    let useful = |key: StatKey| weights[key] > 0.3 && item.stats.val(key) * key.gold() >= total_gold * 0.2;
    for entry in &ctx.picked {
        if entry.api_name == "NoManaNoProblem" && item.stats.val(Mana) != 0.0 && item.stats.val(Ap) != 0.0 && weights[Ap] > weights[Ad] {
            let bonus_ap = item.stats.val(Mana) / 10.0;
            value += f64::min(10.0, bonus_ap * 0.125);
            by.insert(
                0,
                if item.base_id == 3003 {
                    format!("Başmelek +{} YG → Seraph +100 YG", num(bonus_ap))
                } else {
                    format!("{} (+{} YG)", entry.name_tr, num(bonus_ap))
                },
            );
            continue;
        }
        if ctx.signals.as_ref().is_some_and(|a| a.speed_conversion)
            && entry.api_name.strip_prefix("ARAM_").unwrap_or(&entry.api_name) == "BigShot"
        {
            continue;
        }
        if let Some((impact, reason)) = rule_adjustment(entry, item, ctx) {
            if impact > 0.0 {
                value += impact;
            } else {
                penalty += impact;
            }
            if impact.abs() > top_impact {
                top_impact = impact.abs();
                explanation = reason;
            }
            continue;
        }
        let profile = augment_profile(entry);
        if profile.item_ids.contains(&item.base_id) {
            value += 20.0;
            by.insert(0, entry.name_tr.clone());
            continue;
        }
        let hits = profile
            .wants
            .iter()
            .filter(|&&want| {
                !ctx.signals.as_ref().is_some_and(|signals| {
                    (want == "crit" && signals.crit >= 100.0) || (want == "as" && !profile.needs.contains(&"attacks"))
                })
            })
            .filter(|&&want| match want {
                "adaptive" => useful(Ad) || useful(Ap),
                "on_hit" | "dot" | "stasis" | "spellblade" => item.has_passive(want),
                _ => StatKey::parse(want).is_some_and(useful),
            })
            .count();
        if hits > 0 {
            value += 4.0 + hits as f64 * 2.0;
            by.push(entry.name_tr.clone());
        }
    }
    let mut reasons = if by.is_empty() {
        vec![]
    } else {
        let list: Vec<String> = unique(by).into_iter().take(2).collect();
        vec![format!("Eklenti sinerjisi: {}", list.join(" + "))]
    };
    if !explanation.is_empty() {
        reasons.insert(0, explanation);
    }
    Synergy {
        value: f64::min(30.0, value) + penalty.max(-32.0),
        reasons,
    }
}

/// Sıra dışı build'de herkesin aldığı eşya ölçüt değildir.
fn popularity(item: &CatalogItem, ctx: &ItemContext) -> Effect {
    if ctx.build.off_meta {
        Effect::default()
    } else {
        opgg_item_effect(ctx.opgg, item.base_id, &ctx.build.champ.name)
    }
}

struct HeartsteelFit {
    value: f64,
    reason: String,
    close: usize,
}

/// ARAM'da birkaç saniye yakın kalıp normal saldırıyla yük alma fırsatı.
/// Göreli ağırlıklar konum ölçümü veya kesin yük sayısı değildir.
fn heartsteel_fit(ctx: &ItemContext, stat_score: f64) -> HeartsteelFit {
    use StatKey::*;
    let (snapshot, build) = (ctx.snapshot, &ctx.build);
    let opponents = list_enemies(snapshot);
    let mut close: Vec<String> = Vec::new();
    let (mut targets, mut hp_counters, mut durable, mut tanks) = (0.0, 0, 0, 0);
    for player in &opponents {
        let enemy = champion_of(player);
        if enemy.id == 0 {
            continue;
        }
        let front = matches!(enemy.role, ChampRole::Tank | ChampRole::Bruiser);
        let reach = enemy.attack_range.unwrap_or(if enemy.ranged { 550.0 } else { 175.0 });
        let items = player_items(Some(player));
        let gear: Vec<Item> = items.iter().copied().filter(|i| is_finished(i)).collect();
        let tank_gear = gear
            .iter()
            .any(|i| i.stats.val(Hp) >= 500.0 || i.stats.val(Armor) >= 40.0 || i.stats.val(Mr) >= 40.0);
        let glass = !gear.is_empty()
            && !tank_gear
            && gear
                .iter()
                .all(|i| i.stats.val(Ap) != 0.0 || i.stats.val(Lethality) != 0.0 || i.stats.val(Crit) != 0.0);
        let contact = if reach <= 250.0 {
            if glass {
                0.35
            } else if front {
                1.0
            } else {
                0.65
            }
        } else if reach <= 425.0 && front {
            0.8
        } else if enemy.has("dash") && enemy.role == ChampRole::Assassin {
            0.4
        } else {
            0.08
        };
        targets += contact;
        if contact >= 0.65 && tank_gear {
            durable += 1;
        }
        if contact >= 0.65 && (tank_gear || enemy.role == ChampRole::Tank) {
            tanks += 1;
        }
        if contact >= 0.65 {
            close.push(enemy.name.clone());
        }
        if items.iter().any(|i| [3153, 6653].contains(&i.base_id)) {
            hp_counters += 1;
        }
    }
    let range = build.native.attack_range.unwrap_or(if build.native.ranged { 550.0 } else { 175.0 });
    let access = 1.0 - f64::min(0.7, f64::max(0.0, range - 375.0) / 350.0);
    let durability = f64::min(1.0, build.weights[Hp]);
    let planned = finished_count(&ctx.inventory) as f64 - finished_count(&build.owned) as f64;
    let minutes = snapshot.game_time / 60.0 + planned * 4.0;
    let runway = unit((19.0 - minutes) / 13.0);
    let converted = ctx
        .picked
        .iter()
        .any(|a| a.id == 3063 && snapshot.game_mode == GameMode::AramMayhem);
    let exposure = f64::min(1.0, targets / 3.5) * access * durability;
    // Harcanan çatışma süresi arttıkça anlık vuruş kalır, kalıcı canın getirisi azalır.
    let opportunity = f64::max(0.0, 100.0 - stat_score) * 0.85 * exposure;
    let hp_damage = build.champ.has("hp_stacker") && build.champ.has("shielding") && build.weights[Ad] > build.weights[Ap];
    let isolated = opponents.len() >= 4 && close.len() < 2;
    let anchor = isolated && durable > 0 && hp_damage;
    let shared_front = build.champ.role == ChampRole::Bruiser && !hp_damage && ctx.front_allies > 0 && tanks < 2;
    let value = if converted {
        -24.0
    } else {
        opportunity * (0.25 + 0.75 * runway) * (if shared_front { 0.5 } else { 1.0 })
            - 6.0 * (1.0 - runway)
            - 4.0 * hp_counters as f64
            - 10.0 * f64::max(0.0, 1.0 - targets / 2.0)
            + (if isolated {
                if anchor {
                    14.0 * runway
                } else {
                    -14.0
                }
            } else {
                0.0
            })
    };
    let reason = if converted {
        "Boğulmuşun Nefesi ilave canı zırh deşmeye çevirir".to_string()
    } else {
        let mut text = if close.is_empty() {
            "Yakın temas fırsatı az".to_string()
        } else {
            format!("Yakında kalabilecek {} rakip ({})", close.len(), close.join(", "))
        };
        text += if runway >= 0.65 {
            " · erken yük biriktirme"
        } else {
            " · yük biriktirme süresi kısalıyor"
        };
        text += if anchor {
            " · dayanıklı hedef ve canla güçlenen dövüşçü"
        } else if isolated {
            " · düzenli yük almak zor"
        } else {
            ""
        };
        if hp_counters > 0 {
            text += &format!(" · {hp_counters} rakipte cana bağlı hasar eşyası");
        }
        text
    };
    HeartsteelFit {
        value,
        reason,
        close: close.len(),
    }
}

fn crit_route(ctx: &ItemContext) -> bool {
    let style = ctx.snapshot.build_style.unwrap_or_default();
    let w = &ctx.build.weights;
    ctx.snapshot.game_mode == GameMode::AramMayhem
        && !ctx.build.full_w
        && (style == BuildStyle::Crit
            || (style == BuildStyle::Auto && w[StatKey::Ad] > w[StatKey::Ap] && w[StatKey::Ad] >= 0.7 && w[StatKey::Crit] >= 0.7))
}

fn mayhem_fit(item: &CatalogItem, ctx: &ItemContext, reasons: &mut Vec<String>) -> f64 {
    use StatKey::*;
    let (champ, weights) = (&ctx.build.champ, &ctx.build.weights);
    let has = |t: &str| champ.has(t);
    let mut bonus = |value: f64, reason: String| {
        reasons.push(reason);
        value
    };
    let held: Vec<Item> = ctx.inventory.iter().copied().filter(|i| is_finished(i)).collect();
    if item.base_id == 3031 && held.is_empty() && !crit_route(ctx) && !ctx.picked.iter().any(|a| a.id == 1336) {
        return bonus(-22.0, "İlk alımda yüksek maliyetli. Önce temel hasarını oluştur.".into());
    }
    if crit_route(ctx) {
        let crit = stat_sum(&held, Crit);
        if item.base_id == 6676 && held.is_empty() {
            let saving = find_item(3031).map_or(0.0, |edge| {
                remaining_cost(edge, &ctx.build.owned) - remaining_cost(item, &ctx.build.owned)
            });
            return bonus(
                23.0 + (saving / 100.0).clamp(-10.0, 8.0) - 8.0 * pressure(ctx.threats.scores.armor_stack, 30.0, 70.0),
                format!(
                    "İlk eşya: infaz pasifi son vuruşları kolaylaştırır{}",
                    if saving > 0.0 {
                        format!(". Ebedi Kılıç'tan {} altın önce tamamlanır", num(saving))
                    } else {
                        String::new()
                    }
                ),
            );
        }
        if item.base_id == 3031 {
            if held.is_empty() {
                return bonus(-22.0, "Pahalı açılış. Önce kritik şansı veren bir ana eşya tamamla.".into());
            }
            if held.len() <= 2 {
                return bonus(
                    11.0 + (crit / 4.0).min(8.0),
                    format!(
                        "Kritik hasarı için {}. ana eşya. Tamamlanan eşyalardan gelen kritik şansı %{} → %{}.",
                        held.len() + 1,
                        num(crit),
                        num((crit + item.stats.val(Crit)).min(100.0))
                    ),
                );
            }
        }
    }
    match item.base_id {
        2501 | 4633 => {
            let ad = item.base_id == 2501;
            let weight = if ad { weights[Ad] } else { weights[Ap] };
            if weight < 0.7 || ctx.picked.iter().any(|a| a.id == 3063) {
                return 0.0;
            }
            let hp = stat_sum(&held, Hp);
            if hp == 0.0 {
                return 0.0;
            }
            let gain = (hp + item.stats.val(Hp)) * if ad { 0.025 } else { 0.02 };
            let ramp = if !ad && has("dot") { 8.0 } else { 0.0 };
            let key = if ad { Ad } else { Ap };
            return bonus(
                (f64::min(25.0, gain * key.gold() / 55.0) + ramp) * (hp / 700.0).min(1.0),
                format!(
                    "Eşyalardan {} ilave {} (can dönüşümü)",
                    num(round(gain)),
                    if ad { "AD" } else { "AP" }
                ),
            );
        }
        3124 => {
            if has("on_hit") && weights[As] >= 0.7 && held.iter().any(|i| i.has_passive("on_hit")) {
                return bonus(22.0, "Tam yükte her üçüncü saldırı eldeki isabet etkilerini tekrarlar".into());
            }
        }
        3071 => {
            if !ctx.build.full_w && weights[Ad] >= 0.7 && champ.role == ChampRole::Bruiser && ctx.physical_allies > 0 {
                return bonus(
                    ctx.physical_allies.min(2) as f64 * 6.0 + if has("dot") || has("on_hit") { 8.0 } else { 0.0 },
                    "Zırh azaltma takımın fiziksel hasarını da artırır".into(),
                );
            }
        }
        4011 => {
            if !has("on_hit") && !has("attack_speed") {
                return -14.0;
            }
        }
        3107 => {
            if has("ally_support") && ctx.front_allies > 0 {
                return bonus(
                    ctx.front_allies.min(3) as f64 * 5.0,
                    "Ön saftaki takım arkadaşlarına alan iyileştirmesi".into(),
                );
            }
        }
        3179 => {
            if !has("stealth") {
                return -9.0;
            }
        }
        6698 => {
            if !champ.ranged && champ.role == ChampRole::Assassin && has("dash") {
                return bonus(6.0, "Yakına girince alan hasarı".into());
            }
        }
        3031 => {
            if has("attack_speed") && held.is_empty() && ctx.build.totals[Crit] == 0.0 {
                return -8.0;
            }
        }
        3153 => {
            if has("attack_speed") && held.is_empty() && weights[Ad] >= 0.7 && ctx.threats.scores.tank_hp > 10.0 {
                return bonus(
                    9.0 * pressure(ctx.threats.scores.tank_hp, 10.0, 30.0),
                    "Ön hatta karşı saldırı hızı ve mevcut cana bağlı vuruş".into(),
                );
            }
        }
        3116 => {
            if has("dot") && weights[Ap] >= 0.75 && held.iter().any(|i| i.base_id == 6653) {
                return bonus(
                    if has("hp_stacker") { 22.0 } else { 12.0 },
                    "Sürekli yetenek hasarı yavaşlatmayı yeniler".into(),
                );
            }
        }
        _ => {}
    }
    0.0
}

fn observed_fit(item: &CatalogItem, ctx: &ItemContext, reasons: &mut Vec<String>) -> f64 {
    use StatKey::*;
    let Some(a) = &ctx.signals else {
        return 0.0;
    };
    let s = &item.stats;
    let w = &ctx.build.weights;
    let durability = if ctx.snapshot.build_style.unwrap_or_default() == BuildStyle::Auto {
        a.durability
    } else {
        0.0
    };
    let mut change = 0.0;
    let mut add = |points: f64, why: &str| {
        change += points;
        if !why.is_empty() {
            reasons.push(why.into());
        }
    };
    if durability != 0.0 {
        if s.val(Hp) != 0.0 || s.val(Armor) != 0.0 || s.val(Mr) != 0.0 {
            add(
                durability * (s.val(Hp) / 80.0 + if s.val(Armor) != 0.0 || s.val(Mr) != 0.0 { 5.0 } else { 0.0 }).min(13.0),
                "Can ağırlıklı envanteri dayanıklılıkla tamamlar",
            );
        } else if s.val(MagicPenPct) != 0.0 || s.val(ArmorPen) != 0.0 || s.val(MagicPen) != 0.0 || s.val(Lethality) != 0.0 {
            add(-24.0 * durability, "Saf delme, can ağırlıklı dizilime dayanıklılık katmıyor");
        } else if s.val(Ap) != 0.0 || s.val(Ad) != 0.0 {
            // This adjustment intentionally has no separate user-facing reason.
            add(-12.0 * durability, "");
        }
    }
    if a.vamp && item.has_passive("lifeline") && s.val(Mr) == 0.0 && w[Ad] >= 0.7 && a.crit + crit_grant(ctx) >= 100.0 {
        add(
            4.0 * pressure(ctx.threats.scores.burst, 35.0, 75.0),
            "Kritik şansı dolduktan sonra kalkan, can çalmak için zaman kazandırır",
        );
    }
    if a.vamp && item.has_passive("stasis") && w[Ap] >= 0.7 && ctx.build.champ.has("dot") {
        add(6.0, "Sürekli hasar diziliminde yoğun saldırıyı duraklamayla atlatabilirsin");
    }
    if a.hp != 0.0
        && [4633, 2501].contains(&item.base_id)
        && w[if item.base_id == 4633 { Ap } else { Ad }] >= 0.7
        && !ctx.picked.iter().any(|p| p.id == 3063)
    {
        add((a.hp / 70.0).min(13.0), "Mevcut ilave canı hasara çevirir");
    }
    if a.vamp && item.has_passive("heal_amp") && w[Hp] >= 0.4 {
        add(9.0, "Mevcut sömürünün iyileştirmesini artırır");
    }
    if a.speed != 0.0 && w[As] >= 0.3 && durability < 1.0 && (s.val(As) != 0.0 || item.has_passive("on_hit")) {
        add(
            (1.0 - durability) * (a.speed / 4.0).min(14.0),
            "Aldığın saldırı hızını isabet odaklı kullanır",
        );
    }
    if a.cast >= 2 && a.speed == 0.0 && !a.speed_conversion && (s.val(As) != 0.0 || item.has_passive("on_hit")) {
        add(
            if a.attack_cards { -10.0 } else { -16.0 },
            "Mevcut eşyaların yetenek kullanımına odaklı",
        );
    }
    if a.crit >= 100.0 && s.val(Crit) != 0.0 && item.base_id != 3031 && !(a.speed_conversion && s.val(As) != 0.0) {
        reasons.push("Tam yükte kritik şansı dolduğu için fazlasına puan verilmedi".into());
    }
    let skipped = ctx.snapshot.skipped_buys.get(&item.base_id).copied().unwrap_or(0);
    if skipped > 0 && !ctx.snapshot.plan.as_ref().is_some_and(|p| p.locked.contains(&item.base_id)) {
        let paid = 1.0 - remaining_cost(item, &ctx.build.owned) / item.cost.max(1.0);
        change += -(skipped as f64 * 11.0).min(26.0) * (1.0 - paid.max(0.0));
        reasons.push("Daha önce başka ana eşya seçtin, önceliği düşürüldü".into());
    }
    change.clamp(-45.0, 24.0)
}

// Ranking weights use completed purchases, including prior projected path steps.
fn conversion_fit(item: &CatalogItem, ctx: &ItemContext, reasons: &mut Vec<String>) -> f64 {
    use StatKey::*;
    let Some(a) = &ctx.signals else {
        return 0.0;
    };
    if !a.speed_conversion && !a.hp_growth {
        return 0.0;
    }
    let gear: Vec<Item> = ctx.inventory.iter().copied().filter(|i| is_finished(i)).collect();
    let s = &item.stats;
    let w = &ctx.build.weights;
    let mut bonus = 0.0;
    if a.speed_conversion && s.val(As) != 0.0 && !ctx.build.full_w && w[Ad] >= w[Ap] && w[Ad] >= 0.5 {
        let crit = (crit_grant(ctx) + stat_sum(&gear, Crit)).min(100.0);
        let chance = crit / 100.0;
        let ad = stat_sum(&gear, Ad);
        let leverage = 0.15 + 0.89 * chance * chance * (ad / 210.0).min(1.0);
        bonus += s.val(As) * leverage;
        if s.val(Ad) != 0.0 {
            bonus += chance * chance * (s.val(As) / 45.0).min(1.0) * ((210.0 - ad).max(0.0) / 65.0).min(1.0) * (s.val(Ad) / 4.0).min(12.0);
        }
        if item.has_passive("spellblade") {
            bonus *= 0.74;
        }
        reasons.push(format!(
            "İtibarlı, %{} saldırı hızını kritik hasarına çevirir. {}",
            num(s.val(As)),
            if crit >= 100.0 {
                "Kritik şansı tam yükte dolsa da dönüşüm sürer."
            } else {
                "Kritik şansın yükseldikçe dönüşüm daha değerli."
            }
        ));
    }
    if a.hp_growth && s.val(Hp) != 0.0 && !ctx.picked.iter().any(|p| p.id == 3063) && (w[Hp] >= 0.45 || a.hp >= 600.0) {
        let hp = stat_sum(&gear, Hp);
        let rift = gear.iter().any(|i| i.base_id == 4633);
        let mail = gear.iter().any(|i| i.base_id == 2501);
        let regen = item.base_id == 3083;
        let pool = (hp + s.val(Hp))
            * if regen || gear.iter().any(|i| i.base_id == 3083) {
                1.12
            } else {
                1.0
            };
        let converts_ap = item.base_id == 4633 && w[Ap] >= 0.7;
        let converts_ad = item.base_id == 2501 && w[Ad] >= 0.7;
        bonus += (s.val(Hp) / 55.0).min(18.0);
        if regen {
            bonus += 18.0 * pressure(pool, 1400.0, 2000.0);
            reasons.push(format!(
                "Lokomotif yüklerini korumak için can ve çatışma dışında yenilenme. {}",
                if pool >= 2000.0 {
                    "Eşya canı 2000 eşiğini karşılıyor."
                } else {
                    "Yenilenme için 2000 ilave can gerekli."
                }
            ));
        } else if converts_ap || converts_ad {
            bonus += 10.0 * pressure(hp, 0.0, 1000.0);
            reasons.push(format!(
                "Lokomotif ile biriken ilave can {} dönüşür.",
                if converts_ap { "yetenek gücüne" } else { "saldırı gücüne" }
            ));
        } else {
            reasons.push("Lokomotif yüklerini korumak için ek can.".into());
        }
        if rift || mail {
            let points = round(s.val(Hp) * if rift { 0.02 } else { 0.025 });
            bonus += (points / 2.0).min(12.0);
            reasons.push(format!(
                "Eşyanın kendi canı {} sağlar.",
                if rift {
                    format!("Vadiyaran ile +{} AP", num(points))
                } else {
                    format!("Kanzırh ile +{} AD", num(points))
                }
            ));
        }
    }
    bonus
}

pub fn score_item(item: Item, ctx: &ItemContext) -> ItemScore {
    use StatKey::*;
    let build = &ctx.build;
    let StatFit { fit, purity, top } = stat_fit(item, ctx);
    let hits = counter_hits(item, ctx);
    let aug = synergy(item, ctx);
    let mut reasons: Vec<String> = Vec::new();

    let mut passive = 0.0;
    let p = &build.passives;
    for (key, value) in [
        ("on_hit", p.on_hit),
        ("dot", p.dot),
        ("spellblade", p.spellblade),
        ("heal_amp", p.heal_amp),
        ("ult_haste", p.ult_haste),
        ("stasis", p.stasis),
    ] {
        if item.has_passive(key) {
            passive += value * if key == "spellblade" { 12.0 } else { 8.0 };
        }
    }
    if item.has_passive("ally") && ![3181, 3430].contains(&item.base_id) {
        passive += p.ally * 14.0;
    }
    if item.has_passive("anti_tank") {
        passive += 3.0;
    }
    // Savunma eşyası tek başına hasarcıya kontra kazandırmamalı: uyumsuzsa etki de kısılır.
    let counter_raw = hits
        .iter()
        .enumerate()
        .fold(0.0, |s, (i, h)| s + h.value * if i == 0 { 1.0 } else { 0.65 });
    let counter = f64::min(36.0, counter_raw) * f64::min(1.0, purity / 0.6);

    let legendaries = finished_count(&ctx.inventory);
    let mode = ctx.snapshot.game_mode;
    let mut build_bonus = if mode == GameMode::AramMayhem {
        mayhem_fit(item, ctx, &mut reasons)
    } else {
        0.0
    };
    let item_hp = item.stats.val(Hp);
    if build.full_w && item_hp != 0.0 && item.base_id != 3084 {
        reasons.push("Full W için can ve ilave saldırı gücü".into());
        // Benzer stat veriminde daha yüksek canı ayırt et.
        build_bonus += (item_hp - 400.0) / 50.0;
        if item.base_id == 3053 {
            // Katalogda pasif AD sayısal değil. Can Simidi'nin değerini biriken canla ölçekle.
            let hp = stat_sum(ctx.inventory.iter().filter(|i| is_finished(i)), Hp);
            build_bonus += 8.0 + 12.0 * pressure(hp, 400.0, 1400.0);
            reasons.insert(
                0,
                "Pasiften saldırı gücü ve W kullanana kadar koruyabilecek Can Simidi kalkanı".into(),
            );
        }
    }
    if build.weights[Ap] > build.weights[Ad] && build.weights[Ap] >= 0.75 {
        build_bonus += ap_item_fit(item, ctx, &mut reasons);
    }
    let lethality = item.stats.val(Lethality);
    let armor_stack = ctx.threats.scores.armor_stack;
    if lethality != 0.0 {
        // Sabit delme, zırh yığan rakibe karşı erir.
        build_bonus -= pressure(armor_stack, 20.0, 65.0) * 10.0;
        if build.champ.role != ChampRole::Assassin {
            build_bonus -= 4.0;
        } else if ctx.threats.enemy_count > 0 && armor_stack < 30.0 {
            build_bonus += (lethality / 18.0) * 7.0;
            reasons.push(format!("Rakip zırhı düşük (%{}): sabit delme tam verimli", num(armor_stack)));
        }
    }
    let paid = if item.cost > 0.0 {
        1.0 - remaining_cost(item, &build.owned) / item.cost
    } else {
        0.0
    };
    if paid >= 0.12 {
        build_bonus += paid * 16.0;
        reasons.push(format!("Bileşenlerinin %{} kadarı elinde", num(round(paid * 100.0))));
    }
    if item.base_id == 3089 && build.totals[Ap] >= 100.0 {
        build_bonus += f64::min(9.0, build.totals[Ap] / 30.0);
        reasons.push(format!("Elindeki {} yetenek gücünü %30 büyütür", num(round(build.totals[Ap]))));
    }
    if item.base_id == 3031 && build.totals[Crit] + crit_grant(ctx) >= 25.0 && !(crit_route(ctx) && legendaries <= 2) {
        let current_crit = (build.totals[Crit] + crit_grant(ctx)).min(100.0);
        build_bonus += (current_crit / 8.0).min(8.0);
        reasons.push(format!(
            "Eklentiler dahil yaklaşık %{} kritik şansını güçlendirir",
            num(round(current_crit))
        ));
    }
    // Yüzde delme ilk eşya olarak zayıf, ilerleyen eşyalarda güçlüdür.
    if item.stats.val(ArmorPen) != 0.0 || item.stats.val(MagicPenPct) != 0.0 {
        let early_mr = item.stats.val(MagicPenPct) != 0.0 && ctx.threats.scores.mr_stack >= 35.0;
        if legendaries >= 2 {
            build_bonus += 4.0;
        } else if legendaries == 0 && !early_mr {
            build_bonus -= 8.0;
        }
    }
    // Yığılan eşyalar erken alınmalı.
    if item.base_id == 3003 && build.weights[Ap] > build.weights[Ad] && ctx.picked.iter().any(|a| a.api_name == "NoManaNoProblem") {
        // Dönüşümde gelen ilave mana, yük biriktirme süresi nedeniyle indirimli.
        let extra_mana = find_item(3040).map_or(0.0, |i| i.stats.val(Mana)) - item.stats.val(Mana);
        build_bonus += f64::max(0.0, extra_mana / 10.0) * 0.06;
    } else if item.base_id == 3084 && uses_opgg(mode) {
        let stacking = heartsteel_fit(ctx, 8.0 + fit * 52.0);
        build_bonus += stacking.value;
        reasons.insert(0, stacking.reason);
    } else if item.groups.iter().any(|g| g == "manaflow") || [3084, 6657].contains(&item.base_id) {
        build_bonus += if legendaries == 0 { 4.0 } else { -5.0 };
    }
    if !build.champ.ranged && [3085, 3094, 2523].contains(&item.base_id) {
        build_bonus -= 30.0;
    }
    if build.champ.ranged
        && (item.groups.iter().any(|g| g == "hydra") || item.base_id == 3053 || (item.base_id == 3084 && !uses_opgg(mode)))
    {
        build_bonus -= 10.0;
    }

    let defensive = hits.first().is_some_and(|h| h.defensive);
    let counter_reasons: Vec<String> = hits.into_iter().take(2).map(|h| h.reason).collect();
    // En ağır basan gerekçe başa gelir; overlay yalnızca ilkini gösterir.
    if counter > aug.value {
        reasons.splice(0..0, counter_reasons);
        reasons.extend(aug.reasons);
    } else if build_bonus > aug.value && !reasons.is_empty() {
        reasons.extend(aug.reasons);
        reasons.extend(counter_reasons);
    } else {
        reasons.splice(0..0, aug.reasons.into_iter().chain(counter_reasons));
    }
    let mut adjustment = Vec::new();
    build_bonus += observed_fit(item, ctx, &mut adjustment);
    let mut conversions = Vec::new();
    let conversion = conversion_fit(item, ctx, &mut conversions);
    reasons.splice(0..0, conversions.into_iter().chain(adjustment));
    let real = popularity(item, ctx);
    reasons.extend(real.reason);
    let learned = learned_item_effect(ctx.snapshot.learned.as_ref(), mode, &build.champ, item.base_id);
    reasons.extend(learned.reason);
    if !top.is_empty()
        && !ctx
            .signals
            .as_ref()
            .is_some_and(|a| a.durability != 0.0 && item.stats.val(Hp) == 0.0 && item.stats.val(Armor) == 0.0 && item.stats.val(Mr) == 0.0)
    {
        let list = unique(top.iter().map(|k| stat_name(*k)));
        reasons.push(format!("{} build'ine uygun: {}", build.direction, list.join(" + ")));
    }

    ItemScore {
        score: 8.0 + fit * 52.0 + passive + counter + aug.value + conversion + build_bonus + real.value + learned.value,
        counter,
        synergy: aug.value + conversion,
        defensive,
        reasons,
    }
}

// Aynı alışveriş sırasındaki önceki öneriler de mana ihtiyacını karşılayabilir.
fn ap_item_fit(item: &CatalogItem, ctx: &ItemContext, reasons: &mut Vec<String>) -> f64 {
    let champ = &ctx.build.champ;
    let passives = &ctx.build.passives;
    let ThreatProfile {
        fragile,
        enemy_count,
        scores,
        ..
    } = ctx.threats;
    let has = |t: &str| champ.has(t);
    let sustained = has("dot") && (has("anti_tank") || !has("burst"));
    let exposed = fragile.len() >= 4 && fragile.len() as f64 / *enemy_count as f64 >= 0.8 && scores.mr_stack < 25.0;
    let mana_needed = champ.uses_mana && !ctx.inventory.iter().any(|i| is_finished(i) && i.stats.val(StatKey::Mana) != 0.0);
    match item.base_id {
        6653 => {
            if sustained {
                reasons.push(format!("{} sürekli hasarla Liandry yanmasını yeniler", champ.name));
            }
            let base = if sustained {
                21.0
            } else if has("dot") {
                8.0
            } else {
                0.0
            };
            base + 10.0 * pressure(scores.tank_hp, 15.0, 50.0)
        }
        3135 => {
            if scores.mr_stack >= 25.0 {
                reasons.push("Yüzde büyü nüfuzu yüksek büyü direncine karşı etkili".into());
            }
            13.0 * pressure(scores.mr_stack, 12.0, 45.0) + 5.0 * pressure(scores.tank_hp, 25.0, 65.0)
        }
        3118 => {
            if passives.ult_haste < 1.0 {
                return -5.0;
            }
            reasons.push(format!("{} için daha sık ulti ve ulti hasarı", champ.name));
            15.0
        }
        6655 => {
            if !champ.uses_mana || sustained {
                return -8.0;
            }
            let need = mana_needed
                && (has("mana_hungry") || has("poke") || (ctx.snapshot.game_mode == GameMode::AramMayhem && has("burst") && champ.ranged));
            if need {
                reasons.push(format!("{} için mana ve uzaktan yetenek hasarı", champ.name));
            }
            let paired = ctx.inventory.iter().any(|i| i.base_id == 4646);
            let value = if !need {
                0.0
            } else if has("mana_hungry") {
                19.0
            } else if has("burst") && !has("poke") {
                16.0
            } else {
                13.0
            };
            value
                + if exposed {
                    5.0
                } else if paired {
                    -12.0
                } else {
                    0.0
                }
        }
        4646 => {
            let paired = ctx.inventory.iter().any(|i| i.base_id == 6655);
            if paired && !exposed {
                return -14.0;
            }
            if !has("burst") && !has("poke") {
                return 0.0;
            }
            if exposed {
                reasons.push(format!("{} kırılgan rakibe karşı ani hasar", fragile.len()));
            }
            if exposed {
                17.0
            } else if fragile.len() >= 3 {
                6.0
            } else {
                0.0
            }
        }
        _ => 0.0,
    }
}

/// Şampiyonun kullanamayacağı nitelik ağırlıklı eşyaları eler (AD suikastçıya Çelikyürek vb.).
fn is_usable(item: Item, ctx: &ItemContext) -> bool {
    if ctx.snapshot.plan.as_ref().is_some_and(|p| p.rejected.contains(&item.base_id)) {
        return false;
    }
    if ctx.build.full_w && item.kind != ItemKind::Boots {
        // W için hem azami can hem ilave AD. Sterak pasiften AD, Çelikyürek yüklerden can sağlar.
        if item.base_id == 3084 {
            let fit = heartsteel_fit(ctx, 8.0 + stat_fit(item, ctx).fit * 52.0);
            return fit.value > 0.0 && fit.close > 0;
        }
        if item.stats.val(StatKey::Hp) == 0.0 || (item.stats.val(StatKey::Ad) == 0.0 && item.base_id != 3053) {
            return false;
        }
    }
    if ctx.snapshot.game_mode == GameMode::AramMayhem && item.has_passive("cleanse") {
        return false;
    }
    let manaflow = item.groups.iter().any(|g| g == "manaflow");
    if manaflow && ctx.build.owned.iter().any(|i| i.base_id == 3040) {
        return false;
    }
    if manaflow && !ctx.build.champ.uses_mana && !ctx.picked.iter().any(|a| a.id == 3059 && has_rule(a, ctx.snapshot.game_mode)) {
        return false;
    }
    if item.kind == ItemKind::Boots {
        return true;
    }
    if ctx.signals.as_ref().is_some_and(|a| a.speed_conversion)
        && item.stats.val(StatKey::As) != 0.0
        && item.stats.val(StatKey::Crit) != 0.0
        && crit_route(ctx)
    {
        return true;
    }
    let linked = ctx
        .picked
        .iter()
        .any(|p| item_profile(p, ctx.snapshot.game_mode).item_ids.contains(&item.base_id));
    linked
        || stat_fit(
            item,
            &ItemContext {
                inventory: vec![],
                ..ctx.clone()
            },
        )
        .purity
            >= 0.5
}

/// Eldeki bileşenlerin değerini düşerek tamamlama maliyetini hesaplar.
fn remaining_cost(item: &CatalogItem, owned: &[Item]) -> f64 {
    fn discount(id: i64, pool: &mut HashMap<i64, Vec<Item>>) -> f64 {
        if let Some(held) = pool.get_mut(&id).and_then(Vec::pop) {
            return held.cost;
        }
        find_item(id).map_or(0.0, |i| i.from.iter().fold(0.0, |s, &child| s + discount(child, pool)))
    }
    let mut pool: HashMap<i64, Vec<Item>> = HashMap::new();
    for i in owned.iter().filter(|i| matches!(i.kind, ItemKind::Component | ItemKind::Other)) {
        pool.entry(i.id).or_default().push(i);
    }
    let saved = item.from.iter().fold(0.0, |s, &id| s + discount(id, &mut pool));
    f64::max(0.0, item.cost - saved)
}

fn priority_of(result: &ItemScore) -> RecommendationPriority {
    use RecommendationPriority::*;
    if result.counter >= 13.0 && !result.defensive {
        MustCounter
    } else if result.synergy >= 8.0 && result.synergy >= result.counter {
        AugmentSynergy
    } else if result.counter >= 8.0 {
        if result.defensive {
            Defense
        } else {
            MustCounter
        }
    } else {
        Core
    }
}

fn score_any(item: Item, ctx: &ItemContext) -> ItemScore {
    if item.kind == ItemKind::Boots {
        score_boots(item, ctx)
    } else {
        score_item(item, ctx)
    }
}

fn display_score(score: f64) -> f64 {
    clamp(round(score), 0.0, 100.0)
}

pub fn recommend_situational_items(
    snapshot: &LiveGameSnapshot,
    picked: &[AugmentCatalogEntry],
    threats: &ThreatProfile,
    opgg: Option<&OpggData>,
) -> Vec<ItemRecommendation> {
    if snapshot.players.is_empty() {
        return vec![];
    }
    let mut ctx = create_item_context(snapshot, picked, threats, opgg);
    let owned = ctx.build.owned.clone();
    let mode = snapshot.game_mode;
    let mut remaining: Vec<Item> = shop_pool(mode)
        .iter()
        .copied()
        .filter(|i| !optional_only(i, mode) && !owned.iter().any(|o| o.base_id == i.base_id) && is_usable(i, &ctx))
        .collect();

    let mut path: Vec<ItemRecommendation> = Vec::new();
    // Sırayla seçilir: her öneri bir sonrakini etkiler (ikinci Ağır Yara, ikinci delme, %100 üstü kritik elenir).
    let taken = owned.iter().filter(|i| is_finished(i) || i.kind == ItemKind::Boots).count();
    let steps = MIN_SUGGESTIONS.max(INVENTORY_SLOTS.saturating_sub(taken));
    let locked_plan = snapshot.plan.as_ref().map_or(&[][..], |p| &p.locked);
    while path.len() < steps && !remaining.is_empty() {
        // Bileşenler (Gözyaşı, Parıltı...) kendi tamamlanmış eşyalarını engellemez.
        let groups: Vec<&String> = ctx.inventory.iter().filter(|i| is_finished(i)).flat_map(|i| &i.groups).collect();
        let has_boots = ctx.inventory.iter().any(|i| i.kind == ItemKind::Boots);
        remaining.retain(|i| !i.groups.iter().any(|g| groups.contains(&g)) && !(i.kind == ItemKind::Boots && has_boots));
        let needs_anti_heal = mode != GameMode::AramMayhem
            && path.len() >= 2
            && threats.scores.healing >= MUST_ANTI_HEAL
            && !ctx.ally_anti_heal
            && !ctx.inventory.iter().any(|i| i.has_passive("anti_heal"));
        let anti_heal: Vec<Item> = if needs_anti_heal {
            remaining.iter().copied().filter(|i| i.has_passive("anti_heal")).collect()
        } else {
            vec![]
        };
        let locked = locked_plan
            .iter()
            .find_map(|id| remaining.iter().copied().find(|i| i.base_id == *id));
        let choices: Vec<Item> = match locked {
            Some(item) => vec![item],
            None if !anti_heal.is_empty() => anti_heal,
            None => remaining.clone(),
        };
        let mut best: Option<(Item, ItemScore)> = None;
        for item in choices {
            let result = score_any(item, &ctx);
            if best.as_ref().is_none_or(|(_, b)| result.score > b.score) {
                best = Some((item, result));
            }
        }
        let Some((item, result)) = best else { break };
        let mut rec = to_recommendation(item, result, snapshot, &owned);
        // Sıra alım sırasıdır; sonraki adım öncekinden yüksek görünmesin.
        if locked_plan.is_empty() {
            rec.score = f64::min(path.last().map_or(100.0, |r| r.score), rec.score);
        }
        path.push(rec);
        ctx.inventory.push(item);
        remaining.retain(|i| i.id != item.id);
    }
    path
}

/// Tek bir eşyanın şu anki puanı; simülasyonda elle seçilen eşyayı öneriyle kıyaslamak için.
pub fn rate_item(
    item: Item,
    snapshot: &LiveGameSnapshot,
    picked: &[AugmentCatalogEntry],
    threats: &ThreatProfile,
    opgg: Option<&OpggData>,
) -> f64 {
    let ctx = create_item_context(snapshot, picked, threats, opgg);
    display_score(score_any(item, &ctx).score)
}

/// Verilen adaylardan puanı yüksekten alçağa sıralı liste.
fn ranked(items: impl IntoIterator<Item = Item>, ctx: &ItemContext) -> Vec<(Item, ItemScore)> {
    let mut list: Vec<(Item, ItemScore)> = items.into_iter().map(|i| (i, score_item(i, ctx))).collect();
    list.sort_by(|a, b| desc(a.1.score, b.1.score));
    list
}

/// Alım sırasına girmeyen en yakın seçenekler; LLM koçu bunların arasından itiraz edebilir.
/// `count` TS'te varsayılan 6.
pub fn alternative_items(
    snapshot: &LiveGameSnapshot,
    picked: &[AugmentCatalogEntry],
    threats: &ThreatProfile,
    path: &[ItemRecommendation],
    opgg: Option<&OpggData>,
    count: usize,
) -> Vec<ItemRecommendation> {
    if snapshot.players.is_empty() {
        return vec![];
    }
    let ctx = create_item_context(snapshot, picked, threats, opgg);
    let mut taken: Vec<i64> = ctx.build.owned.iter().map(|i| i.base_id).collect();
    taken.extend(path.iter().filter_map(|r| find_item(r.item_id)).map(|i| i.base_id));
    let groups: Vec<&String> = ctx.inventory.iter().filter(|i| is_finished(i)).flat_map(|i| &i.groups).collect();
    let mode = snapshot.game_mode;
    let candidates = shop_pool(mode).iter().copied().filter(|i| {
        i.kind != ItemKind::Boots
            && !optional_only(i, mode)
            && !taken.contains(&i.base_id)
            && !i.groups.iter().any(|g| groups.contains(&g))
            && is_usable(i, &ctx)
    });
    ranked(candidates, &ctx)
        .into_iter()
        .take(count)
        .map(|(item, result)| to_recommendation(item, result, snapshot, &ctx.build.owned))
        .collect()
}

/// Alım sırasına, otomatik alıma ve koçun satın alma listesine girmez.
pub fn optional_buys(
    snapshot: &LiveGameSnapshot,
    picked: &[AugmentCatalogEntry],
    threats: &ThreatProfile,
    path: &[ItemRecommendation],
) -> OptionalBuys {
    let mut options: Vec<OptionalBuy> = Vec::new();
    let mut note = String::new();
    let mode = snapshot.game_mode;
    if mode != GameMode::AramMayhem || path.is_empty() {
        return OptionalBuys { options, note };
    }
    let ctx = create_item_context(snapshot, picked, threats, None);
    let BuildProfile { owned, weights, champ, .. } = &ctx.build;
    let add = |options: &mut Vec<OptionalBuy>, item: Item, purpose: &str, reason: String| {
        options.push(OptionalBuy {
            item_id: item.id,
            name: item.name_tr.clone(),
            cost: remaining_cost(item, owned),
            purpose: purpose.into(),
            reason,
        });
    };
    let t = &threats.scores;
    if t.healing >= 40.0 || threats.sources.healing.len() >= 2 {
        if owned.iter().any(|i| i.has_passive("anti_heal")) {
            note = "Ağır Yara sende var.".into();
        } else if ctx.ally_anti_heal {
            note = "Takım arkadaşında Ağır Yara var. Önceliği kendi dizilimine verebilirsin.".into();
        } else {
            let id = if champ.role == ChampRole::Tank {
                3076
            } else if weights[StatKey::Ap] > weights[StatKey::Ad] {
                3916
            } else {
                3123
            };
            let rejected = |base: i64| snapshot.plan.as_ref().is_some_and(|p| p.rejected.contains(&base));
            if let Some(part) = find_item(id).filter(|p| !rejected(p.base_id)) {
                let how = match id {
                    3076 => "Sana normal saldırıyla vuranlara uygular.",
                    3916 => "Büyü hasarıyla uygula. Morello’ya tamamlamak şart değil.",
                    _ => "Fiziksel hasarla uygula.",
                };
                let reason = format!(
                    "Takımda Ağır Yara yok. {} sık iyileşiyor. {how}",
                    names(threats, ThreatKey::Healing)
                );
                add(&mut options, part, "İyileşmeyi azaltmak için", reason);
            }
        }
    }
    let mut excluded: Vec<i64> = owned.iter().map(|i| i.base_id).collect();
    excluded.extend(path.iter().filter_map(|r| find_item(r.item_id)).map(|i| i.base_id));
    let groups: Vec<&String> = owned.iter().filter(|i| is_finished(i)).flat_map(|i| &i.groups).collect();
    let candidates: Vec<Item> = shop_pool(mode)
        .iter()
        .copied()
        .filter(|i| {
            i.kind != ItemKind::Boots
                && !excluded.contains(&i.base_id)
                && !optional_only(i, mode)
                && !i.groups.iter().any(|g| groups.contains(&g))
                && is_usable(i, &ctx)
        })
        .collect();
    type Need = (f64, &'static str, ThreatKey, fn(&CatalogItem) -> bool);
    let mut needs: [Need; 6] = [
        (t.shielding, "Kalkanları zayıflatmak için", ThreatKey::Shielding, |i| {
            i.has_passive("anti_shield")
        }),
        (t.burst, "Ani hasardan korunmak için", ThreatKey::Burst, |i| {
            ["stasis", "lifeline", "anti_burst"].iter().any(|p| i.has_passive(p))
        }),
        (t.tank_hp, "Can biriktirenlere karşı", ThreatKey::TankHp, |i| {
            i.has_passive("anti_tank")
        }),
        (
            t.auto_attack,
            "Normal saldırıları yavaşlatmak için",
            ThreatKey::AutoAttack,
            |i| i.has_passive("as_slow"),
        ),
        (t.ap_damage, "Büyü hasarına karşı", ThreatKey::ApDamage, |i| {
            i.stats.val(StatKey::Mr) >= 25.0
        }),
        (t.ad_damage, "Fiziksel hasara karşı", ThreatKey::AdDamage, |i| {
            i.stats.val(StatKey::Armor) >= 25.0
        }),
    ];
    needs.sort_by(|a, b| desc(a.0, b.0));
    for (pressure, goal, key, matches) in needs {
        if options.len() >= 2 {
            break;
        }
        if pressure < 35.0 {
            continue;
        }
        let open = candidates
            .iter()
            .copied()
            .filter(|i| matches(i) && !options.iter().any(|o| o.item_id == i.id));
        if let Some((best, _)) = ranked(open, &ctx).into_iter().next() {
            let reason = format!("Özellikle {} seni zorluyorsa değerlendirebilirsin.", names(threats, key));
            add(&mut options, best, goal, reason);
        }
    }
    OptionalBuys { options, note }
}

fn to_recommendation(item: Item, mut result: ItemScore, snapshot: &LiveGameSnapshot, owned: &[Item]) -> ItemRecommendation {
    let to_pay = remaining_cost(item, owned);
    let priority = priority_of(&result);
    result.reasons.truncate(3);
    ItemRecommendation {
        item_id: item.id,
        name_tr: item.name_tr.clone(),
        name_en: item.name_en.clone(),
        cost: item.cost,
        remaining_cost: to_pay,
        score: display_score(result.score),
        priority,
        reasons: result.reasons,
        affordable: snapshot.current_gold >= to_pay,
        tags: item.passives.clone(),
    }
}

/// Çizmeler ucuz olduğundan nitelik toplamı yerine doğrudan ihtiyaca göre puanlanır.
fn score_boots(item: Item, ctx: &ItemContext) -> ItemScore {
    use StatKey::*;
    let (weights, champ) = (&ctx.build.weights, &ctx.build.champ);
    let t = &ctx.threats.scores;
    let frontline = matches!(champ.role, ChampRole::Tank | ChampRole::Bruiser | ChampRole::Skirmisher);
    let guard = if frontline { 1.0 } else { 0.6 };
    let (value, reason) = match item.base_id {
        3006 => (weights[As] * 20.0, "Saldırı hızı build'in için en verimli çizme".to_string()),
        3020 => (weights[MagicPen] * 20.0, "Sabit büyü nüfuzu hasarını doğrudan artırır".to_string()),
        3158 => (weights[Haste] * 17.0, "Yetenek hızı kitine en çok bunu katar".to_string()),
        3047 => (
            (pressure(t.ad_damage, 40.0, 90.0) * 14.0 + pressure(t.auto_attack, 30.0, 80.0) * 10.0) * guard,
            format!("Düz vuruş ve AD hasarına karşı: {}", names(ctx.threats, ThreatKey::AutoAttack)),
        ),
        3111 => (
            (pressure(t.ap_damage, 40.0, 90.0) * 12.0 + pressure(t.hard_cc, 40.0, 90.0) * 12.0) * guard,
            format!("AP hasarı ve kontrol zincirine karşı: {}", names(ctx.threats, ThreatKey::HardCc)),
        ),
        3009 | 3005 => (6.0, "Hareket hızı".to_string()),
        3008 => (
            weights[Omnivamp].max(weights[Lifesteal]) * 12.0,
            "Sömürü ile sürdürülebilirlik".to_string(),
        ),
        _ => (0.0, "Hareket hızı".to_string()),
    };
    let boot_window = if ctx.signals.is_some() {
        6.0 * (1.0 - pressure(ctx.build.legendary_count as f64, 2.0, 5.0))
    } else {
        6.0
    };
    let aug = if ctx.signals.is_some() {
        synergy(item, ctx)
    } else {
        Synergy {
            value: 0.0,
            reasons: vec![],
        }
    };
    let real = popularity(item, ctx);
    let defensive = item.base_id == 3047 || item.base_id == 3111;
    let mut reasons = vec![reason];
    reasons.extend(aug.reasons);
    reasons.extend(real.reason);
    ItemScore {
        // İlk büyük eşyadan sonra çizme önceliği artar.
        score: 44.0 + value + aug.value * 0.5 + (if finished_count(&ctx.inventory) >= 1 { boot_window } else { 0.0 }) + real.value,
        counter: if defensive { value * 0.6 } else { 0.0 },
        synergy: aug.value * 0.5,
        defensive,
        reasons,
    }
}
