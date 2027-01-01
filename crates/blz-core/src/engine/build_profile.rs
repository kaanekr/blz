use crate::data::champions::ChampionMeta;
use crate::data::items::{Item, RawStats, StatKey, StatMap};
use crate::types::*;
use serde::{Serialize, Serializer};

/// PassiveKey başına bir değer.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
pub struct Passives {
    pub on_hit: f64,
    pub dot: f64,
    pub spellblade: f64,
    pub heal_amp: f64,
    pub ally: f64,
    pub stasis: f64,
    pub ult_haste: f64,
}

fn item_ids<S: Serializer>(items: &[Item], s: S) -> Result<S::Ok, S::Error> {
    s.collect_seq(items.iter().map(|i| i.id))
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildProfile {
    pub full_w: bool,
    /// Rolü ve hasar türü seçilen build'e göredir.
    pub champ: ChampionMeta,
    /// Seçimden bağımsız, şampiyonun kendi hali.
    pub native: ChampionMeta,
    /// Her niteliğin bu oyuncu için şu anki değeri (0 = işe yaramaz, 1 = birincil).
    pub weights: StatMap,
    pub passives: Passives,
    #[serde(serialize_with = "item_ids")]
    pub owned: Vec<Item>,
    pub totals: StatMap,
    pub legendary_count: i64,
    /// Arayüzde gösterilen build yönü, ör. "AP · kritik".
    pub direction: String,
    /// Yön eldeki eşyalardan mı okundu, yoksa şampiyon varsayılanı mı?
    pub from_items: bool,
    /// Oyuncu şampiyonun alışılmış rolünden farklı bir build seçti; genel istatistik ona uymaz.
    pub off_meta: bool,
    pub attack_reliance: f64,
    pub ability_reliance: f64,
}

pub fn resolve_stats(_stats: &RawStats, _weights: &StatMap) -> Vec<(StatKey, f64)> {
    todo!()
}
pub fn build_profile(_snapshot: &LiveGameSnapshot, _picked: &[AugmentCatalogEntry], _threats: &ThreatProfile) -> BuildProfile {
    todo!()
}
