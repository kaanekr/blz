use blz_core::types::{PlayerScoutReport, RiotApiSettings};
use leptos::prelude::*;

/// `src/components/LobbyScout.tsx`
#[component]
pub fn LobbyScout(
    #[prop(into)] riot_settings: Signal<RiotApiSettings>,
    #[prop(into)] reports: Signal<Vec<PlayerScoutReport>>,
    #[prop(into)] loading: Signal<bool>,
    #[prop(into)] error: Signal<Option<String>>,
    on_scout_current_lobby: Callback<()>,
    on_scout_single_id: Callback<String>,
    on_open_settings: Callback<()>,
) -> impl IntoView {
    let _ = (
        riot_settings,
        reports,
        loading,
        error,
        on_scout_current_lobby,
        on_scout_single_id,
        on_open_settings,
    );
}
