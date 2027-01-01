use crate::icons::{Radar, Search, ShieldCheck};
use crate::keyed_for::KeyedFor;
use blz_core::js::num;
use blz_core::types::{PlayerScoutReport, RiotApiSettings};
use leptos::prelude::*;

#[component]
pub fn LobbyScout(
    #[prop(into)] riot_settings: Signal<RiotApiSettings>,
    #[prop(into)] reports: Signal<Vec<PlayerScoutReport>>,
    #[prop(into)] loading: Signal<bool>,
    #[prop(into)] error: Signal<Option<String>>,
    on_scout_current_lobby: Callback<()>,
    on_scout_single_id: Callback<String>,
    on_open_settings: Callback<()>,
) -> impl IntoView {
    let manual_id = RwSignal::new(String::new());
    let has_key = Memo::new(move |_| riot_settings.with(|s| !s.api_key.trim().is_empty()));
    let valid_id = move || manual_id.with(|id| id.contains('#'));
    let empty = Memo::new(move |_| reports.with(Vec::is_empty));

    view! {
        <div class="rounded-xl border border-zinc-800 bg-zinc-900/80 p-4">
            <div class="mb-3 flex flex-wrap items-center justify-between gap-2">
                <div class="flex items-center gap-2 text-xs font-semibold tracking-wider text-zinc-200 uppercase">
                    <Radar class="h-4 w-4 text-amber-400" />
                    <span>"Riot LoL API Lobi Analizi (" {move || riot_settings.with(|s| s.platform.clone())} ")"</span>
                </div>

                <div class="flex items-center gap-2">
                    {move || {
                        if has_key.get() {
                            view! {
                                <button
                                    type="button"
                                    on:click=move |_| on_scout_current_lobby.run(())
                                    disabled=move || loading.get()
                                    class="flex items-center gap-1.5 rounded-lg bg-zinc-100 px-3 py-1.5 text-xs font-semibold text-zinc-950 transition hover:bg-amber-400 disabled:opacity-50"
                                >
                                    <ShieldCheck class="h-3.5 w-3.5" />
                                    <span>{move || if loading.get() { "Taranıyor..." } else { "Lobiyi Tara (Match-V5)" }}</span>
                                </button>
                            }
                                .into_any()
                        } else {
                            view! {
                                <button
                                    type="button"
                                    on:click=move |_| on_open_settings.run(())
                                    class="rounded-lg border border-amber-500/40 bg-amber-500/15 px-3 py-1.5 text-xs font-semibold text-amber-300 hover:bg-amber-500/25"
                                >
                                    "Riot API Anahtarı Gir"
                                </button>
                            }
                                .into_any()
                        }
                    }}
                </div>
            </div>

            // Quick manual Riot ID lookup
            <div class="mb-3 flex items-center gap-2">
                <div class="flex flex-1 items-center gap-2 rounded-lg border border-zinc-800 bg-zinc-950 px-2.5 py-1.5">
                    <Search class="h-3.5 w-3.5 text-zinc-500" />
                    <input
                        type="text"
                        prop:value=move || manual_id.get()
                        on:input=move |ev| manual_id.set(event_target_value(&ev))
                        on:keydown=move |ev| {
                            if ev.key() == "Enter" && manual_id.with_untracked(|id| id.contains('#')) {
                                on_scout_single_id.run(manual_id.get_untracked());
                            }
                        }
                        placeholder="Tek oyuncu sorgula (örn: Oyuncu#TR1)"
                        class="w-full bg-transparent text-xs text-zinc-100 outline-none placeholder:text-zinc-500"
                    />
                </div>
                <button
                    type="button"
                    disabled=move || loading.get() || !has_key.get() || !valid_id()
                    on:click=move |_| on_scout_single_id.run(manual_id.get_untracked())
                    class="rounded-lg border border-zinc-700 bg-zinc-800 px-3 py-1.5 text-xs font-medium text-zinc-200 hover:border-amber-400 disabled:opacity-40"
                >
                    "Sorgula"
                </button>
            </div>

            {move || {
                error
                    .get()
                    .filter(|e| !e.is_empty())
                    .map(|e| {
                        view! {
                            <div class="mb-3 rounded-lg border border-rose-500/30 bg-rose-500/10 px-3 py-2 text-xs text-rose-300">
                                {e}
                            </div>
                        }
                    })
            }}

            {move || {
                if empty.get() {
                    view! {
                        <p class="text-xs text-zinc-500">
                            "Account-V1, League-V4 ve Match-V5 uçlarıyla lobideki oyuncuların lig, kazanma oranı, son 5 maç formu ve Porofessor tarzı tehdit etiketlerini çeker."
                        </p>
                    }
                        .into_any()
                } else {
                    view! {
                        <div class="space-y-2">
                            <KeyedFor each=move || reports.with(|list| keys(list)) key=Clone::clone let:key>
                                {report_card(reports, key)}
                            </KeyedFor>
                        </div>
                    }
                        .into_any()
                }
            }}
        </div>
    }
}

/// `riotId-championName`; yinelenen anahtar listeyi bozmasın diye sıra numarasıyla.
type Key = (String, usize);

fn keys(list: &[PlayerScoutReport]) -> Vec<Key> {
    let mut keys: Vec<Key> = Vec::with_capacity(list.len());
    for rep in list {
        let name = format!("{}-{}", rep.riot_id, rep.champion_name);
        let seen = keys.iter().filter(|k| k.0 == name).count();
        keys.push((name, seen));
    }
    keys
}

fn report_card(reports: Signal<Vec<PlayerScoutReport>>, key: Key) -> impl IntoView {
    let report = Memo::new(move |_| reports.with(|list| keys(list).iter().position(|k| *k == key).and_then(|i| list.get(i).cloned())));
    view! { <div class="rounded-lg border border-zinc-800 bg-zinc-950/70 p-2.5 text-xs">{move || report.get().map(report_body)}</div> }
}

fn report_body(rep: PlayerScoutReport) -> impl IntoView {
    let champion =
        (!rep.champion_name.is_empty()).then(|| view! { <span class="ml-2 text-zinc-400">"(" {rep.champion_name.clone()} ")"</span> });
    let lp = if rep.lp > 0.0 {
        format!("{} LP", num(rep.lp))
    } else {
        String::new()
    };
    let detail = match rep.error.filter(|e| !e.is_empty()) {
        Some(error) => view! { <p class="mt-1 text-[11px] text-rose-400">{error}</p> }.into_any(),
        None => view! {
            <div class="mt-1.5 flex flex-wrap items-center gap-1.5">
                <span class="rounded bg-zinc-900 px-1.5 py-0.5 text-[10px] text-zinc-400">
                    "Son " {num(rep.recent_games)} " Maç: " {num(rep.recent_wins)} "G / "
                    {num(f64::max(0.0, rep.recent_games - rep.recent_wins))} "M"
                </span>
                {rep
                    .tags
                    .into_iter()
                    .map(|t| {
                        view! {
                            <span class="rounded border border-amber-500/30 bg-amber-500/10 px-1.5 py-0.5 text-[10px] font-medium text-amber-200">
                                {t}
                            </span>
                        }
                    })
                    .collect_view()}
            </div>
        }
        .into_any(),
    };
    view! {
        <div class="flex flex-wrap items-center justify-between gap-2">
            <div>
                <span class="font-semibold text-zinc-100">{rep.riot_id}</span>
                {champion}
            </div>
            <div class="flex items-center gap-2 font-mono text-[11px]">
                <span class="text-amber-300">{rep.tier} " " {rep.rank} " " {lp}</span>
                <span class="text-zinc-400">"WR %" {num(rep.winrate)}</span>
                <span class="text-zinc-400">"KDA " {num(rep.avg_kda)}</span>
            </div>
        </div>

        {detail}
    }
}
