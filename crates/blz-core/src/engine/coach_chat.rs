use super::coach::AbilityBook;
use super::live_v5::BoundSlots;
use crate::data::items::Item;
use crate::types::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Turn {
    pub question: String,
    pub answer: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub second: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TopicKind {
    #[serde(rename = "Eşya")]
    Item,
    #[serde(rename = "Eklenti")]
    Augment,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Topic {
    pub kind: TopicKind,
    pub id: i64,
    pub name: String,
    pub terms: Vec<String>,
}

pub fn coach_topics(_mode: GameMode, _catalog: &[AugmentCatalogEntry]) -> Vec<Topic> {
    todo!()
}
pub fn matched_topics<'a>(_topics: &'a [Topic], _text: &str) -> Vec<&'a Topic> {
    todo!()
}
#[allow(clippy::too_many_arguments)]
pub fn question_prompt(
    _question: &str,
    _history: &[Turn],
    _topics: &[Topic],
    _snapshot: &LiveGameSnapshot,
    _picked: &[AugmentCatalogEntry],
    _offered: &[i64],
    _catalog: &[AugmentCatalogEntry],
    _threats: &ThreatProfile,
    _slots: &BoundSlots,
    _abilities: &AbilityBook,
    _focus: &[String],
) -> String {
    todo!()
}
/// Err: kullanıcıya gösterilecek hata metni (TS'te fırlatılan hata).
pub fn parse_question_reply(_raw: &str, _mode: GameMode, _alternative_id: Option<i64>, _owned: &[Item]) -> Result<String, String> {
    todo!()
}
