use crate::data::items::Item;
use crate::types::LiveGameSnapshot;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SkillSample {
    pub slot: String,
    pub kind: String,
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Benchmark {
    pub skills: Vec<SkillSample>,
    pub aa: f64,
    pub spell: f64,
    pub hp: f64,
    pub ad: f64,
    pub ap: f64,
    pub physical: f64,
    pub magic: f64,
}

pub fn benchmark(_snapshot: &LiveGameSnapshot, _owned: &[Item], _candidate: Option<Item>) -> Benchmark {
    todo!()
}
