use super::build_picker::BuildPicker;
use super::item_plan::{ItemPlan, PlanBar, PlanProps};
use crate::icons::{Coins, Download, Sword};
use crate::keyed_for::KeyedFor;
use blz_core::data::items::ItemKind;
use blz_core::engine::build_profile::BuildProfile;
use blz_core::engine::build_styles::BuildStyle;
use blz_core::engine::items::{is_finished, OptionalBuys};
use blz_core::js::{num, round};
use blz_core::types::{ItemRecommendation, RecommendationPriority};
use leptos::prelude::*;

fn priority(priority: RecommendationPriority) -> (&'static str, &'static str) {
    match priority {
        RecommendationPriority::MustCounter => (
            "ZORUNLU KONTRA",
            "rounded border px-1.5 py-0.5 text-[10px] font-semibold border-rose-500/40 bg-rose-500/15 text-rose-300",
        ),
        RecommendationPriority::AugmentSynergy => (
            "AUGMENT SINERJISI",
            "rounded border px-1.5 py-0.5 text-[10px] font-semibold border-fuchsia-500/40 bg-fuchsia-500/15 text-fuchsia-300",
        ),
        RecommendationPriority::Defense => (
            "SAVUNMA",
            "rounded border px-1.5 py-0.5 text-[10px] font-semibold border-sky-500/40 bg-sky-500/15 text-sky-300",
        ),
        RecommendationPriority::Core => (
            "CEKIRDEK",
            "rounded border px-1.5 py-0.5 text-[10px] font-semibold border-zinc-700 bg-zinc-800 text-zinc-300",
        ),
    }
}

/// Bitmiş eşya ve çizmelerden sonra kalan envanter yeri.
fn free_slots(build: &BuildProfile) -> usize {
    6_usize.saturating_sub(build.owned.iter().filter(|i| is_finished(i) || i.kind == ItemKind::Boots).count())
}

/// `on_buy` yalnızca simülasyonda `Some` olur.
#[component]
pub fn ItemAdvisor(
    planning: PlanProps,
    #[prop(into)] situational: Signal<OptionalBuys>,
    #[prop(into)] items: Signal<Vec<ItemRecommendation>>,
    #[prop(into)] build_profile: Signal<BuildProfile>,
    #[prop(into)] build_style: Signal<BuildStyle>,
    on_change_style: Callback<BuildStyle>,
    #[prop(into)] has_players: Signal<bool>,
    #[prop(into)] data_status: Signal<String>,
    #[prop(into)] current_gold: Signal<f64>,
    #[prop(into)] export_message: Signal<Option<String>>,
    #[prop(into)] exporting: Signal<bool>,
    on_export_to_lcu: Callback<()>,
    #[prop(optional, into)] on_buy: Signal<Option<Callback<i64>>>,
) -> impl IntoView {
    let free = Memo::new(move |_| build_profile.with(free_slots));
    let players = Memo::new(move |_| has_players.get());
    let has_items = Memo::new(move |_| items.with(|i| !i.is_empty()));
    let has_situational = Memo::new(move |_| situational.with(|s| !s.options.is_empty() || !s.note.is_empty()));
    let can_buy = Memo::new(move |_| on_buy.with(Option::is_some));
    let native = Signal::derive(move || build_profile.with(|b| b.native.clone()));
    let buy = move |item_id: i64| {
        if let Some(buy) = on_buy.get_untracked() {
            buy.run(item_id);
        }
    };

    let item_row = move |item_id: i64| {
        let item = Memo::new(move |_| items.with(|list| list.iter().find(|i| i.item_id == item_id).cloned()));
        let index = Memo::new(move |_| items.with(|list| list.iter().position(|i| i.item_id == item_id).unwrap_or(0)));
        let affordable = Memo::new(move |_| item.with(|i| i.as_ref().is_some_and(|i| i.affordable)));
        let kind = Memo::new(move |_| item.with(|i| priority(i.as_ref().map_or(RecommendationPriority::Core, |i| i.priority))));
        view! {
            <div class="rounded-xl border border-zinc-800/90 bg-zinc-950/70 p-3 transition hover:border-zinc-700">
                <div class="flex items-center justify-between gap-2">
                    <div class="flex flex-wrap items-center gap-2">
                        <span class="font-mono text-xs text-zinc-400">
                            {move || {
                                let index = index.get();
                                if index < free.get() { format!("#{}", index + 1) } else { "Takas adayı".to_string() }
                            }}
                        </span>
                        <span class="text-sm font-semibold text-zinc-100">{move || item.with(|i| i.as_ref().map(|i| i.name_tr.clone()))}</span>
                        <span class=move || kind.get().1>{move || kind.get().0}</span>
                    </div>

                    <div class="flex shrink-0 items-center gap-2">
                        <span class=move || {
                            if affordable.get() {
                                "font-mono text-xs font-semibold text-emerald-400"
                            } else {
                                "font-mono text-xs text-zinc-500"
                            }
                        }>
                            {move || item.with(|i| i.as_ref().map(|i| num(i.remaining_cost)))}
                            "g "
                            {move || if affordable.get() { "(Alınır)" } else { "" }}
                        </span>
                        <span class="rounded-md bg-zinc-800 px-2 py-0.5 font-mono text-xs font-bold text-amber-300">
                            {move || item.with(|i| i.as_ref().map(|i| num(i.score)))}
                        </span>
                        {move || {
                            can_buy
                                .get()
                                .then(|| {
                                    view! {
                                        <button
                                            type="button"
                                            on:click=move |_| buy(item_id)
                                            class="rounded-md bg-amber-500 px-2 py-0.5 text-xs font-semibold text-zinc-950 hover:bg-amber-400"
                                        >
                                            "Al"
                                        </button>
                                    }
                                })
                        }}
                    </div>
                </div>

                <div class="mt-1.5 space-y-0.5">
                    <ItemPlan
                        snapshot=planning.snapshot
                        build_profile=planning.build
                        change=planning.change
                        options=planning.options
                        id=item_id
                    />
                    {move || {
                        item.with(|i| {
                            i.as_ref()
                                .map(|i| {
                                    i.reasons
                                        .iter()
                                        .map(|reason| view! { <p class="text-xs text-zinc-400">"- " {reason.clone()}</p> })
                                        .collect_view()
                                })
                        })
                    }}
                </div>
            </div>
        }
    };

    let option_row = move |item_id: i64| {
        let option = Memo::new(move |_| situational.with(|s| s.options.iter().find(|o| o.item_id == item_id).cloned()));
        view! {
            <div class="rounded-lg border border-teal-900/60 bg-teal-950/20 p-3">
                <p class="text-xs text-teal-300">{move || option.with(|o| o.as_ref().map(|o| o.purpose.clone()))}</p>
                <div class="my-1 flex items-center gap-2 text-sm">
                    <strong class="mr-auto">{move || option.with(|o| o.as_ref().map(|o| o.name.clone()))}</strong>
                    <span class="font-mono text-xs text-amber-300">{move || option.with(|o| o.as_ref().map(|o| num(o.cost)))} "g"</span>
                    {move || {
                        can_buy
                            .get()
                            .then(|| {
                                view! {
                                    <button
                                        type="button"
                                        on:click=move |_| buy(item_id)
                                        class="rounded bg-teal-300 px-2 py-1 text-xs text-zinc-950"
                                    >
                                        "Al"
                                    </button>
                                }
                            })
                    }}
                </div>
                <p class="text-xs leading-relaxed text-zinc-400">{move || option.with(|o| o.as_ref().map(|o| o.reason.clone()))}</p>
            </div>
        }
    };

    view! {
        <div class="rounded-xl border border-zinc-800 bg-zinc-900/80 p-4">
            <div class="mb-3 flex flex-wrap items-center justify-between gap-2">
                <div class="flex items-center gap-2 text-xs font-semibold tracking-wider text-zinc-200 uppercase">
                    <Sword class="h-4 w-4 text-amber-400" />
                    <span>"Alım Sırası"</span>
                </div>

                <div class="flex items-center gap-2">
                    <span class="inline-flex items-center gap-1 rounded-md border border-zinc-800 bg-zinc-950 px-2 py-1 font-mono text-xs text-amber-300">
                        <Coins class="h-3.5 w-3.5" />
                        {move || num(round(current_gold.get()))}
                        "g"
                    </span>
                    <button
                        type="button"
                        on:click=move |_| on_export_to_lcu.run(())
                        disabled=move || exporting.get() || !players.get() || !has_items.get()
                        class="flex items-center gap-1.5 rounded-lg border border-zinc-700 bg-zinc-800 px-2.5 py-1.5 text-xs font-medium text-zinc-200 transition hover:border-amber-400 hover:text-amber-300"
                    >
                        <Download class="h-3.5 w-3.5" />
                        <span>{move || if exporting.get() { "Doğrulanıyor…" } else { "Eşyaları aktar" }}</span>
                    </button>
                </div>
            </div>

            {move || {
                players.get().then(|| view! { <BuildPicker champ=native value=build_style on_change=on_change_style /> })
            }}
            {move || {
                players
                    .get()
                    .then(|| {
                        view! {
                            <PlanBar
                                snapshot=planning.snapshot
                                build_profile=planning.build
                                change=planning.change
                                options=planning.options
                            />
                        }
                    })
            }}

            {move || {
                players
                    .get()
                    .then(|| {
                        view! {
                            <p class="mb-3 text-xs text-zinc-400">
                                "Build yönün: "
                                <strong class="text-amber-300">{move || build_profile.with(|b| b.direction.clone())}</strong>
                                " "
                                <span class="text-zinc-500">
                                    {move || {
                                        if build_style.get() != BuildStyle::Auto {
                                            "(senin seçimin)".to_string()
                                        } else {
                                            build_profile
                                                .with(|b| {
                                                    if b.from_items {
                                                        "(eşyalarından okundu)".to_string()
                                                    } else {
                                                        format!("({} varsayılanı)", b.champ.name)
                                                    }
                                                })
                                        }
                                    }}
                                </span>
                                {move || {
                                    let status = data_status.get();
                                    (!status.is_empty()).then(|| view! { <span class="block text-zinc-500">{status}</span> })
                                }}
                                {move || {
                                    build_profile
                                        .with(|b| {
                                            (!b.champ.curated)
                                                .then(|| {
                                                    view! {
                                                        <span class="block text-zinc-500">
                                                            {b.champ.name.clone()}
                                                            " için ayrıntılı profil yok; öneriler genel rol bilgisine dayanıyor."
                                                        </span>
                                                    }
                                                })
                                        })
                                }}
                            </p>
                        }
                    })
            }}

            {move || {
                export_message
                    .get()
                    .filter(|m| !m.is_empty())
                    .map(|message| {
                        view! {
                            <div class="mb-3 rounded-lg border border-zinc-700 bg-zinc-950 px-3 py-1.5 text-xs text-zinc-300">{message}</div>
                        }
                    })
            }}

            {move || {
                if has_items.get() {
                    view! {
                        <div class="space-y-2">
                            <KeyedFor
                                each=move || items.with(|i| i.iter().map(|i| i.item_id).collect::<Vec<_>>())
                                key=|id| *id
                                children=item_row
                            />
                        </div>
                    }
                        .into_any()
                } else {
                    view! {
                        <p class="text-xs text-zinc-500">
                            "Maç başladığında build'ine ve rakiplere göre alım sırası burada listelenir."
                        </p>
                    }
                        .into_any()
                }
            }}
            {move || {
                has_situational
                    .get()
                    .then(|| {
                        view! {
                            <section class="mt-4 space-y-2 border-t border-zinc-800 pt-3">
                                <h3 class="text-xs font-semibold tracking-wide text-teal-300">"Duruma göre alternatifler"</h3>
                                {move || {
                                    let note = situational.with(|s| s.note.clone());
                                    (!note.is_empty()).then(|| view! { <p class="text-xs text-zinc-400">{note}</p> })
                                }}
                                <KeyedFor
                                    each=move || situational.with(|s| s.options.iter().map(|o| o.item_id).collect::<Vec<_>>())
                                    key=|id| *id
                                    children=option_row
                                />
                            </section>
                        }
                    })
            }}
        </div>
    }
}
