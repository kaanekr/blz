use super::item_plan::PlanProps;
use blz_core::engine::build_profile::BuildProfile;
use blz_core::engine::build_styles::BuildStyle;
use blz_core::engine::items::OptionalBuys;
use blz_core::types::ItemRecommendation;
use leptos::prelude::*;

/// `src/components/ItemAdvisor.tsx`. `on_buy` yalnızca simülasyonda `Some` olur.
#[component]
pub fn ItemAdvisor(
    planning: PlanProps,
    #[prop(into)] situational: Signal<OptionalBuys>,
    #[prop(into)] items: Signal<Vec<ItemRecommendation>>,
    #[prop(into)] build_profile: Signal<BuildProfile>,
    #[prop(into)] build_style: Signal<BuildStyle>,
    on_change_style: Callback<BuildStyle>,
    #[prop(into)] has_players: Signal<bool>,
    #[prop(into)] data_status: Signal<String>,
    #[prop(into)] current_gold: Signal<f64>,
    #[prop(into)] export_message: Signal<Option<String>>,
    #[prop(into)] exporting: Signal<bool>,
    on_export_to_lcu: Callback<()>,
    #[prop(optional, into)] on_buy: Signal<Option<Callback<i64>>>,
) -> impl IntoView {
    let _ = (
        planning,
        situational,
        items,
        build_profile,
        build_style,
        on_change_style,
        has_players,
        data_status,
        current_gold,
        export_message,
        exporting,
        on_export_to_lcu,
        on_buy,
    );
}
