use blz_core::types::{LlmSettings, RiotApiSettings};
use leptos::prelude::*;

/// `src/components/SettingsModal.tsx`
#[component]
pub fn SettingsModal(
    #[prop(into)] open: Signal<bool>,
    #[prop(into)] riot_settings: Signal<RiotApiSettings>,
    #[prop(into)] llm_settings: Signal<LlmSettings>,
    on_change_riot: Callback<RiotApiSettings>,
    on_change_llm: Callback<LlmSettings>,
    on_close: Callback<()>,
) -> impl IntoView {
    let _ = (open, riot_settings, llm_settings, on_change_riot, on_change_llm, on_close);
}
