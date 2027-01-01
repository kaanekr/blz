use super::build_profile::BuildProfile;
use crate::data::items::{CatalogItem, Item, ItemKind};
use crate::data::opgg::OpggData;
use crate::types::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct ItemContext<'a> {
    pub snapshot: &'a LiveGameSnapshot,
    pub threats: &'a ThreatProfile,
    pub build: BuildProfile,
    pub picked: Vec<AugmentCatalogEntry>,
    /// Eldekiler + bu listede daha önce önerilmiş eşyalar.
    pub inventory: Vec<Item>,
    /// Müttefiklerden biri zaten Ağır Yara uyguluyor mu?
    pub ally_anti_heal: bool,
    pub front_allies: usize,
    pub physical_allies: usize,
    /// Gerçek maç verisi; yalnızca ARAM ve Şamata'da vardır.
    pub opgg: Option<&'a OpggData>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ItemScore {
    pub score: f64,
    pub counter: f64,
    pub synergy: f64,
    pub defensive: bool,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OptionalBuy {
    pub item_id: i64,
    pub name: String,
    pub cost: f64,
    pub purpose: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct OptionalBuys {
    pub options: Vec<OptionalBuy>,
    pub note: String,
}

/// OP.GG Arena için veri yayımlamıyor; ARAM verisi oraya taşınmaz.
pub fn uses_opgg(mode: GameMode) -> bool {
    mode.is_aram()
}
pub fn is_finished(i: &CatalogItem) -> bool {
    matches!(i.kind, ItemKind::Legendary | ItemKind::Prismatic) || i.base_id == 3040
}

pub fn create_item_context<'a>(
    _snapshot: &'a LiveGameSnapshot,
    _picked: &[AugmentCatalogEntry],
    _threats: &'a ThreatProfile,
    _opgg: Option<&'a OpggData>,
) -> ItemContext<'a> {
    todo!()
}
pub fn score_item(_item: Item, _ctx: &ItemContext) -> ItemScore {
    todo!()
}
pub fn recommend_situational_items(
    _snapshot: &LiveGameSnapshot,
    _picked: &[AugmentCatalogEntry],
    _threats: &ThreatProfile,
    _opgg: Option<&OpggData>,
) -> Vec<ItemRecommendation> {
    todo!()
}
pub fn rate_item(
    _item: Item,
    _snapshot: &LiveGameSnapshot,
    _picked: &[AugmentCatalogEntry],
    _threats: &ThreatProfile,
    _opgg: Option<&OpggData>,
) -> f64 {
    todo!()
}
/// `count` TS'te varsayılan 6.
pub fn alternative_items(
    _snapshot: &LiveGameSnapshot,
    _picked: &[AugmentCatalogEntry],
    _threats: &ThreatProfile,
    _path: &[ItemRecommendation],
    _opgg: Option<&OpggData>,
    _count: usize,
) -> Vec<ItemRecommendation> {
    todo!()
}
pub fn optional_buys(
    _snapshot: &LiveGameSnapshot,
    _picked: &[AugmentCatalogEntry],
    _threats: &ThreatProfile,
    _path: &[ItemRecommendation],
) -> OptionalBuys {
    todo!()
}
