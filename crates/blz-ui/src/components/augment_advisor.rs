use blz_core::engine::bound_slots::BoundSlotMap;
use blz_core::types::*;
use leptos::prelude::*;

/// `src/components/AugmentAdvisor.tsx`
#[component]
pub fn AugmentAdvisor(
    #[prop(into)] card_count: Signal<usize>,
    #[prop(optional, into)] bound_slots: Signal<BoundSlotMap>,
    #[prop(optional)] on_select_bound_slot: Option<Callback<(i64, i64, Option<AbilitySlot>)>>,
    #[prop(into)] catalog: Signal<Vec<AugmentCatalogEntry>>,
    #[prop(into)] offered_ids: Signal<Vec<i64>>,
    #[prop(into)] picked_augments: Signal<Vec<AugmentCatalogEntry>>,
    #[prop(into)] recommendations: Signal<Vec<AugmentRecommendation>>,
    #[prop(into)] scanning: Signal<bool>,
    #[prop(into)] auto_scan: Signal<bool>,
    #[prop(into)] last_scan: Signal<Option<OcrScanResult>>,
    #[prop(into)] scan_error: Signal<Option<String>>,
    on_scan_now: Callback<()>,
    on_toggle_auto_scan: Callback<()>,
    on_set_offered_slot: Callback<(usize, Option<i64>)>,
    on_pick_augment: Callback<AugmentCatalogEntry>,
    on_remove_picked: Callback<i64>,
) -> impl IntoView {
    let _ = (
        card_count,
        bound_slots,
        on_select_bound_slot,
        catalog,
        offered_ids,
        picked_augments,
        recommendations,
        scanning,
        auto_scan,
        last_scan,
        scan_error,
        on_scan_now,
        on_toggle_auto_scan,
        on_set_offered_slot,
        on_pick_augment,
        on_remove_picked,
    );
}
