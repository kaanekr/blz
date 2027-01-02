use crate::archive::{archive, forget, load_ticks};
use crate::keyed_for::KeyedFor;
use blz_core::data::items::game_data_version;
use blz_core::engine::replay::{replay, restore_purchases, shadow_samples, Replayed, Session, ShadowSample, Tick};
use blz_core::engine::review::{inventory_changes, match_frame, Change, Choice, Frame};
use blz_core::js::{num, to_fixed};
use leptos::prelude::*;
use leptos::task::spawn_local;
use std::collections::HashSet;
use std::sync::Arc;
use wasm_bindgen::JsValue;

/// Seçili maç ve karar anları.
type Selected = Option<(Session, Arc<Vec<Tick>>)>;

fn time(n: f64) -> String {
    format!("{}:{:0>2}", num((n / 60.0).floor()), num((n % 60.0).floor()))
}

#[derive(Clone, Copy)]
struct Panel {
    sessions: RwSignal<Vec<Session>>,
    selected: RwSignal<Selected>,
    message: RwSignal<String>,
    samples: RwSignal<Vec<String>>,
    request: StoredValue<u64>,
}

impl Panel {
    fn ticket(self) -> u64 {
        self.request.update_value(|n| *n += 1);
        self.request.get_value()
    }

    fn current(self, ticket: u64) -> bool {
        self.request.try_get_value() == Some(ticket)
    }

    fn load(self, id: Option<String>) {
        let ticket = self.ticket();
        spawn_local(async move {
            let result = async {
                let list = archive().await?;
                let session = list.iter().find(|s| Some(&s.id) == id.as_ref()).or_else(|| list.first()).cloned();
                let ticks = match &session {
                    Some(session) => load_ticks(&session.id).await?,
                    None => Vec::new(),
                };
                Ok::<_, String>((list, session, ticks))
            }
            .await;
            match result {
                Ok((list, session, ticks)) => {
                    if !self.current(ticket) {
                        return;
                    }
                    self.sessions.set(list);
                    self.samples.set(Vec::new());
                    let found = !ticks.is_empty();
                    self.selected.set(session.filter(|_| found).map(|s| (s, Arc::new(ticks))));
                    self.message.set(if found {
                        String::new()
                    } else {
                        "Henüz kayıt yok. İlk canlı maçla otomatik başlar.".into()
                    });
                }
                Err(error) => {
                    self.message.try_set(error);
                }
            }
        });
    }

    fn shadow(self) {
        let ticket = self.ticket();
        let sessions = self.sessions.get_untracked();
        spawn_local(async move {
            let mut groups: Groups = Vec::new();
            for s in &sessions {
                if !self.current(ticket) {
                    return;
                }
                match load_ticks(&s.id).await {
                    Ok(ticks) => add_samples(&mut groups, shadow_samples(&ticks)),
                    Err(error) => {
                        self.message.try_set(error);
                        return;
                    }
                }
            }
            let lines = shadow_lines(&groups);
            if self.current(ticket) {
                self.samples.set(if lines.is_empty() {
                    vec!["Kesintisiz ve karşılaştırılabilir 90 sn penceresi yok.".into()]
                } else {
                    lines
                });
            }
        });
    }
}

/// `Map<key, Map<action, delta[]>>`, ekleme sırasıyla.
type Groups = Vec<(String, Vec<(String, Vec<f64>)>)>;

/// Bir maçın örnekleri; aynı (durum, karar) maç başına bir kez sayılır.
fn add_samples(groups: &mut Groups, rows: Vec<ShadowSample>) {
    let mut seen = HashSet::new();
    for r in rows {
        if !seen.insert((r.key.clone(), r.action.clone())) {
            continue;
        }
        let at = groups.iter().position(|(key, _)| *key == r.key).unwrap_or_else(|| {
            groups.push((r.key.clone(), Vec::new()));
            groups.len() - 1
        });
        let group = &mut groups[at].1;
        match group.iter_mut().find(|(action, _)| *action == r.action) {
            Some((_, values)) => values.push(r.delta),
            None => group.push((r.action, vec![r.delta])),
        }
    }
}

fn median(values: &[f64]) -> f64 {
    let mut v = values.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let last = v.len().saturating_sub(1);
    let at = |i: usize| v.get(i).copied().unwrap_or(f64::NAN);
    (at(last / 2) + at(v.len() / 2)) / 2.0
}

fn family(action: &str) -> &str {
    action.split(" · ").next().unwrap_or("")
}

fn shadow_lines(groups: &Groups) -> Vec<String> {
    groups
        .iter()
        .flat_map(|(key, group)| {
            group.iter().map(move |(action, values)| {
                let other: Vec<f64> = group
                    .iter()
                    .filter(|(a, _)| a != action && family(a) == family(action))
                    .flat_map(|(_, v)| v.iter().copied())
                    .collect();
                let compared = if values.len().min(other.len()) < 5 {
                    " · karşılaştırma yetersiz".to_string()
                } else {
                    format!(" · alternatiflere fark {}", to_fixed(median(values) - median(&other), 2))
                };
                format!(
                    "{key} · {action} · n={} · ortanca değişim {}{compared}",
                    values.len(),
                    to_fixed(median(values), 2)
                )
            })
        })
        .collect()
}

#[derive(Clone, PartialEq)]
struct Moment {
    tick: Tick,
    next: Replayed,
    frame: Frame,
}

fn observed_purchases(ticks: &[Tick]) -> Vec<(usize, f64, Vec<String>)> {
    let mut seen = HashSet::new();
    ticks
        .iter()
        .enumerate()
        .filter_map(|(i, tick)| {
            let me = tick.snapshot.players.iter().find(|p| p.is_active_player)?;
            let names = me
                .items
                .iter()
                .filter_map(|entry| blz_core::data::items::find_item(entry.item_id))
                .filter(|item| blz_core::engine::items::is_finished(item) && seen.insert(item.base_id))
                .map(|item| item.name_tr.clone())
                .collect::<Vec<_>>();
            (!names.is_empty()).then_some((i, tick.snapshot.game_time, names))
        })
        .collect()
}

#[component]
fn Playback(selected: RwSignal<Selected>) -> impl IntoView {
    let index = RwSignal::new(0_usize);
    let restored =
        Memo::new(move |_| selected.with(|selected| selected.as_ref().map(|(_, ticks)| restore_purchases(ticks)).unwrap_or_default()));
    let moment = Memo::new(move |_| {
        selected.with(|selected| {
            let (session, _) = selected.as_ref()?;
            restored.with(|ticks| {
                let tick = ticks.get(index.get()).or_else(|| ticks.first())?;
                Some(Moment {
                    tick: tick.clone(),
                    next: replay(tick, session.stats.as_ref()),
                    frame: match_frame(&tick.snapshot, &tick.picked),
                })
            })
        })
    });
    let events = Memo::new(move |_| {
        selected.with(|selected| {
            let mut events: Vec<Change> = Vec::new();
            let mut previous: Option<Frame> = None;
            for r in selected.iter().flat_map(|(_, ticks)| ticks.iter()) {
                let frame = match_frame(&r.snapshot, &r.picked);
                events.extend(inventory_changes(previous.as_ref(), &frame));
                previous = Some(frame);
            }
            events
        })
    });
    let purchases =
        Memo::new(move |_| selected.with(|selected| selected.as_ref().map(|(_, ticks)| observed_purchases(ticks)).unwrap_or_default()));
    let max = move || selected.with(|s| s.as_ref().map_or(0, |(_, ticks)| ticks.len().saturating_sub(1)));
    let read = move |f: fn(&Moment) -> String| move || moment.with(|m| m.as_ref().map(f));

    view! {
        <div class="mt-3 space-y-2">
            <b>
                {read(|m| {
                    format!(
                        "{} · {} altın · {} · {}",
                        time(m.frame.second),
                        num(m.frame.gold),
                        m.tick.snapshot.build_style.map_or("", |s| s.as_str()),
                        m.tick.patch,
                    )
                })}
            </b>
            {move || (!purchases.get().is_empty()).then(|| view! {
                <div class="rounded bg-zinc-950 p-2">
                    <p>"Envanterde ilk görülen ana eşyalar"</p>
                    <p class="text-zinc-400">"Eşyaya tıklayınca bir önceki kayıt açılır. Zamanlar ilk gözlemdir."</p>
                    <div class="mt-2 flex flex-wrap gap-2">
                        {purchases.get().into_iter().map(|(i, at, names)| view! {
                            <button type="button" class="rounded border border-teal-800 px-2 py-1 text-teal-300" on:click=move |_| index.set(i.saturating_sub(1))>{format!("{} · {}{}", time(at), names.join(" + "), if i == 0 { " (başlangıçta elde)" } else { "" })}</button>
                        }).collect_view()}
                    </div>
                </div>
            })}
            <input
                type="range"
                aria-label="Maç anı"
                class="w-full"
                min="0"
                max=max
                prop:value=move || index.get().to_string()
                on:input=move |ev| index.set(event_target_value(&ev).parse().unwrap_or(0))
            />
            {move || {
                moment
                    .with(|m| m.as_ref().is_some_and(|m| m.tick.patch != game_data_version()))
                    .then(|| view! { <p class="text-amber-300">"Yama değişti. Yeniden hesaplama güncel kataloğu kullanır."</p> })
            }}
            <div class="grid grid-cols-2 gap-2">
                {move || {
                    moment
                        .with(|m| {
                            m.as_ref()
                                .map(|m| {
                                    (
                                        column(format!("Kayıt · {}", m.tick.version), &m.tick.items, &m.tick.cards),
                                        column("Bugünkü hesap".into(), &m.next.items, &m.next.cards),
                                    )
                                })
                        })
                }}
            </div>
            <p>
                "Eklentiler · "
                {read(|m| {
                    let names = m.frame.picked.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ");
                    if names.is_empty() { "—".into() } else { names }
                })}
            </p>
            {move || {
                moment
                    .with(|m| {
                        m.as_ref()
                            .map(|m| {
                                m.frame
                                    .players
                                    .iter()
                                    .map(|p| {
                                        let ally = p.team == m.tick.snapshot.active_team;
                                        let items = p.items.iter().map(|x| x.name.as_str()).collect::<Vec<_>>().join(", ");
                                        view! {
                                            <p>
                                                <b class=if ally { "text-sky-300" } else { "text-red-300" }>{p.champion.clone()}</b>
                                                {format!(
                                                    " sv. {} · {}/{}/{} · {items}",
                                                    num(p.level),
                                                    num(p.kills),
                                                    num(p.deaths),
                                                    num(p.assists),
                                                )}
                                            </p>
                                        }
                                    })
                                    .collect_view()
                            })
                    })
            }}
            <details>
                <summary>"Gözlenen eşya ve kart değişimleri"</summary>
                <div class="max-h-52 overflow-auto">
                    {move || {
                        let second = moment.with(|m| m.as_ref().map(|m| m.frame.second))?;
                        Some(
                            events
                                .with(|events| {
                                    events
                                        .iter()
                                        .filter(|e| e.second <= second)
                                        .rev()
                                        .map(|e| {
                                            view! {
                                                <p>{format!("{} · {} · {} · {} ×{}", time(e.second), e.champion, e.event, e.name, e.quantity)}</p>
                                            }
                                        })
                                        .collect_view()
                                }),
                        )
                    }}
                </div>
            </details>
        </div>
    }
}

fn column(title: String, items: &[Choice], cards: &[Choice]) -> impl IntoView {
    view! {
        <div class="rounded bg-zinc-950 p-2">
            <b class="text-teal-300">{title}</b>
            {items.iter().map(|v| view! { <p>{format!("{} · {}", v.name, num(v.score))}</p> }).collect_view()}
            {cards
                .iter()
                .map(|v| view! { <p class="text-amber-200">{format!("{} · {}", v.name, num(v.score))}</p> })
                .collect_view()}
        </div>
    }
}

#[component]
pub fn ReplayPanel(#[prop(into)] error: Signal<String>, #[prop(into)] playing: Signal<bool>) -> impl IntoView {
    let panel = Panel {
        sessions: RwSignal::new(Vec::new()),
        selected: RwSignal::new(None),
        message: RwSignal::new(String::new()),
        samples: RwSignal::new(Vec::new()),
        request: StoredValue::new(0),
    };
    let Panel {
        sessions,
        selected,
        message,
        samples,
        ..
    } = panel;
    let has_selected = Memo::new(move |_| selected.with(Option::is_some));
    let selected_id = Memo::new(move |_| selected.with(|s| s.as_ref().map(|(session, _)| session.id.clone())));
    let playing = Memo::new(move |_| playing.get());
    let current_id = move || selected_id.get_untracked();

    view! {
        <div class="mt-3 text-xs text-zinc-300">
            {move || {
                let error = error.get();
                (!error.is_empty()).then(|| view! { <p class="text-red-300">{error}</p> })
            }}
            <details
                class="rounded-xl border border-zinc-800 bg-zinc-900 p-3"
                on:toggle=move |ev| {
                    if event_target::<web_sys::Element>(&ev).has_attribute("open") {
                        panel.load(None);
                    }
                }
            >
                <summary class="cursor-pointer text-teal-300">"Maç kaydı · geçmiş kararlar"</summary>
                <p>"Yerel kayıt · 10 saniyede bir ve önemli değişikliklerde. İlk görülen eşyanın alış saati bilinmeyebilir."</p>
                {move || {
                    let message = message.get();
                    (!message.is_empty()).then(|| view! { <p>{message}</p> })
                }}
                {move || {
                    has_selected
                        .get()
                        .then(|| {
                            view! {
                                <select
                                    aria-label="Kayıtlı maç"
                                    class="my-2 w-full bg-zinc-800 p-2"
                                    on:change=move |ev| {
                                        let id = event_target_value(&ev);
                                        if let Some(current) = current_id() {
                                            event_target::<web_sys::HtmlSelectElement>(&ev).set_value(&current);
                                        }
                                        panel.load(Some(id));
                                    }
                                >
                                    <KeyedFor each=move || sessions.get() key=|s| (s.id.clone(), s.champion.clone(), s.mode.clone()) let:s>
                                        {
                                            let id = s.id.clone();
                                            let start = js_sys::Date::new(&JsValue::from_f64(s.start));
                                            let start = String::from(start.to_locale_string("tr", &JsValue::UNDEFINED));
                                            view! {
                                                <option
                                                    value=s.id.clone()
                                                    prop:selected=move || selected_id.with(|v| v.as_ref() == Some(&id))
                                                >
                                                    {format!("{} · {start} · {}", s.champion, s.mode)}
                                                </option>
                                            }
                                        }
                                    </KeyedFor>
                                </select>
                                // Maç değişince oynatıcı baştan kurulur (`key={selected.session.id}`).
                                {move || {
                                    selected_id.track();
                                    view! { <Playback selected=selected /> }
                                }}
                                <div class="mt-3 flex gap-4 text-teal-300">
                                    <button on:click=move |_| panel.load(current_id())>"Yenile"</button>
                                    <button disabled=move || playing.get() on:click=move |_| panel.shadow()>
                                        "Gölge analizi" {move || if playing.get() { " · maçtan sonra" } else { "" }}
                                    </button>
                                    {move || {
                                        (!playing.get())
                                            .then(|| {
                                                view! {
                                                    <button on:click=move |_| {
                                                        let confirmed = window().confirm_with_message("Bu maç kaydı silinsin mi?").unwrap_or(false);
                                                        let Some(id) = current_id().filter(|_| confirmed) else { return };
                                                        spawn_local(async move {
                                                            match forget(&id).await {
                                                                Ok(()) => panel.load(None),
                                                                Err(error) => {
                                                                    message.try_set(error);
                                                                }
                                                            }
                                                        });
                                                    }>"Kaydı sil"</button>
                                                }
                                            })
                                    }}
                                </div>
                                {move || {
                                    let lines = samples.get();
                                    (!lines.is_empty())
                                        .then(|| {
                                            view! {
                                                <div class="mt-2 max-h-52 overflow-auto">
                                                    <p>"İki 90 sn penceresinde takım ve rakibe göre skor, seviye ve minyon katkısı farkı. Nedensellik göstermez, canlı puana katılmaz."</p>
                                                    {lines.into_iter().map(|s| view! { <p class="mt-2">{s}</p> }).collect_view()}
                                                </div>
                                            }
                                        })
                                }}
                            }
                        })
                }}
            </details>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use blz_core::engine::live_v5::BoundSlots;
    use blz_core::engine::replay::freeze_decision;
    use blz_core::types::{LiveGameSnapshot, LiveItem, LivePlayer};
    #[test]
    fn purchase_navigation_uses_first_observations_and_ignores_components_and_rebuys() {
        let tick = |time, ids: &[i64]| {
            let snapshot = LiveGameSnapshot {
                game_time: time,
                players: vec![LivePlayer {
                    is_active_player: true,
                    items: ids
                        .iter()
                        .map(|&item_id| LiveItem {
                            item_id,
                            count: 1,
                            ..Default::default()
                        })
                        .collect(),
                    ..Default::default()
                }],
                ..Default::default()
            };
            freeze_decision(&snapshot, &[], &[], &BoundSlots::default(), &[], &[], &[], None)
        };
        let rows = observed_purchases(&[
            tick(10.0, &[3508]),
            tick(20.0, &[3508, 1036]),
            tick(30.0, &[]),
            tick(40.0, &[3508, 6676]),
        ]);
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].0, rows[0].1), (0, 10.0));
        assert_eq!((rows[1].0, rows[1].1), (3, 40.0));
        assert_eq!(rows[1].2.len(), 1);
    }
}
