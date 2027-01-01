use crate::bridge::{fetch_opgg_data, set_summoner_spells};
use crate::hooks;
use crate::icons::{Check, Wand2};
use crate::keyed_for::KeyedFor;
use crate::storage;
use blz_core::data::champions::{champions, ChampionMeta};
use blz_core::data::opgg::OpggData;
use blz_core::engine::spells::{recommend_spells, SpellPick};
use blz_core::types::{ChampSelectState, GameMode};
use leptos::prelude::*;
use leptos::task::spawn_local;
use std::cell::Cell;
use std::rc::Rc;

const AUTO_KEY: &str = "blz_auto_spells";

fn status_text(selecting: bool, champ: bool, ready: bool, picks: bool) -> &'static str {
    if !selecting {
        "Şampiyon seçimi açılınca büyülerini burada önerir."
    } else if !champ {
        "Şampiyonun belli olunca öneri gelir."
    } else if !ready {
        "Hazırlanıyor..."
    } else if !picks {
        "Bu modda büyü önerisi yok (yalnızca ARAM ve Şamata)."
    } else {
        ""
    }
}

/// `select`: şampiyon seçimi açık değilse `None`.
#[component]
pub fn SpellPanel(#[prop(into)] select: Signal<Option<ChampSelectState>>, #[prop(into)] mode: Signal<GameMode>) -> impl IntoView {
    let auto = RwSignal::new(storage::get(AUTO_KEY).as_deref() != Some("0"));
    let error = RwSignal::new(String::new());
    let opgg = RwSignal::new(None::<(i64, Option<OpggData>)>);
    // Şampiyon başına bir kez uygulanır; sonradan elle yapılan seçim ezilmez.
    let applied_for = StoredValue::new(0_i64);

    let champ_id = Memo::new(move |_| select.with(|s| s.as_ref().map_or(0, |s| s.local_champion_id)));
    // Katalogda olmayan kimlik `None` sayılır.
    let champ_key = Memo::new(move |_| {
        let id = champ_id.get();
        champions().iter().find(|c| c.id == id).map(|c| c.id)
    });
    let champ = move || -> Option<&'static ChampionMeta> { champ_key.get().and_then(|id| champions().iter().find(|c| c.id == id)) };

    hooks::use_effect(
        move || champ_key.get(),
        move |key| {
            error.set(String::new());
            let Some(found) = key.and_then(|id| champions().iter().find(|c| c.id == id)) else {
                opgg.set(None);
                // Yedek sıraya bırakılan şampiyon geri alınırsa yeniden uygulansın.
                applied_for.set_value(0);
                return;
            };
            let stale = Rc::new(Cell::new(false));
            let flag = stale.clone();
            hooks::cleanup(move || flag.set(true));
            spawn_local(async move {
                let data = fetch_opgg_data(found.id, &found.name).await.unwrap_or(None);
                if !stale.get() {
                    opgg.set(Some((found.id, data)));
                }
            });
        },
    );

    let ready = Memo::new(move |_| {
        champ_key
            .get()
            .is_some_and(|id| opgg.with(|o| o.as_ref().is_some_and(|o| o.0 == id)))
    });
    let picks: Memo<Option<Vec<SpellPick>>> = Memo::new(move |_| {
        let champ = champ()?;
        if !ready.get() {
            return None;
        }
        let mode = mode.get();
        opgg.with(|o| recommend_spells(champ, mode, o.as_ref().and_then(|o| o.1.as_ref())))
    });
    let has_picks = Memo::new(move |_| picks.with(Option::is_some));
    let active = Memo::new(move |_| {
        picks.with(|picks| {
            select.with(|select| match (select, picks) {
                (Some(select), Some(picks)) => picks.iter().all(|p| select.local_spells.contains(&p.id)),
                _ => false,
            })
        })
    });

    let apply = move || {
        let Some((first, second)) = picks.with_untracked(|p| p.as_ref().and_then(|p| Some((p.first()?.id, p.get(1)?.id)))) else {
            return;
        };
        error.set(String::new());
        spawn_local(async move {
            if let Err(message) = set_summoner_spells(first, second).await {
                let _ = error.try_set(message);
            }
        });
    };

    Effect::new(move |_| {
        let enabled = auto.get();
        let has = picks.with(Option::is_some);
        let id = champ_id.get();
        if !enabled || !has || applied_for.get_value() == id {
            return;
        }
        applied_for.set_value(id);
        apply();
    });

    let toggle = move || {
        let next = !auto.get_untracked();
        // Açıldığı anda, o ana kadar elle yapılmış seçim ezilmesin.
        if next {
            applied_for.set_value(champ_id.get_untracked());
        }
        auto.set(next);
        storage::set(AUTO_KEY, if next { "1" } else { "0" });
    };

    let status = move || {
        status_text(
            select.with(Option::is_some),
            champ_key.get().is_some(),
            ready.get(),
            has_picks.get(),
        )
    };

    view! {
        <div class="rounded-xl border border-zinc-800 bg-zinc-900/80 p-4">
            <div class="flex flex-wrap items-center justify-between gap-2">
                <div class="flex items-center gap-2 text-xs font-semibold text-zinc-200">
                    <Wand2 class="h-4 w-4 text-amber-400" />
                    <span>"Sihirdar büyüleri" {move || champ().map(|c| format!(": {}", c.name))}</span>
                </div>
                <button
                    type="button"
                    on:click=move |_| toggle()
                    title="Açıkken önerilen büyüleri istemcide şampiyon başına bir kez kendisi seçer"
                    class=move || {
                        if auto.get() {
                            "rounded-lg border px-2.5 py-1.5 text-xs font-medium border-amber-500/50 bg-amber-500/15 text-amber-300"
                        } else {
                            "rounded-lg border px-2.5 py-1.5 text-xs font-medium border-zinc-700 bg-zinc-800/70 text-zinc-400 hover:text-zinc-200"
                        }
                    }
                >
                    "Kendisi seçsin: " {move || if auto.get() { "Açık" } else { "Kapalı" }}
                </button>
            </div>

            {move || {
                let text = status();
                (!text.is_empty()).then(|| view! { <p class="mt-2 text-xs text-zinc-400">{text}</p> })
            }}

            {move || {
                has_picks
                    .get()
                    .then(|| {
                        view! {
                            <div class="mt-3 flex flex-wrap items-center gap-3">
                                <ul class="min-w-0 flex-1 space-y-1">
                                    <KeyedFor
                                        each=move || picks.get().unwrap_or_default()
                                        key=|p| (p.id, p.name.clone(), p.reason.clone())
                                        children=|p| {
                                            view! {
                                                <li class="text-xs text-zinc-400">
                                                    <span class="font-semibold text-zinc-100">{p.name}</span>
                                                    ": "
                                                    {p.reason}
                                                </li>
                                            }
                                        }
                                    />
                                </ul>
                                {move || {
                                    if active.get() {
                                        view! {
                                            <span class="flex items-center gap-1 text-xs font-medium text-emerald-300">
                                                <Check class="h-3.5 w-3.5" />
                                                " İstemcide seçili"
                                            </span>
                                        }
                                            .into_any()
                                    } else {
                                        view! {
                                            <button
                                                type="button"
                                                on:click=move |_| apply()
                                                class="rounded-lg bg-amber-500 px-3 py-1.5 text-xs font-semibold text-zinc-950 hover:bg-amber-400"
                                            >
                                                "Uygula"
                                            </button>
                                        }
                                            .into_any()
                                    }
                                }}
                            </div>
                        }
                    })
            }}
            {move || {
                let text = error.get();
                (!text.is_empty()).then(|| view! { <p class="mt-2 text-xs text-rose-300">{text}</p> })
            }}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_follows_the_selection() {
        assert!(status_text(false, false, false, false).starts_with("Şampiyon seçimi"));
        assert!(status_text(true, false, false, false).starts_with("Şampiyonun belli"));
        assert_eq!(status_text(true, true, false, false), "Hazırlanıyor...");
        assert!(status_text(true, true, true, false).starts_with("Bu modda"));
        assert_eq!(status_text(true, true, true, true), "");
    }
}
