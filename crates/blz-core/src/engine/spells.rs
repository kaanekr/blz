use crate::data::champions::ChampionMeta;
use crate::data::opgg::OpggData;
use crate::types::GameMode;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SpellPick {
    pub id: i64,
    pub name: String,
    pub reason: String,
}

pub fn spell_name(_id: i64) -> Option<&'static str> {
    todo!()
}
pub fn recommend_spells(_champ: &ChampionMeta, _mode: GameMode, _opgg: Option<&OpggData>) -> Option<Vec<SpellPick>> {
    todo!()
}
