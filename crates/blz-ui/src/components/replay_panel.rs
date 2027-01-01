use leptos::prelude::*;

/// `src/components/ReplayPanel.tsx`
#[component]
pub fn ReplayPanel(#[prop(into)] error: Signal<String>, #[prop(into)] playing: Signal<bool>) -> impl IntoView {
    let _ = (error, playing);
}
