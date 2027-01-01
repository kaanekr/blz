use crate::types::AbilitySlot;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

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

#[derive(Deserialize)]
struct DictionaryAbility {
    tus: String,
    #[serde(rename = "adTr")]
    ad_tr: Option<String>,
    #[serde(rename = "adEn")]
    ad_en: Option<String>,
}

#[derive(Deserialize)]
struct DictionaryChampion {
    key: String,
    name: String,
    yetenekler: Vec<DictionaryAbility>,
}

#[derive(Deserialize)]
struct Dictionary {
    sampiyonlar: Vec<DictionaryChampion>,
}

static DICTIONARY: LazyLock<Dictionary> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../data/abilityDictionary.json")).expect("paketlenmiş yetenek sözlüğü bozuk"));

/// Şampiyon adını/anahtarını yetenekler.json anahtarına dönüştürür.
pub fn normalize_champion_key(name: &str) -> String {
    let cleaned: String = name
        .to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        .collect();
    match cleaned.as_str() {
        "wukong" => "monkeyking".into(),
        "nunuwillump" => "nunu".into(),
        "renataglasc" => "renata".into(),
        _ => cleaned,
    }
}

/// Aktif şampiyonun Q/W/E/R Türkçe ve İngilizce yetenek adlarını paketlenmiş sözlükten çıkarır.
pub fn extract_champion_abilities(name: &str) -> ChampionAbilityNames {
    let champion_key = normalize_champion_key(name);
    if champion_key.is_empty() {
        return ChampionAbilityNames::default();
    }
    let champ = DICTIONARY
        .sampiyonlar
        .iter()
        .find(|c| normalize_champion_key(&c.key) == champion_key || normalize_champion_key(&c.name) == champion_key);
    let abilities = champ
        .map(|champ| {
            champ
                .yetenekler
                .iter()
                .filter_map(|y| {
                    Some(AbilitySlotName {
                        slot: AbilitySlot::parse(&y.tus)?,
                        name_tr: y.ad_tr.clone().unwrap_or_default(),
                        name_en: y.ad_en.clone().unwrap_or_default(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    ChampionAbilityNames { champion_key, abilities }
}
