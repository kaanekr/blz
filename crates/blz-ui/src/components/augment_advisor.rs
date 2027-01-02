use super::bound_slot_picker::BoundSlotPicker;
use super::grades::grade_style;
use crate::icons::{Check, Plus, ScanLine, Search, Sparkles, X};
use crate::keyed_for::KeyedFor;
use blz_core::engine::bound_slots::{find_bound_entry, BoundSlotMap};
use blz_core::js::{lower_tr, num, round};
use blz_core::types::*;
use leptos::html;
use leptos::prelude::*;

fn tier_badge(tier: &str) -> &'static str {
    match tier {
        "Prismatic" => "rounded border px-1.5 py-0.5 text-[10px] font-medium text-fuchsia-300 bg-fuchsia-500/15 border-fuchsia-500/30",
        "Gold" => "rounded border px-1.5 py-0.5 text-[10px] font-medium text-amber-300 bg-amber-500/15 border-amber-500/30",
        _ => "rounded border px-1.5 py-0.5 text-[10px] font-medium text-zinc-300 bg-zinc-700/40 border-zinc-600",
    }
}

fn kind_label(kind: CardKind) -> (&'static str, &'static str) {
    match kind {
        CardKind::Augment => (
            "EKLENTI",
            "rounded border px-1.5 py-0.5 text-[10px] font-semibold border-sky-500/30 bg-sky-500/10 text-sky-300",
        ),
        CardKind::PrismaticAnvil => (
            "PRIZMATIK ORS",
            "rounded border px-1.5 py-0.5 text-[10px] font-semibold border-fuchsia-500/40 bg-fuchsia-500/15 text-fuchsia-300",
        ),
        CardKind::LegendaryAnvil => (
            "EFSANEVI ORS",
            "rounded border px-1.5 py-0.5 text-[10px] font-semibold border-amber-500/40 bg-amber-500/15 text-amber-300",
        ),
        CardKind::StatAnvil => (
            "NITELIK ORSU",
            "rounded border px-1.5 py-0.5 text-[10px] font-semibold border-emerald-500/40 bg-emerald-500/15 text-emerald-300",
        ),
    }
}

/// Arama kutusunun sonuçları: boş sorguda ilk 12 kayıt.
fn filter_catalog<'a>(catalog: &'a [AugmentCatalogEntry], query: &str) -> Vec<&'a AugmentCatalogEntry> {
    let q = lower_tr(query.trim());
    if q.is_empty() {
        return catalog.iter().take(12).collect();
    }
    let en = query.trim().to_lowercase();
    catalog
        .iter()
        .filter(|a| lower_tr(&a.name_tr).contains(&q) || a.name_en.to_lowercase().contains(&en))
        .take(12)
        .collect()
}

/// `text.replace(/\s+/g, " ")`
fn collapse_spaces(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut space = false;
    for c in text.chars() {
        // JS `\s`: U+FEFF dahil, U+0085 hariç.
        if (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}' {
            if !space {
                out.push(' ');
            }
            space = true;
        } else {
            out.push(c);
            space = false;
        }
    }
    out
}

#[component]
pub fn AugmentAdvisor(
    #[prop(into)] card_count: Signal<usize>,
    on_resize_offer: Callback<usize>,
    #[prop(optional, into)] bound_slots: Signal<BoundSlotMap>,
    #[prop(optional)] on_select_bound_slot: Option<Callback<(i64, i64, Option<AbilitySlot>)>>,
    #[prop(into)] catalog: Signal<Vec<AugmentCatalogEntry>>,
    #[prop(into)] offered_ids: Signal<Vec<i64>>,
    #[prop(into)] picked_augments: Signal<Vec<AugmentCatalogEntry>>,
    #[prop(into)] recommendations: Signal<Vec<AugmentRecommendation>>,
    #[prop(into)] scanning: Signal<bool>,
    #[prop(into)] auto_scan: Signal<bool>,
    #[prop(into)] last_scan: Signal<Option<OcrScanResult>>,
    #[prop(into)] scan_error: Signal<Option<String>>,
    on_scan_now: Callback<()>,
    on_toggle_auto_scan: Callback<()>,
    on_set_offered_slot: Callback<(usize, Option<i64>)>,
    on_pick_augment: Callback<AugmentCatalogEntry>,
    on_remove_picked: Callback<i64>,
) -> impl IntoView {
    let active_slot = RwSignal::new(None::<usize>);
    let query = RwSignal::new(String::new());
    let filtered = Memo::new(move |_| query.with(|q| catalog.with(|c| filter_catalog(c, q).into_iter().cloned().collect::<Vec<_>>())));
    let picking = Memo::new(move |_| active_slot.get().is_some());
    let has_picked = Memo::new(move |_| picked_augments.with(|p| !p.is_empty()));
    let has_recs = Memo::new(move |_| recommendations.with(|r| !r.is_empty()));

    let search_input = NodeRef::<html::Input>::new();
    // `autoFocus`: arama paneli her açılışta odağı alır.
    Effect::new(move |_| {
        if let Some(input) = search_input.get() {
            request_animation_frame(move || {
                let _ = input.focus();
            });
        }
    });

    let picked_chip = move |augment_id: i64| {
        let name = move || picked_augments.with(|p| p.iter().find(|a| a.id == augment_id).map(|a| a.name_tr.clone()));
        view! {
            <span class="inline-flex items-center gap-1 rounded-md border border-amber-500/30 bg-amber-500/10 px-2 py-0.5 text-xs text-amber-200">
                <span>{name}</span>
                <button
                    type="button"
                    on:click=move |_| on_remove_picked.run(augment_id)
                    class="text-amber-400/70 hover:text-amber-200"
                    title="Kaldır"
                >
                    <X class="h-3 w-3" />
                </button>
            </span>
        }
    };

    let card_slot = move |slot: usize| {
        let augment = Memo::new(move |_| {
            let id = offered_ids.with(|ids| ids.get(slot).copied())?;
            catalog.with(|c| c.iter().find(|a| a.id == id).map(|a| (a.name_tr.clone(), a.tier.clone())))
        });
        let scan_card = Memo::new(move |_| {
            last_scan.with(|s| {
                s.as_ref()
                    .and_then(|s| s.cards.iter().find(|c| c.slot_index == slot as i64).cloned())
            })
        });
        let active = Memo::new(move |_| active_slot.get() == Some(slot));
        view! {
            <button
                type="button"
                on:click=move |_| {
                    active_slot.set((!active.get_untracked()).then_some(slot));
                    query.set(String::new());
                }
                class=move || {
                    if active.get() {
                        "flex flex-col items-start rounded-lg border p-2.5 text-left transition border-amber-400 bg-amber-500/10"
                    } else {
                        "flex flex-col items-start rounded-lg border p-2.5 text-left transition border-zinc-800 bg-zinc-950/60 hover:border-zinc-700"
                    }
                }
            >
                <div class="flex w-full items-center justify-between">
                    <span class="text-[10px] font-medium text-zinc-500 uppercase">"Kart " {slot + 1}</span>
                    {move || {
                        scan_card
                            .with(|c| {
                                c.as_ref()
                                    .map(|c| {
                                        let class = if c.matched_id.is_some_and(|id| id != 0) {
                                            "font-mono text-[10px] text-emerald-400"
                                        } else {
                                            "font-mono text-[10px] text-rose-400"
                                        };
                                        view! { <span class=class>"%" {num(round(c.confidence * 100.0))}</span> }
                                    })
                            })
                    }}
                </div>
                <span class="mt-0.5 text-xs font-semibold text-zinc-100 [overflow-wrap:anywhere]">
                    {move || augment.with(|a| a.as_ref().map_or_else(|| "Eşleşmedi / Manuel Seç".to_string(), |a| a.0.clone()))}
                </span>
                {move || {
                    match scan_card.with(|c| c.as_ref().map(|c| collapse_spaces(&c.raw_text))) {
                        Some(text) => {
                            let text = if text.is_empty() { "(boş)".to_string() } else { text };
                            Some(
                                view! {
                                    <span class="mt-1 text-[10px] text-zinc-500 [overflow-wrap:anywhere]">"OCR: " {text}</span>
                                }
                                    .into_any(),
                            )
                        }
                        None => {
                            augment
                                .with(|a| a.as_ref().map(|a| a.1.clone()))
                                .map(|tier| view! { <span class="mt-1 text-[10px] text-zinc-500">{tier}</span> }.into_any())
                        }
                    }
                }}
            </button>
        }
    };

    let search_row = move |augment_id: i64| {
        let entry =
            Memo::new(move |_| filtered.with(|f| f.iter().find(|a| a.id == augment_id).map(|a| (a.name_tr.clone(), a.tier.clone()))));
        view! {
            <button
                type="button"
                on:click=move |_| {
                    if let Some(slot) = active_slot.get_untracked() {
                        on_set_offered_slot.run((slot, Some(augment_id)));
                    }
                    active_slot.set(None);
                }
                class="flex items-center justify-between rounded-md border border-zinc-800/80 bg-zinc-900/70 px-2.5 py-1.5 text-left text-xs hover:border-amber-500/40 hover:bg-zinc-800"
            >
                <span class="truncate font-medium text-zinc-200">{move || entry.with(|e| e.as_ref().map(|e| e.0.clone()))}</span>
                <span class="ml-2 shrink-0 text-[10px] text-zinc-500">{move || entry.with(|e| e.as_ref().map(|e| e.1.clone()))}</span>
            </button>
        }
    };

    let recommendation_row = move |augment_id: i64| {
        let rec = Memo::new(move |_| recommendations.with(|list| list.iter().find(|r| r.augment.id == augment_id).cloned()));
        let score = Memo::new(move |_| rec.with(|r| r.as_ref().map_or(0.0, |r| r.score)));
        let bound_entry = Memo::new(move |_| bound_slots.with(|slots| find_bound_entry(slots, augment_id).cloned()));
        let physical_slot = Memo::new(move |_| {
            bound_entry
                .with(|e| e.as_ref().map(|e| e.slot_index))
                .unwrap_or_else(|| offered_ids.with(|ids| ids.iter().position(|id| *id == augment_id).map_or(-1, |i| i as i64)))
        });
        let is_top = Memo::new(move |_| {
            let score = score.get();
            score > 0.0 && recommendations.with(|list| list.first().is_some_and(|r| r.score == score))
        });
        let already_picked = Memo::new(move |_| picked_augments.with(|p| p.iter().any(|a| a.id == augment_id)));
        let rank = move || {
            let score = score.get();
            if score > 0.0 {
                format!(
                    "#{}",
                    1 + recommendations.with(|list| list.iter().filter(|r| r.score > score).count())
                )
            } else {
                "—".to_string()
            }
        };
        let kind = Memo::new(move |_| kind_label(rec.with(|r| r.as_ref().and_then(|r| r.augment.kind).unwrap_or_default())));
        let tier = Memo::new(move |_| rec.with(|r| r.as_ref().map(|r| r.augment.tier.clone()).unwrap_or_default()));
        let picker = Memo::new(move |_| {
            let spell = rec.with(|r| r.as_ref().is_some_and(|r| r.augment.spell_bound.as_deref() == Some("spell")));
            (spell && physical_slot.get() >= 0).then(|| physical_slot.get())
        });
        let current_slot = Signal::derive(move || bound_entry.with(|e| e.as_ref().and_then(|e| e.slot)));
        let source = Signal::derive(move || bound_entry.with(|e| e.as_ref().map(|e| e.source).unwrap_or_default()));
        let confidence = Signal::derive(move || bound_entry.with(|e| e.as_ref().and_then(|e| e.confidence)));
        let has_details = Memo::new(move |_| rec.with(|r| r.as_ref().is_some_and(|r| r.reasons.len() > 1)));
        view! {
            <div class=move || {
                if is_top.get() {
                    "rounded-xl border p-3 transition border-amber-500/50 bg-amber-500/10"
                } else {
                    "rounded-xl border p-3 transition border-zinc-800 bg-zinc-950/60"
                }
            }>
                <div class="flex flex-wrap items-start justify-between gap-2">
                    <div class="min-w-0 flex-[1_1_210px] [overflow-wrap:anywhere]">
                        <div class="flex flex-wrap items-center gap-2">
                            <span class="font-mono text-xs font-bold text-zinc-400">{rank}</span>
                            <span class="text-sm font-semibold text-zinc-100">
                                {move || rec.with(|r| r.as_ref().map(|r| r.augment.name_tr.clone()))}
                            </span>
                            <span class=move || kind.get().1>{move || kind.get().0}</span>
                            <span class=move || tier.with(|t| tier_badge(t))>{move || tier.get()}</span>
                            {move || {
                                is_top
                                    .get()
                                    .then(|| {
                                        view! {
                                            <span class="rounded bg-amber-500 px-1.5 py-0.5 text-[10px] font-bold text-zinc-950">
                                                {move || {
                                                    let score = score.get();
                                                    if recommendations.with(|list| list.get(1).is_some_and(|r| r.score == score)) {
                                                        "EŞİT PUAN"
                                                    } else {
                                                        "EN YÜKSEK PUAN"
                                                    }
                                                }}
                                            </span>
                                        }
                                    })
                            }}
                        </div>
                        <p class="mt-1 text-xs text-zinc-400">{move || rec.with(|r| r.as_ref().map(|r| r.augment.desc_tr.clone()))}</p>
                        {move || {
                            rec.with(|r| r.as_ref().and_then(|r| r.spell_warning.clone()))
                                .filter(|w| !w.is_empty())
                                .map(|warning| view! { <p class="mt-1 text-xs text-amber-300">{warning}</p> })
                        }}
                        {move || {
                            let slot_index = picker.get()?;
                            let on_select = on_select_bound_slot?;
                            Some(
                                view! {
                                    <BoundSlotPicker
                                        augment_id=augment_id
                                        slot_index=slot_index
                                        current_slot=current_slot
                                        source=source
                                        confidence=confidence
                                        on_select=on_select
                                    />
                                },
                            )
                        }}
                    </div>

                    <div class="flex shrink-0 items-center gap-2">
                        <div class=move || {
                            rec.with(|r| {
                                format!("rounded-lg border px-2 py-1 text-center {}", r.as_ref().map_or("", |r| grade_style(&r.grade)))
                            })
                        }>
                            <div class="text-lg leading-tight font-bold tabular-nums">{move || num(score.get())}</div>
                        </div>
                        <button
                            type="button"
                            on:click=move |_| {
                                if let Some(r) = rec.get_untracked() {
                                    on_pick_augment.run(r.augment);
                                }
                            }
                            disabled=move || already_picked.get()
                            class="flex items-center gap-1 rounded-lg border border-zinc-700 bg-zinc-800 px-2.5 py-1.5 text-xs font-medium text-zinc-200 hover:border-amber-400 hover:text-amber-300 disabled:opacity-40"
                        >
                            {move || {
                                if already_picked.get() {
                                    view! { <Check class="h-3.5 w-3.5" /> }.into_any()
                                } else {
                                    view! { <Plus class="h-3.5 w-3.5" /> }.into_any()
                                }
                            }}
                            <span>{move || if already_picked.get() { "Seçili" } else { "Aldım" }}</span>
                        </button>
                    </div>
                </div>

                <p class="mt-2 text-xs leading-relaxed text-zinc-200 [overflow-wrap:anywhere]">
                    {move || {
                        rec.with(|r| r.as_ref().and_then(|r| r.evidence.clone()))
                            .filter(|e| !e.is_empty())
                            .map(|e| view! { <span class="text-amber-200">{e} " · "</span> })
                    }}
                    {move || rec.with(|r| r.as_ref().and_then(|r| r.reasons.first().cloned()))}
                </p>
                {move || {
                    has_details
                        .get()
                        .then(|| {
                            view! {
                                <details class="mt-2 text-xs">
                                    <summary class="cursor-pointer text-amber-200">"Puan ayrıntıları"</summary>
                                    <div class="mt-2 max-h-64 space-y-2 overflow-y-auto rounded bg-zinc-950/70 p-2 leading-relaxed text-zinc-300 [overflow-wrap:anywhere]">
                                        {move || {
                                            rec.with(|r| {
                                                r.as_ref()
                                                    .map(|r| {
                                                        r.reasons.iter().skip(1).map(|line| view! { <p>{line.clone()}</p> }).collect_view()
                                                    })
                                            })
                                        }}
                                    </div>
                                </details>
                            }
                        })
                }}
            </div>
        }
    };

    view! {
        <div class="rounded-xl border border-zinc-800 bg-zinc-900/80 p-4">
            <div class="mb-3 flex flex-wrap items-center justify-between gap-2">
                <div class="flex items-center gap-2 text-xs font-semibold tracking-wider text-zinc-200 uppercase">
                    <Sparkles class="h-4 w-4 text-amber-400" />
                    <span>"Eklenti & Örs (Augment / Anvil) Motoru"</span>
                </div>

                <div class="flex items-center gap-2">
                    <button
                        type="button"
                        on:click=move |_| on_toggle_auto_scan.run(())
                        class=move || {
                            if auto_scan.get() {
                                "rounded-lg border px-2.5 py-1.5 text-xs font-medium transition border-amber-500/50 bg-amber-500/15 text-amber-300"
                            } else {
                                "rounded-lg border px-2.5 py-1.5 text-xs font-medium transition border-zinc-700 bg-zinc-800/70 text-zinc-400 hover:text-zinc-200"
                            }
                        }
                    >
                        "Otomatik okuma: " {move || if auto_scan.get() { "Açık" } else { "Kapalı" }}
                    </button>
                    <button
                        type="button"
                        on:click=move |_| on_scan_now.run(())
                        disabled=move || scanning.get()
                        class="flex items-center gap-1.5 rounded-lg bg-amber-500 px-3 py-1.5 text-xs font-semibold text-zinc-950 transition hover:bg-amber-400 disabled:opacity-50"
                    >
                        <ScanLine class="h-3.5 w-3.5" />
                        <span>{move || if scanning.get() { "Taranıyor..." } else { "Kartları Oku (F9)" }}</span>
                    </button>
                </div>
            </div>

            // Active picked augments
            <div class="mb-3 flex flex-wrap items-center gap-1.5">
                <span class="text-[11px] font-medium text-zinc-500">"Seçili Eklentilerin:"</span>
                {move || {
                    if has_picked.get() {
                        view! {
                            <KeyedFor
                                each=move || picked_augments.with(|p| p.iter().map(|a| a.id).collect::<Vec<_>>())
                                key=|id| *id
                                children=picked_chip
                            />
                        }
                            .into_any()
                    } else {
                        view! { <span class="text-[11px] text-zinc-600">"Henüz seçilmedi"</span> }.into_any()
                    }
                }}
            </div>

            {move || {
                match scan_error.get().filter(|e| !e.is_empty()) {
                    Some(error) => Some(view! { <p class="mb-3 text-xs text-rose-300">{error}</p> }.into_any()),
                    None => {
                        last_scan
                            .with(|s| {
                                s.as_ref()
                                    .filter(|s| !s.cards.is_empty())
                                    .map(|s| {
                                        format!(
                                            "{} {}x{}, {} ms",
                                            s.capture_source,
                                            num(s.width),
                                            num(s.height),
                                            num(s.latency_ms),
                                        )
                                    })
                            })
                            .map(|text| view! { <p class="mb-3 text-[11px] text-zinc-400">{text}</p> }.into_any())
                    }
                }
            }}

            <div class="mb-2 flex justify-end">
                <button type="button" class="text-xs text-zinc-400 hover:text-amber-300"
                    on:click=move |_| { active_slot.set(None); on_resize_offer.run(if card_count.get_untracked() == 4 { 3 } else { 4 }); }>
                    {move || if card_count.get() == 4 { "3 karta dön" } else { "4. kartı ekle" }}
                </button>
            </div>
            <div class=move || if card_count.get() == 4 { "mb-4 grid gap-2 grid-cols-2" } else { "mb-4 grid gap-2 grid-cols-3" }>
                <KeyedFor each=move || 0..card_count.get() key=|slot| *slot children=card_slot />
            </div>

            // Inline manual search picker
            {move || {
                picking
                    .get()
                    .then(|| {
                        view! {
                            <div class="mb-4 rounded-lg border border-zinc-700 bg-zinc-950 p-3">
                                <div class="mb-2 flex items-center gap-2 rounded-md border border-zinc-800 bg-zinc-900 px-2.5 py-1.5">
                                    <Search class="h-3.5 w-3.5 text-zinc-500" />
                                    <input
                                        node_ref=search_input
                                        type="text"
                                        prop:value=move || query.get()
                                        on:input=move |e| query.set(event_target_value(&e))
                                        placeholder=move || {
                                            format!("Kart {} için Türkçe veya İngilizce eklenti ara...", active_slot.get().unwrap_or(0) + 1)
                                        }
                                        class="w-full bg-transparent text-xs text-zinc-100 outline-none placeholder:text-zinc-500"
                                        autofocus=true
                                    />
                                    <button type="button" on:click=move |_| active_slot.set(None) class="text-zinc-500 hover:text-zinc-300">
                                        <X class="h-3.5 w-3.5" />
                                    </button>
                                </div>
                                <div class="grid max-h-40 grid-cols-2 gap-1.5 overflow-y-auto">
                                    <KeyedFor
                                        each=move || filtered.with(|f| f.iter().map(|a| a.id).collect::<Vec<_>>())
                                        key=|id| *id
                                        children=search_row
                                    />
                                </div>
                            </div>
                        }
                    })
            }}

            // Ranked Augment Output
            {move || {
                if has_recs.get() {
                    view! {
                        <div class="space-y-2.5">
                            <KeyedFor
                                each=move || recommendations.with(|r| r.iter().map(|r| r.augment.id).collect::<Vec<_>>())
                                key=|id| *id
                                children=recommendation_row
                            />
                        </div>
                    }
                        .into_any()
                } else {
                    view! {
                        <p class="text-xs text-zinc-500">
                            "Ekrandaki 3 veya 4 eklentinin tamamını tarat veya yukarıdaki slotlardan seç; motor şampiyon + mevcut eklenti + lobi tehditlerine göre en iyi seçimi sıralasın."
                        </p>
                    }
                        .into_any()
                }
            }}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_is_turkish_aware_and_limited() {
        let entry = |id: i64, tr: &str, en: &str| AugmentCatalogEntry {
            id,
            name_tr: tr.into(),
            name_en: en.into(),
            ..Default::default()
        };
        let mut catalog: Vec<_> = (0..20).map(|i| entry(i, "Deneme", "Test")).collect();
        catalog.push(entry(20, "IŞIK Yağmuru", "Rain of Light"));
        assert_eq!(filter_catalog(&catalog, "  ").len(), 12);
        assert_eq!(filter_catalog(&catalog, "ışık")[0].id, 20);
        assert_eq!(filter_catalog(&catalog, " RAIN ")[0].id, 20);
        assert_eq!(filter_catalog(&catalog, "deneme").len(), 12);
    }

    #[test]
    fn ocr_whitespace_collapses() {
        assert_eq!(collapse_spaces("a \n\t b  "), "a b ");
        assert_eq!(collapse_spaces(""), "");
    }
}
