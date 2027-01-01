//! 5, 8-10) Rakip profili, build uyumu, kombolar ve istatistik desteği.
use super::{champ_playstyles, norm_path_name, AD, AP, HEAL, TANK};
use crate::engine::v5::types::*;
use crate::js::{clamp, group_tr, num, round, round1, unique};
use fancy_regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;

static ANTI_TANK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"gerçek hasar|büyü nüfuzu|zırh delme|(azami|maks(?:imum)?)\s*can[^.]{0,35}hasar|hasar[^.]{0,35}(azami|maks(?:imum)?)\s*can")
        .expect("sabit desen")
});

pub(super) struct EnemyInfo {
    pub score_delta: f64,
    /// Rakip girilmediyse 0.
    pub burst_ratio: f64,
    pub note: String,
}

pub(super) fn evaluate_enemies(enemies: &[String], enemy_builds: &[String], path: &str, aug: &V5Augment) -> EnemyInfo {
    let list: Vec<&String> = enemies.iter().filter(|e| !e.is_empty()).collect();
    if list.is_empty() {
        return EnemyInfo {
            score_delta: 0.0,
            burst_ratio: 0.0,
            note: "Rakip girilmedi; dengeli 5v5 varsayıldı.".into(),
        };
    }
    let (mut tank, mut squishy, mut burst) = (0.0, 0.0, 0.0);
    let mut observed = 0;
    for (i, enemy) in list.iter().enumerate() {
        let champ = get_champion(enemy);
        let build = norm_path_name(enemy_builds.get(i).map_or("", String::as_str));
        let (t, s, b) = match build.as_str() {
            TANK => (1.0, 0.0, 0.25),
            AP | AD | "Karma" => (0.0, 1.0, 0.85),
            HEAL => (0.0, 0.7, 0.25),
            _ => match champ {
                Some(ec) => {
                    // Rakip buildi bilinmiyor: ARAM Şamata oynanış önceliği (Malphite/Nunu/Blitzcrank tanktır VARSAYMA!)
                    let has_ap = champ_playstyles(&ec.key).iter().any(|p| p.path == AP);
                    let tag = |t: &str| ec.tags.iter().any(|v| v == t);
                    if tag("Tank") && has_ap {
                        // Hibrit seçenekli Şamata şampiyonları (Malphite, Blitzcrank, Nunu, Maokai, Cho...)
                        (0.48, 0.52, 0.60)
                    } else if tag("Tank") {
                        (0.82, 0.18, 0.30)
                    } else if tag("Assassin") || tag("Mage") || tag("Marksman") {
                        (0.12, 0.88, if tag("Assassin") { 0.90 } else { 0.65 })
                    } else {
                        (0.40, 0.60, 0.50)
                    }
                }
                None => (0.35, 0.65, 0.45),
            },
        };
        tank += t;
        squishy += s;
        burst += b;
        if [TANK, AP, AD, "Karma", HEAL].contains(&build.as_str()) {
            observed += 1;
        }
    }
    let n = list.len() as f64;
    let tank_ratio = tank / n;
    let squishy_ratio = squishy / n;
    let burst_ratio = burst / n;

    let mut delta = 0.0;
    let desc = aug.desc_tr.to_lowercase();
    let family = aug.trigger_family.as_str();
    let defensive_shield = family == "lifeline_shield" || family == "shield_event";
    let anti_tank = !defensive_shield && ANTI_TANK.is_match(&desc).unwrap_or(false);
    let anti_squishy = family == "burst_pen_stack" || aug.gives("lethality") || desc.contains("infaz") || desc.contains("patlama");
    let defensive = family == "lifeline_shield" || aug.gives("armor") || aug.gives("mr") || aug.gives("hp");

    if anti_tank {
        delta += (tank_ratio - 0.35) * 14.0;
    }
    if anti_squishy {
        delta += (squishy_ratio - 0.55) * 12.0;
    }
    if defensive {
        delta += (burst_ratio - 0.45) * (if path != TANK { 12.0 } else { 6.0 });
    }

    let pct = |v: f64| num(round(v * 100.0));
    let note = if observed > 0 {
        format!(
            "Rakip analizi ({observed} bilinen build): Tank oranı %{}, kırılgan %{}, patlama tehdidi %{}.",
            pct(tank_ratio),
            pct(squishy_ratio),
            pct(burst_ratio)
        )
    } else {
        format!(
            "Rakip buildleri bilinmiyor; Şamata öncelik olasılığı (Tank %{}, kırılgan %{}).",
            pct(tank_ratio),
            pct(squishy_ratio)
        )
    };

    EnemyInfo {
        score_delta: clamp(round1(delta), -9.0, 10.0),
        burst_ratio,
        note,
    }
}

/// Saf ARAM Şamata build uyumu ve dönüş (pivot) bedeli: (buildFit, pivotPenalty).
pub(super) fn build_fit(aug: &V5Augment, path: &str, stats: &EffectiveStats, minutes: f64) -> (f64, f64) {
    let has_ap = aug.gives("ap") || aug.gives("magic_pen");
    let has_ad = aug.gives("ad") || aug.gives("lethality") || aug.gives("crit");
    let has_tank = aug.gives("hp") || aug.gives("armor") || aug.gives("mr");
    let has_heal = aug.gives("heal_power") || aug.gives("sustain");
    let family = aug.trigger_family.as_str();

    let mut fit = 0.0;
    let mut pivot = 0.0;

    match path {
        AP => {
            if has_ap {
                fit += 6.5;
            } else if has_ad && !has_tank {
                fit -= 5.0;
                pivot = -stats.investment_depth * 10.5;
            } else if has_tank && family != "hp_to_ap_conversion" && family != "lifeline_shield" {
                fit -= 1.8;
            }
        }
        AD => {
            if has_ad {
                fit += 6.5;
            } else if has_ap && !has_tank {
                fit -= 5.5;
                pivot = -stats.investment_depth * 11.0;
            } else if has_tank && family != "lifeline_shield" {
                fit -= 1.5;
            }
        }
        TANK => {
            if has_tank {
                fit += 7.0;
            } else if (has_ap || has_ad) && family != "heal_to_damage" && family != "hp_to_ap_conversion" {
                fit -= 3.2;
                pivot = -stats.investment_depth * 7.5;
            }
        }
        HEAL => {
            if has_heal || ["heal_to_damage", "heal_event", "shield_event"].contains(&family) {
                fit += 7.5;
            } else if has_ad && !has_ap {
                fit -= 4.0;
            }
        }
        _ => {}
    }

    // Erken oyunda dönüş daha ucuz
    let scale = if minutes <= 5.0 { 0.55 } else { 1.0 };
    (round1(fit), round1(pivot * scale))
}

#[derive(Default)]
pub(super) struct ComboResult {
    pub completed: f64,
    pub potential: f64,
    pub block_penalty: f64,
    pub active: Vec<ActiveCombo>,
    pub potentials: Vec<PotentialCombo>,
    pub anti_hits: Vec<AntiHit>,
}

fn combo_bonus(kind: &str) -> f64 {
    match kind {
        "build_defining" => 13.0,
        "stat_chain" => 10.0,
        "triple_synergy" => 11.0,
        _ => 7.5,
    }
}

/// Kombo kimlikleri için `localeCompare`: alt çizgi rakam ve harflerden önce gelir.
fn id_key(id: &str) -> Vec<u32> {
    id.chars().map(|c| if c == '_' { 0 } else { u32::from(c) }).collect()
}

/// 9) Tekrarsız kombolar ve anti-sinerjiler.
pub(super) fn combos_and_blocks(aug: &V5Augment, owned: &[i64], time_left: f64) -> ComboResult {
    let mut out = ComboResult::default();

    // En güçlü katkı, veri satırı sırasından bağımsız olarak tam ağırlık alır.
    let mut list: Vec<(usize, &V5Combo)> = Vec::new();
    for cb in &DATA.combos {
        // Kart listesinde iki kez geçen komboyu küme anahtarı zaten teke indirir.
        if cb.cards.contains(&aug.id) {
            list.push((list.len(), cb));
        }
    }
    list.sort_by(|(_, a), (_, b)| {
        crate::js::desc(combo_bonus(&a.kind), combo_bonus(&b.kind)).then_with(|| id_key(&a.id).cmp(&id_key(&b.id)))
    });

    let remaining = 3usize.saturating_sub(owned.len());
    let mut seen: Vec<Vec<i64>> = Vec::new();
    for (_, cb) in list {
        let unique_cards = unique(cb.cards.iter().copied());
        let mut cluster = unique_cards.clone();
        cluster.sort_unstable();
        if seen.contains(&cluster) {
            continue;
        }
        seen.push(cluster);
        let others: Vec<i64> = unique_cards.into_iter().filter(|id| *id != aug.id).collect();
        let missing: Vec<i64> = others.iter().copied().filter(|id| !owned.contains(id)).collect();
        if missing.is_empty() && !others.is_empty() {
            let weight = if out.completed > 0.0 { 0.45 } else { 1.0 };
            let bonus = round1(f64::min(18.0 - out.completed, combo_bonus(&cb.kind) * weight));
            out.completed = round1(out.completed + bonus);
            out.active.push(ActiveCombo {
                id: cb.id.clone(),
                label: cb.label.clone(),
                why: cb.why.clone(),
                evidence: cb.evidence.clone(),
                bonus: round1(bonus),
            });
        } else if !missing.is_empty() && missing.len() <= remaining && missing.iter().all(|id| get_augment(*id).is_some()) {
            // Her eksik çekiliş belirsizlik ekler; eldeki teklif sayısı gelecek çekilişin kanıtı değildir.
            let pot = (if cb.kind == "build_defining" { 2.4 } else { 1.5 }) * time_left / missing.len() as f64;
            if out.potentials.len() < 3 {
                let weight = if out.potentials.is_empty() { 1.0 } else { 0.35 };
                let bonus = round1(f64::min(4.5 - out.potential, pot * weight));
                out.potential = round1(out.potential + bonus);
                out.potentials.push(PotentialCombo {
                    id: cb.id.clone(),
                    label: cb.label.clone(),
                    why: cb.why.clone(),
                    missing_cards: missing,
                    bonus,
                });
            }
        }
    }

    for ab in &DATA.anti_synergies {
        // Veride bir kart iki kez yazılmışsa kayıt da iki kez sayılır.
        for _ in ab.cards.iter().filter(|id| **id == aug.id) {
            if ab.cards.iter().any(|id| *id != aug.id && owned.contains(id)) {
                out.block_penalty -= 6.0;
                out.anti_hits.push(AntiHit {
                    label: ab.label.clone(),
                    reason: ab.reason.clone(),
                });
            }
        }
    }

    out.completed = clamp(round1(out.completed), 0.0, 18.0);
    out.potential = clamp(round1(out.potential), 0.0, 4.5);
    out.block_penalty = round1(out.block_penalty);
    out
}

/// 10) İstatistik desteği (AramHex 64,45M maç, Bayes büzmeli, çoklu yol korumalı).
pub(super) fn stat_support(champ_key: &str, aug: &V5Augment, playstyle_count: usize) -> StatInfo {
    let Some(raw) = DATA.stats_compact.get(&format!("{champ_key}|{}", aug.id)).and_then(Value::as_array) else {
        return StatInfo {
            score: 0.0,
            delta_pp: None,
            games: 0.0,
            high_delta_pp: None,
            note: "AramHex verisinde yok.".into(),
        };
    };
    let at = |i: usize| raw.get(i).and_then(Value::as_f64);
    let (delta, games, high) = (at(0).unwrap_or(0.0), at(1).unwrap_or(0.0), at(2));
    // Karıştırıcı koruması: çok buildli şampiyonlarda genel WR farkının ağırlığı azalır
    let multi_route = playstyle_count >= 2;
    let guard = if multi_route { 0.60 } else { 1.0 };
    let trust = clamp(games.max(10.0).log10() / 5.0, 0.15, 1.0);
    let val = clamp((delta * 1.15) * trust * guard, -6.5, 7.5);
    let signed = |v: f64| format!("{}{}", if v >= 0.0 { "+" } else { "" }, num(v));
    let mut note = format!("AramHex ({} maç): {} puan", group_tr(games as i64), signed(delta));
    if let Some(high) = high {
        note.push_str(&format!(" (üst küme: {})", signed(high)));
    }
    if multi_route {
        note.push_str(" [çoklu build koruması ×0,6]");
    }
    StatInfo {
        score: round1(val),
        delta_pp: Some(delta),
        games,
        high_delta_pp: high,
        note,
    }
}
