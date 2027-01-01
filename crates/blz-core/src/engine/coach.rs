use super::build_profile::BuildProfile;
use crate::data::opgg::OpggData;
use crate::types::*;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChampionAbilities {
    pub key: String,
    pub spells: Vec<String>,
    pub against: Vec<String>,
    pub playing: Vec<String>,
}
pub type AbilityBook = IndexMap<String, ChampionAbilities>;

#[derive(Debug, Clone, PartialEq)]
pub struct CoachRequest {
    pub mode: GameMode,
    pub prompt: String,
    pub cards: IndexMap<String, AugmentRecommendation>,
    pub items: IndexMap<String, ItemRecommendation>,
    /// Modele verilen metin; cevaptaki adların gerçekten verildiğini denetlemek için.
    pub facts: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoachPick<T> {
    pub rec: T,
    pub why: String,
    pub agrees: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoachAdvice {
    pub card: Option<CoachPick<AugmentRecommendation>>,
    pub buys: Vec<CoachPick<ItemRecommendation>>,
    pub play: String,
    pub danger: String,
    /// Verilmeyen bir eşya/şampiyon andığı için atılan cümle sayısı.
    pub dropped: usize,
}

/// Paketlenmiş `data/abilities.json`.
pub fn load_abilities() -> &'static AbilityBook {
    todo!()
}
#[allow(clippy::too_many_arguments)]
pub fn build_coach_request(
    _snapshot: &LiveGameSnapshot,
    _picked: &[AugmentCatalogEntry],
    _path: &[ItemRecommendation],
    _cards: &[AugmentRecommendation],
    _threats: &ThreatProfile,
    _build: &BuildProfile,
    _focus: &[String],
    _opgg: Option<&OpggData>,
    _abilities: &AbilityBook,
) -> CoachRequest {
    todo!()
}
pub fn parse_coach_reply(_raw: &str, _request: &CoachRequest) -> Option<CoachAdvice> {
    todo!()
}
