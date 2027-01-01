use blz_core::data::items::Item;
use blz_core::engine::simulation::Decision;
use blz_core::types::{GameMode, LiveGameSnapshot};
use leptos::prelude::*;

/// `src/components/SimulationPanel.tsx`
#[component]
pub fn SimulationPanel(
    #[prop(into)] snapshot: Signal<LiveGameSnapshot>,
    #[prop(into)] decisions: Signal<Vec<Decision>>,
    #[prop(into)] message: Signal<String>,
    on_start: Callback<(GameMode, String, Vec<String>)>,
    on_advance: Callback<f64>,
    on_deal: Callback<()>,
    on_buy: Callback<Item>,
    on_remove_item: Callback<i64>,
) -> impl IntoView {
    let _ = (snapshot, decisions, message, on_start, on_advance, on_deal, on_buy, on_remove_item);
}
