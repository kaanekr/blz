use super::threats::champion_of;
use crate::data::items::find_item;
use crate::js::unique;
use crate::types::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    pub name: String,
    pub score: f64,
    pub reasons: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FrameItem {
    pub id: i64,
    pub name: String,
    pub count: i64,
    pub price: f64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FramePlayer {
    pub champion: String,
    pub team: String,
    pub me: bool,
    pub level: f64,
    pub kills: f64,
    pub deaths: f64,
    pub assists: f64,
    pub cs: f64,
    pub items: Vec<FrameItem>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FramePick {
    pub id: i64,
    pub name: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    pub second: f64,
    pub gold: f64,
    pub mode: GameMode,
    pub players: Vec<FramePlayer>,
    pub picked: Vec<FramePick>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Change {
    pub second: f64,
    pub team: String,
    pub champion: String,
    pub event: String,
    pub name: String,
    pub id: i64,
    pub quantity: i64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DecisionEntry {
    pub second: f64,
    pub kind: String,
    pub data: Value,
}

pub fn item_choice(r: &ItemRecommendation) -> Choice {
    Choice {
        name: r.name_tr.clone(),
        score: r.score,
        cost: Some(r.remaining_cost),
        reasons: r.reasons.clone(),
    }
}
pub fn card_choice(r: &AugmentRecommendation) -> Choice {
    Choice {
        name: r.augment.name_tr.clone(),
        score: r.score,
        cost: None,
        reasons: [r.spell_warning.as_ref(), r.versus.as_ref()]
            .into_iter()
            .flatten()
            .chain(&r.reasons)
            .filter(|v| !v.is_empty())
            .cloned()
            .collect(),
    }
}
pub fn match_frame(s: &LiveGameSnapshot, picked: &[AugmentCatalogEntry]) -> Frame {
    let players = s
        .players
        .iter()
        .map(|p| FramePlayer {
            champion: champion_of(p).name,
            team: p.team.clone(),
            me: p.is_active_player,
            level: p.level,
            kills: p.kills,
            deaths: p.deaths,
            assists: p.assists,
            cs: p.creep_score,
            items: p
                .items
                .iter()
                .map(|i| FrameItem {
                    id: i.item_id,
                    name: find_item(i.item_id)
                        .map(|c| c.name_tr.as_str())
                        .filter(|n| !n.is_empty())
                        .unwrap_or(&i.display_name)
                        .to_string(),
                    count: if i.count == 0 { 1 } else { i.count },
                    price: i.price,
                })
                .collect(),
        })
        .collect();
    Frame {
        second: s.game_time.floor(),
        gold: s.current_gold,
        mode: s.game_mode,
        players,
        picked: picked
            .iter()
            .map(|a| FramePick {
                id: a.id,
                name: a.name_tr.clone(),
            })
            .collect(),
    }
}
pub fn inventory_changes(prev: Option<&Frame>, now: &Frame) -> Vec<Change> {
    let mut changes = Vec::new();
    for p in &now.players {
        let last = prev.and_then(|f| {
            f.players
                .iter()
                .find(|x| x.team == p.team && x.champion == p.champion && x.me == p.me)
        });
        let before: &[FrameItem] = last.map_or(&[], |l| &l.items);
        for id in unique(before.iter().chain(&p.items).map(|i| i.id)) {
            let count = |items: &[FrameItem]| items.iter().filter(|i| i.id == id).map(|i| i.count).sum::<i64>();
            let delta = count(&p.items) - count(before);
            if delta == 0 {
                continue;
            }
            let event = if last.is_none() {
                "ilk görüldü"
            } else if delta > 0 {
                "envantere girdi"
            } else {
                "envanterden çıktı"
            };
            let name = p
                .items
                .iter()
                .chain(before)
                .find(|i| i.id == id)
                .map(|i| i.name.clone())
                .unwrap_or_default();
            changes.push(Change {
                second: now.second,
                team: p.team.clone(),
                champion: p.champion.clone(),
                event: event.into(),
                name,
                id,
                quantity: delta.abs(),
            });
        }
        if p.me {
            for a in &now.picked {
                if prev.is_some_and(|f| f.picked.iter().any(|b| a.id == b.id)) {
                    continue;
                }
                changes.push(Change {
                    second: now.second,
                    team: p.team.clone(),
                    champion: p.champion.clone(),
                    event: if prev.is_some() {
                        "eklenti seçildi"
                    } else {
                        "ilk görülen eklenti"
                    }
                    .into(),
                    name: a.name.clone(),
                    id: a.id,
                    quantity: 1,
                });
            }
        }
    }
    changes
}

#[derive(Debug, Clone, Default)]
pub struct ReviewLog {
    pub last: Option<Frame>,
    pub changes: Vec<Change>,
    pub decisions: Vec<DecisionEntry>,
    pub(crate) keys: HashMap<String, String>,
}
impl ReviewLog {
    pub fn record(&mut self, second: f64, kind: &str, key: &str, data: Value) {
        if self.keys.get(kind).is_some_and(|k| k == key) {
            return;
        }
        self.keys.insert(kind.to_string(), key.to_string());
        self.decisions.push(DecisionEntry {
            second,
            kind: kind.to_string(),
            data,
        });
    }
    pub fn observe(&mut self, frame: Frame) {
        if frame.players.is_empty() {
            return;
        }
        self.changes.extend(inventory_changes(self.last.as_ref(), &frame));
        self.last = Some(frame);
    }
}
