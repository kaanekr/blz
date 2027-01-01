use crate::hooks;
use crate::icons::{GraduationCap, RefreshCw, X};
use crate::keyed_for::KeyedFor;
use crate::training::{
    add_player, find_player, list_friends, parse_player_input, remove_player, set_training_enabled, sync_matches, TrackedPlayer,
    TrainingData,
};
use blz_core::engine::learning::LearnedModel;
use leptos::prelude::*;
use leptos::task::spawn_local;
use std::cell::Cell;
use std::future::Future;
use std::time::Duration;

const AUTO_SYNC_MS: f64 = 30.0 * 60_000.0;
const BUTTON: &str =
    "rounded-lg border border-zinc-700 bg-zinc-800 px-2.5 py-1.5 text-xs text-zinc-200 hover:border-amber-400 disabled:opacity-50";

#[derive(Clone, Copy)]
struct Job {
    status: RwSignal<String>,
    busy: RwSignal<bool>,
}

impl Job {
    fn run(self, job: impl Future<Output = Result<String, String>> + 'static) {
        self.busy.set(true);
        spawn_local(async move {
            let text = job.await.unwrap_or_else(|error| error);
            self.status.try_set(text);
            self.busy.try_set(false);
        });
    }

    async fn sync(self) -> Result<String, String> {
        sync_matches(move |text| {
            self.status.try_set(text);
        })
        .await
    }

    /// Depoya yazılamadıysa nedeni gösterilir.
    fn report(self, result: Result<(), String>) {
        if let Err(error) = result {
            self.status.set(error);
        }
    }
}

/// `can_auto_sync`: istemci açık ve maçta değil; arka planda eşitlenebilir.
#[component]
pub fn TrainingPanel(
    #[prop(into)] data: Signal<TrainingData>,
    #[prop(into)] model: Signal<Option<LearnedModel>>,
    #[prop(into)] can_auto_sync: Signal<bool>,
) -> impl IntoView {
    let input = RwSignal::new(String::new());
    let friends = RwSignal::new(None::<Vec<TrackedPlayer>>);
    let job = Job {
        status: RwSignal::new(String::new()),
        busy: RwSignal::new(false),
    };
    let Job { status, busy } = job;
    let players = Memo::new(move |_| data.with(|d| d.players.clone()));
    let no_players = Memo::new(move |_| players.with(Vec::is_empty));

    hooks::use_effect(
        move || can_auto_sync.get() && !no_players.get(),
        move |due| {
            if !due {
                return;
            }
            // Son deneme de sayılır; okunamayan oyuncu yüzünden sürekli yeniden denenmesin.
            let last = Cell::new(data.with_untracked(|d| d.synced_at));
            let check = move || {
                if js_sys::Date::now() - last.get() < AUTO_SYNC_MS {
                    return;
                }
                last.set(js_sys::Date::now());
                job.run(job.sync());
            };
            check();
            if let Ok(timer) = set_interval_with_handle(check, Duration::from_millis(60_000)) {
                hooks::cleanup(move || timer.clear());
            }
        },
    );

    let add = move || {
        job.run(async move {
            let (game_name, tag_line) = parse_player_input(&input.get_untracked()).ok_or("Ad#TAG ya da OP.GG profil adresi yaz.")?;
            add_player(find_player(&game_name, &tag_line).await?)?;
            input.try_set(String::new());
            job.sync().await
        })
    };
    let toggle_friends = move || {
        if friends.with_untracked(Option::is_some) {
            friends.set(None);
        } else {
            job.run(async move {
                friends.try_set(Some(list_friends().await?));
                Ok(String::new())
            });
        }
    };
    let summary = move || {
        let count = data.with(|d| d.matches.len());
        if count > 0 {
            let learned = model.with(|m| {
                m.as_ref().map(|m| {
                    format!(
                        ", {} tanesi güncel yamalardan; takip ettiklerinden {} oyun",
                        m.matches, m.friend_rows
                    )
                })
            });
            format!("{count} maç birikti{}.", learned.unwrap_or_default())
        } else {
            "Gölge modu · geçmiş maç sonuçları canlı öneri puanını değiştirmez.".to_string()
        }
    };
    let friends_open = Memo::new(move |_| friends.with(Option::is_some));

    view! {
        <div class="rounded-xl border border-zinc-800 bg-zinc-900/80 p-4">
            <div class="mb-2 flex flex-wrap items-center justify-between gap-2">
                <div class="flex items-center gap-2 text-xs font-semibold text-zinc-200">
                    <GraduationCap class="h-4 w-4 text-amber-400" />
                    <span>"Maçlardan öğrenme"</span>
                </div>
                <div class="flex gap-2">
                    <button type="button" class=BUTTON on:click=move |_| set_training_enabled(!data.with_untracked(|d| d.enabled))>
                        "Puanlara kat: " {move || if data.with(|d| d.enabled) { "Açık" } else { "Kapalı" }}
                    </button>
                    <button
                        type="button"
                        disabled=move || busy.get() || no_players.get()
                        on:click=move |_| job.run(job.sync())
                        class="flex items-center gap-1.5 rounded-lg bg-amber-500 px-3 py-1.5 text-xs font-semibold text-zinc-950 hover:bg-amber-400 disabled:opacity-50"
                    >
                        {move || {
                            let class = if busy.get() { "h-3.5 w-3.5 animate-spin" } else { "h-3.5 w-3.5 " };
                            view! { <RefreshCw class=class /> }
                        }}
                        "Şimdi eğit"
                    </button>
                </div>
            </div>

            <p class="text-xs text-zinc-400">{summary}</p>

            {move || {
                (!no_players.get())
                    .then(|| {
                        view! {
                            <div class="mt-2 flex flex-wrap gap-1.5">
                                <KeyedFor each=move || players.get() key=|p| (p.puuid.clone(), p.name.clone()) let:p>
                                    <span class="inline-flex items-center gap-1 rounded-md border border-amber-500/30 bg-amber-500/10 px-2 py-0.5 text-xs text-amber-200">
                                        {p.name.clone()}
                                        <button
                                            type="button"
                                            title=format!("{} oyuncusunu çıkar", p.name)
                                            on:click=move |_| job.report(remove_player(&p.puuid))
                                            class="hover:text-white"
                                        >
                                            <X class="h-3 w-3" />
                                        </button>
                                    </span>
                                </KeyedFor>
                            </div>
                        }
                    })
            }}

            <form
                class="mt-3 flex flex-wrap gap-2"
                on:submit=move |ev| {
                    ev.prevent_default();
                    add();
                }
            >
                <input
                    prop:value=move || input.get()
                    on:input=move |ev| input.set(event_target_value(&ev))
                    aria-label="Oyuncu ekle"
                    placeholder="Ad#TAG ya da OP.GG adresi"
                    class="min-w-0 flex-1 rounded-lg border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 text-xs text-zinc-200 outline-none focus:border-amber-500"
                />
                <button type="submit" disabled=move || busy.get() || input.with(|i| i.trim().is_empty()) class=BUTTON>
                    "Ekle"
                </button>
                <button type="button" disabled=move || busy.get() class=BUTTON on:click=move |_| toggle_friends()>
                    {move || if friends_open.get() { "Listeyi kapat" } else { "Arkadaşlarımdan seç" }}
                </button>
            </form>

            {move || {
                friends_open
                    .get()
                    .then(|| {
                        view! {
                            <div class="mt-2 grid max-h-48 grid-cols-2 gap-1 overflow-y-auto rounded-lg border border-zinc-800 bg-zinc-950 p-2">
                                {move || {
                                    friends
                                        .with(|f| f.as_ref().is_some_and(Vec::is_empty))
                                        .then(|| view! { <span class="text-xs text-zinc-500">"Arkadaş listen boş."</span> })
                                }}
                                <KeyedFor
                                    each=move || friends.get().unwrap_or_default()
                                    key=|f| (f.puuid.clone(), f.name.clone())
                                    let:f
                                >
                                    {friend(players, job, f)}
                                </KeyedFor>
                            </div>
                        }
                    })
            }}
            {move || {
                let status = status.get();
                (!status.is_empty()).then(|| view! { <p class="mt-2 text-xs text-zinc-300">{status}</p> })
            }}
        </div>
    }
}

fn friend(players: Memo<Vec<TrackedPlayer>>, job: Job, f: TrackedPlayer) -> impl IntoView {
    let puuid = f.puuid.clone();
    let tracked = Memo::new(move |_| players.with(|list| list.iter().any(|p| p.puuid == puuid)));
    let name = f.name.clone();
    view! {
        <label class="flex min-w-0 items-center gap-2 text-xs text-zinc-300">
            <input
                type="checkbox"
                prop:checked=move || tracked.get()
                on:change=move |ev| {
                    let checked = event_target_checked(&ev);
                    job.report(if checked { add_player(f.clone()) } else { remove_player(&f.puuid) });
                    // Yazılamadıysa kutu kayıtlı duruma döner.
                    event_target::<web_sys::HtmlInputElement>(&ev).set_checked(tracked.get_untracked());
                }
            />
            <span class="truncate">{name}</span>
        </label>
    }
}
