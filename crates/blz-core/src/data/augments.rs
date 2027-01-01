use super::items::{Item, RawStats};
use crate::types::{AugmentCatalogEntry, GameMode};
use serde::Serialize;

/// Metinden çıkarılan eklenti profili. Değerler önceki motorun anahtarlarıdır
/// (needs: "attacks", stats: StatKey adı, wants: StatKey adı | "on_hit" | "dot" | "stasis" | "spellblade" | "adaptive" ...).
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AugmentProfile {
    pub known: bool,
    pub needs: Vec<&'static str>,
    /// true: ihtiyaçlardan biri yeter.
    pub either: bool,
    pub stats: Vec<crate::data::items::StatKey>,
    pub effects: Vec<&'static str>,
    pub wants: Vec<&'static str>,
    pub counters: Vec<&'static str>,
    pub item_ids: Vec<i64>,
}

/// Sonuç önbelleğe alınır; aynı kart için tekrar çağırmak ucuzdur.
pub fn augment_profile(_entry: &AugmentCatalogEntry) -> std::sync::Arc<AugmentProfile> {
    todo!()
}
pub fn shard_stats(_id: i64) -> Option<&'static RawStats> {
    todo!()
}
pub fn augment_catalog() -> &'static [AugmentCatalogEntry] {
    todo!()
}
pub fn card_item(_entry: &AugmentCatalogEntry) -> Option<Item> {
    todo!()
}
pub fn merge_remote_catalog(_remote: &[AugmentCatalogEntry]) -> Vec<AugmentCatalogEntry> {
    todo!()
}
pub fn catalog_for_mode(_catalog: &[AugmentCatalogEntry], _mode: GameMode) -> Vec<AugmentCatalogEntry> {
    todo!()
}
