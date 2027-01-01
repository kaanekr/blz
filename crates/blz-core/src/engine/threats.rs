use crate::data::champions::{lookup_champion, ChampRole, ChampionMeta, DamageClass, Deals};
use crate::data::items::{find_item, Item, ItemKind, StatKey};
use crate::js::{clamp, desc, num, round, unit};
use crate::types::{FedThreat, GameMode, LiveGameSnapshot, LivePlayer, PerThreat, ThreatKey, ThreatProfile};
use serde::{Deserialize, Serialize};

pub fn champion_of(player: &LivePlayer) -> ChampionMeta {
    lookup_champion(&[&player.raw_champion_name, &player.champion_name])
}

pub fn active_player(snapshot: &LiveGameSnapshot) -> Option<&LivePlayer> {
    snapshot.players.iter().find(|p| p.is_active_player)
}

pub fn player_items(player: Option<&LivePlayer>) -> Vec<Item> {
    player
        .map(|p| p.items.iter().filter_map(|i| find_item(i.item_id)).collect())
        .unwrap_or_default()
}

pub fn list_enemies(snapshot: &LiveGameSnapshot) -> Vec<&LivePlayer> {
    let others: Vec<&LivePlayer> = snapshot.players.iter().filter(|p| !p.is_active_player).collect();
    if snapshot.active_team.is_empty() {
        return others;
    }
    let enemies: Vec<&LivePlayer> = others.iter().copied().filter(|p| p.team != snapshot.active_team).collect();
    // Arena'da istemci herkesi aynı takımda bildirirse analiz boş kalmasın.
    if enemies.is_empty() && snapshot.game_mode == GameMode::Arena {
        others
    } else {
        enemies
    }
}

/// Oyuncu rakip mi? (`list_enemies` içindeki aynı kayıt.)
pub fn is_enemy(enemies: &[&LivePlayer], player: &LivePlayer) -> bool {
    enemies.iter().any(|e| std::ptr::eq(*e, player))
}

pub fn fed_multiplier(p: &LivePlayer) -> f64 {
    let kda = (p.kills + p.assists * 0.5) / p.deaths.max(1.0);
    if p.kills >= 6.0 || (kda >= 3.0 && p.kills >= 3.0) {
        1.4
    } else if p.kills >= 4.0 {
        1.15
    } else if p.deaths >= 5.0 && kda < 0.8 {
        0.75
    } else {
        1.0
    }
}

/// observedBuild sonucu; alanları TS dönüşüyle aynı JSON'u vermeli.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObservedBuild {
    /// "AP" | "AD" | "Tank" | "Destek" | "Karma"; okunamıyorsa None.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// "AD" | "AP" | "Karma"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offense: Option<String>,
    pub confidence: f64,
    pub total: f64,
    pub ad_share: f64,
}

/// Yalnız güncel envanter. Hız, mana ve uyarlanabilir kuvvet iki yönde de kullanılabilir.
pub fn observed_build(items: &[Item]) -> ObservedBuild {
    use StatKey::*;
    let (mut ad, mut ap, mut tank, mut support, mut completed) = (0.0, 0.0, 0.0, 0.0, false);
    for item in items {
        if item.kind == ItemKind::Boots {
            continue;
        }
        let v = |key: StatKey| item.stats.val(key) * key.gold();
        let a = v(Ad) + v(Lethality) + v(ArmorPen) + v(Crit);
        let m = v(Ap) + v(MagicPen) + v(MagicPenPct);
        if matches!(item.kind, ItemKind::Legendary | ItemKind::Prismatic) && a + m > 0.0 {
            completed = true;
        }
        ad += a;
        ap += m;
        tank += v(Hp) + v(Armor) + v(Mr);
        support += item.stats.val(HealPower) * 150.0;
    }
    let total: f64 = ad + ap;
    // Bir küçük parça yönü kesinleştirmez. Kayıp Cilt veya Kazma düzeyinde varsayım kalkar.
    let confidence = if completed { 1.0 } else { unit(total / 800.0) };
    let offense = (confidence >= 1.0).then(|| {
        if ad > 2.0 * ap {
            "AD"
        } else if ap > 2.0 * ad {
            "AP"
        } else {
            "Karma"
        }
    });
    let label = if support >= 800.0 && support >= f64::max(tank, total) {
        Some("Destek")
    } else if tank >= 800.0 && tank > total {
        Some("Tank")
    } else {
        offense
    };
    ObservedBuild {
        label: label.map(String::from),
        offense: offense.map(String::from),
        confidence,
        total,
        ad_share: if total != 0.0 { ad / total } else { 0.0 },
    }
}

/// adDamage ve apDamage dışındaki tehditlere bir rakibin katkısı (0-1).
fn enemy_contribution(champ: &ChampionMeta, items: &[Item], build: &ObservedBuild) -> PerThreat<f64> {
    use StatKey::*;
    let has = |t: &str| champ.has(t);
    let sum = |key: StatKey| items.iter().fold(0.0, |acc, i| acc + i.stats.val(key));
    let passives = |tag: &str| items.iter().filter(|i| i.has_passive(tag)).count() as f64;
    let label = build.label.as_deref();

    // AD/AP yönü ve ön safta kalabilme ayrı. Yakın dövüşçü hasarla birlikte direnç de alabilir.
    let durable_melee = !champ.ranged && (sum(Armor) + sum(Mr) >= 40.0 || sum(Hp) >= 400.0);
    let frontline = if label == Some("Tank") {
        0.5
    } else if durable_melee {
        0.3
    } else if label.is_some() {
        0.0
    } else {
        match champ.role {
            ChampRole::Tank => 0.5,
            ChampRole::Bruiser => 0.3,
            _ => 0.0,
        }
    };
    let attacker = if build.offense.as_deref() == Some("AP") && !has("on_hit") && !has("attack_speed") {
        0.05
    } else if champ.role == ChampRole::Marksman {
        0.8
    } else if has("attack_speed") || has("on_hit") {
        0.65
    } else if champ.role == ChampRole::Bruiser {
        0.3
    } else {
        0.05
    };
    let flag = |on: bool, value: f64| if on { value } else { 0.0 };

    PerThreat {
        healing: unit(
            flag(has("healing"), 0.65) + (sum(Lifesteal) + sum(Omnivamp)) / 40.0 + sum(HealPower) / 50.0 + passives("heal_amp") * 0.25,
        ),
        shielding: unit(flag(has("shielding"), 0.6) + passives("shield") * 0.25 + sum(HealPower) / 50.0),
        tank_hp: unit(frontline + flag(has("hp_stacker"), 0.15) + sum(Hp) / 2000.0),
        armor_stack: unit(frontline * 0.4 + sum(Armor) / 130.0),
        mr_stack: unit(frontline * 0.4 + sum(Mr) / 130.0),
        ap_damage: 0.0,
        ad_damage: 0.0,
        hard_cc: if has("hard_cc") {
            if champ.role == ChampRole::Tank {
                1.0
            } else {
                0.7
            }
        } else {
            0.0
        },
        burst: unit(flag(has("burst"), 0.6) + sum(Lethality) / 90.0 + flag(champ.role == ChampRole::Assassin, 0.25)),
        auto_attack: unit(attacker + sum(As) / 300.0 + sum(Crit) / 250.0),
    }
}

/// Dizilimden türetilen tehdit ağırlığı (ad, ap), ölçülen fiziksel/büyü hasarı değildir.
fn damage_split(champ: &ChampionMeta, build: &ObservedBuild) -> (f64, f64) {
    let prior = match champ.deals {
        Deals::Ad => 1.0,
        Deals::Ap => 0.0,
        Deals::Mixed => 0.5,
    };
    let ad = prior * (1.0 - build.confidence) + build.ad_share * build.confidence;
    // Defenses affect durability. Buying pure armor/MR must not redistribute
    // offensive power across the enemy team or erase observed offensive items.
    let weight = if build.offense.is_some() {
        1.0
    } else {
        match champ.role {
            ChampRole::Tank => 0.45,
            ChampRole::Enchanter => 0.35,
            ChampRole::Bruiser => 0.85,
            _ => 1.0,
        }
    };
    let item_power = 1.0 + f64::min(0.6, build.total / 10000.0);
    (ad * weight * item_power, (1.0 - ad) * weight * item_power)
}

struct Row<'a> {
    player: &'a LivePlayer,
    champ: ChampionMeta,
    fed: f64,
    parts: PerThreat<f64>,
    ad: f64,
    ap: f64,
}

fn score(v: f64) -> f64 {
    clamp(round(v), 0.0, 100.0)
}

/// `focus_ids` doluysa yalnızca bu rakipler analiz edilir (Arena'da sıradaki rakip takım gibi).
pub fn analyze_enemy_threats(snapshot: &LiveGameSnapshot, focus_ids: &[String]) -> ThreatProfile {
    let mut out = ThreatProfile::default();
    let all = list_enemies(snapshot);
    let focused: Vec<&LivePlayer> = all.iter().copied().filter(|p| focus_ids.contains(&p.riot_id)).collect();
    let enemies = if focused.is_empty() { all } else { focused };
    if enemies.is_empty() {
        return out;
    }

    let rows: Vec<Row> = enemies
        .iter()
        .map(|&player| {
            let champ = champion_of(player);
            let items = player_items(Some(player));
            let build = observed_build(&items);
            let parts = enemy_contribution(&champ, &items, &build);
            let (ad, ap) = damage_split(&champ, &build);
            Row {
                player,
                fed: fed_multiplier(player),
                champ,
                parts,
                ad,
                ap,
            }
        })
        .collect();

    use ThreatKey::*;
    for key in ThreatKey::ALL {
        if key == AdDamage || key == ApDamage {
            continue;
        }
        // Dayanıklılık öldürme sayısıyla değil eşyayla artar; fed çarpanı yalnızca etkiye uygulanır.
        let use_fed = !matches!(key, TankHp | ArmorStack | MrStack | HardCc);
        let mut values: Vec<(&str, f64)> = rows
            .iter()
            .map(|r| (r.champ.name.as_str(), unit(r.parts.get(key) * if use_fed { r.fed } else { 1.0 })))
            .collect();
        values.sort_by(|a, b| desc(a.1, b.1));
        let mean = values.iter().fold(0.0, |s, x| s + x.1) / values.len() as f64;
        let top = &values[..values.len().min(2)];
        let peak = top.iter().fold(0.0, |s, x| s + x.1) / top.len() as f64;
        // Tek bir uç rakip de önemlidir, ama lobi geneli daha ağır basar.
        *out.scores.get_mut(key) = score((mean * 0.6 + peak * 0.4) * 100.0);
        *out.sources.get_mut(key) = values.iter().filter(|x| x.1 >= 0.4).map(|x| x.0.to_string()).take(3).collect();
    }

    let ad = rows.iter().fold(0.0, |s, r| s + r.ad * r.fed);
    let ap = rows.iter().fold(0.0, |s, r| s + r.ap * r.fed);
    out.scores.ad_damage = score((ad / (ad + ap)) * 100.0);
    out.scores.ap_damage = 100.0 - out.scores.ad_damage;
    let dealers = |part: fn(&Row) -> f64| -> Vec<String> {
        let mut list: Vec<&Row> = rows.iter().filter(|r| part(r) > 0.3).collect();
        list.sort_by(|a, b| desc(part(a) * a.fed, part(b) * b.fed));
        list.iter().map(|r| r.champ.name.clone()).take(3).collect()
    };
    out.sources.ad_damage = dealers(|r| r.ad);
    out.sources.ap_damage = dealers(|r| r.ap);

    out.fragile = rows
        .iter()
        .filter(|r| r.parts.tank_hp.max(r.parts.armor_stack).max(r.parts.mr_stack) < 0.3)
        .map(|r| r.champ.name.clone())
        .collect();

    let mut fed_threats: Vec<FedThreat> = rows
        .iter()
        .filter(|r| r.fed >= 1.4)
        .map(|r| {
            let p = r.player;
            let kda = (p.kills + p.assists * 0.5) / p.deaths.max(1.0);
            FedThreat {
                champion_name: r.champ.name.clone(),
                kda: format!("{}/{}/{}", num(p.kills), num(p.deaths), num(p.assists)),
                damage_type: if r.ad > r.ap * 2.0 {
                    DamageClass::Ad
                } else if r.ap > r.ad * 2.0 {
                    DamageClass::Ap
                } else {
                    DamageClass::Hybrid
                },
                danger_score: score(45.0 + p.kills * 4.0 + (kda - 2.0) * 5.0),
            }
        })
        .collect();
    fed_threats.sort_by(|a, b| desc(a.danger_score, b.danger_score));
    fed_threats.truncate(3);
    out.fed_threats = fed_threats;

    for (key, min, label) in [
        (Healing, 45.0, "Yüksek İyileşme"),
        (TankHp, 50.0, "Tank / Can Yığılması"),
        (Shielding, 45.0, "Yoğun Kalkan"),
        (ArmorStack, 40.0, "Rakip Zırh Kasıyor"),
        (MrStack, 40.0, "Rakip Büyü Direnci Kasıyor"),
        (Burst, 55.0, "Yüksek Anlık Hasar"),
        (HardCc, 55.0, "Ağır Kitle Kontrol"),
        (ApDamage, 65.0, "AP ağırlıklı tehdit"),
        (AdDamage, 65.0, "AD ağırlıklı tehdit"),
    ] {
        let value = *out.scores.get(key);
        if value >= min {
            out.summary_tags.push(format!("{label} (%{})", num(value)));
        }
    }

    out.enemy_count = enemies.len() as i64;
    out
}
