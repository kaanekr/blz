use blz_core::types::{LivePlayer, ThreatProfile};
use leptos::prelude::*;

/// `src/components/ThreatMeter.tsx`
#[component]
pub fn ThreatMeter(
    #[prop(into)] profile: Signal<ThreatProfile>,
    #[prop(into)] enemies: Signal<Vec<LivePlayer>>,
    #[prop(into)] focus_ids: Signal<Vec<String>>,
    on_toggle_focus: Callback<String>,
    on_clear_focus: Callback<()>,
) -> impl IntoView {
    let _ = (profile, enemies, focus_ids, on_toggle_focus, on_clear_focus);
}
