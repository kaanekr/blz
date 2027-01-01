use crate::training::TrainingData;
use blz_core::engine::learning::LearnedModel;
use leptos::prelude::*;

/// `src/components/TrainingPanel.tsx`. `can_auto_sync`: istemci açık ve maçta değil; arka planda eşitlenebilir.
#[component]
pub fn TrainingPanel(
    #[prop(into)] data: Signal<TrainingData>,
    #[prop(into)] model: Signal<Option<LearnedModel>>,
    #[prop(into)] can_auto_sync: Signal<bool>,
) -> impl IntoView {
    let _ = (data, model, can_auto_sync);
}
