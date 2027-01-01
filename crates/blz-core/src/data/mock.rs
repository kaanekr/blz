use crate::types::LiveGameSnapshot;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MockScenario {
    pub id: String,
    pub label: String,
    pub description: String,
    pub snapshot: LiveGameSnapshot,
    pub offered_augment_ids: Vec<i64>,
    pub picked_augment_ids: Vec<i64>,
}

static SCENARIOS: LazyLock<Vec<MockScenario>> = LazyLock::new(|| super::items::parse(include_str!("../../data/mock-scenarios.json")));

pub fn mock_scenarios() -> &'static [MockScenario] {
    &SCENARIOS
}
