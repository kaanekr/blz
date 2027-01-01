use crate::types::{AbilitySlot, BoundSource, OcrCardDetection};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoundSlotEntry {
    pub slot_index: i64,
    pub augment_id: i64,
    pub slot: Option<AbilitySlot>,
    pub source: BoundSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f64>,
    /// OCR'ın bu kartta ilk/son okuduğu bağlı tuş (gerçek yetenek değişimini ayırt etmek için).
    #[serde(default)]
    pub ocr_bound_slot: Option<AbilitySlot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offer_signature: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_signature: Option<String>,
}

/// Anahtar: kartın ekrandaki sırası.
pub type BoundSlotMap = BTreeMap<i64, BoundSlotEntry>;

pub fn build_offer_signature(_cards: &[OcrCardDetection]) -> String {
    todo!()
}
pub fn reconcile_bound_slots(_prev: &BoundSlotMap, _cards: &[OcrCardDetection], _cards_open: bool) -> BoundSlotMap {
    todo!()
}
pub fn set_manual_bound_slot(_state: &BoundSlotMap, _slot_index: i64, _augment_id: i64, _slot: Option<AbilitySlot>) -> BoundSlotMap {
    todo!()
}
pub fn find_bound_entry(_state: &BoundSlotMap, _augment_id: i64) -> Option<&BoundSlotEntry> {
    todo!()
}
/// Kartların augmentId -> BoundSlotEntry eşlemesi.
pub fn to_augment_bound_map(_state: &BoundSlotMap) -> BTreeMap<i64, BoundSlotEntry> {
    todo!()
}
