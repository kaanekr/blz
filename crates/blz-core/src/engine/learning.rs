use crate::data::champions::ChampionMeta;
use crate::data::opgg::Effect;
use crate::types::GameMode;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MatchRow {
    pub champion: i64,
    /// 0 (kayıp / sonuncu) - 1 (galibiyet / birinci).
    pub result: f64,
    pub augments: Vec<i64>,
    pub items: Vec<i64>,
    /// Takip edilen oyuncunun kimliği; diğer oyuncular kimliksiz saklanır.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MatchRecord {
    pub id: i64,
    pub at: f64,
    pub patch: String,
    pub mode: GameMode,
    pub rows: Vec<MatchRow>,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Tally {
    pub picks: f64,
    pub result: f64,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LearnedModel {
    pub matches: i64,
    pub friend_rows: i64,
    pub table: HashMap<String, Tally>,
}

pub fn train_model(_matches: &[MatchRecord], _tracked: &HashSet<String>) -> LearnedModel {
    todo!()
}
pub fn learned_augment_effect(_model: Option<&LearnedModel>, _mode: GameMode, _champ: &ChampionMeta, _id: i64) -> Effect {
    todo!()
}
pub fn learned_item_effect(_model: Option<&LearnedModel>, _mode: GameMode, _champ: &ChampionMeta, _base_id: i64) -> Effect {
    todo!()
}
