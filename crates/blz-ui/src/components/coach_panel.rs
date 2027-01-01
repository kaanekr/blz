use blz_core::engine::coach::CoachAdvice;
use blz_core::engine::coach_chat::{Topic, Turn};
use leptos::prelude::*;

/// `src/components/CoachPanel.tsx`. `on_ask` boş dizgiyle "durum değerlendirmesi" ister. Maç değişince yeniden kurulur.
#[component]
pub fn CoachPanel(
    #[prop(into)] provider: Signal<String>,
    #[prop(into)] source: Signal<String>,
    #[prop(into)] enabled: Signal<bool>,
    #[prop(into)] has_match: Signal<bool>,
    #[prop(into)] loading: Signal<bool>,
    #[prop(into)] advice: Signal<Option<CoachAdvice>>,
    #[prop(into)] error: Signal<String>,
    #[prop(into)] instant: Signal<String>,
    #[prop(into)] topics: Signal<Vec<Topic>>,
    #[prop(into)] history: Signal<Vec<Turn>>,
    #[prop(into)] pending: Signal<String>,
    on_ask: Callback<String>,
    on_clear: Callback<()>,
    on_open_settings: Callback<()>,
) -> impl IntoView {
    let _ = (
        provider,
        source,
        enabled,
        has_match,
        loading,
        advice,
        error,
        instant,
        topics,
        history,
        pending,
        on_ask,
        on_clear,
        on_open_settings,
    );
}
