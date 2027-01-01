//! Katsayı kayıtlarının ve ulti profillerinin tipli görünümü.
use crate::data::items::parse;
use crate::engine::v5::types::get_coeff_record;
use serde::Deserialize;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::LazyLock;

#[derive(Deserialize)]
pub struct Part {
    pub kind: String,
    #[serde(default)]
    pub by: Option<String>,
    #[serde(default)]
    pub value: Option<f64>,
    #[serde(default)]
    pub levels: Option<Vec<f64>>,
}

#[derive(Deserialize)]
pub struct Formula {
    pub key: String,
    pub role: String,
    #[serde(default)]
    pub parts: Vec<Part>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Icd {
    pub global_sec: Option<f64>,
    pub per_target_sec: Option<f64>,
    pub level_curve_sec: Option<Vec<f64>>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Stacking {
    pub mode: String,
    pub max_stacks: Option<f64>,
    pub stack_duration_sec: Option<f64>,
    pub stacks_per_hit: Option<f64>,
    pub burst_window_sec: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    pub id: i64,
    #[serde(default)]
    pub trigger_family: String,
    #[serde(default)]
    pub source_class: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub coeff_found: bool,
    #[serde(default)]
    values: Option<Map<String, Value>>,
    #[serde(default)]
    official_desc_overrides: Option<Map<String, Value>>,
    #[serde(default)]
    quant_mechanics: Option<Map<String, Value>>,
    #[serde(default)]
    pub formulas: Option<Vec<Formula>>,
    #[serde(default)]
    pub icd: Option<Icd>,
    #[serde(default)]
    pub stacking: Option<Stacking>,
    #[serde(default)]
    pub ticks_per_second: Option<f64>,
    #[serde(default)]
    pub damage_duration_sec: Option<f64>,
}

fn number(map: &Option<Map<String, Value>>, key: &str) -> Option<f64> {
    map.as_ref()?.get(key)?.as_f64()
}

impl Record {
    pub fn load(id: i64) -> Option<Record> {
        Some(Record::deserialize(get_coeff_record(id)?).expect("paketlenmiş oyun verisi bozuk"))
    }
    /// `values.X`; yoksa None.
    pub fn value(&self, key: &str) -> Option<f64> {
        number(&self.values, key)
    }
    /// `officialDescOverrides.X`; yoksa None.
    pub fn over(&self, key: &str) -> Option<f64> {
        number(&self.official_desc_overrides, key)
    }
    /// `quantMechanics.X`; yoksa ya da null ise 0 (JS'te "yok" sayılır).
    pub fn q(&self, key: &str) -> f64 {
        number(&self.quant_mechanics, key).unwrap_or(0.0)
    }
    pub fn formulas(&self) -> &[Formula] {
        self.formulas.as_deref().unwrap_or(&[])
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Flags {
    pub global: bool,
    pub targeted: bool,
    pub execute: bool,
    pub copy: bool,
    pub form: bool,
    pub save: bool,
}

/// Bir yetenek biçimi: (ölçek türü, seviye başına değerler) listesi.
pub type Row = Vec<(String, Vec<f64>)>;

#[derive(Deserialize, Default)]
pub struct UltimateProfile {
    #[serde(default)]
    pub flags: Flags,
    #[serde(flatten)]
    pub slots: HashMap<String, Vec<Row>>,
}

pub static ULTIMATE_PROFILES: LazyLock<HashMap<String, UltimateProfile>> =
    LazyLock::new(|| parse(include_str!("../../../../data/ultimateProfiles.json")));
