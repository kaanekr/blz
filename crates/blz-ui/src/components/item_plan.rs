use blz_core::engine::build_profile::BuildProfile;
use blz_core::types::{ItemPlan as Plan, ItemRecommendation, LiveGameSnapshot};
use leptos::prelude::*;

/// `PlanProps` (`src/components/ItemPlan.tsx`): plan düğmelerinin ortak girdileri.
#[derive(Clone, Copy)]
pub struct PlanProps {
    pub snapshot: Signal<LiveGameSnapshot>,
    pub build: Signal<BuildProfile>,
    pub change: Callback<Plan>,
    pub options: Signal<Vec<ItemRecommendation>>,
}

/// `PlanBar`, `src/components/ItemPlan.tsx`
#[component]
pub fn PlanBar(
    #[prop(into)] snapshot: Signal<LiveGameSnapshot>,
    #[prop(into)] build_profile: Signal<BuildProfile>,
    change: Callback<Plan>,
    #[prop(into)] options: Signal<Vec<ItemRecommendation>>,
) -> impl IntoView {
    let _ = (snapshot, build_profile, change, options);
}

/// `ItemPlan`, `src/components/ItemPlan.tsx`. `id`: satırın eşyası (satır başına sabit).
#[component]
pub fn ItemPlan(
    #[prop(into)] snapshot: Signal<LiveGameSnapshot>,
    #[prop(into)] build_profile: Signal<BuildProfile>,
    change: Callback<Plan>,
    #[prop(into)] options: Signal<Vec<ItemRecommendation>>,
    id: i64,
) -> impl IntoView {
    let _ = (snapshot, build_profile, change, options, id);
}
