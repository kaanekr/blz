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

/// Bkz. boundSlotState.ts `normalizeSig`: Türkçe harfleri ve OCR karışıklıklarını sadeleştirir.
fn normalize_sig(text: Option<&str>) -> String {
    let folded: String = text
        .unwrap_or("")
        .chars()
        .map(|c| match c {
            'İ' | 'I' | 'ı' | 'Í' | 'í' | 'Ì' | 'ì' | 'Î' | 'î' | 'Ï' | 'ï' => 'i',
            'Ş' | 'ş' => 's',
            'Ğ' | 'ğ' => 'g',
            'Ü' | 'ü' | 'Ú' | 'ú' | 'Ù' | 'ù' | 'Û' | 'û' => 'u',
            'Ö' | 'ö' | 'Ó' | 'ó' | 'Ò' | 'ò' | 'Ô' | 'ô' => 'o',
            'Ç' | 'ç' => 'c',
            '1' | '|' => 'i',
            '0' => 'o',
            _ => c,
        })
        .collect();
    folded
        .to_lowercase()
        .split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit()))
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Yalnız ASCII imzalar için (normalize_sig çıktısı).
fn levenshtein(a: &str, b: &str) -> usize {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let (m, n) = (a.len(), b.len());
    if m == 0 {
        return n;
    }
    if n == 0 {
        return m;
    }
    let mut prev: Vec<usize> = (0..=n).collect();
    let mut curr = vec![0; n + 1];
    for i in 1..=m {
        curr[0] = i;
        for j in 1..=n {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            curr[j] = (prev[j] + 1).min(curr[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[n]
}

fn is_same_body_text(prev: Option<&str>, next: &str) -> bool {
    let prev = match prev {
        Some(p) if !p.is_empty() && !next.is_empty() => p,
        _ => return true,
    };
    if prev == next {
        return true;
    }
    let max_len = prev.len().max(next.len());
    let tolerance = ((max_len as f64 * 0.08).floor() as usize).max(2);
    levenshtein(prev, next) <= tolerance
}

pub fn build_offer_signature(cards: &[OcrCardDetection]) -> String {
    let mut sorted: Vec<&OcrCardDetection> = cards.iter().collect();
    sorted.sort_by_key(|d| d.slot_index);
    sorted
        .iter()
        .map(|d| format!("{}:{}", d.slot_index, d.matched_id.unwrap_or(0)))
        .collect::<Vec<_>>()
        .join("|")
}

/// OCR tarama sonuçlarıyla eldeki bağlı tuş durumunu uzlaştırır:
/// - Kart ekranı kapandıysa (`cards_open == false` veya boş tarama) tüm seçimleri temizler.
/// - Kart yenilendiğinde, teklif grubu değiştiğinde veya kartın gövde metni değiştiğinde eski manuel tuşu temizler.
/// - Aynı teklif ve aynı gövdede aynı kart duruyorsa kullanıcının manuel seçimini korur.
pub fn reconcile_bound_slots(prev: &BoundSlotMap, cards: &[OcrCardDetection], cards_open: bool) -> BoundSlotMap {
    if !cards_open || cards.is_empty() {
        return BoundSlotMap::new();
    }
    let offer_signature = build_offer_signature(cards);
    let changed_slots = cards
        .iter()
        .filter(|d| {
            d.matched_id
                .is_some_and(|id| prev.get(&d.slot_index).is_some_and(|e| e.augment_id != id))
        })
        .count();
    let is_new_offer_screen = changed_slots >= 2;

    let mut next = BoundSlotMap::new();
    for det in cards {
        let Some(matched_id) = det.matched_id else { continue };
        let body_signature = normalize_sig(det.body_text.as_deref());
        let existing = prev.get(&det.slot_index);
        let same_body = is_same_body_text(existing.and_then(|e| e.body_signature.as_deref()), &body_signature);
        let ocr_slot_changed = existing
            .and_then(|e| e.ocr_bound_slot)
            .is_some_and(|seen| det.bound_slot.is_some_and(|now| now != seen) && det.bound_confidence.unwrap_or(0.0) >= 0.78);

        match existing {
            Some(e)
                if !is_new_offer_screen
                    && e.augment_id == matched_id
                    && e.source == BoundSource::Manual
                    && same_body
                    && !ocr_slot_changed =>
            {
                next.insert(
                    det.slot_index,
                    BoundSlotEntry {
                        slot_index: det.slot_index,
                        ocr_bound_slot: e.ocr_bound_slot.or(det.bound_slot),
                        offer_signature: Some(offer_signature.clone()),
                        ..e.clone()
                    },
                );
            }
            _ => {
                next.insert(
                    det.slot_index,
                    BoundSlotEntry {
                        slot_index: det.slot_index,
                        augment_id: matched_id,
                        slot: det.bound_slot,
                        source: det.bound_source.unwrap_or(if det.bound_slot.is_some() {
                            BoundSource::Ocr
                        } else {
                            BoundSource::Unknown
                        }),
                        confidence: det.bound_confidence,
                        ocr_bound_slot: det.bound_slot,
                        offer_signature: Some(offer_signature.clone()),
                        body_signature: Some(body_signature),
                    },
                );
            }
        }
    }
    next
}

/// Otomatik algılanan veya boş kalan tuşu kullanıcının manuel seçimiyle günceller.
pub fn set_manual_bound_slot(state: &BoundSlotMap, slot_index: i64, augment_id: i64, slot: Option<AbilitySlot>) -> BoundSlotMap {
    let prev = state.get(&slot_index);
    let entry = BoundSlotEntry {
        slot_index,
        augment_id,
        slot,
        source: if slot.is_some() {
            BoundSource::Manual
        } else {
            BoundSource::Unknown
        },
        confidence: Some(if slot.is_some() { 1.0 } else { 0.0 }),
        ocr_bound_slot: prev.and_then(|p| p.ocr_bound_slot.or(if p.source == BoundSource::Ocr { p.slot } else { None })),
        offer_signature: prev.and_then(|p| p.offer_signature.clone()),
        body_signature: prev.and_then(|p| p.body_signature.clone()),
    };
    let mut next = state.clone();
    next.insert(slot_index, entry);
    next
}

/// Puan sırasından bağımsız olarak belirli bir eklentinin fiziksel OCR kaydını bulur.
pub fn find_bound_entry(state: &BoundSlotMap, augment_id: i64) -> Option<&BoundSlotEntry> {
    state.values().find(|entry| entry.augment_id == augment_id)
}

/// Kartların augmentId -> BoundSlotEntry eşlemesi.
pub fn to_augment_bound_map(state: &BoundSlotMap) -> BTreeMap<i64, BoundSlotEntry> {
    state.values().map(|entry| (entry.augment_id, entry.clone())).collect()
}
