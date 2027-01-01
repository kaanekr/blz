use leptos::prelude::*;
use serde_json::Value;

/// `ReviewKind` (`src/engine/review.ts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewKind {
    Item,
    Augment,
}

impl ReviewKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Item => "item",
            Self::Augment => "augment",
        }
    }
}

/// `src/components/ReviewButton.tsx`. `capture` raporun tamamını verir: `kind`, `choices` (`Choice` listesi), `second` ve
/// maçın geri kalanı; olduğu gibi `bridge::save_review`'a gider. Maç değişince yeniden kurulur.
#[component]
pub fn ReviewButton(kind: ReviewKind, capture: Callback<(), Value>) -> impl IntoView {
    let _ = (kind, capture);
}
