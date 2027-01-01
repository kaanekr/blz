use crate::icons::{AlertTriangle, ShieldAlert};
use crate::keyed_for::KeyedFor;
use blz_core::data::champions::DamageClass;
use blz_core::engine::threats::{champion_of, observed_build, player_items};
use blz_core::js::{desc, num};
use blz_core::types::{LivePlayer, ThreatKey, ThreatProfile};
use leptos::prelude::*;

const THREAT_BARS: [(ThreatKey, &str, &str); 9] = [
    (ThreatKey::Healing, "İyileşme", "bg-emerald-500"),
    (ThreatKey::TankHp, "Tank / Can", "bg-amber-500"),
    (ThreatKey::Shielding, "Kalkan", "bg-cyan-400"),
    (ThreatKey::ArmorStack, "Zırh Yığma", "bg-orange-500"),
    (ThreatKey::MrStack, "Büyü Direnci", "bg-violet-500"),
    (ThreatKey::Burst, "Anlık Hasar", "bg-rose-500"),
    (ThreatKey::HardCc, "Kitle Kontrol", "bg-sky-500"),
    (ThreatKey::AdDamage, "AD Tehdidi", "bg-red-400"),
    (ThreatKey::ApDamage, "AP Tehdidi", "bg-indigo-400"),
];

/// Puanı 10 ve üstü çubuklar, yüksekten alçağa (`THREAT_BARS` sırası).
fn active_bars(profile: &ThreatProfile) -> Vec<usize> {
    let score = |i: usize| *profile.scores.get(THREAT_BARS[i].0);
    let mut bars: Vec<usize> = (0..THREAT_BARS.len()).filter(|i| score(*i) >= 10.0).collect();
    bars.sort_by(|a, b| desc(score(*a), score(*b)));
    bars
}

fn damage_text(class: DamageClass) -> &'static str {
    match class {
        DamageClass::Ad => "AD",
        DamageClass::Ap => "AP",
        DamageClass::Hybrid => "Hybrid",
        DamageClass::Tank => "Tank",
    }
}

#[component]
pub fn ThreatMeter(
    #[prop(into)] profile: Signal<ThreatProfile>,
    #[prop(into)] enemies: Signal<Vec<LivePlayer>>,
    #[prop(into)] focus_ids: Signal<Vec<String>>,
    on_toggle_focus: Callback<String>,
    on_clear_focus: Callback<()>,
) -> impl IntoView {
    let has_enemies = Memo::new(move |_| enemies.with(|e| !e.is_empty()));
    let has_focus = Memo::new(move |_| focus_ids.with(|f| !f.is_empty()));
    let bars = Memo::new(move |_| profile.with(active_bars));
    let has_bars = Memo::new(move |_| bars.with(|b| !b.is_empty()));

    let enemy_button = move |riot_id: String| {
        let id = riot_id.clone();
        // (şampiyon adı, eşyalardan okunan dizilim)
        let info = Memo::new(move |_| {
            enemies.with(|list| {
                list.iter()
                    .find(|e| e.riot_id == id)
                    .map(|e| (champion_of(e).name, observed_build(&player_items(Some(e))).label))
            })
        });
        let id = riot_id.clone();
        let focused = Memo::new(move |_| focus_ids.with(|f| f.contains(&id)));
        view! {
            <button
                type="button"
                aria-pressed=move || focused.get().to_string()
                on:click=move |_| on_toggle_focus.run(riot_id.clone())
                class=move || {
                    if focused.get() {
                        "rounded-md border px-2 py-0.5 text-xs transition border-amber-400 bg-amber-500/20 text-amber-200"
                    } else {
                        "rounded-md border px-2 py-0.5 text-xs transition border-zinc-700 bg-zinc-800/60 text-zinc-300 hover:border-zinc-500"
                    }
                }
            >
                {move || info.with(|i| i.as_ref().map(|i| i.0.clone()))}
                {move || {
                    info.with(|i| i.as_ref().and_then(|i| i.1.clone()))
                        .filter(|label| !label.is_empty())
                        .map(|label| {
                            view! {
                                <span class="ml-1 font-semibold" title="Eşyalardan okunan dizilim">
                                    "· " {label}
                                </span>
                            }
                        })
                }}
            </button>
        }
    };

    let bar_row = move |index: usize| {
        let (key, label, color) = THREAT_BARS[index];
        let value = Memo::new(move |_| profile.with(|p| *p.scores.get(key)));
        view! {
            <div class="space-y-1">
                <div class="flex items-center justify-between text-xs">
                    <span class="text-zinc-300">{label}</span>
                    <span class="font-mono text-zinc-400">"%" {move || num(value.get())}</span>
                </div>
                <div class="h-1.5 w-full overflow-hidden rounded-full bg-zinc-800">
                    <div
                        class=format!("h-full rounded-full transition-all duration-300 {color}")
                        style=move || format!("width: {}%", num(value.get()))
                    ></div>
                </div>
            </div>
        }
    };

    view! {
        <div class="rounded-xl border border-zinc-800 bg-zinc-900/80 p-4">
            <div class="mb-3 flex items-center justify-between">
                <div class="flex items-center gap-2 text-xs font-semibold tracking-wider text-zinc-300 uppercase">
                    <ShieldAlert class="h-4 w-4 text-amber-400" />
                    <span>"Canlı Rakip Tehdit Analizi"</span>
                </div>
                <span class="text-xs text-zinc-500">{move || profile.with(|p| p.enemy_count)} " rakip izleniyor"</span>
            </div>

            {move || {
                has_enemies
                    .get()
                    .then(|| {
                        view! {
                            <div class="mb-3 flex flex-wrap items-center gap-1.5">
                                <span class="text-[11px] text-zinc-500">
                                    {move || {
                                        if has_focus.get() { "Yalnızca seçilen rakiplere göre:" } else { "Odaklanmak için rakip seç:" }
                                    }}
                                </span>
                                <KeyedFor
                                    each=move || enemies.with(|e| e.iter().map(|p| p.riot_id.clone()).collect::<Vec<_>>())
                                    key=|id| id.clone()
                                    children=enemy_button
                                />
                                {move || {
                                    has_focus
                                        .get()
                                        .then(|| {
                                            view! {
                                                <button
                                                    type="button"
                                                    on:click=move |_| on_clear_focus.run(())
                                                    class="text-[11px] text-zinc-400 underline hover:text-zinc-200"
                                                >
                                                    "Tümü"
                                                </button>
                                            }
                                        })
                                }}
                            </div>
                        }
                    })
            }}

            {move || {
                profile
                    .with(|p| {
                        (!p.fed_threats.is_empty())
                            .then(|| {
                                let rows = p
                                    .fed_threats
                                    .iter()
                                    .map(|fed| {
                                        view! {
                                            <div class="flex items-center gap-1.5 rounded-md border border-rose-500/30 bg-rose-500/10 px-2 py-1 text-xs text-rose-200">
                                                <AlertTriangle class="h-3.5 w-3.5 text-rose-400" />
                                                <span class="font-semibold">{fed.champion_name.clone()}</span>
                                                <span class="text-rose-300/80">{fed.kda.clone()}</span>
                                                <span class="rounded bg-rose-500/20 px-1 text-[10px] font-medium">
                                                    {damage_text(fed.damage_type)}
                                                </span>
                                            </div>
                                        }
                                    })
                                    .collect_view();
                                view! { <div class="mb-3 flex flex-wrap gap-1.5">{rows}</div> }
                            })
                    })
            }}

            {move || {
                if has_bars.get() {
                    view! {
                        <div class="grid grid-cols-1 gap-2 sm:grid-cols-2">
                            <KeyedFor each=move || bars.get() key=|i| *i children=bar_row />
                        </div>
                    }
                        .into_any()
                } else {
                    view! {
                        <p class="text-xs text-zinc-500">
                            "Maç başladığında rakip şampiyonlar ve aldıkları eşyalar otomatik taranır."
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
    fn bars_are_filtered_and_sorted() {
        let mut profile = ThreatProfile::default();
        profile.scores.healing = 20.0;
        profile.scores.burst = 40.0;
        profile.scores.shielding = 9.0;
        profile.scores.tank_hp = 20.0;
        profile.scores.auto_attack = 90.0;
        let keys: Vec<ThreatKey> = active_bars(&profile).into_iter().map(|i| THREAT_BARS[i].0).collect();
        assert_eq!(keys, [ThreatKey::Burst, ThreatKey::Healing, ThreatKey::TankHp]);
    }
}
