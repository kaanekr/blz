use super::items::{is_finished, recommend_situational_items};
use super::live_v5::{recommend_live_v5, BoundSlots};
use super::review::{card_choice, item_choice, Choice};
use super::threats::{active_player, analyze_enemy_threats, champion_of, player_items};
use crate::data::augments::{augment_catalog, catalog_for_mode};
use crate::data::items::{find_item, game_data_version, shop_pool};
use crate::data::opgg::OpggData;
use crate::js::num;
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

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
        version: "6.14.6".into(),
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

/// Completed purchases already observed in this game and build context.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PurchaseMemory {
    pub key: String,
    pub time: f64,
    pub seen: BTreeSet<i64>,
    pub skipped: BTreeMap<i64, u32>,
    pub next: Option<i64>,
}

pub fn purchases_before(s: &LiveGameSnapshot, previous: Option<&PurchaseMemory>, epoch: &str) -> PurchaseMemory {
    let key = serde_json::json!([epoch, s.active_champion, s.game_mode, s.build_style]).to_string();
    let prior = previous.filter(|p| p.key == key && s.game_time >= p.time - 30.0);
    let owned: BTreeSet<i64> = player_items(active_player(s))
        .iter()
        .filter(|i| is_finished(i))
        .map(|i| i.base_id)
        .collect();
    let mut result = PurchaseMemory {
        key,
        time: s.game_time,
        seen: prior.map(|p| p.seen.clone()).unwrap_or_default(),
        skipped: prior.map(|p| p.skipped.clone()).unwrap_or_default(),
        next: None,
    };
    if let Some(next) = prior.and_then(|p| p.next) {
        let added: Vec<_> = owned.difference(&result.seen).copied().collect();
        let locked_purchase = s.plan.as_ref().is_some_and(|p| p.locked.iter().any(|id| added.contains(id)));
        if !owned.contains(&next) && !added.is_empty() && !locked_purchase {
            let count = result.skipped.entry(next).or_default();
            *count = count.saturating_add(1);
        }
    }
    for id in owned {
        result.seen.insert(id);
        result.skipped.remove(&id);
    }
    result
}

pub fn with_recommendation(mut memory: PurchaseMemory, id: Option<i64>) -> PurchaseMemory {
    memory.next = id.and_then(find_item).filter(|i| is_finished(i)).map(|i| i.base_id);
    memory
}

fn legacy_purchase_recording(version: &str) -> bool {
    let parts = version.split('.').map(str::parse::<u32>).collect::<Result<Vec<_>, _>>();
    parts.map_or(true, |parts| parts.as_slice() < [6, 14, 6].as_slice())
}

/// Restore old Mayhem recordings using only information available at each tick.
pub fn restore_purchases(ticks: &[Tick]) -> Vec<Tick> {
    let mut memory = None;
    ticks
        .iter()
        .map(|tick| {
            if tick.snapshot.game_mode != GameMode::AramMayhem {
                return tick.clone();
            }
            let before = purchases_before(&tick.snapshot, memory.as_ref(), "");
            let top = tick
                .items
                .first()
                .and_then(|choice| shop_pool(tick.snapshot.game_mode).iter().find(|item| item.name_tr == choice.name))
                .map(|item| item.id);
            memory = Some(with_recommendation(before.clone(), top));
            let mut restored = tick.clone();
            // 6.14.6 and later record the map, including an intentionally empty map.
            if legacy_purchase_recording(&tick.version) && tick.snapshot.skipped_buys.is_empty() {
                restored.snapshot.skipped_buys = before.skipped;
            }
            restored
        })
        .collect()
}

#[cfg(test)]
mod purchase_tests {
    use super::*;
    fn snapshot(ids: &[i64]) -> LiveGameSnapshot {
        LiveGameSnapshot {
            active_champion: "Caitlyn".into(),
            players: vec![LivePlayer {
                is_active_player: true,
                items: ids
                    .iter()
                    .map(|&item_id| LiveItem {
                        item_id,
                        count: 1,
                        ..Default::default()
                    })
                    .collect(),
                ..Default::default()
            }],
            ..Default::default()
        }
    }
    #[test]
    fn counts_alternatives_once_and_resets_context() {
        let first = with_recommendation(purchases_before(&snapshot(&[]), None, ""), Some(3508));
        assert!(purchases_before(&snapshot(&[1036]), Some(&first), "").skipped.is_empty());
        let once = with_recommendation(purchases_before(&snapshot(&[6676]), Some(&first), ""), Some(3508));
        assert_eq!(once.skipped.get(&3508), Some(&1));
        assert_eq!(purchases_before(&snapshot(&[6676]), Some(&once), "").skipped, once.skipped);
        let twice = purchases_before(&snapshot(&[6676, 3031]), Some(&once), "");
        assert_eq!(twice.skipped.get(&3508), Some(&2));
        assert!(purchases_before(&snapshot(&[3508]), Some(&twice), "").skipped.is_empty());
        assert!(purchases_before(&snapshot(&[]), Some(&twice), "new").skipped.is_empty());
    }
    #[test]
    fn explicit_locks_do_not_count_as_skips() {
        let previous = with_recommendation(purchases_before(&snapshot(&[]), None, ""), Some(3508));
        let mut s = snapshot(&[6676]);
        s.plan = Some(ItemPlan {
            locked: vec![6676],
            rejected: vec![],
        });
        assert!(purchases_before(&s, Some(&previous), "").skipped.is_empty());
    }
    #[test]
    fn old_snapshots_default_to_empty_memory() {
        let mut value = serde_json::to_value(snapshot(&[])).unwrap();
        value.as_object_mut().unwrap().remove("skippedBuys");
        assert!(serde_json::from_value::<LiveGameSnapshot>(value).unwrap().skipped_buys.is_empty());
    }
    fn tick(ids: &[i64], recommendation: i64) -> Tick {
        let mut s = snapshot(ids);
        s.game_mode = GameMode::AramMayhem;
        Tick {
            snapshot: s,
            picked: vec![],
            offers: vec![],
            slots: BoundSlots::default(),
            focus: vec![],
            stats: false,
            version: "6.14.1".into(),
            patch: game_data_version().into(),
            items: vec![Choice {
                name: find_item(recommendation).unwrap().name_tr.clone(),
                score: 0.0,
                reasons: vec![],
                cost: None,
            }],
            cards: vec![],
        }
    }
    #[test]
    fn restoration_uses_only_past_recommendations_and_keeps_recorded_memory() {
        let first = tick(&[], 3508);
        let second = tick(&[6676], 3508);
        let mut third = tick(&[6676, 3031], 3508);
        third.snapshot.skipped_buys.insert(3508, 7);
        let restored = restore_purchases(&[first.clone(), second.clone(), third]);
        assert!(restored[0].snapshot.skipped_buys.is_empty());
        assert_eq!(restored[1].snapshot.skipped_buys.get(&3508), Some(&1));
        assert_eq!(restored[2].snapshot.skipped_buys.get(&3508), Some(&7));
        assert_eq!(restore_purchases(&[first, second])[1], restored[1]);
        let mut modern = tick(&[6676], 3508);
        modern.version = "6.14.7".into();
        assert!(restore_purchases(&[tick(&[], 3508), modern])[1].snapshot.skipped_buys.is_empty());
    }
    #[test]
    fn sales_rebuys_and_clock_restarts_are_not_new_choices() {
        let first = with_recommendation(purchases_before(&snapshot(&[]), None, ""), Some(3508));
        let purchased = with_recommendation(purchases_before(&snapshot(&[6676]), Some(&first), ""), Some(3508));
        let sold = with_recommendation(purchases_before(&snapshot(&[]), Some(&purchased), ""), Some(3508));
        assert_eq!(purchases_before(&snapshot(&[6676]), Some(&sold), "").skipped.get(&3508), Some(&1));
        let old = PurchaseMemory { time: 100.0, ..purchased };
        assert!(purchases_before(&snapshot(&[]), Some(&old), "").skipped.is_empty());
        let mut changed = snapshot(&[]);
        changed.active_champion = "Jinx".into();
        assert!(purchases_before(&changed, Some(&old), "").seen.is_empty());
    }
}
