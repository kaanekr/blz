use crate::data::items::Item;
use crate::types::*;

/// Simülasyonda verilen bir karar ve o an motorun en iyi seçeneği.
#[derive(Debug, Clone, PartialEq)]
pub struct Decision {
    /** "augment" | "item" */
    pub kind: &'static str,
    pub name: String,
    pub score: f64,
    pub best_name: String,
    pub best_score: f64,
}

/// 0 (dahil) - 1 (hariç) arası sayı üreteci; arayüz `js_sys::Math::random` verir.
pub type Random<'a> = &'a mut dyn FnMut() -> f64;

pub fn gold_per_second(_mode: GameMode) -> f64 {
    todo!()
}
pub fn start_simulation(_mode: GameMode, _champion: &str, _enemies: &[String]) -> LiveGameSnapshot {
    todo!()
}
pub fn random_enemies(_own: &str, _count: usize, _random: Random) -> Vec<String> {
    todo!()
}
pub fn advance(_snapshot: &LiveGameSnapshot, _seconds: f64) -> LiveGameSnapshot {
    todo!()
}
pub fn why_not_buy(_snapshot: &LiveGameSnapshot, _item: Item) -> Option<String> {
    todo!()
}
pub fn buy_item(_snapshot: &LiveGameSnapshot, _item: Item) -> LiveGameSnapshot {
    todo!()
}
pub fn remove_item(_snapshot: &LiveGameSnapshot, _item_id: i64) -> LiveGameSnapshot {
    todo!()
}
pub fn deal_cards(_catalog: &[AugmentCatalogEntry], _picked: &[i64], _random: Random, _count: usize) -> Vec<i64> {
    todo!()
}
