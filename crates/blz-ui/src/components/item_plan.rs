//! `src/components/ItemPlan.tsx`
use crate::storage;
use blz_core::data::items::{find_item, Item, ItemKind};
use blz_core::engine::build_profile::BuildProfile;
use blz_core::engine::compare::{benchmark, Benchmark};
use blz_core::engine::shop_rules::conflicts;
use blz_core::js::num;
use blz_core::types::{ItemPlan as Plan, ItemRecommendation, LiveGameSnapshot};
use leptos::html;
use leptos::prelude::*;

/// `PlanProps` (`src/components/ItemPlan.tsx`): plan düğmelerinin ortak girdileri.
#[derive(Clone, Copy)]
pub struct PlanProps {
    pub snapshot: Signal<LiveGameSnapshot>,
    pub build: Signal<BuildProfile>,
    pub change: Callback<Plan>,
    pub options: Signal<Vec<ItemRecommendation>>,
}

fn favorite_key(snapshot: &LiveGameSnapshot) -> String {
    serde_json::json!(["blz.favorite", snapshot.game_mode, snapshot.active_champion, snapshot.build_style]).to_string()
}

fn parse_favorite(saved: &str) -> Vec<i64> {
    saved
        .split(',')
        .filter_map(|id| id.trim().parse().ok())
        .filter(|id| find_item(*id).is_some())
        .collect()
}

fn item_name(id: i64) -> String {
    find_item(id).map(|i| i.name_tr.clone()).unwrap_or_default()
}

#[derive(Clone, PartialEq)]
struct Bar {
    key: String,
    plan: Plan,
    favorite: Vec<i64>,
}

/// `PlanBar`, `src/components/ItemPlan.tsx`
#[component]
pub fn PlanBar(
    #[prop(into)] snapshot: Signal<LiveGameSnapshot>,
    #[prop(into)] build_profile: Signal<BuildProfile>,
    change: Callback<Plan>,
    #[prop(into)] options: Signal<Vec<ItemRecommendation>>,
) -> impl IntoView {
    // Ortak `PlanProps`'un çubukta kullanılmayan alanları.
    let _ = (build_profile, options);
    // Kayıtlı tercih değişince yeniden okunur.
    let refresh = RwSignal::new(0_u32);
    let bar = Memo::new(move |_| {
        refresh.track();
        snapshot.with(|s| {
            let plan = s.plan.clone()?;
            if s.active_champion.is_empty() {
                return None;
            }
            let key = favorite_key(s);
            let favorite = storage::get(&key).map(|saved| parse_favorite(&saved)).unwrap_or_default();
            (plan.locked.len() + plan.rejected.len() + favorite.len() > 0).then_some(Bar { key, plan, favorite })
        })
    });

    move || {
        bar.get().map(|Bar { key, plan, favorite }| {
            let chips = plan
                .locked
                .iter()
                .chain(&plan.rejected)
                .map(|&id| {
                    let label = if plan.locked.contains(&id) { "Kilit" } else { "Reddedildi" };
                    let plan = plan.clone();
                    view! {
                        <button on:click=move |_| {
                            let mut next = plan.clone();
                            next.locked.retain(|x| *x != id);
                            next.rejected.retain(|x| *x != id);
                            change.run(next);
                        }>{label} " · " {item_name(id)} " ×"</button>
                    }
                })
                .collect_view();
            let reset = (!plan.locked.is_empty() || !plan.rejected.is_empty())
                .then(|| view! { <button on:click=move |_| change.run(Plan::default())>"Sıfırla"</button> });
            let save = (!plan.locked.is_empty()).then(|| {
                let key = key.clone();
                let text = plan.locked.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
                view! {
                    <button on:click=move |_| {
                        storage::set(&key, &text);
                        refresh.update(|n| *n += 1);
                    }>"Kilitleri bu tarz için kaydet"</button>
                }
            });
            let stored = (!favorite.is_empty()).then(|| {
                let names = favorite.iter().map(|id| item_name(*id)).collect::<Vec<_>>().join(", ");
                let mut loaded = plan.clone();
                loaded.locked = favorite.iter().copied().filter(|id| !plan.rejected.contains(id)).collect();
                let key = key.clone();
                view! {
                    <button on:click=move |_| change.run(loaded.clone())>"Tercihimi yükle · " {names}</button>
                    <button on:click=move |_| {
                        storage::remove(&key);
                        refresh.update(|n| *n += 1);
                    }>"Tercihi sil"</button>
                }
            });
            view! { <div class="my-2 flex flex-wrap gap-2 text-xs text-amber-200">{chips} {reset} {save} {stored}</div> }
        })
    }
}

/// Kilitle / kilidi kaldır (`replace`: eskisini reddedip yenisini kilitle). `base`: satırdaki eşya.
fn pinned(plan: &Plan, base: i64, candidate: Item, replace: bool) -> Plan {
    let locked = plan.locked.contains(&base);
    let rest: Vec<i64> = plan
        .locked
        .iter()
        .copied()
        .filter(|&x| {
            let other = find_item(x);
            x != base
                && x != candidate.base_id
                && !other.is_some_and(|o| conflicts(o, candidate))
                && !(candidate.kind == ItemKind::Boots && other.is_some_and(|o| o.kind == ItemKind::Boots))
        })
        .collect();
    let next_locked = if locked && !replace {
        rest
    } else {
        std::iter::once(candidate.base_id).chain(rest).collect()
    };
    let mut rejected = plan.rejected.clone();
    if replace {
        rejected.push(base);
    }
    Plan {
        locked: next_locked,
        rejected,
    }
}

fn skill_line(result: &Benchmark) -> String {
    let line = result
        .skills
        .iter()
        .map(|x| {
            let kind = match x.kind.as_str() {
                "magic" => "büyü",
                "physical" => "fiziksel",
                "true" => "gerçek",
                "heal" => "iyileştirme",
                "shield" => "kalkan",
                other => other,
            };
            format!("{} {kind} {}", x.slot, num(x.value))
        })
        .collect::<Vec<_>>()
        .join(" · ");
    if line.is_empty() {
        "Yetenek katsayısı yok".into()
    } else {
        line
    }
}

fn comparison(snapshot: &LiveGameSnapshot, owned: &[Item], item: Item) -> impl IntoView {
    let v = benchmark(snapshot, owned, Some(item));
    view! {
        <p class="mt-2">
            <b>{item.name_tr.clone()}</b>
            {format!(" · {} can · {} AD · {} AP", num(v.hp), num(v.ad), num(v.ap))}
            <br />
            {format!("5 sn saldırı {} · Örnek büyü {}", num(v.aa), num(v.spell))}
            <br />
            {format!("Etkin can · fiziksel {} / büyü {}", num(v.physical), num(v.magic))}
            <br />
            {skill_line(&v)}
        </p>
    }
}

/// `ItemPlan`, `src/components/ItemPlan.tsx`. `id`: satırın eşyası (satır başına sabit).
#[component]
pub fn ItemPlan(
    #[prop(into)] snapshot: Signal<LiveGameSnapshot>,
    #[prop(into)] build_profile: Signal<BuildProfile>,
    change: Callback<Plan>,
    #[prop(into)] options: Signal<Vec<ItemRecommendation>>,
    id: i64,
) -> impl IntoView {
    let open = RwSignal::new(false);
    let compare = RwSignal::new(0_i64);
    find_item(id).map(|item| {
        let base = item.base_id;
        let plan = move || snapshot.with_untracked(|s| s.plan.clone().unwrap_or_default());
        let locked = Memo::new(move |_| snapshot.with(|s| s.plan.as_ref().is_some_and(|p| p.locked.contains(&base))));
        let choices = Memo::new(move |_| options.with(|o| o.iter().filter(|o| o.item_id != id).cloned().collect::<Vec<_>>()));
        let other = Memo::new(move |_| {
            let wanted = compare.get();
            choices.with(|list| list.iter().find(|o| o.item_id == wanted).or_else(|| list.first()).cloned())
        });
        let other_id = Memo::new(move |_| other.with(|o| o.as_ref().map(|o| o.item_id)));
        let has_other = Memo::new(move |_| other_id.get().is_some());
        let shown = Memo::new(move |_| open.get() && has_other.get());
        let pin = move |target: i64, replace: bool| {
            if let Some(candidate) = find_item(target) {
                change.run(pinned(&plan(), base, candidate, replace));
            }
        };

        let select = NodeRef::<html::Select>::new();
        // Seçenekler yenilense de seçili eşya korunur.
        Effect::new(move |_| {
            choices.track();
            let (Some(element), Some(value)) = (select.get(), other_id.get()) else {
                return;
            };
            request_animation_frame(move || element.set_value(&value.to_string()));
        });

        let option_row = move |item_id: i64| {
            let text = move || {
                choices.with(|list| {
                    list.iter()
                        .find(|o| o.item_id == item_id)
                        .map(|o| format!("{} · {} · {}g", o.name_tr, num(o.score), num(o.remaining_cost)))
                })
            };
            view! {
                <option value=item_id.to_string() selected=other_id.get_untracked() == Some(item_id)>
                    {text}
                </option>
            }
        };

        view! {
            <div class="mt-2 text-xs">
                <div class="flex flex-wrap gap-3 text-teal-300">
                    <button on:click=move |_| pin(id, false)>{move || if locked.get() { "Kilidi kaldır" } else { "Kilitle" }}</button>
                    <button on:click=move |_| {
                        let mut next = plan();
                        next.locked.retain(|x| *x != base);
                        next.rejected.push(base);
                        change.run(next);
                    }>"Bu maç önerme"</button>
                    {move || {
                        has_other
                            .get()
                            .then(|| {
                                view! {
                                    <button on:click=move |_| {
                                        open.update(|o| *o = !*o)
                                    }>{move || if open.get() { "Kapat" } else { "Karşılaştır / değiştir" }}</button>
                                }
                            })
                    }}
                </div>
                {move || {
                    shown
                        .get()
                        .then(|| {
                            view! {
                                <div class="mt-2 rounded bg-zinc-900 p-2 text-zinc-300">
                                    <select
                                        node_ref=select
                                        aria-label="Alternatif eşya"
                                        class="w-full bg-zinc-800 p-1"
                                        on:change=move |e| compare.set(event_target_value(&e).parse().unwrap_or(0))
                                    >
                                        <For
                                            each=move || choices.with(|c| c.iter().map(|o| o.item_id).collect::<Vec<_>>())
                                            key=|id| *id
                                            children=option_row
                                        />
                                    </select>
                                    {move || {
                                        let alternative = other_id.get().and_then(find_item);
                                        snapshot
                                            .with(|s| {
                                                build_profile
                                                    .with(|b| {
                                                        std::iter::once(item)
                                                            .chain(alternative)
                                                            .map(|candidate| comparison(s, &b.owned, candidate))
                                                            .collect_view()
                                                    })
                                            })
                                    }}
                                    <p class="my-2 text-zinc-400">
                                        "Tahmin · Meraki 25.08 arşivi, tahmini yetenek seviyesi, rakip ortalaması. Her yetenek ayrı örnektir. Kesintisiz saldırı ve 200 + %80 AP örnek büyü ayrı ölçülür. Tüm pasifleri ve eklentileri kapsamaz."
                                    </p>
                                    <p>
                                        {move || {
                                            other.with(|o| o.as_ref().map(|o| o.reasons.iter().take(2).cloned().collect::<Vec<_>>().join(" · ")))
                                        }}
                                    </p>
                                    <button
                                        class="mt-2 text-teal-300"
                                        on:click=move |_| {
                                            if let Some(target) = other_id.get_untracked() {
                                                pin(target, true);
                                            }
                                        }
                                    >
                                        "Bunu kilitle ve eskisini reddet"
                                    </button>
                                </div>
                            }
                        })
                }}
            </div>
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use blz_core::data::items::all_items;

    fn boots() -> Vec<Item> {
        all_items()
            .iter()
            .filter(|i| i.kind == ItemKind::Boots && i.id == i.base_id)
            .collect()
    }

    #[test]
    fn locking_toggles_and_replacing_rejects() {
        let (a, b) = (boots()[0], boots()[1]);
        let empty = Plan::default();
        let locked = pinned(&empty, a.base_id, a, false);
        assert_eq!(locked.locked, [a.base_id]);
        assert_eq!(pinned(&locked, a.base_id, a, false).locked, Vec::<i64>::new());
        let swapped = pinned(&locked, a.base_id, b, true);
        assert_eq!((swapped.locked, swapped.rejected), (vec![b.base_id], vec![a.base_id]));
    }

    #[test]
    fn saved_favorite_keeps_known_items_only() {
        let a = boots()[0].id;
        assert_eq!(parse_favorite(&format!("{a},0,abc,999999999")), [a]);
        assert_eq!(parse_favorite(""), Vec::<i64>::new());
    }

    #[test]
    fn favorite_key_matches_the_stored_format() {
        let snapshot = LiveGameSnapshot {
            active_champion: "Jhin".into(),
            ..Default::default()
        };
        assert_eq!(favorite_key(&snapshot), r#"["blz.favorite","unknown","Jhin",null]"#);
    }
}
