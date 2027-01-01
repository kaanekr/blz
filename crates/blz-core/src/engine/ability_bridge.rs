use crate::types::AbilitySlot;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AbilitySlotName {
    pub slot: AbilitySlot,
    pub name_tr: String,
    pub name_en: String,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampionAbilityNames {
    pub champion_key: String,
    pub abilities: Vec<AbilitySlotName>,
}

pub fn normalize_champion_key(_name: &str) -> String {
    todo!()
}
/// Paketlenmiş `data/abilityDictionary.json` sözlüğünden okur.
pub fn extract_champion_abilities(_name: &str) -> ChampionAbilityNames {
    todo!()
}
