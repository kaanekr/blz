use crate::icons::{FlaskConical, X};
use crate::keyed_for::KeyedFor;
use blz_core::data::champions::champions;
use blz_core::data::items::{find_item, shop_pool, Item};
use blz_core::engine::simulation::{random_enemies, Decision};
use blz_core::js::{num, round};
use blz_core::types::{GameMode, LiveGameSnapshot, LiveItem};
use leptos::prelude::*;
use std::cmp::Ordering;
use std::sync::LazyLock;

const MODES: [(GameMode, &str); 3] = [
    (GameMode::AramMayhem, "ARAM Şamata"),
    (GameMode::Arena, "Arena"),
    (GameMode::Aram, "ARAM"),
];
const FIELD: &str =
    "min-w-0 rounded-md border border-zinc-700 bg-zinc-950 px-2 py-1.5 text-xs text-zinc-200 outline-none focus:border-amber-500";
const BUTTON: &str = "rounded-lg border border-zinc-700 bg-zinc-800 px-2.5 py-1.5 text-xs font-medium text-zinc-200 hover:border-amber-400";

static NAMES: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    let mut names: Vec<&str> = champions().iter().map(|c| c.name.as_str()).collect();
    names.sort_by(|a, b| compare_tr(a, b));
    names
});

/// `a.localeCompare(b, "tr")`
fn compare_tr(a: &str, b: &str) -> Ordering {
    let locales = js_sys::Array::of1(&"tr".into());
    js_sys::JsString::from(a)
        .locale_compare(b, &locales, &js_sys::Object::new())
        .cmp(&0)
}

/// `toLocaleLowerCase("tr")`
fn lower(text: &str) -> String {
    String::from(js_sys::JsString::from(text).to_locale_lower_case(Some("tr")))
}

/// Denetimli `<select>`: kullanıcının seçtiği değer kabul edilmediyse modeldeki değere döner.
fn restore(event: &web_sys::Event, value: &str) {
    let select = event_target::<web_sys::HtmlSelectElement>(event);
    select.set_value(value);
    if select.selected_index() < 0 {
        select.set_selected_index(0);
    }
}

fn name_options(selected: impl Fn() -> String + Copy + Send + Sync + 'static) -> impl IntoView {
    NAMES
        .iter()
        .map(|&n| view! { <option prop:selected=move || selected() == n>{n}</option> })
        .collect_view()
}

/// Aynı eşyadan birden fazla olabilir; anahtar sıra numarasıyla tekilleşir.
fn keyed_items(items: &[LiveItem]) -> Vec<(i64, usize, String)> {
    items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let seen = items[..i].iter().filter(|x| x.item_id == item.item_id).count();
            let name = find_item(item.item_id).map_or_else(|| item.display_name.clone(), |c| c.name_tr.clone());
            (item.item_id, seen, name)
        })
        .collect()
}

#[component]
pub fn SimulationPanel(
    #[prop(into)] snapshot: Signal<LiveGameSnapshot>,
    #[prop(into)] decisions: Signal<Vec<Decision>>,
    #[prop(into)] message: Signal<String>,
    on_start: Callback<(GameMode, String, Vec<String>)>,
    on_advance: Callback<f64>,
    on_deal: Callback<()>,
    on_buy: Callback<Item>,
    on_remove_item: Callback<i64>,
) -> impl IntoView {
    let item_name = RwSignal::new(String::new());
    let game_mode = Memo::new(move |_| snapshot.with(|s| s.game_mode));
    let champion = Memo::new(move |_| snapshot.with(|s| s.active_champion.clone()));
    let level = move || snapshot.with(|s| s.players.iter().find(|p| p.is_active_player).map_or(1.0, |p| p.level));
    let my_items = Memo::new(move |_| {
        snapshot.with(|s| {
            s.players
                .iter()
                .find(|p| p.is_active_player)
                .map_or_else(Vec::new, |p| keyed_items(&p.items))
        })
    });
    let enemies = Memo::new(move |_| {
        snapshot.with(|s| {
            s.players
                .iter()
                .filter(|p| p.team != s.active_team)
                .map(|p| p.champion_name.clone())
                .collect::<Vec<_>>()
        })
    });
    let shop = Memo::new(move |_| {
        let mut shop: Vec<Item> = shop_pool(game_mode.get()).to_vec();
        shop.sort_by(|a, b| compare_tr(&a.name_tr, &b.name_tr));
        shop
    });

    let start = move |mode: GameMode, champion: String, rivals: Vec<String>| on_start.run((mode, champion, rivals));
    let restart = move || start(game_mode.get_untracked(), champion.get_untracked(), enemies.get_untracked());

    let buy_by_name = move || {
        let q = lower(item_name.get_untracked().trim());
        let item = shop.with_untracked(|shop| {
            shop.iter()
                .copied()
                .find(|i| lower(&i.name_tr) == q || i.name_en.to_lowercase() == q)
        });
        let Some(item) = item else { return };
        on_buy.run(item);
        item_name.set(String::new());
    };
    let summary = move || {
        decisions.with(|list| {
            let same = list.iter().filter(|d| d.score >= d.best_score).count();
            format!("{} kararının {same} tanesinde motorun en iyi seçeneğini aldın.", list.len())
        })
    };
    let minutes = move || {
        let time = snapshot.with(|s| s.game_time);
        format!("{}:{:0>2}", num((time / 60.0).floor()), num((time % 60.0).floor()))
    };
    let has_items = Memo::new(move |_| my_items.with(|i| !i.is_empty()));
    let has_decisions = Memo::new(move |_| decisions.with(|d| !d.is_empty()));

    let rival = move |i: usize| {
        let value = move || enemies.with(|e| e.get(i).cloned().unwrap_or_default());
        view! {
            <select
                aria-label=format!("Rakip {}", i + 1)
                class=FIELD
                on:change=move |ev| {
                    let chosen = event_target_value(&ev);
                    let mut next = enemies.get_untracked();
                    if !chosen.is_empty() {
                        match next.get_mut(i) {
                            Some(slot) => *slot = chosen,
                            None => next.push(chosen),
                        }
                    } else if i < next.len() {
                        next.remove(i);
                    }
                    next.retain(|n| !n.is_empty());
                    start(game_mode.get_untracked(), champion.get_untracked(), next);
                    restore(&ev, &enemies.with_untracked(|e| e.get(i).cloned().unwrap_or_default()));
                }
            >
                <option value="" prop:selected=move || value().is_empty()>
                    "Rakip yok"
                </option>
                {NAMES
                    .iter()
                    .map(|&n| {
                        view! { <option prop:selected=move || enemies.with(|e| e.get(i).is_some_and(|v| v == n))>{n}</option> }
                    })
                    .collect_view()}
            </select>
        }
    };

    view! {
        <div class="rounded-xl border border-amber-500/30 bg-zinc-900/80 p-4">
            <div class="mb-3 flex flex-wrap items-center justify-between gap-2">
                <div class="flex items-center gap-2 text-xs font-semibold text-zinc-200">
                    <FlaskConical class="h-4 w-4 text-amber-400" />
                    <span>"Simülasyon"</span>
                </div>
                <span class="font-mono text-xs text-amber-300">
                    {minutes} " · seviye " {move || num(level())} " · " {move || num(round(snapshot.with(|s| s.current_gold)))} " altın"
                </span>
            </div>

            <div class="grid grid-cols-2 gap-2">
                <select
                    aria-label="Mod"
                    class=FIELD
                    on:change=move |ev| {
                        let value = event_target_value(&ev);
                        if let Some(&(mode, _)) = MODES.iter().find(|(mode, _)| mode.as_str() == value) {
                            start(mode, champion.get_untracked(), enemies.get_untracked());
                        }
                        restore(&ev, game_mode.get_untracked().as_str());
                    }
                >
                    {MODES
                        .into_iter()
                        .map(|(id, label)| {
                            view! {
                                <option value=id.as_str() prop:selected=move || game_mode.get() == id>
                                    {label}
                                </option>
                            }
                        })
                        .collect_view()}
                </select>
                <select
                    aria-label="Şampiyonun"
                    class=FIELD
                    on:change=move |ev| {
                        start(game_mode.get_untracked(), event_target_value(&ev), enemies.get_untracked());
                        restore(&ev, &champion.get_untracked());
                    }
                >
                    {name_options(move || champion.get())}
                </select>
            </div>

            <div class="mt-2 grid grid-cols-3 gap-2">
                {(0..5).map(rival).collect_view()}
                <button
                    type="button"
                    class=BUTTON
                    on:click=move |_| {
                        let champion = champion.get_untracked();
                        let rivals = random_enemies(&champion, 5, &mut js_sys::Math::random);
                        start(game_mode.get_untracked(), champion, rivals);
                    }
                >
                    "Rastgele rakip"
                </button>
            </div>

            <div class="mt-3 flex flex-wrap gap-2">
                <button type="button" class=BUTTON on:click=move |_| on_deal.run(())>
                    "Kart dağıt"
                </button>
                <button type="button" class=BUTTON on:click=move |_| on_advance.run(120.0)>
                    "2 dakika ilerlet"
                </button>
                <button type="button" class=BUTTON on:click=move |_| restart()>
                    "Başa al"
                </button>
            </div>

            <form
                class="mt-3 flex gap-2"
                on:submit=move |ev| {
                    ev.prevent_default();
                    buy_by_name();
                }
            >
                <input
                    list="blz-shop"
                    aria-label="Eşya al"
                    placeholder="Eşya adı yazıp al (ya da listedeki Al düğmesi)"
                    prop:value=move || item_name.get()
                    on:input=move |ev| item_name.set(event_target_value(&ev))
                    class=format!("{FIELD} flex-1")
                />
                <datalist id="blz-shop">
                    <KeyedFor each=move || shop.get() key=|i| i.id let:i>
                        <option value=i.name_tr.clone()>{num(i.cost)} " altın"</option>
                    </KeyedFor>
                </datalist>
                <button type="submit" class=BUTTON>
                    "Al"
                </button>
            </form>

            {move || {
                has_items
                    .get()
                    .then(|| {
                        view! {
                            <div class="mt-2 flex flex-wrap gap-1.5">
                                <KeyedFor each=move || my_items.get() key=Clone::clone let:entry>
                                    {
                                        let (id, _, name) = entry;
                                        view! {
                                            <span class="inline-flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-800 px-2 py-0.5 text-xs text-zinc-200">
                                                {name}
                                                <button
                                                    type="button"
                                                    title="Çıkar, altını geri al"
                                                    on:click=move |_| on_remove_item.run(id)
                                                    class="hover:text-white"
                                                >
                                                    <X class="h-3 w-3" />
                                                </button>
                                            </span>
                                        }
                                    }
                                </KeyedFor>
                            </div>
                        }
                    })
            }}
            {move || {
                let message = message.get();
                (!message.is_empty()).then(|| view! { <p class="mt-2 text-xs text-rose-300">{message}</p> })
            }}

            {move || {
                has_decisions
                    .get()
                    .then(|| {
                        view! {
                            <div class="mt-3 border-t border-zinc-800 pt-2">
                                <p class="text-xs text-zinc-300">{summary}</p>
                                <ol class="mt-1 max-h-40 space-y-0.5 overflow-y-auto">
                                    {move || {
                                        decisions
                                            .get()
                                            .into_iter()
                                            .map(|d| {
                                                let verdict = if d.score < d.best_score {
                                                    format!(" (motor: {} {})", d.best_name, num(d.best_score))
                                                } else {
                                                    " (en iyi seçenek)".to_string()
                                                };
                                                view! {
                                                    <li class="text-xs text-zinc-400">
                                                        <span class="text-zinc-200">{d.name} " " {num(d.score)}</span>
                                                        {verdict}
                                                    </li>
                                                }
                                            })
                                            .collect_view()
                                    }}
                                </ol>
                            </div>
                        }
                    })
            }}
        </div>
    }
}
