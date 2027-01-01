//! coachUsage.ts ve training.ts'in depodan bağımsız bölümü; tarayıcı deposu arayüz kasasındadır.
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    pub day: String,
    pub requests: f64,
    pub input: f64,
    pub output: f64,
    pub thinking: f64,
    pub total: f64,
    pub unknown: f64,
    pub estimated_input: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TokenCount {
    pub input: f64,
    pub output: f64,
    pub thinking: f64,
    pub total: f64,
}

pub fn count_tokens(_usage: &Map<String, Value>) -> Option<TokenCount> {
    todo!()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackedPlayer {
    pub puuid: String,
    pub name: String,
}

/// "Ad#TAG" ya da OP.GG profil adresi (…/summoners/tr/Ad-TAG) -> (gameName, tagLine).
pub fn parse_player_input(_input: &str) -> Option<(String, String)> {
    todo!()
}
