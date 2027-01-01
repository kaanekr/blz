//! `src/components/BoundSlotPicker.tsx`
use blz_core::types::{AbilitySlot, BoundSource};
use leptos::prelude::*;

fn confidence_text(source: BoundSource, confidence: Option<f64>) -> String {
    match (source, confidence) {
        (BoundSource::Ocr, Some(c)) => format!("OCR %{}", blz_core::js::num(blz_core::js::round(c * 100.0))),
        (BoundSource::Manual, _) => "Manuel".into(),
        (BoundSource::Verified, _) => "Doğrulanmış".into(),
        _ => "Belirsiz".into(),
    }
}

/// 32 yeteneğe bağlı eklenti için tek tık manuel Q/W/E/R seçici.
/// OCR otomatik bulsa bile kullanıcı tek tıkla düzeltebilir.
#[component]
pub fn BoundSlotPicker(
    augment_id: i64,
    slot_index: i64,
    #[prop(into)] current_slot: Signal<Option<AbilitySlot>>,
    #[prop(into)] source: Signal<BoundSource>,
    #[prop(optional, into)] confidence: Signal<Option<f64>>,
    on_select: Callback<(i64, i64, Option<AbilitySlot>)>,
) -> impl IntoView {
    view! {
        <div class="mt-1 flex items-center gap-1 text-[11px]">
            <span class="text-zinc-400">"Bağlı (" {move || confidence_text(source.get(), confidence.get())} "):"</span>
            {AbilitySlot::ALL
                .into_iter()
                .map(|slot| {
                    let active = Memo::new(move |_| current_slot.get() == Some(slot));
                    view! {
                        <button
                            type="button"
                            data-slot=slot.as_str()
                            data-active=move || if active.get() { "true" } else { "false" }
                            on:click=move |_| on_select.run((slot_index, augment_id, (!active.get_untracked()).then_some(slot)))
                            class=move || {
                                if active.get() {
                                    "rounded px-1.5 py-0.5 font-semibold transition bg-amber-500 text-zinc-950"
                                } else {
                                    "rounded px-1.5 py-0.5 font-semibold transition bg-zinc-800 text-zinc-300 hover:bg-zinc-700"
                                }
                            }
                        >
                            {slot.as_str()}
                        </button>
                    }
                })
                .collect_view()}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_label() {
        assert_eq!(confidence_text(BoundSource::Ocr, Some(0.875)), "OCR %88");
        assert_eq!(confidence_text(BoundSource::Ocr, None), "Belirsiz");
        assert_eq!(confidence_text(BoundSource::Manual, None), "Manuel");
    }
}
