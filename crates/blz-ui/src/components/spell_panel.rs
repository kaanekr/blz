use blz_core::types::{ChampSelectState, GameMode};
use leptos::prelude::*;

/// `src/components/SpellPanel.tsx`. `select`: şampiyon seçimi açık değilse `None`.
#[component]
pub fn SpellPanel(#[prop(into)] select: Signal<Option<ChampSelectState>>, #[prop(into)] mode: Signal<GameMode>) -> impl IntoView {
    let _ = (select, mode);
}
