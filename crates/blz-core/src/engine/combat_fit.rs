use super::v5::types::Abilities;
use crate::data::champions::ChampionMeta;
use serde::Serialize;
use std::collections::HashMap;

/// combatContext girdisi; Option alanlar TS'teki isteğe bağlı alanlardır.
#[derive(Debug, Clone)]
pub struct Fight {
    pub allies: Vec<ChampionMeta>,
    pub sword: Option<HashMap<String, f64>>,
    pub total_ad: Option<f64>,
    pub max_hp: Option<f64>,
    pub champ: ChampionMeta,
    pub enemies: Vec<ChampionMeta>,
    pub abilities: Option<Abilities>,
    pub level: f64,
    pub path: Option<String>,
    /// BuildStyle::as_str() değeri.
    pub style: Option<String>,
    pub attack_speed: f64,
    pub ability_haste: f64,
    pub ap: Option<f64>,
    pub attack_range: Option<f64>,
    pub bonus_hp: f64,
    pub armor: f64,
    pub mr: f64,
    /// Yüzde (0-100).
    pub crit_chance: f64,
    pub enemy_builds: Option<Vec<String>>,
    pub owned: Vec<i64>,
    pub items: Vec<i64>,
    pub minutes: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Fit {
    pub score: f64,
    pub base: f64,
    #[serde(rename = "use")]
    pub used: f64,
    pub summary: String,
    pub details: Vec<String>,
}

/// Maç başına bir kez hesaplanan ortak değerler; alanlar serbestçe eklenebilir.
pub struct CombatContext {}

impl CombatContext {
    pub fn new(_fight: Fight) -> Self {
        todo!()
    }
    /// Koşulu bilinmeyen kart için None.
    pub fn evaluate(&self, _id: i64, _score: f64, _slot: Option<&str>) -> Option<Fit> {
        todo!()
    }
}
