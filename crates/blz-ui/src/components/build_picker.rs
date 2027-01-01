use crate::keyed_for::KeyedFor;
use blz_core::data::champions::ChampionMeta;
use blz_core::engine::build_styles::{style_options, BuildStyle, StyleOption};
use leptos::prelude::*;

#[component]
pub fn BuildPicker(
    #[prop(into)] champ: Signal<ChampionMeta>,
    #[prop(into)] value: Signal<BuildStyle>,
    on_change: Callback<BuildStyle>,
) -> impl IntoView {
    let options = Memo::new(move |_| champ.with(style_options));
    view! {
        <div class="mb-3 flex flex-wrap gap-1.5" role="group" aria-label="Build seç">
            <KeyedFor each=move || options.get() key=|o| o.id let:o>
                {
                    let id = o.id;
                    let option = Memo::new(move |_| options.with(|list| list.iter().find(|x| x.id == id).cloned()).unwrap_or_else(|| o.clone()));
                    view! {
                        <button
                            type="button"
                            aria-pressed=move || (id == value.get()).to_string()
                            on:click=move |_| on_change.run(id)
                            title=move || option.with(|o| champ.with(|c| title(o, &c.name)))
                            class=move || option.with(|o| class(o, value.get()))
                        >
                            {move || option.with(|o| o.label.clone())}
                        </button>
                    }
                }
            </KeyedFor>
        </div>
    }
}

fn title(option: &StyleOption, champ: &str) -> String {
    if option.id == BuildStyle::Auto {
        "Şampiyonun varsayılanıyla başlar, aldığın eşyalara göre yön değiştirir".into()
    } else if option.fits {
        format!("{champ} için {} build'i", option.label)
    } else {
        format!("{champ} kiti bu yöne yatkın değil, yine de seçebilirsin")
    }
}

fn class(option: &StyleOption, value: BuildStyle) -> &'static str {
    if option.id == value {
        "rounded-md border px-2.5 py-1 text-xs font-medium border-amber-400 bg-amber-500/20 text-amber-200"
    } else if option.fits {
        "rounded-md border px-2.5 py-1 text-xs font-medium border-zinc-700 bg-zinc-800 text-zinc-200 hover:border-amber-400"
    } else {
        "rounded-md border px-2.5 py-1 text-xs font-medium border-dashed border-zinc-700 text-zinc-400 hover:text-zinc-200"
    }
}
