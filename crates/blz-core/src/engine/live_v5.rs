use crate::data::opgg::OpggData;
use crate::types::*;
use std::collections::BTreeMap;

/// augmentId -> bağlı tuş.
pub type BoundSlots = BTreeMap<i64, AbilitySlot>;

pub fn live_v5_paths(_champ: &str) -> Vec<String> {
    todo!()
}
/// Desteklenmeyen her kart önceki öneri motorunda kalır.
#[allow(clippy::too_many_arguments)]
pub fn recommend_live_v5(
    _offered: &[i64],
    _snapshot: &LiveGameSnapshot,
    _picked: &[AugmentCatalogEntry],
    _catalog: &[AugmentCatalogEntry],
    _threats: &ThreatProfile,
    _opgg: Option<&OpggData>,
    _slots: &BoundSlots,
    _path_override: Option<&str>,
) -> Vec<AugmentRecommendation> {
    todo!()
}
