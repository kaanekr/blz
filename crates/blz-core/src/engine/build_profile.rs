use super::build_styles::{style_rule, BuildStyle};
use super::threats::{active_player, champion_of, player_items};
use crate::data::augments::{card_item, shard_stats};
use crate::data::champions::{lookup_champion, ChampRole, ChampionMeta, DamageClass, Deals};
use crate::data::items::{Item, ItemKind, RawStats, StatKey, StatMap, STAT_KEYS};
use crate::js::{clamp, desc};
use crate::types::*;
use serde::{Serialize, Serializer};

/// PassiveKey başına bir değer.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
pub struct Passives {
    pub on_hit: f64,
    pub dot: f64,
    pub spellblade: f64,
    pub heal_amp: f64,
    pub ally: f64,
    pub stasis: f64,
    pub ult_haste: f64,
}

fn item_ids<S: Serializer>(items: &[Item], s: S) -> Result<S::Ok, S::Error> {
    s.collect_seq(items.iter().map(|i| i.id))
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildProfile {
    pub full_w: bool,
    /// Rolü ve hasar türü seçilen build'e göredir.
    pub champ: ChampionMeta,
    /// Seçimden bağımsız, şampiyonun kendi hali.
    pub native: ChampionMeta,
    /// Her niteliğin bu oyuncu için şu anki değeri (0 = işe yaramaz, 1 = birincil).
    pub weights: StatMap,
    pub passives: Passives,
    #[serde(serialize_with = "item_ids")]
    pub owned: Vec<Item>,
    pub totals: StatMap,
    pub legendary_count: i64,
    /// Arayüzde gösterilen build yönü, ör. "AP · kritik".
    pub direction: String,
    /// Yön eldeki eşyalardan mı okundu, yoksa şampiyon varsayılanı mı?
    pub from_items: bool,
    /// Oyuncu şampiyonun alışılmış rolünden farklı bir build seçti; genel istatistik ona uymaz.
    pub off_meta: bool,
    pub attack_reliance: f64,
    pub ability_reliance: f64,
}

impl Passives {
    /// Anahtar adıyla erişim ("on_hit", "dot" ...).
    pub(crate) fn get_mut(&mut self, key: &str) -> Option<&mut f64> {
        Some(match key {
            "on_hit" => &mut self.on_hit,
            "dot" => &mut self.dot,
            "spellblade" => &mut self.spellblade,
            "heal_amp" => &mut self.heal_amp,
            "ally" => &mut self.ally,
            "stasis" => &mut self.stasis,
            "ult_haste" => &mut self.ult_haste,
            _ => return None,
        })
    }
}

/// "power" = şampiyonun ana hasar niteliği (AD ya da AP), "pen" = ona karşılık gelen delme.
fn role_weights(role: ChampRole) -> (f64, f64, StatMap) {
    use StatKey::*;
    let (power, pen, rest): (f64, f64, &[(StatKey, f64)]) = match role {
        ChampRole::Marksman => (
            1.0,
            0.7,
            &[
                (As, 0.75),
                (Crit, 0.45),
                (Haste, 0.35),
                (Lifesteal, 0.5),
                (Omnivamp, 0.4),
                (Hp, 0.2),
                (Armor, 0.15),
                (Mr, 0.2),
                (Ms, 0.4),
                (Tenacity, 0.2),
            ],
        ),
        ChampRole::Mage => (
            1.0,
            0.95,
            &[
                (Haste, 0.75),
                (Mana, 0.5),
                (Hp, 0.35),
                (Armor, 0.25),
                (Mr, 0.25),
                (Ms, 0.35),
                (Omnivamp, 0.3),
                (Tenacity, 0.15),
            ],
        ),
        ChampRole::Assassin => (
            1.0,
            1.0,
            &[
                (Haste, 0.7),
                (As, 0.15),
                (Hp, 0.25),
                (Armor, 0.25),
                (Mr, 0.25),
                (Ms, 0.45),
                (Omnivamp, 0.35),
                (Lifesteal, 0.3),
                (Tenacity, 0.2),
            ],
        ),
        ChampRole::Bruiser => (
            0.9,
            0.45,
            &[
                (As, 0.35),
                (Haste, 0.75),
                (Hp, 0.8),
                (Armor, 0.6),
                (Mr, 0.6),
                (Lifesteal, 0.55),
                (Omnivamp, 0.65),
                (Ms, 0.45),
                (Tenacity, 0.6),
            ],
        ),
        ChampRole::Skirmisher => (
            0.95,
            0.55,
            &[
                (As, 0.7),
                (Crit, 0.2),
                (Haste, 0.5),
                (Hp, 0.5),
                (Armor, 0.4),
                (Mr, 0.4),
                (Lifesteal, 0.65),
                (Omnivamp, 0.55),
                (Ms, 0.45),
                (Tenacity, 0.5),
            ],
        ),
        ChampRole::Tank => (
            0.2,
            0.1,
            &[
                (Haste, 0.7),
                (Hp, 1.0),
                (Armor, 0.95),
                (Mr, 0.95),
                (Ms, 0.5),
                (Tenacity, 0.6),
                (Mana, 0.3),
            ],
        ),
        ChampRole::Enchanter => (
            0.6,
            0.2,
            &[
                (Haste, 0.9),
                (HealPower, 1.0),
                (Mana, 0.4),
                (Hp, 0.45),
                (Armor, 0.35),
                (Mr, 0.35),
                (Ms, 0.5),
                (Tenacity, 0.2),
            ],
        ),
    };
    (power, pen, StatMap::of(rest))
}

fn attack_reliance(role: ChampRole) -> f64 {
    match role {
        ChampRole::Marksman => 1.0,
        ChampRole::Skirmisher => 0.95,
        ChampRole::Bruiser => 0.6,
        ChampRole::Assassin => 0.4,
        ChampRole::Tank => 0.3,
        ChampRole::Mage => 0.12,
        ChampRole::Enchanter => 0.15,
    }
}

fn ability_reliance(role: ChampRole) -> f64 {
    match role {
        ChampRole::Mage | ChampRole::Enchanter => 1.0,
        ChampRole::Assassin => 0.95,
        ChampRole::Bruiser => 0.8,
        ChampRole::Tank => 0.75,
        ChampRole::Skirmisher => 0.6,
        ChampRole::Marksman => 0.45,
    }
}

fn base_weights(champ: &ChampionMeta) -> StatMap {
    use StatKey::*;
    let (power, pen, mut w) = role_weights(champ.role);
    let has = |t: &str| champ.has(t);
    let ad =
        matches!(champ.damage, DamageClass::Ad | DamageClass::Hybrid) || (champ.damage == DamageClass::Tank && champ.deals == Deals::Ad);
    let ap =
        matches!(champ.damage, DamageClass::Ap | DamageClass::Hybrid) || (champ.damage == DamageClass::Tank && champ.deals == Deals::Ap);
    let split = if champ.damage == DamageClass::Hybrid { 0.8 } else { 1.0 };
    if ad {
        w[Ad] = power * split;
        w[ArmorPen] = pen * split;
        w[Lethality] = pen
            * split
            * match champ.role {
                ChampRole::Assassin => 1.0,
                ChampRole::Marksman => 0.55,
                _ => 0.35,
            };
    }
    if ap {
        w[Ap] = power * split;
        w[MagicPen] = pen * split;
        w[MagicPenPct] = pen * split;
    }
    if !ad {
        w[Crit] = 0.0;
        w[Lifesteal] = w[Lifesteal].min(0.15);
    }
    if has("crit") && ad {
        w[Crit] = if matches!(champ.role, ChampRole::Marksman | ChampRole::Skirmisher) {
            1.0
        } else {
            0.35
        };
    }
    if has("on_hit") || has("attack_speed") {
        w[As] = w[As].max(if champ.role == ChampRole::Tank { 0.3 } else { 0.85 });
    } else if matches!(champ.role, ChampRole::Mage | ChampRole::Enchanter) {
        w[As] = 0.03;
    }
    if has("on_hit") && !has("crit") {
        w[Crit] = w[Crit].min(0.25);
    }
    if has("ability_haste") {
        w[Haste] += 0.15;
    }
    if has("hp_stacker") {
        w[Hp] += 0.15;
    }
    if has("healing") && champ.role != ChampRole::Enchanter {
        w[Omnivamp] += 0.1;
    }
    if has("mana_hungry") {
        w[Mana] = 0.8;
    }
    if !champ.uses_mana {
        w[Mana] = 0.0;
    }
    w
}

/// Hasar veren ultisini sık kullanmaktan özellikle yararlanan AP şampiyonları.
const ULT_CASTERS: [&str; 11] = [
    "ahri",
    "annie",
    "fiddlesticks",
    "karthus",
    "kassadin",
    "lissandra",
    "malphite",
    "malzahar",
    "swain",
    "teemo",
    "vex",
];

fn base_passives(champ: &ChampionMeta) -> Passives {
    let has = |t: &str| champ.has(t);
    let role = champ.role;
    Passives {
        on_hit: if has("on_hit") {
            1.0
        } else if has("attack_speed") {
            0.4
        } else {
            0.1
        },
        dot: if has("dot") {
            1.0
        } else if matches!(role, ChampRole::Mage | ChampRole::Tank) {
            0.6
        } else {
            0.2
        },
        spellblade: if has("spellblade") {
            1.0
        } else if matches!(role, ChampRole::Bruiser | ChampRole::Skirmisher) {
            0.45
        } else {
            0.15
        },
        heal_amp: if has("healing") || has("shielding") { 0.9 } else { 0.1 },
        ally: match role {
            ChampRole::Enchanter => 1.0,
            ChampRole::Tank => 0.25,
            _ => -1.0,
        },
        stasis: 0.4,
        ult_haste: if ULT_CASTERS.contains(&champ.key.as_str()) { 1.0 } else { 0.3 },
    }
}

/// "adaptive" ve tanımsız nitelikleri çözerek düz nitelik listesi verir.
pub fn resolve_stats(stats: &RawStats, weights: &StatMap) -> Vec<(StatKey, f64)> {
    stats
        .0
        .iter()
        .filter_map(|(key, &value)| {
            // Uyarlanabilir kuvvet AP olarak yazılır; AD karşılığı %60'ıdır.
            if key == "adaptive" {
                Some(if weights[StatKey::Ap] > weights[StatKey::Ad] {
                    (StatKey::Ap, value)
                } else {
                    (StatKey::Ad, value * 0.6)
                })
            } else {
                StatKey::parse(key).map(|k| (k, value))
            }
        })
        .collect()
}

pub fn build_profile(snapshot: &LiveGameSnapshot, picked: &[AugmentCatalogEntry], threats: &ThreatProfile) -> BuildProfile {
    use StatKey::*;
    let me = active_player(snapshot);
    let native = me.map_or_else(|| lookup_champion(&[&snapshot.active_champion]), champion_of);
    let chosen = snapshot.build_style.filter(|s| *s != BuildStyle::Auto);
    let full_w = style_rule(BuildStyle::FullW).is_some_and(|r| r.fits(&native))
        && (chosen == Some(BuildStyle::FullW)
            || (chosen.is_none() && snapshot.game_mode == GameMode::AramMayhem && !picked.iter().any(|a| a.id == 3063)));
    let style = if full_w {
        style_rule(BuildStyle::FullW)
    } else {
        chosen.filter(|s| *s != BuildStyle::FullW).and_then(style_rule)
    };
    let mut champ = native.clone();
    if let Some(style) = &style {
        champ.role = style.role;
        champ.damage = style.damage(&native);
    }
    let off_meta = champ.role != native.role || (champ.damage == DamageClass::Ap) != (native.damage == DamageClass::Ap);
    let live = player_items(me);
    // "Aldım" denilen örs eşyaları canlı veriye düşene kadar envanterde sayılır.
    let mut owned = live.clone();
    owned.extend(
        picked
            .iter()
            .filter_map(card_item)
            .filter(|i| !live.iter().any(|l| l.base_id == i.base_id)),
    );

    let mut weights = base_weights(&champ);
    let mut passives = base_passives(&champ);
    if let Some(style) = &style {
        style.apply_weights(&mut weights);
        style.apply_passives(&mut passives);
    }
    let mut totals = StatMap::default();
    let mut gold = StatMap::default();
    for item in &owned {
        for (key, value) in resolve_stats(&item.stats, &weights) {
            totals[key] += value;
            gold[key] += value * key.gold();
        }
    }

    // --- 1) Eldeki eşyalar build yönünü belirler ---------------------------
    let ad_gold = gold[Ad] + gold[Lethality] + gold[ArmorPen] + gold[Crit];
    let ap_gold = gold[Ap] + gold[MagicPen] + gold[MagicPenPct];
    let def_gold = gold[Hp] + gold[Armor] + gold[Mr];
    let offense = ad_gold + ap_gold;
    let from_items = offense + def_gold >= 1500.0;
    let free = style.is_none();

    // Oyuncu yönü kendisi seçtiyse eldeki eşyalar onu değiştirmez.
    if free && offense >= 700.0 {
        let trust = f64::min(0.75, offense / 6000.0);
        let ad_share = ad_gold / offense;
        let power = weights[Ad].max(weights[Ap]);
        let pen = weights[ArmorPen].max(weights[MagicPen]);
        let mix = |base: f64, share: f64, top: f64| base * (1.0 - trust) + f64::min(1.0, share * 1.15) * top * trust;
        let (kit_ad, kit_ap) = (weights[Ad], weights[Ap]);
        // Kitinin hiç ölçeklenmediği türe tek eşyayla dönülmez; ancak build çoğunlukla oradaysa.
        if kit_ad > 0.0 || (ad_share > 0.6 && offense > 3000.0) {
            weights[Ad] = mix(kit_ad, ad_share, power);
            weights[ArmorPen] = mix(weights[ArmorPen], ad_share, pen);
            weights[Lethality] *= if kit_ad > 0.0 { 1.0 - trust * (1.0 - ad_share) } else { 1.0 };
        }
        if kit_ap > 0.0 || (ad_share < 0.4 && offense > 3000.0) {
            weights[Ap] = mix(kit_ap, 1.0 - ad_share, power);
            weights[MagicPen] = mix(weights[MagicPen], 1.0 - ad_share, pen);
            weights[MagicPenPct] = weights[MagicPen];
        }
    }

    if free && offense + def_gold >= 2500.0 {
        // Tank yapan dövüşçü ya da hasar yapan tank: ağırlık harcanan altına kayar.
        let def_share = def_gold / (offense + def_gold);
        let expected = match champ.role {
            ChampRole::Tank => 0.9,
            ChampRole::Bruiser => 0.45,
            ChampRole::Enchanter => 0.4,
            _ => 0.12,
        };
        let drift = clamp(def_share - expected, -0.5, 0.5);
        if drift.abs() > 0.15 {
            for key in [Hp, Armor, Mr] {
                weights[key] = clamp(weights[key] + drift * 0.7, 0.05, 1.15);
            }
            for key in [Ad, Ap] {
                if weights[key] > 0.0 {
                    weights[key] = clamp(weights[key] - drift * 0.6, 0.05, 1.1);
                }
            }
        }
    }

    if free && weights[Ad] > 0.3 && champ.role != ChampRole::Tank {
        let total = gold[Crit] + gold[As] + gold[Lethality];
        if total >= 500.0 {
            let crit_strength = if weights[Crit] >= 0.2 { 0.6 } else { 0.2 };
            let lethality_strength = if weights[Lethality] >= 0.3 { 0.6 } else { 0.2 };
            for (key, strength) in [(Crit, crit_strength), (As, 0.35), (Lethality, lethality_strength)] {
                weights[key] = clamp(weights[key] + (gold[key] / total - 0.33) * strength, 0.05, 1.1);
            }
        }
        if owned
            .iter()
            .any(|i| i.has_passive("on_hit") && !i.groups.iter().any(|g| g == "spellblade"))
        {
            passives.on_hit = f64::min(1.2, passives.on_hit + 0.25);
        }
    }
    if owned.iter().any(|i| i.has_passive("dot")) {
        passives.dot = f64::min(1.2, passives.dot + 0.1);
    }

    // --- 2) Alınmış eklentiler nitelik değerlerini değiştirir ---------------
    for entry in picked {
        let profile = super::item_mechanics::item_profile(entry, snapshot.game_mode);
        for &want in &profile.wants {
            match want {
                "on_hit" | "dot" | "stasis" | "spellblade" => {
                    if let Some(p) = passives.get_mut(want) {
                        *p = f64::min(1.4, *p + 0.4);
                    }
                }
                "adaptive" => {
                    let key = if weights[Ap] > weights[Ad] { Ap } else { Ad };
                    weights[key] += 0.05;
                }
                // Mücevherli Eldiven türü eklentiler, normalde kritik kullanmayanlara da kritik açar.
                "crit" => weights[Crit] = f64::max(weights[Crit] + 0.25, 0.75),
                "ap" | "ad" => {
                    let key = if want == "ap" { Ap } else { Ad };
                    weights[key] += if weights[key] > 0.3 { 0.15 } else { 0.1 };
                }
                // Dönüşümün YG getirisi eşya puanında ayrıca hesaplanır.
                "mana" => {
                    if champ.uses_mana && entry.api_name != "NoManaNoProblem" {
                        weights[Mana] += 0.5;
                    }
                }
                _ => {
                    if let Some(key) = StatKey::parse(want) {
                        weights[key] += 0.25;
                    }
                }
            }
        }
        if shard_stats(entry.id).is_some_and(|s| s.val(Crit) != 0.0) {
            totals[Crit] += 10.0;
        }
    }

    // --- 3) Savunma değeri rakibin hasar türüne göre bölünür ----------------
    if threats.enemy_count > 0 {
        weights[Armor] *= 0.5 + threats.scores.ad_damage / 100.0;
        weights[Mr] *= 0.5 + threats.scores.ap_damage / 100.0;
    }
    for key in STAT_KEYS {
        weights[key] = clamp(weights[key], 0.0, 1.25);
    }

    let legendary_count = owned
        .iter()
        .filter(|i| matches!(i.kind, ItemKind::Legendary | ItemKind::Prismatic))
        .count() as i64;

    // --- 4) Okunabilir yön etiketi ------------------------------------------
    let hybrid = (weights[Ad] - weights[Ap]).abs() < 0.2 && weights[Ad] > 0.3;
    let defensive = weights[Hp].max(weights[Armor]).max(weights[Mr]) > weights[Ad].max(weights[Ap]) + 0.15;
    let mut parts = vec![if champ.role == ChampRole::Enchanter {
        "Destek"
    } else if defensive {
        "Tank"
    } else if hybrid {
        "Karma"
    } else if weights[Ap] > weights[Ad] {
        "AP"
    } else {
        "AD"
    }];
    let mut leaning = [
        ("kritik", gold[Crit]),
        ("isabet / saldırı hızı", gold[As]),
        ("zırh deşme", gold[Lethality]),
    ];
    leaning.sort_by(|a, b| desc(a.1, b.1));
    if leaning[0].1 >= 600.0 {
        parts.push(leaning[0].0);
    } else if gold[Hp] + gold[Armor] + gold[Mr] >= 1500.0 && !defensive {
        parts.push("dayanıklı");
    }

    let direction = style.as_ref().map_or_else(|| parts.join(" · "), |s| s.label.to_string());
    let on_hit_kit = champ.has("on_hit") || champ.has("attack_speed");
    BuildProfile {
        full_w,
        attack_reliance: f64::max(attack_reliance(champ.role), if on_hit_kit { 0.8 } else { 0.0 }),
        ability_reliance: ability_reliance(champ.role),
        champ,
        native,
        weights,
        passives,
        owned,
        totals,
        legendary_count,
        direction,
        from_items,
        off_meta,
    }
}
