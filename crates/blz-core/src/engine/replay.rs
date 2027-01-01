use super::items::{is_finished, recommend_situational_items};
use super::live_v5::{recommend_live_v5, BoundSlots};
use super::review::{card_choice, item_choice, Choice};
use super::threats::{active_player, analyze_enemy_threats, champion_of, player_items};
use crate::data::augments::{augment_catalog, catalog_for_mode};
use crate::data::items::game_data_version;
use crate::data::opgg::OpggData;
use crate::js::num;
use crate::types::*;
use serde::{Deserialize, Serialize};

/// Kayıtlı bir karar anı; IndexedDB "blz-replay" deposundaki biçimle aynıdır.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tick {
    pub snapshot: LiveGameSnapshot,
    pub picked: Vec<AugmentCatalogEntry>,
    pub offers: Vec<i64>,
    #[serde(default)]
    pub slots: BoundSlots,
    pub focus: Vec<String>,
    pub stats: bool,
    pub version: String,
    pub patch: String,
    pub items: Vec<Choice>,
    pub cards: Vec<Choice>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub champion: String,
    pub start: f64,
    pub stats: Option<OpggData>,
    pub mode: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Replayed {
    pub items: Vec<Choice>,
    pub cards: Vec<Choice>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ShadowSample {
    pub key: String,
    pub action: String,
    pub at: f64,
    pub delta: f64,
}

#[allow(clippy::too_many_arguments)]
pub fn freeze_decision(
    snapshot: &LiveGameSnapshot,
    picked: &[AugmentCatalogEntry],
    offers: &[i64],
    slots: &BoundSlots,
    focus: &[String],
    items: &[ItemRecommendation],
    cards: &[AugmentRecommendation],
    stats: Option<&OpggData>,
) -> Tick {
    let mut frozen = snapshot.clone();
    frozen.learned = None;
    frozen.error = None;
    for (i, p) in frozen.players.iter_mut().enumerate() {
        p.riot_id = i.to_string();
    }
    Tick {
        snapshot: frozen,
        picked: picked.to_vec(),
        offers: offers.to_vec(),
        slots: slots.clone(),
        focus: snapshot
            .players
            .iter()
            .enumerate()
            .filter(|(_, p)| focus.contains(&p.riot_id))
            .map(|(i, _)| i.to_string())
            .collect(),
        stats: stats.is_some(),
        version: "6.14.1".into(),
        patch: game_data_version().into(),
        items: items.iter().map(item_choice).collect(),
        cards: cards.iter().map(card_choice).collect(),
    }
}

pub fn replay(tick: &Tick, stats: Option<&OpggData>) -> Replayed {
    let s = &tick.snapshot;
    let data = stats.filter(|_| tick.stats);
    let threats = analyze_enemy_threats(s, &tick.focus);
    let catalog = catalog_for_mode(augment_catalog(), s.game_mode);
    Replayed {
        items: recommend_situational_items(s, &tick.picked, &threats, data)
            .iter()
            .map(item_choice)
            .collect(),
        cards: recommend_live_v5(&tick.offers, s, &tick.picked, &catalog, &threats, data, &tick.slots, None)
            .iter()
            .map(card_choice)
            .collect(),
    }
}

/// Oyuncunun katkısı eksi iki takım ortalamasının yarısı.
fn contribution(t: &Tick) -> f64 {
    let s = &t.snapshot;
    let Some(me) = active_player(s) else { return 0.0 };
    let value = |p: &LivePlayer| {
        p.kills + 0.5 * p.assists - p.deaths
            + p.level * 0.4
            + p.creep_score / 25.0
            + player_items(Some(p)).iter().filter(|i| is_finished(i)).count() as f64 * 0.5
    };
    let mean = |same: bool| {
        let team: Vec<&LivePlayer> = s
            .players
            .iter()
            .filter(|p| !p.is_active_player && (p.team == me.team) == same)
            .collect();
        team.iter().fold(0.0, |n, p| n + value(p)) / (team.len() as f64).max(1.0)
    };
    value(me) - 0.5 * (mean(true) + mean(false))
}

fn actions(t: &Tick) -> Vec<String> {
    player_items(active_player(&t.snapshot))
        .iter()
        .filter(|i| is_finished(i))
        .map(|i| format!("Eşya · {}", i.name_tr))
        .chain(t.picked.iter().map(|a| format!("Kart · {}", a.name_tr)))
        .collect()
}

fn sorted(mut list: Vec<String>) -> String {
    list.sort();
    list.join(",")
}

fn roster(t: &Tick) -> String {
    sorted(
        t.snapshot
            .players
            .iter()
            .map(|p| format!("{}/{}/{}", p.team, p.champion_name, p.is_active_player))
            .collect(),
    )
}

// 90 saniyelik iki pencerenin göreli katkı farkı. Nedensellik veya doğrudan hasar ölçümü değildir.
pub fn shadow_samples(ticks: &[Tick]) -> Vec<ShadowSample> {
    let mut rows = Vec::new();
    let window = |at: f64| {
        let i = ticks.iter().rposition(|t| t.snapshot.game_time <= at)?;
        (ticks[i].snapshot.game_time >= at - 12.0).then_some(i)
    };
    for i in 1..ticks.len() {
        let (t, last) = (&ticks[i], &ticks[i - 1]);
        let s = &t.snapshot;
        let at = s.game_time;
        let Some(me) = active_player(s) else { continue };
        if active_player(&last.snapshot).is_none() || at - last.snapshot.game_time > 15.0 {
            continue;
        }
        let prev = actions(last);
        let now = actions(t);
        let added: Vec<&String> = now.iter().filter(|x| !prev.contains(x)).collect();
        if added.len() != 1 {
            continue;
        }
        let (Some(l), Some(r)) = (window(at - 90.0), window(at + 90.0)) else {
            continue;
        };
        let (left, right) = (&ticks[l], &ticks[r]);
        if right.snapshot.game_time < at + 78.0 || active_player(&left.snapshot).is_none() || active_player(&right.snapshot).is_none() {
            continue;
        }
        if actions(right).join(",") != now.join(",") || actions(left).join(",") != prev.join(",") {
            continue;
        }
        // Reject interrupted windows, temporary purchases, style changes and sales.
        if prev.iter().any(|x| !now.contains(x)) {
            continue;
        }
        let span = ticks.get(l..=r).unwrap_or_default();
        let team = roster(t);
        let (after, before) = (sorted(now.clone()), sorted(prev.clone()));
        let interrupted = span.iter().enumerate().any(|(k, u)| {
            let dt = if k > 0 {
                u.snapshot.game_time - span[k - 1].snapshot.game_time
            } else {
                0.0
            };
            dt < 0.0
                || dt > 15.0
                || active_player(&u.snapshot).is_none()
                || u.patch != t.patch
                || u.snapshot.build_style != s.build_style
                || roster(u) != team
                || sorted(actions(u)) != *(if u.snapshot.game_time < at { &before } else { &after })
        });
        if interrupted {
            continue;
        }
        let threats = analyze_enemy_threats(s, &[]);
        let damage = if threats.scores.ad_damage >= 60.0 {
            "AD"
        } else if threats.scores.ap_damage >= 60.0 {
            "AP"
        } else {
            "karma"
        };
        let key = [
            t.patch.clone(),
            s.game_mode.as_str().into(),
            champion_of(me).key,
            s.build_style.map_or("auto", |b| b.as_str()).into(),
            num((at / 300.0).floor()),
            num((me.level / 4.0).floor()),
            damage.into(),
            if threats.scores.tank_hp >= 40.0 { "ön saf" } else { "hafif" }.into(),
        ]
        .join("/");
        let middle = contribution(t);
        // Satın alınan eşyanın kendisini performans kazancı sayma.
        let delta = (contribution(right) - middle) * 90.0 / (right.snapshot.game_time - at)
            - (contribution(last) - contribution(left)) * 90.0 / (last.snapshot.game_time - left.snapshot.game_time);
        rows.push(ShadowSample {
            key,
            action: added[0].clone(),
            at,
            delta,
        });
    }
    rows
}
