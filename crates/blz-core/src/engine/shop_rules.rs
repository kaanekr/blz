use crate::data::items::{CatalogItem, Item};
use crate::types::GameMode;

pub fn aram_shop_rule(_mode: GameMode) -> &'static str {
    todo!()
}
pub fn suggests_removed_item(_text: &str, _mode: GameMode) -> bool {
    todo!()
}
pub fn conflicts(_a: &CatalogItem, _b: &CatalogItem) -> bool {
    todo!()
}
pub fn check_purchases(_text: &str, _mode: GameMode, _owned: &[Item], _fallback: Option<i64>) -> String {
    todo!()
}
