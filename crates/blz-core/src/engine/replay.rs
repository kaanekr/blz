use super::live_v5::BoundSlots;
use super::review::Choice;
use crate::data::opgg::OpggData;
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
    _snapshot: &LiveGameSnapshot,
    _picked: &[AugmentCatalogEntry],
    _offers: &[i64],
    _slots: &BoundSlots,
    _focus: &[String],
    _items: &[ItemRecommendation],
    _cards: &[AugmentRecommendation],
    _stats: Option<&OpggData>,
) -> Tick {
    todo!()
}
pub fn replay(_tick: &Tick, _stats: Option<&OpggData>) -> Replayed {
    todo!()
}
pub fn shadow_samples(_ticks: &[Tick]) -> Vec<ShadowSample> {
    todo!()
}
