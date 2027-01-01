//! `src/components/ReviewButton.tsx`
use crate::bridge::{is_tauri_runtime, save_review};
use crate::icons::{Flag, X};
use crate::storage;
use blz_core::engine::review::Choice;
use blz_core::js::num;
use leptos::prelude::*;
use leptos::task::spawn_local;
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

/// Raporun ekranda gösterilen kısmı.
#[derive(Clone, PartialEq)]
struct Shown {
    second: f64,
    choices: Vec<Choice>,
}

impl Shown {
    fn of(report: &Value) -> Self {
        Self {
            second: report["second"].as_f64().unwrap_or(0.0),
            choices: serde_json::from_value(report["choices"].clone()).unwrap_or_default(),
        }
    }
}

async fn store(report: &Value, kind: ReviewKind) -> Result<String, String> {
    if is_tauri_runtime() {
        let path = save_review(report).await?;
        Ok(format!("Kaydedildi · {path}"))
    } else {
        let key = format!("blz_review_{}_{}", num(js_sys::Date::now()), kind.as_str());
        storage::try_set(&key, &storage::to_json_string(report)?)?;
        Ok(format!("Bu tarayıcıya kaydedildi · {key}"))
    }
}

/// `capture` raporun tamamını verir: `kind`, `choices` (`Choice` listesi), `second` ve maçın geri kalanı; olduğu gibi
/// `bridge::save_review`'a gider. Maç değişince yeniden kurulur.
#[component]
pub fn ReviewButton(kind: ReviewKind, capture: Callback<(), Value>) -> impl IntoView {
    let result = RwSignal::new(None::<Shown>);
    let status = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let label = match kind {
        ReviewKind::Item => "Eşya",
        ReviewKind::Augment => "Eklenti",
    };
    let save = move || {
        busy.set(true);
        status.set("Kaydediliyor…".into());
        let report = capture.run(());
        result.set(Some(Shown::of(&report)));
        spawn_local(async move {
            let message = store(&report, kind).await.unwrap_or_else(|e| format!("Kayıt başarısız · {e}"));
            status.try_set(message);
            busy.try_set(false);
        });
    };
    let open = Memo::new(move |_| status.with(|s| !s.is_empty()));

    view! {
        <div class="mb-2 text-xs">
            <button
                type="button"
                disabled=move || busy.get()
                on:click=move |_| save()
                title="Maçın bu anını cihazına kaydet ve seçenekleri karşılaştır"
                class="flex items-center gap-2 rounded-lg border border-amber-700/60 bg-amber-950/30 px-3 py-2 text-amber-200 hover:bg-amber-900/50"
            >
                <Flag size=14 />
                {label}
                " önerisini bildir"
            </button>
            {move || {
                open.get()
                    .then(|| {
                        view! {
                            <div role="status" class="mt-2 rounded-lg border border-zinc-700 bg-zinc-900 p-3 text-zinc-200">
                                <button
                                    aria-label="Karşılaştırmayı kapat"
                                    disabled=move || busy.get()
                                    class="float-right"
                                    on:click=move |_| status.set(String::new())
                                >
                                    <X size=16 />
                                </button>
                                {move || result.get().map(|shown| comparison(kind, shown))}
                                <p class="mt-2 break-all text-zinc-400">{move || status.get()}</p>
                            </div>
                        }
                    })
            }}
        </div>
    }
}

fn comparison(kind: ReviewKind, result: Shown) -> impl IntoView {
    let heading = match kind {
        ReviewKind::Item => "Sıradaki büyük eşya için alternatifler",
        ReviewKind::Augment => "Sunulan eklentiler",
    };
    let lead = match result.choices.as_slice() {
        [first, second, ..] => Some(if first.score == second.score {
            "İlk iki seçenek eşit puanda.".to_string()
        } else {
            format!("{} ikinci seçeneğin {} puan önünde.", first.name, num(first.score - second.score))
        }),
        _ => None,
    };
    view! {
        <strong>
            {format!("{}:{:0>2} · {heading}", num((result.second / 60.0).floor()), num(result.second % 60.0))}
        </strong>
        {lead.map(|text| view! { <p class="mt-2 text-emerald-200">{text}</p> })}
        {result
            .choices
            .iter()
            .take(3)
            .enumerate()
            .map(|(i, c)| {
                let cost = c.cost.map(|cost| format!(" · {} altın", num(cost)));
                view! {
                    <div class="mt-2 border-t border-zinc-800 pt-2">
                        <span class=if i == 0 { "text-emerald-300" } else { "text-sky-200" }>
                            {format!("{}. {} · {} puan ", i + 1, c.name, num(c.score))}
                            {cost}
                        </span>
                        <p class="mt-1 leading-relaxed">
                            {c.reasons.iter().take(3).map(String::as_str).collect::<Vec<_>>().join(" · ")}
                        </p>
                    </div>
                }
            })
            .collect_view()}
        {(result.choices.len() < 2).then(|| view! { <p>"Karşılaştırmak için yeterli seçenek yok."</p> })}
    }
}
