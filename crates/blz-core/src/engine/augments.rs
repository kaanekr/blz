use crate::data::opgg::OpggData;
use crate::types::*;

pub fn recommend_augments(
    _offered: &[i64],
    _snapshot: &LiveGameSnapshot,
    _picked: &[AugmentCatalogEntry],
    _catalog: &[AugmentCatalogEntry],
    _threats: &ThreatProfile,
    _opgg: Option<&OpggData>,
) -> Vec<AugmentRecommendation> {
    todo!()
}
