use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OpggAugment {
    pub tier: f64,
    pub performance: f64,
    pub popular: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpggItem {
    pub pick_rate: f64,
    pub play: f64,
    pub delta: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpggSpells {
    pub ids: Vec<i64>,
    pub pick_rate: f64,
    pub play: f64,
}

/// Bir şampiyonun OP.GG'deki ARAM eşya ve Şamata eklenti verisi.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct OpggData {
    /// OP.GG yalnızca 3. ve daha düşük kademeleri verir; en iyi iki kademe listede yoktur.
    pub augments: IndexMap<i64, OpggAugment>,
    /// Anahtar: taban eşya ID'si.
    pub items: IndexMap<i64, OpggItem>,
    /// Şampiyonun öne çıkan bütün eşyaları (ilk üçlü dahil); az maçlılar da buradadır.
    pub built: Vec<i64>,
    /// En sık seçilen sihirdar büyüsü çifti.
    pub spells: Option<OpggSpells>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Effect {
    pub value: f64,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    Top,
    Fine,
    Weak,
    Unknown,
}

pub fn parse_opgg_text(_text: &str) -> Result<Value, String> {
    todo!()
}
pub fn parse_opgg_stats(_augments: &str, _items: &str) -> Result<OpggData, String> {
    todo!()
}
pub fn opgg_champion_name(_name: &str) -> String {
    todo!()
}
pub fn opgg_standing(_data: Option<&OpggData>, _id: i64) -> Standing {
    todo!()
}
pub fn opgg_augment_effect(_data: Option<&OpggData>, _id: i64, _champion: &str) -> Effect {
    todo!()
}
pub fn opgg_item_effect(_data: Option<&OpggData>, _base_id: i64, _champion: &str) -> Effect {
    todo!()
}
