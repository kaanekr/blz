//! oyun üstündeki HUD.
use super::bound_slot_picker::BoundSlotPicker;
use super::grades::grade_style;
use crate::bridge::{fit_overlay_height, remember_overlay_position};
use crate::hooks;
use crate::icons::{Lock, LockOpen, ScanLine, X};
use crate::keyed_for::KeyedFor;
use blz_core::engine::bound_slots::{find_bound_entry, BoundSlotMap};
use blz_core::engine::items::OptionalBuys;
use blz_core::js::{num, round};
use blz_core::types::*;
use leptos::html;
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;

const LABEL: &str = "text-[11px] font-semibold text-zinc-400";

#[component]
pub fn OverlayView(
    #[prop(optional, into)] situational: Signal<OptionalBuys>,
    #[prop(into)] snapshot: Signal<LiveGameSnapshot>,
    #[prop(into)] threats: Signal<ThreatProfile>,
    #[prop(into)] items: Signal<Vec<ItemRecommendation>>,
    #[prop(into)] augments: Signal<Vec<AugmentRecommendation>>,
    #[prop(into)] offered_ids: Signal<Vec<i64>>,
    #[prop(into)] direction: Signal<String>,
    /// Build yönünü sıradakine geçirir.
    on_next_style: Callback<()>,
    #[prop(into)] picked_augments: Signal<Vec<AugmentCatalogEntry>>,
    on_pick_augment: Callback<AugmentCatalogEntry>,
    on_remove_picked: Callback<i64>,
    /// Kart ekranı şu an açık mı? Kapandıysa hangisinin alındığı sorulur.
    #[prop(into)]
    cards_open: Signal<bool>,
    #[prop(into)] scan_error: Signal<Option<String>>,
    #[prop(into)] scanning: Signal<bool>,
    on_scan_now: Callback<()>,
    #[prop(into)] locked: Signal<bool>,
    on_toggle_lock: Callback<()>,
    #[prop(optional, into)] bound_slots: Signal<BoundSlotMap>,
    #[prop(optional)] on_select_bound_slot: Option<Callback<(i64, i64, Option<AbilitySlot>)>>,
) -> impl IntoView {
    let root = NodeRef::<html::Div>::new();
    let detail_id = RwSignal::new(None::<i64>);
    let locked = Memo::new(move |_| locked.get());
    hooks::use_effect(move || (offered_ids.get(), locked.get()), move |_| detail_id.set(None));

    // Pencere içeriği kadar yer kaplar; boş saydam alan oyundaki tıklamaları yutmaz.
    Effect::new(move |_| {
        let Some(el) = root.get() else { return };
        let target = el.clone();
        let resized = Closure::<dyn FnMut()>::new(move || {
            let height = f64::from(target.offset_height());
            spawn_local(fit_overlay_height(height));
        });
        let Ok(observer) = web_sys::ResizeObserver::new(resized.as_ref().unchecked_ref()) else {
            return;
        };
        observer.observe(&el);
        hooks::cleanup(move || {
            observer.disconnect();
            drop(resized);
        });
    });

    hooks::subscribe(remember_overlay_position());

    let max_height = window()
        .screen()
        .ok()
        .and_then(|s| s.avail_height().ok())
        .map_or(260.0, |h| f64::max(260.0, f64::from(h) * 0.74));

    let champion = Memo::new(move |_| snapshot.with(|s| s.active_champion.clone()));
    let static_title = Memo::new(move |_| champion.with(String::is_empty) || locked.get());
    let stale = Memo::new(move |_| snapshot.with(|s| s.stale_since.is_some_and(|t| t != 0.0)));
    let has_augments = Memo::new(move |_| augments.with(|a| !a.is_empty()));
    let has_items = Memo::new(move |_| items.with(|i| !i.is_empty()));
    let has_situational = Memo::new(move |_| situational.with(|s| !s.options.is_empty() || !s.note.is_empty()));
    let tags = Memo::new(move |_| threats.with(|t| t.summary_tags.iter().take(3).cloned().collect::<Vec<_>>().join(" · ")));
    let has_picked = Memo::new(move |_| picked_augments.with(|p| !p.is_empty()));

    let augment_row = move |augment_id: i64| {
        let rec = Memo::new(move |_| augments.with(|list| list.iter().find(|r| r.augment.id == augment_id).cloned()));
        let rank = move || augments.with(|list| list.iter().position(|r| r.augment.id == augment_id));
        let bound_entry = Memo::new(move |_| bound_slots.with(|slots| find_bound_entry(slots, augment_id).cloned()));
        let physical_slot = Memo::new(move |_| {
            bound_entry
                .with(|e| e.as_ref().map(|e| e.slot_index))
                .unwrap_or_else(|| offered_ids.with(|ids| ids.iter().position(|id| *id == augment_id).map_or(-1, |i| i as i64)))
        });
        let expanded = Memo::new(move |_| !locked.get() && detail_id.get() == Some(augment_id));
        let best = Memo::new(move |_| {
            augments.with(|list| {
                let score = rec.with(|r| r.as_ref().map(|r| r.score));
                score.is_some_and(|s| s > 0.0 && list.first().is_some_and(|first| first.score == s))
            })
        });
        let score = move || rec.with(|r| r.as_ref().map(|r| num(r.score)));
        let grade = move || rec.with(|r| r.as_ref().map(|r| grade_style(&r.grade)).unwrap_or(""));
        let name = move || rec.with(|r| r.as_ref().map(|r| r.augment.name_tr.clone()));
        let picker = Memo::new(move |_| {
            let spell = rec.with(|r| r.as_ref().is_some_and(|r| r.augment.spell_bound.as_deref() == Some("spell")));
            (spell && !locked.get() && physical_slot.get() >= 0).then(|| physical_slot.get())
        });
        let resolved = move || rec.with(|r| r.as_ref().and_then(|r| r.resolved_slot.clone()));
        let current_slot = Signal::derive(move || {
            bound_entry
                .with(|e| e.as_ref().and_then(|e| e.slot))
                .or_else(|| resolved().and_then(|r| r.slot))
        });
        let source = Signal::derive(move || {
            bound_entry
                .with(|e| e.as_ref().map(|e| e.source))
                .or_else(|| resolved().map(|r| r.source))
                .unwrap_or(BoundSource::Unknown)
        });
        let confidence = Signal::derive(move || {
            bound_entry
                .with(|e| e.as_ref().and_then(|e| e.confidence))
                .or_else(|| resolved().and_then(|r| r.confidence))
        });
        view! {
            <div
                data-augment-id=augment_id
                data-rank-index=rank
                data-physical-slot=move || physical_slot.get()
                class=move || if best.get() { "rounded-md px-1.5 py-1 bg-amber-500/10" } else { "rounded-md px-1.5 py-1" }
            >
                <div class="flex items-center gap-2">
                    <button
                        type="button"
                        disabled=move || locked.get()
                        aria-expanded=move || expanded.get().to_string()
                        on:click=move |_| detail_id.set((!expanded.get_untracked()).then_some(augment_id))
                        class="flex min-w-0 flex-1 items-center gap-2 text-left enabled:cursor-pointer enabled:hover:text-amber-300"
                    >
                        <span class=move || {
                            format!("min-w-9 shrink-0 rounded border px-1 text-center text-sm font-bold tabular-nums {}", grade())
                        }>{score}</span>
                        <span class=move || {
                            if best.get() {
                                "min-w-0 text-xs font-semibold [overflow-wrap:anywhere] text-amber-200"
                            } else {
                                "min-w-0 text-xs font-semibold [overflow-wrap:anywhere]"
                            }
                        }>{name} " " {move || (!locked.get()).then(|| if expanded.get() { "▴" } else { "▾" })}</span>
                    </button>
                    {move || {
                        (!locked.get())
                            .then(|| {
                                view! {
                                    <button
                                        type="button"
                                        on:click=move |_| {
                                            if let Some(r) = rec.get_untracked() {
                                                on_pick_augment.run(r.augment);
                                            }
                                        }
                                        class="rounded border border-zinc-700 px-2 py-1 text-[11px] hover:border-amber-400"
                                    >
                                        "Aldım"
                                    </button>
                                }
                            })
                    }}
                </div>
                {move || {
                    (cards_open.get() || expanded.get())
                        .then(|| {
                            view! {
                                <p class="mt-1 text-[11px] leading-snug text-zinc-300">
                                    {move || rec.with(|r| r.as_ref().and_then(|r| r.reasons.first().cloned()))}
                                </p>
                            }
                        })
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
                {move || {
                    expanded
                        .get()
                        .then(|| {
                            view! {
                                <div tabindex="0" class="mt-2 max-h-48 space-y-2 overflow-y-auto rounded-md bg-zinc-900 p-2 text-xs leading-relaxed text-zinc-300">
                                    <p class="text-zinc-100">{move || rec.with(|r| r.as_ref().map(|r| r.augment.desc_tr.clone()))}</p>
                                    {move || {
                                        rec.with(|r| {
                                            r.as_ref()
                                                .map(|r| {
                                                    r.reasons.iter().skip(1).map(|line| view! { <p>{line.clone()}</p> }).collect_view()
                                                })
                                        })
                                    }}
                                </div>
                            }
                        })
                }}
            </div>
        }
    };

    let item_row = move |item_id: i64| {
        let item = Memo::new(move |_| items.with(|list| list.iter().find(|i| i.item_id == item_id).cloned()));
        let affordable = Memo::new(move |_| item.with(|i| i.as_ref().is_some_and(|i| i.affordable)));
        let more = Memo::new(move |_| !locked.get() && item.with(|i| i.as_ref().is_some_and(|i| i.reasons.len() > 1)));
        view! {
            <div>
                <div class="flex items-baseline justify-between gap-2 text-xs">
                    <span class="min-w-0 font-semibold">{move || item.with(|i| i.as_ref().map(|i| i.name_tr.clone()))}</span>
                    <span class=move || {
                        if affordable.get() {
                            "shrink-0 font-mono text-[11px] text-emerald-300"
                        } else {
                            "shrink-0 font-mono text-[11px] text-zinc-400"
                        }
                    }>
                        {move || {
                            if affordable.get() {
                                "alınabilir".to_string()
                            } else {
                                let gold = snapshot.with(|s| s.current_gold);
                                item.with(|i| {
                                    i.as_ref().map(|i| format!("{} eksik", num((i.remaining_cost - gold).ceil()))).unwrap_or_default()
                                })
                            }
                        }}
                    </span>
                </div>
                <p class="text-[11px] text-zinc-400">{move || item.with(|i| i.as_ref().and_then(|i| i.reasons.first().cloned()))}</p>
                {move || {
                    more.get()
                        .then(|| {
                            view! {
                                <details class="text-[11px] text-zinc-300">
                                    <summary class="cursor-pointer text-zinc-400">"Diğer nedenler"</summary>
                                    {move || {
                                        item.with(|i| {
                                            i.as_ref()
                                                .map(|i| {
                                                    i.reasons.iter().skip(1).map(|line| view! { <p>{line.clone()}</p> }).collect_view()
                                                })
                                        })
                                    }}
                                </details>
                            }
                        })
                }}
            </div>
        }
    };

    view! {
        <div
            node_ref=root
            class=move || {
                if locked.get() {
                    "overflow-hidden rounded-xl border bg-zinc-950/90 text-zinc-100 border-zinc-800"
                } else {
                    "overflow-hidden rounded-xl border bg-zinc-950/90 text-zinc-100 border-amber-500/50"
                }
            }
        >
            <div
                data-tauri-drag-region="true"
                class=move || {
                    if locked.get() {
                        "flex items-center justify-between gap-2 border-b border-zinc-800 px-3 py-2"
                    } else {
                        "flex items-center justify-between gap-2 border-b border-zinc-800 px-3 py-2 cursor-move"
                    }
                }
            >
                <div data-tauri-drag-region="true" class="min-w-0 truncate text-xs">
                    <span class="pointer-events-none font-bold text-amber-300">
                        {move || champion.with(|c| if c.is_empty() { "BLZ".to_string() } else { c.clone() })}
                    </span>
                    {move || {
                        if static_title.get() {
                            view! {
                                <span class="pointer-events-none ml-1.5 text-zinc-400">
                                    {move || {
                                        if champion.with(|c| !c.is_empty()) { direction.get() } else { "Maç bekleniyor".to_string() }
                                    }}
                                </span>
                            }
                                .into_any()
                        } else {
                            view! {
                                <button
                                    type="button"
                                    on:click=move |_| on_next_style.run(())
                                    title="Build yönünü değiştir"
                                    class="ml-1.5 rounded bg-zinc-800 px-1.5 py-1 text-[11px] text-zinc-200 hover:bg-zinc-700"
                                >
                                    {move || direction.get()}
                                    " ▸"
                                </button>
                            }
                                .into_any()
                        }
                    }}
                </div>
                {move || {
                    if locked.get() {
                        view! {
                            <span class="flex shrink-0 items-center gap-1 text-[11px] text-zinc-400">
                                <Lock class="h-3 w-3" />
                                " F10"
                            </span>
                        }
                            .into_any()
                    } else {
                        view! {
                            <div class="flex shrink-0 items-center gap-1">
                                <button
                                    type="button"
                                    on:click=move |_| on_scan_now.run(())
                                    disabled=move || scanning.get()
                                    title="Kartları şimdi oku (F9)"
                                    class="flex items-center gap-1 rounded bg-zinc-800 px-1.5 py-1 text-[11px] text-zinc-200 hover:bg-zinc-700 disabled:opacity-50"
                                >
                                    <ScanLine class="h-3 w-3" />
                                    " "
                                    {move || if scanning.get() { "Okunuyor" } else { "F9" }}
                                </button>
                                <button
                                    type="button"
                                    on:click=move |_| on_toggle_lock.run(())
                                    title="Kilitle: tıklamalar oyuna geçer. F10 ile geri açılır."
                                    class="flex items-center gap-1 rounded bg-zinc-800 px-1.5 py-1 text-[11px] text-zinc-200 hover:bg-zinc-700"
                                >
                                    <LockOpen class="h-3 w-3" />
                                    " F10"
                                </button>
                            </div>
                        }
                            .into_any()
                    }
                }}
            </div>

            <div
                style=format!("max-height: {}px", num(max_height))
                class="space-y-2.5 overflow-y-auto px-3 py-2.5 [overflow-wrap:anywhere]"
            >
                {move || {
                    stale.get()
                        .then(|| view! { <p class="text-[11px] text-amber-300">"Bağlantı bekleniyor · puanlar son maç verisine göre"</p> })
                }}
                {move || {
                    scan_error
                        .get()
                        .filter(|e| !e.is_empty())
                        .map(|e| view! { <p class="text-[11px] leading-snug text-rose-300">{e}</p> })
                }}

                {move || {
                    has_augments
                        .get()
                        .then(|| {
                            view! {
                                <section>
                                    <div class=LABEL>
                                        {move || if cards_open.get() { "Kartlar" } else { "Hangisini aldın?" }}
                                        " · "
                                        {move || if locked.get() { "Ayrıntılar için F10" } else { "Ayrıntı için ada tıkla" }}
                                    </div>
                                    <div class="mt-1 space-y-1">
                                        <KeyedFor
                                            each=move || augments.with(|a| a.iter().map(|r| r.augment.id).collect::<Vec<_>>())
                                            key=|id| *id
                                            children=augment_row
                                        />
                                    </div>
                                </section>
                            }
                        })
                }}

                {move || {
                    has_items
                        .get()
                        .then(|| {
                            view! {
                                <section>
                                    <div class=format!("flex justify-between {LABEL}")>
                                        <span>"Sıradaki eşya"</span>
                                        <span class="font-mono text-amber-300">
                                            {move || num(round(snapshot.with(|s| s.current_gold)))}
                                            " altın"
                                        </span>
                                    </div>
                                    <div class="mt-1 space-y-1.5">
                                        <KeyedFor
                                            each=move || items.with(|i| i.iter().take(3).map(|i| i.item_id).collect::<Vec<_>>())
                                            key=|id| *id
                                            children=item_row
                                        />
                                    </div>
                                </section>
                            }
                        })
                }}

                {move || {
                    has_situational
                        .get()
                        .then(|| {
                            view! {
                                <section class="space-y-1 border-t border-zinc-800 pt-2 text-[11px]">
                                    <div class="font-semibold text-teal-300">"Duruma göre alternatifler"</div>
                                    {move || {
                                        situational
                                            .with(|s| {
                                                let note = (!s.note.is_empty()).then(|| view! { <p class="text-zinc-400">{s.note.clone()}</p> });
                                                let options = s
                                                    .options
                                                    .iter()
                                                    .map(|o| {
                                                        view! {
                                                            <p class="text-zinc-300">
                                                                {o.purpose.clone()} " · " <strong>{o.name.clone()}</strong> " (" {num(o.cost)} "g)"
                                                            </p>
                                                        }
                                                    })
                                                    .collect_view();
                                                (note, options)
                                            })
                                    }}
                                </section>
                            }
                        })
                }}
                {move || {
                    let text = tags.get();
                    (!text.is_empty()).then(|| view! { <p class="text-[11px] leading-snug text-rose-200">{text}</p> })
                }}

                {move || {
                    has_picked
                        .get()
                        .then(|| {
                            view! {
                                <div class="flex flex-wrap gap-1">
                                    <KeyedFor
                                        each=move || picked_augments.get()
                                        key=|a| a.id
                                        children=move |a| {
                                            let id = a.id;
                                            view! {
                                                <button
                                                    type="button"
                                                    title="Yanlışsa tıkla, kaldır"
                                                    on:click=move |_| on_remove_picked.run(id)
                                                    class="flex items-center gap-1 rounded bg-zinc-800 px-1.5 py-0.5 text-[11px] text-zinc-300 hover:text-rose-300"
                                                >
                                                    {a.name_tr}
                                                    {move || (!locked.get()).then(|| view! { <X class="h-2.5 w-2.5" /> })}
                                                </button>
                                            }
                                        }
                                    />
                                </div>
                            }
                        })
                }}
            </div>
        </div>
    }
}
