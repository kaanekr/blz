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

pub fn item_choice(_r: &ItemRecommendation) -> Choice {
    todo!()
}
pub fn card_choice(_r: &AugmentRecommendation) -> Choice {
    todo!()
}
pub fn match_frame(_s: &LiveGameSnapshot, _picked: &[AugmentCatalogEntry]) -> Frame {
    todo!()
}
pub fn inventory_changes(_prev: Option<&Frame>, _now: &Frame) -> Vec<Change> {
    todo!()
}

#[derive(Debug, Clone, Default)]
pub struct ReviewLog {
    pub last: Option<Frame>,
    pub changes: Vec<Change>,
    pub decisions: Vec<DecisionEntry>,
    pub(crate) keys: HashMap<String, String>,
}
impl ReviewLog {
    pub fn record(&mut self, _second: f64, _kind: &str, _key: &str, _data: Value) {
        todo!()
    }
    pub fn observe(&mut self, _frame: Frame) {
        todo!()
    }
}
