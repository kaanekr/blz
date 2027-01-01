use super::v5::types::{Abilities, V5Ability};
use crate::data::champions::{ChampRole, ChampionMeta};
use crate::data::items::{find_item, Item, ItemKind, StatKey};
use crate::js::{num, round, to_fixed, unit};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::LazyLock;

/// combatContext girdisi; Option alanlar TS'teki isteğe bağlı alanlardır.
#[derive(Debug, Clone)]
pub struct Fight {
    pub allies: Vec<ChampionMeta>,
    pub sword: Option<HashMap<String, f64>>,
    pub total_ad: Option<f64>,
    pub max_hp: Option<f64>,
    pub champ: ChampionMeta,
    pub enemies: Vec<ChampionMeta>,
    pub abilities: Option<Abilities>,
    pub level: f64,
    pub path: Option<String>,
    /// BuildStyle::as_str() değeri.
    pub style: Option<String>,
    pub attack_speed: f64,
    pub ability_haste: f64,
    pub ap: Option<f64>,
    pub attack_range: Option<f64>,
    pub bonus_hp: f64,
    pub armor: f64,
    pub mr: f64,
    /// Yüzde (0-100).
    pub crit_chance: f64,
    pub enemy_builds: Option<Vec<String>>,
    pub owned: Vec<i64>,
    pub items: Vec<i64>,
    pub minutes: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Fit {
    pub score: f64,
    pub base: f64,
    #[serde(rename = "use")]
    pub used: f64,
    pub summary: String,
    pub details: Vec<String>,
}

/// Tetik koşulu etki etiketinden farklı olabilir. Örneğin #2005'in can çalması
/// bir sonuçtur, tetikleyicisi iyileştirme değildir. Yalnız Şamata kimlikleri.
pub const CONDITIONS: &[(&str, &[i64])] = &[
    (
        "direct",
        &[
            1005, 1006, 1007, 1013, 1022, 1026, 1030, 1034, 1038, 1041, 1046, 1047, 1053, 1056, 1057, 1060, 1062, 1068, 1071, 1080, 1084,
            1097, 1098, 1103, 1105, 1115, 1116, 1138, 1150, 1151, 1170, 1180, 1195, 1205, 1206, 1237, 1238, 1243, 1301, 1305, 1311, 1325,
            1329, 1331, 1335, 1337, 1347, 1348, 1358, 1384, 1386, 1389, 1402, 1403, 1404, 1416, 1420, 1421, 2009, 2018, 2043, 2119, 2127,
            2132, 2134, 3004, 3059, 3063, 3071, 3094, 3132, 3263, 3264, 3265, 12317,
        ],
    ),
    ("item", &[1002, 1152, 1156, 1318, 1320, 1336, 1996, 2140, 2141, 2143, 2157, 3150]),
    (
        "close",
        &[
            1025, 1061, 1134, 1187, 1308, 1319, 1361, 1401, 2032, 2065, 2091, 2115, 2139, 3039, 3134, 3262,
        ],
    ),
    ("aura", &[2102]),
    ("style", &[2005]),
    ("engage", &[1310, 1392, 2088, 3079, 2080, 2098, 2026]),
    ("attack", &[1036, 1074, 1087, 1129, 1181, 1225, 1379, 2016, 2096, 3058, 3085, 3129]),
    ("rapid", &[1079, 1081, 1328, 2126, 2135, 3131]),
    ("third", &[3016]),
    ("fourth", &[1051]),
    ("weave", &[1054, 1058, 3048, 3049, 3078]),
    ("farAttack", &[3052]),
    ("crit", &[1077, 2010, 3018]),
    ("sustained", &[1001, 1028, 1045, 2107, 3116]),
    ("long", &[1113, 2103]),
    ("spell", &[1029, 1048, 1072, 1133, 1390, 1415, 2087, 3086]),
    ("two", &[3036]),
    ("cc", &[1018, 1136, 1149, 1323, 1375]),
    ("slow", &[1044]),
    ("dash", &[1019, 1027, 1063, 1073, 1315]),
    ("channel", &[2131]),
    ("ally", &[1076, 1141, 2004, 2133, 3149, 3163]),
    ("shield", &[1314, 2144]),
    ("sustain", &[1037, 1118, 1324, 1095, 2104]),
    ("heal", &[1015]),
    ("ult", &[1011, 1088, 1112, 1194, 1211, 1344, 1349, 1413, 3055, 3118]),
    ("takedown", &[1154, 1322, 1326, 1353, 1373, 1388, 2099, 3081, 3121, 3159]),
    ("low", &[1020, 1332, 1333]),
    ("mana", &[3051]),
    (
        "bound",
        &[
            1067, 2054, 2055, 2062, 2064, 2072, 2073, 2076, 2077, 2078, 2100, 2111, 2116, 2123, 2125, 2129, 2136, 2138, 3053, 3060, 3075,
            3088, 3123, 3170, 3171, 3172, 3173,
        ],
    ),
    ("kit", &[1004, 1092, 1104, 1204, 1214, 2083]),
    ("allyShield", &[3025]),
];

static BY_ID: LazyLock<HashMap<i64, &'static str>> =
    LazyLock::new(|| CONDITIONS.iter().flat_map(|(key, ids)| ids.iter().map(|id| (*id, *key))).collect());

/// Tek bir eşyanın yeterli olduğu yükseltmeler ve birden fazla eşya isteyen görevler.
fn required_items(id: i64) -> Option<&'static [i64]> {
    Some(match id {
        1152 => &[3084],
        1156 => &[3089, 3157],
        1318 => &[3157],
        1319 | 1361 => &[3068, 6664],
        1320 => &[6676],
        1336 => &[3031],
        1379 => &[4011],
        1996 => &[3078, 3100, 6662, 2510, 3508],
        2140 => &[3074],
        2141 => &[3074, 6698, 3748],
        2143 => &[6610],
        2157 => &[6333],
        3150 => &[4646],
        _ => return None,
    })
}

fn mean(values: impl ExactSizeIterator<Item = f64>, fallback: f64) -> f64 {
    let n = values.len();
    if n == 0 {
        fallback
    } else {
        values.fold(0.0, |sum, v| sum + v) / n as f64
    }
}

struct Factor {
    label: String,
    value: f64,
}

fn factor(label: impl Into<String>, value: f64) -> Factor {
    Factor {
        label: label.into(),
        value: unit(value),
    }
}

fn has_ally(v: &str) -> bool {
    v == "ally" || v == "both"
}

fn heals_self(a: &V5Ability) -> bool {
    a.heal_type == "self" || a.heal_type == "both"
}

fn moves(a: &V5Ability) -> bool {
    a.mobility_type == "dash" || a.mobility_type == "blink"
}

/// Maç başına bir kez hesaplanan ortak değerler.
///
/// Bunlar göreli kullanım katsayılarıdır. Canlı konum veya ölçülmüş olasılık değildir.
/// V5 zaten stat, eşya, bekleme süresi ve uyumluluk hesaplar. Burada sadece
/// ideal fırsatın ne kadarının kullanılabileceği, ilgili etki payına uygulanır.
pub struct CombatContext {
    f: Fight,
    inventory: Vec<Item>,
    spaces: f64,
    /// `f.abilities` içindeki sıraları.
    basics: Vec<usize>,
    front: bool,
    speed_scaling: bool,
    on_hits: f64,
    auto: bool,
    dive: f64,
    enemy_bulk: f64,
    pressure: f64,
    reach: f64,
    natural: f64,
    close: f64,
    tank: f64,
    /// Kendini iyileştiren ilk yeteneğin tuşu.
    self_heal: Option<String>,
    empowered: bool,
    peel: f64,
    relief: f64,
    survive: f64,
    target: f64,
    attacks: f64,
    attack_rate: f64,
    long_range: f64,
    skills: f64,
    different: f64,
    weave: f64,
    can_heal: bool,
    can_shield: bool,
    has_support: bool,
    near_reason: String,
    uptime: f64,
    windows: [f64; 3],
    hits: f64,
    attack_note: String,
}

impl CombatContext {
    pub fn new(f: Fight) -> Self {
        let c = &f.champ;
        let inventory: Vec<Item> = f.items.iter().filter_map(|id| find_item(*id)).collect();
        let finished = inventory
            .iter()
            .filter(|i| matches!(i.kind, ItemKind::Legendary | ItemKind::Boots | ItemKind::Prismatic))
            .count();
        let spaces = (6.0 - finished as f64).max(0.0);
        let has = |tag: &str| c.has(tag);
        let kit: Vec<&V5Ability> = f.abilities.iter().flat_map(|a| a.values()).collect();
        let basic_ids: Vec<usize> = kit
            .iter()
            .enumerate()
            .filter(|(_, a)| "QWE".contains(a.slot.as_str()) && !a.damage_types.is_empty())
            .map(|(i, _)| i)
            .collect();
        let basics: Vec<&V5Ability> = basic_ids.iter().map(|i| kit[*i]).collect();
        let far = basics.iter().filter(|a| a.raw_range > 600.0 && a.raw_range < 10000.0).count();
        let path = f.path.as_deref();
        let style = f.style.as_deref();
        let poke = c.ranged && has("poke") && c.role == ChampRole::Mage;
        let front = !c.ranged || path == Some("Full Tank") || style == Some("bruiser");
        let speed_scaling = kit.iter().any(|a| a.scalings.iter().any(|s| s == "saldiri_hizi"));
        let on_hits = inventory.iter().filter(|i| i.has_passive("on_hit")).count() as f64;
        let auto = c.role == ChampRole::Marksman
            || has("on_hit")
            || has("attack_speed")
            || style == Some("crit")
            || style == Some("on_hit")
            || (path == Some("Full AD") && style != Some("lethality") && style != Some("bruiser"));
        let dive = mean(
            f.enemies.iter().map(|e| {
                if e.id == 0 {
                    0.45
                } else {
                    (if !e.ranged { 0.72 } else { 0.08 }) + (if e.has("dash") { 0.25 } else { 0.0 })
                }
            }),
            0.45,
        );
        let enemy_bulk = mean(
            f.enemies
                .iter()
                .enumerate()
                .map(|(i, e)| match f.enemy_builds.as_ref().and_then(|b| b.get(i)) {
                    Some(build) if !build.is_empty() && build != "Bilinmiyor" => {
                        if build == "Full Tank" {
                            1.0
                        } else {
                            0.2
                        }
                    }
                    _ => match e.role {
                        ChampRole::Tank => 1.0,
                        ChampRole::Bruiser => 0.75,
                        _ if e.id != 0 => 0.2,
                        _ => 0.5,
                    },
                }),
            0.5,
        );
        let pressure = mean(
            f.enemies
                .iter()
                .map(|e| (if e.has("burst") { 0.55 } else { 0.0 }) + (if e.has("hard_cc") { 0.45 } else { 0.0 })),
            0.5,
        );
        let reach = if !basics.is_empty() {
            far as f64 / basics.len() as f64
        } else if poke {
            1.0
        } else {
            0.5
        };
        let short_range = basics.iter().filter(|a| a.raw_range > 0.0 && a.raw_range <= 600.0).count() as f64;
        let enters_melee = basics.iter().any(|a| moves(a) && a.raw_range <= 600.0);
        let natural = if front {
            0.95
        } else if c.role == ChampRole::Assassin {
            0.8
        } else if poke {
            0.35 - 0.2 * reach
        } else {
            unit(0.45 + short_range * 0.09 + (if enters_melee { 0.16 } else { 0.0 }))
        };
        let close = natural + (1.0 - natural) * dive;
        let tank = unit((f.bonus_hp / 1800.0) + (f.armor + f.mr - 65.0 - f.level * 4.0).max(0.0) / 220.0);
        let self_heal = kit.iter().find(|a| heals_self(a));
        let empowered = kit.iter().any(|a| a.is_empowered_attack);
        let ap = f.ap.unwrap_or(0.0);
        let recovery = match self_heal {
            Some(heal) => {
                0.12 + 0.08 * unit(f.ability_haste / 60.0)
                    + (if heal.scalings.iter().any(|s| s == "ap") {
                        0.08 * unit(ap / 350.0)
                    } else {
                        0.0
                    })
            }
            None if has("healing") || has("shielding") => 0.08,
            None => 0.0,
        };
        let drain = inventory.iter().fold(0.0, |sum, i| {
            sum + i.stats.val(StatKey::Lifesteal) * (if auto { 1.0 } else { 0.4 }) + i.stats.val(StatKey::Omnivamp)
        });
        // Koruma yalnızca rakipten gelen baskının bir bölümünü geri kazandırır.
        let peel = unit(f.allies.iter().fold(0.0, |n, a| {
            n + if a.has("ally_support") {
                0.25
            } else if a.has("hard_cc") {
                0.1
            } else {
                0.0
            }
        }));
        let relief = pressure * peel * 0.55;
        let survive = unit(0.78 + (if front { 0.14 } else { 0.0 }) + tank * 0.35 - (pressure - relief) * 0.24 + recovery + drain / 100.0);
        let target = unit(0.67 + 0.33 * enemy_bulk - (if has("burst") { 0.13 } else { 0.0 }));
        let attacks = if auto {
            0.98
        } else if front {
            if empowered {
                0.98
            } else {
                0.83
            }
        } else {
            (if poke { 0.23 } else { 0.44 }) + 0.42 * dive
        };
        let attack_rate = f.attack_speed * attacks;
        let long_range = unit(
            (0.4 + 0.6 * reach)
                * (if poke {
                    1.0
                } else if front {
                    0.56
                } else {
                    0.86
                })
                * (1.0 - 0.35 * dive),
        );
        let reliable_of = |a: &V5Ability| reliable(a, c.ranged, front, close);
        let skills = if !basics.is_empty() {
            basics.iter().fold(0.0, |sum, a| sum + reliable_of(a))
        } else if !kit.is_empty() {
            0.0
        } else {
            1.6
        };
        let different = unit(skills / 2.0);
        let weave = (attacks * unit(skills)).sqrt();
        let can_heal = has("healing") || kit.iter().any(|a| a.heal_type != "none");
        let can_shield = has("shielding") || kit.iter().any(|a| a.shield_type != "none");
        let has_support = kit.iter().any(|a| has_ally(&a.heal_type) || has_ally(&a.shield_type)) || has("ally_support");
        let near_reason = format!(
            "Yakın temas · {} yakın dövüşçü, {} atılabilen rakip",
            f.enemies.iter().filter(|e| e.id != 0 && !e.ranged).count(),
            f.enemies.iter().filter(|e| e.has("dash")).count()
        );
        // Zaman pencereleri aynı ağırlıkta. Güvenli menzil ve iyileşme saldırı
        // süresini korur. Aynı riski sonradan ikinci kez puandan düşmeyiz.
        let uptime = survive + (1.0 - survive) * (if c.ranged && !front { 1.0 - dive } else { 0.0 });
        let windows = [3.0, 6.0, 10.0].map(|seconds: f64| {
            let busy = basics.iter().fold(0.0, |n, a| {
                n + cast_count(a, f.level, f.ability_haste, seconds) * (if a.is_channel { 1.25 } else { 0.25 })
            });
            let time = (seconds - busy).max(0.0) * (1.0 - (1.0 - uptime) * seconds / 10.0);
            time * attack_rate
        });
        let hits = mean(windows.into_iter(), 0.0);
        let attack_note = format!(
            "3 / 6 / 10 sn tahmini saldırı · {} · {} isabet eşyası",
            windows.map(|n| to_fixed(n, 1)).join(" / "),
            num(on_hits)
        );
        let self_heal = self_heal.map(|a| a.slot.clone());
        CombatContext {
            inventory,
            spaces,
            basics: basic_ids,
            front,
            speed_scaling,
            on_hits,
            auto,
            dive,
            enemy_bulk,
            pressure,
            reach,
            natural,
            close,
            tank,
            self_heal,
            empowered,
            peel,
            relief,
            survive,
            target,
            attacks,
            attack_rate,
            long_range,
            skills,
            different,
            weave,
            can_heal,
            can_shield,
            has_support,
            near_reason,
            uptime,
            windows,
            hits,
            attack_note,
            f,
        }
    }

    /// Koşulu bilinmeyen kart için None.
    pub fn evaluate(&self, id: i64, score: f64, slot: Option<&str>) -> Option<Fit> {
        let condition = *BY_ID.get(&id)?;
        let f = &self.f;
        let c = &f.champ;
        let has = |tag: &str| c.has(tag);
        let kit: Vec<&V5Ability> = f.abilities.iter().flat_map(|a| a.values()).collect();
        let basics: Vec<&V5Ability> = self.basics.iter().map(|i| kit[*i]).collect();
        let (dive, close, survive, target) = (self.dive, self.close, self.survive, self.target);
        let (attacks, attack_rate, uptime, windows, hits) = (self.attacks, self.attack_rate, self.uptime, self.windows, self.hits);
        let reliable_of = |a: &V5Ability| reliable(a, c.ranged, self.front, close);
        let casts_of = |a: &V5Ability, seconds: f64| cast_count(a, f.level, f.ability_haste, seconds);
        let cooldown = |a: &V5Ability| rank_cooldown(a, f.level, f.ability_haste).max(0.5);
        // Kesirli son saldırı için iki komşu tam saldırı sayısının beklentisi.
        let cycles = |size: f64| {
            mean(
                windows.into_iter().map(|n| {
                    let k = n.floor();
                    (k / size).floor() * (1.0 - n + k) + ((k + 1.0) / size).floor() * (n - k)
                }),
                0.0,
            )
        };

        let contact = || factor(self.near_reason.clone(), close);
        let staying = || {
            factor(
                if self.relief != 0.0 {
                    "Çatışmada kalma (takım koruması dahil)"
                } else {
                    "Çatışmada kalma"
                },
                survive,
            )
        };
        let alive = || factor("Hedefin komboya dayanması", target);
        let aa = || factor("Normal saldırı fırsatı", attacks);
        let distant = || factor("Uzaktan isabet fırsatı", self.long_range);
        let ult = f.abilities.as_ref().and_then(|a| a.get("R"));
        let ultimate = || factor("Ulti kullanımı", if f.owned.contains(&1004) { 0.0 } else { 1.0 });
        let spells: Vec<&V5Ability> = kit.iter().copied().filter(|a| matches!(a.slot.as_str(), "Q" | "W" | "E")).collect();
        let ap_skills: Vec<&V5Ability> = spells.iter().copied().filter(|a| a.scalings.iter().any(|s| s == "ap")).collect();
        let ally_skills = spells
            .iter()
            .copied()
            .filter(|a| has_ally(&a.heal_type) || has_ally(&a.shield_type));

        let bound = slot
            .filter(|s| !s.is_empty())
            .and_then(|s| f.abilities.as_ref().and_then(|a| a.get(s)));
        let mut parts: Vec<Factor> = Vec::new();
        let mut share = 1.0;
        let mut note = String::new();
        let original = score;
        let mut score = score;
        // Tekrarlı etkilerde ortalama verimi karşılaştır. Göreli değer
        // puanın olasılık oranını ölçekler, sabit puan eklemez.
        let scale = |score: &mut f64, ratio: f64| {
            *score = round(100.0 * *score * ratio / (100.0 - *score + *score * ratio).max(0.001));
        };

        match condition {
            "style" => {
                // Her hasar kaynağının ardışık tekrarını çıkar. Her saldırı için
                // araya başka bir hasar kaynağı girmeli. Çoklu isabet yeni tuş sayılmaz.
                let mut sources: Vec<f64> = basics.iter().map(|a| casts_of(a, 6.0) * reliable_of(a)).collect();
                if kit.is_empty() {
                    sources.push(self.skills);
                }
                // Yetenekleri ve normal saldırıları aynı anda kullanmış sayma.
                // Süreler yaklaşık; kanal süresi bilinmiyorsa tek bir kısa kanal varsay.
                let cast_time = basics
                    .iter()
                    .fold(0.0, |sum, a| sum + (if a.is_channel { 1.25 } else { 0.25 }) * casts_of(a, 6.0));
                let attack_window = (6.0 - cast_time).max(0.0);
                sources.push(attack_window * attack_rate);
                let total = sources.iter().fold(0.0, |sum, n| sum + n);
                let biggest = sources.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                let alternating = total.min(2.0 * (total - biggest) + 1.0);
                let style = unit(alternating / 6.0);
                // Stil hareket hızı, salvo menziline girmeden de kullanılabilir.
                // Alan saldırısı ilk hedef ölünce de çevredeki diğer hedeflere ulaşabilir.
                let others = (f.enemies.iter().filter(|e| e.id != 0).count() as f64 - 1.0).max(0.0);
                let replacement = 1.0 - (1.0 - close * (0.18 + 0.34 * dive)).powf(others);
                let available = target + (1.0 - target) * replacement;
                let salvo = close * survive * available;
                let parts = [
                    factor("Farklı saldırı ve yetenek zinciri", style),
                    contact(),
                    staying(),
                    factor("Salvo için en az bir hedef kalması", available),
                ];
                let note = format!(
                    "S stiline hazırlık · 6 sn içinde yaklaşık {} dönüşümlü isabet. Salvo için hedef yakında kalmalı.",
                    to_fixed(alternating, 1)
                );
                let mut fit = result(score, style * (0.15 + 0.85 * salvo), &parts, &note);
                let slots: Vec<&str> = basics.iter().map(|a| a.slot.as_str()).collect();
                let slots = slots.join(" / ");
                fit.details.push(format!(
                    "{} ve {}normal saldırılar{}",
                    if slots.is_empty() { "Temel yetenekler" } else { &slots },
                    if self.empowered { "güçlendirilmiş " } else { "" },
                    match &self.self_heal {
                        Some(heal) => format!(" · {heal} ile kendini iyileştirme"),
                        None => String::new(),
                    }
                ));
                fit.details
                    .push(format!("Saldırılar için tahmini süre {} sn", to_fixed(attack_window, 1)));
                return Some(fit);
            }
            "close" => {
                if id == 1134 && c.ranged {
                    let b = |key: &str, fallback: f64| f.sword.as_ref().and_then(|s| s.get(key)).copied().unwrap_or(fallback);
                    let melee = b("MeleeAttackRange", 200.0);
                    let nonzero = |v: Option<f64>| v.filter(|v| *v != 0.0 && !v.is_nan());
                    let range = melee.max(nonzero(f.attack_range).or_else(|| nonzero(c.attack_range)).unwrap_or(500.0));
                    let lost = 1.0 - melee / range;
                    let access = unit(close + (1.0 - close) * (b("BonusMS", 0.2) + self.peel * 0.35));
                    let hp = f.max_hp.unwrap_or(580.0 + 95.0 * (f.level - 1.0) + f.bonus_hp);
                    let before =
                        5.0 * attack_rate * f.total_ad.unwrap_or(60.0 + 3.0 * f.level) * (1.0 + 0.75 * f.crit_chance / 100.0) * survive;
                    // Katsayı tablosundaki temel kazançlar. Menzile bağlı ek yükün formülü bilinmiyor.
                    let raw = before * (1.0 + b("BonusAD", 0.24)) * (1.0 + b("BonusAS", 0.2));
                    let contact_time = 1.0 - lost * (1.0 - access);
                    let sustain = raw * contact_time * 0.6 * b("BonusLifesteal", 0.2);
                    let bulk = 1.0 + b("BonusHP", 0.24) + sustain / hp.max(1.0);
                    let exposure = 1.0 + lost * (1.0 + self.pressure) * (1.0 - self.peel * 0.55) * (1.0 - self.tank * 0.55);
                    let safe = unit(bulk / exposure);
                    let after = raw * contact_time * safe;
                    // Carbon teorik artışı zaten sayıyor. Kaybedilen vuruş süresinden sonra
                    // sadece kullanılabilir kısmı koru. Saldırmayan kitlerde savunma ayrı değer taşır.
                    let damage_use = if raw > 0.0 { unit(after / raw) } else { 0.0 };
                    let attack_share = unit(attacks * (if self.auto { 1.0 } else { 1.0 - self.reach * 0.5 }));
                    let defense_use = unit(bulk / exposure);
                    let retained = attack_share * damage_use + (1.0 - attack_share) * defense_use;
                    let stat_share = (b("BonusAD", 0.24) + b("BonusAS", 0.2) + b("BonusLifesteal", 0.2))
                        / (b("BonusAD", 0.24) + b("BonusAS", 0.2) + b("BonusLifesteal", 0.2) + b("BonusHP", 0.24) + b("BonusMS", 0.2));
                    parts = vec![
                        factor("Erişim ve hayatta kalma", retained),
                        factor("Saldırı niteliklerini kullanma", 1.0 - stat_share * (1.0 - attack_share)),
                    ];
                    note = format!(
                        "Menzil {} → {} · 5 sn tahmini normal saldırı hasarı (zırh öncesi) {} → {} · can {} → {} · erişim {} · güvenli süre oranı {}",
                        num(range),
                        num(melee),
                        num(round(before)),
                        num(round(after)),
                        num(round(hp)),
                        num(round(hp * (1.0 + b("BonusHP", 0.24)))),
                        to_fixed(contact_time, 2),
                        to_fixed(safe, 2)
                    );
                } else {
                    parts = vec![
                        contact(),
                        factor("Temas sırasında hayatta kalma", 1.0 - (1.0 - survive) * (1.0 - self.natural)),
                    ];
                    share = if [1134, 1308, 1401, 3039].contains(&id) { 0.55 } else { 0.9 };
                }
            }
            "aura" => parts = vec![contact(), staying()],
            "engage" => {
                parts = vec![
                    staying(),
                    factor("İçeri girme uyumu", if self.front || has("dash") { 1.0 } else { 0.68 }),
                ];
                share = 0.7;
            }
            "attack" => {
                parts = vec![aa()];
                share = if id == 3129 { 0.45 } else { 0.85 };
            }
            "rapid" => {
                let volume = if id == 1079 {
                    mean(windows.into_iter().map(|n| n.min(6.0)), 0.0)
                } else {
                    hits
                };
                let speed_value = 1.0 + if self.speed_scaling { 1.0 } else { 0.0 } / 3.0 + self.on_hits / 6.0;
                let ratio =
                    volume / (if id == 1079 { 4.0 } else { 6.0 }) * (if [1079, 1081, 3131].contains(&id) { speed_value } else { 1.0 });
                scale(&mut score, ratio);
                note = format!(
                    "{}{}",
                    self.attack_note,
                    if self.speed_scaling {
                        " · saldırı hızı ölçeklenmesi"
                    } else {
                        ""
                    }
                );
            }
            "third" | "fourth" => {
                let needed = if condition == "third" { 3.0 } else { 4.0 };
                let count = cycles(needed);
                let same = if needed == 3.0 {
                    target * unit(attack_rate * 4.0 / (needed - 1.0))
                } else {
                    1.0
                };
                let procs = count * same;
                scale(&mut score, procs.max(1.0));
                parts = vec![factor("İlk seriyi tamamlama", unit(procs).sqrt())];
                note = format!("{} · ortalama {} tam seri", self.attack_note, to_fixed(procs, 2));
            }
            "weave" => {
                parts = vec![factor("Yetenek arasına saldırı ekleme", self.weave)];
                share = 0.9;
            }
            "farAttack" => parts = vec![aa(), factor("Mesafeyi koruma", 1.0 - 0.4 * dive)],
            "crit" => {
                if id == 2010 {
                    let repeats = hits * unit((f.crit_chance + 25.0) / 100.0);
                    let sources = self.on_hits
                        + if has("on_hit") || kit.iter().any(|a| a.is_empowered_attack) {
                            1.0
                        } else {
                            0.0
                        };
                    // Normal kritik katkısı korunur, yalnız tekrar kısmı kaynak ister.
                    scale(&mut score, 0.55 + 0.45 * repeats * sources / 2.0);
                    note = format!("{} · {} kritik fırsatı", self.attack_note, to_fixed(repeats, 1));
                } else {
                    parts = vec![aa(), factor("Kritik fırsatı", f.crit_chance / 50.0)];
                    share = 0.45;
                }
            }
            "sustained" => {
                parts = vec![staying(), alive()];
                share = 0.6;
            }
            "long" => parts = vec![distant()],
            "spell" => {
                parts = vec![factor("Hasar yeteneğiyle isabet", unit(self.skills))];
                share = 0.6;
            }
            "two" => {
                parts = vec![factor(
                    "Farklı hasar yetenekleri",
                    if basics.len() == 1 { 0.0 } else { self.different },
                )]
            }
            "cc" => {
                let hard = has("hard_cc") || kit.iter().any(|a| a.cc_type == "hard_cc");
                parts = vec![factor("Hareketsiz bırakma", if hard { 1.0 } else { 0.25 })];
            }
            "slow" => {
                let soft = kit.iter().any(|a| a.cc_type == "soft_cc");
                parts = vec![factor("Yavaşlatma kaynağı", if soft { 1.0 } else { 0.65 })];
            }
            "dash" => {
                let value = if has("dash") {
                    1.0
                } else if kit.iter().any(|a| moves(a)) {
                    0.75
                } else {
                    0.25
                };
                parts = vec![factor("Atılma fırsatı", value)];
            }
            "channel" => {
                let value = if kit.iter().any(|a| a.is_channel) { 1.0 } else { 0.3 };
                parts = vec![factor("Yoğunlaşma", value), staying()];
            }
            "ally" => {
                let rate = ally_skills.fold(0.0, |n, a| n + (if a.is_aoe { 2.0 } else { 1.0 }) / cooldown(a));
                let coverage = if id == 2004 { unit(8.0 * rate) } else { unit(6.0 * rate) };
                let value = if rate != 0.0 {
                    coverage.sqrt()
                } else if self.has_support {
                    0.6
                } else {
                    0.3
                };
                parts = vec![factor("Takım arkadaşına etki sıklığı", value)];
                if rate != 0.0 {
                    note = format!("10 sn başına tahmini {} iyileştirme veya kalkan hedefi", to_fixed(10.0 * rate, 1));
                }
                if id == 2004 && rate != 0.0 {
                    note.push_str(" · 50 yük için takımın hasar isabetleri gerekir");
                }
            }
            "allyShield" => {
                let shields = kit.iter().any(|a| has_ally(&a.shield_type));
                parts = vec![factor("Takım arkadaşına kalkan", if shields { 1.0 } else { 0.3 })];
            }
            "shield" => parts = vec![factor("Kalkan kaynağı", if self.can_shield { 1.0 } else { 0.65 })],
            "sustain" => {
                parts = vec![factor(
                    "İyileştirme veya kalkan",
                    if self.can_heal || self.can_shield { 1.0 } else { 0.45 },
                )];
                share = 0.7;
            }
            "heal" => parts = vec![factor("İyileştirme", if self.can_heal { 1.0 } else { 0.6 })],
            "ult" => {
                parts = vec![ultimate()];
                if let Some(ult) = ult.filter(|_| id == 1088) {
                    let damage = !ult.damage_types.is_empty();
                    let defensive = ult.heal_type != "none" || ult.shield_type != "none";
                    let repeat = if damage || defensive { 1.0 } else { close };
                    let access = if ult.raw_range > 0.0 && ult.raw_range <= 600.0 {
                        close
                    } else {
                        1.0
                    };
                    parts.push(factor("İkinci ulti için hedef ve süre", repeat * access * uptime));
                    note = if damage {
                        "İkinci ulti · tekrar isabet ve çatışma süresi"
                    } else {
                        "İkinci ulti · doğrudan hasar yok, yeniden kullanım fırsatı tahmini"
                    }
                    .into();
                }
                if id == 1349 {
                    let follow = mean(basics.iter().map(|a| reliable_of(a) * unit(6.0 / (cooldown(a) / 4.0))), 0.0);
                    parts.push(factor("Ulti sonrası temel yetenekler", 0.25 + 0.75 * follow * uptime));
                }
            }
            "takedown" => {
                parts = vec![factor("Alt etme fırsatı", 1.0 - 0.3 * self.enemy_bulk)];
                share = 0.55;
            }
            "low" => {
                parts = vec![staying()];
                share = 0.4;
            }
            "mana" => parts = vec![factor("Mana harcama", if c.uses_mana { 1.0 } else { 0.0 })],
            "bound" => {
                if bound.is_some_and(|b| !b.damage_types.is_empty() && b.raw_range > 0.0 && b.raw_range <= 600.0) && c.ranged {
                    parts = vec![contact()];
                }
                share = 0.45;
            }
            // Sayısal katkı ve özel yetenek koşulları zaten V5'te.
            // Bunlara ikinci bir genel yakın dövüş veya saldırı indirimi uygulanmaz.
            "direct" | "item" | "kit" => {
                if id == 1022 {
                    let extra_hits = (0.60f64 * 0.65).min((2.5 - f.attack_speed).max(0.0)) * hits / f.attack_speed;
                    let sources = self.on_hits
                        + if self.speed_scaling { 1.0 } else { 0.0 }
                        + if f.style.as_deref() == Some("on_hit") { 1.0 } else { 0.0 };
                    scale(&mut score, extra_hits / 2.0 * (1.0 + sources / 3.0));
                    note = format!("{} · yaklaşık {} ek saldırı", self.attack_note, to_fixed(extra_hits, 1));
                }
                if id == 1030 && !spells.is_empty() {
                    let haste = f.ap.filter(|v| !v.is_nan()).unwrap_or(0.0) * 0.30;
                    let casts = ap_skills
                        .iter()
                        .fold(0.0, |n, a| n + 10.0 / cooldown(a) * haste / (100.0 + f.ability_haste));
                    let heal = ap_skills.iter().find(|a| heals_self(a));
                    // Hız tüm temel yeteneklere yarar. YG yatırımıyla büyüyen
                    // tekrarların payını, normal saldırıların kapladığı süreyle tart.
                    let frequency = |a: &V5Ability| 10.0 / cooldown(a);
                    let total = spells.iter().fold(0.0, |n, a| n + frequency(a));
                    let scaled = ap_skills.iter().fold(0.0, |n, a| n + frequency(a));
                    let dependence = windows[2] / (windows[2] + total);
                    parts.push(factor("Yetenek hızından yararlanma", 1.0 - dependence * (1.0 - scaled / total)));
                    note = format!(
                        "YG ile güçlenen {} temel yetenek · 10 sn başına yaklaşık {} ek kullanım{}",
                        ap_skills.len(),
                        to_fixed(casts, 2),
                        match heal {
                            Some(heal) => format!(" · {} ile kendini iyileştirme", heal.slot),
                            None => String::new(),
                        }
                    );
                    let boost = if heal.is_some() { 1.0 + (1.0 - survive) } else { 1.0 };
                    scale(&mut score, 1.0 + casts / spells.len() as f64 * boost);
                }
            }
            _ => return None,
        }
        if let Some(required) = required_items(id) {
            let all = [1156, 1361, 2141].contains(&id);
            let missing: Vec<i64> = required
                .iter()
                .copied()
                .filter(|base| !self.inventory.iter().any(|i| i.base_id == *base))
                .collect();
            let needed = if all {
                missing.len()
            } else {
                usize::from(missing.len() == required.len())
            };
            if needed > 0 {
                let needed = needed as f64;
                let future = (self.spaces / needed).min(1.0) * unit((24.0 - f.minutes) / (6.0 * needed));
                let names: Vec<&str> = missing
                    .iter()
                    .filter_map(|id| find_item(*id).map(|i| i.name_tr.as_str()))
                    .filter(|n| !n.is_empty())
                    .collect();
                let names = names.join(if all { " + " } else { " / " });
                // Hemen gelen altın, bileşen ve niteliklerin değeri korunur.
                let immediate = if id == 1379 {
                    0.65
                } else if [1152, 1996, 3150].contains(&id) {
                    0.0
                } else {
                    0.25
                };
                parts.push(factor(
                    format!("Eksik eşya · {names}"),
                    immediate + (1.0 - immediate) * 0.75 * future,
                ));
            }
        }
        let used = parts.iter().fold(1.0, |n, p| n * p.value);
        let mut fit = result(score, 1.0 - share + share * used, &parts, &note);
        if !note.is_empty() {
            fit.details.push(note);
        }
        if original != score {
            fit.details.push(format!("Çatışma verimi · {} → {}", num(original), num(score)));
        }
        Some(fit)
    }
}

/// Yeteneğin şu anki kademesindeki bekleme süresi (yetenek hızı uygulanmış).
fn rank_cooldown(a: &V5Ability, level: f64, haste: f64) -> f64 {
    let rank = (a.cooldowns.len() as f64 - 1.0).min(((level - 1.0) / 4.0).floor());
    let base = if rank >= 0.0 {
        a.cooldowns.get(rank as usize).copied()
    } else {
        None
    };
    base.filter(|v| *v != 0.0 && !v.is_nan()).unwrap_or(8.0) / (1.0 + haste / 100.0)
}

fn cast_count(a: &V5Ability, level: f64, haste: f64, seconds: f64) -> f64 {
    1.0 + ((seconds - 0.01) / rank_cooldown(a, level, haste).max(0.5)).floor()
}

fn reliable(a: &V5Ability, ranged: bool, front: bool, close: f64) -> f64 {
    if a.raw_range > 600.0 && a.raw_range < 10000.0 && ranged {
        0.76
    } else {
        (if front && moves(a) { 0.97 } else { 0.9 }) * close
    }
}

fn result(base: f64, used: f64, parts: &[Factor], note: &str) -> Fit {
    let score = round(base * unit(used));
    let weakest = parts
        .iter()
        .min_by(|a, b| a.value.partial_cmp(&b.value).unwrap_or(std::cmp::Ordering::Equal));
    let summary = if !note.is_empty() {
        note.to_string()
    } else {
        weakest.filter(|_| score < base).map(|w| w.label.clone()).unwrap_or_default()
    };
    let mut details = vec![format!(
        "Model puanı {} × kullanım katsayısı {} → {}",
        num(base),
        to_fixed(used, 2),
        num(score)
    )];
    details.extend(parts.iter().map(|p| format!("{} · {}", p.label, to_fixed(p.value, 2))));
    Fit {
        score,
        base,
        used,
        summary,
        details,
    }
}
