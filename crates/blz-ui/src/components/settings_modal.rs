use crate::bridge::fetch_agy_models;
use crate::hooks;
use crate::icons::X;
use crate::keyed_for::KeyedFor;
use blz_core::types::{LlmSettings, RiotApiSettings};
use leptos::prelude::*;
use leptos::task::spawn_local;

const PLATFORMS: [(&str, &str); 5] = [
    ("TR1", "TR1 (Türkiye)"),
    ("EUW1", "EUW1 (Batı Avrupa)"),
    ("EUN1", "EUN1 (Kuzey/Doğu Avrupa)"),
    ("NA1", "NA1 (Kuzey Amerika)"),
    ("KR", "KR (Kore)"),
];

const PROVIDERS: [(&str, &str); 4] = [
    ("agy", "AGY Bridge (Yerel agy CLI — API anahtarsız)"),
    ("gemini", "Google Gemini API"),
    ("openai", "OpenAI / OpenRouter Uyumlu"),
    ("ollama", "Yerel Ollama (API anahtarsız)"),
];

fn default_model(provider: &str) -> &'static str {
    match provider {
        "agy" => "gemini-4-hydrogen-low",
        "gemini" => "gemini-2.5-flash",
        "ollama" => "llama3.1",
        _ => "gpt-4o-mini",
    }
}

#[component]
pub fn SettingsModal(
    #[prop(into)] open: Signal<bool>,
    #[prop(into)] riot_settings: Signal<RiotApiSettings>,
    #[prop(into)] llm_settings: Signal<LlmSettings>,
    on_change_riot: Callback<RiotApiSettings>,
    on_change_llm: Callback<LlmSettings>,
    on_close: Callback<()>,
) -> impl IntoView {
    let agy_models = RwSignal::new(vec!["gemini-4-hydrogen-low".to_string(), "gemini-helium-low".to_string()]);

    hooks::use_effect(
        move || (open.get(), llm_settings.with(|s| s.provider.clone())),
        move |(open, provider)| {
            if !open || provider != "agy" {
                return;
            }
            spawn_local(async move {
                if let Ok(list) = fetch_agy_models().await {
                    if !list.is_empty() {
                        agy_models.try_set(list);
                    }
                }
            });
        },
    );

    let open = Memo::new(move |_| open.get());
    let provider = Memo::new(move |_| llm_settings.with(|s| s.provider.clone()));
    let is_agy = Memo::new(move |_| provider.with(|p| p == "agy"));
    let needs_key = Memo::new(move |_| provider.with(|p| p != "ollama" && p != "agy"));
    let needs_url = Memo::new(move |_| provider.with(|p| p != "gemini" && p != "agy"));
    // `onChangeLlm({ ...llmSettings, alan })`
    let change_llm = move |edit: &dyn Fn(&mut LlmSettings)| {
        let mut next = llm_settings.get_untracked();
        edit(&mut next);
        on_change_llm.run(next);
    };
    let change_riot = move |edit: &dyn Fn(&mut RiotApiSettings)| {
        let mut next = riot_settings.get_untracked();
        edit(&mut next);
        on_change_riot.run(next);
    };
    let model = move || llm_settings.with(|s| s.model.clone());

    let modal = move || {
        view! {
            <div class="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-xs">
                <div class="max-h-[90vh] w-full max-w-md overflow-y-auto rounded-2xl border border-zinc-800 bg-zinc-900 p-5 shadow-2xl">
                    <div class="mb-4 flex items-center justify-between">
                        <h2 class="text-sm font-bold text-zinc-100">"Riot LoL API & LLM Ayarları"</h2>
                        <button
                            type="button"
                            on:click=move |_| on_close.run(())
                            class="rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
                        >
                            <X class="h-4 w-4" />
                        </button>
                    </div>

                    // Riot Developer API Section
                    <div class="mb-5 space-y-3 border-b border-zinc-800 pb-4 text-xs">
                        <div class="font-semibold tracking-wider text-amber-400 uppercase">
                            "Resmi Riot LoL API (Account-V1 / League-V4 / Match-V5)"
                        </div>

                        <div>
                            <label class="mb-1 block text-zinc-400">"Sunucu Bölgesi"</label>
                            <select
                                on:change=move |ev| {
                                    let value = event_target_value(&ev);
                                    change_riot(&|s| s.platform = value.clone());
                                }
                                class="w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-2 text-zinc-100 outline-none focus:border-amber-500"
                            >
                                {PLATFORMS
                                    .into_iter()
                                    .map(|(value, label)| {
                                        view! {
                                            <option value=value prop:selected=move || riot_settings.with(|s| s.platform == value)>
                                                {label}
                                            </option>
                                        }
                                    })
                                    .collect_view()}
                            </select>
                        </div>

                        <div>
                            <label class="mb-1 block text-zinc-400">
                                "Riot Developer API Anahtarı (RGAPI-..., yalnızca yerel cihazda saklanır)"
                            </label>
                            <input
                                type="password"
                                prop:value=move || riot_settings.with(|s| s.api_key.clone())
                                on:input=move |ev| {
                                    let value = event_target_value(&ev);
                                    change_riot(&|s| s.api_key = value.clone());
                                }
                                placeholder="RGAPI-xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx"
                                class="w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-2 text-zinc-100 outline-none focus:border-amber-500"
                            />
                        </div>
                    </div>

                    // Optional LLM Section
                    <div class="space-y-3 text-xs">
                        <div class="font-semibold tracking-wider text-zinc-300 uppercase">"Opsiyonel AI Taktik Yorumu"</div>

                        <label class="flex items-center justify-between rounded-lg border border-zinc-800 bg-zinc-950/60 px-3 py-2.5">
                            <span class="font-medium text-zinc-200">"LLM Strateji Yorumu Aktif"</span>
                            <input
                                type="checkbox"
                                prop:checked=move || llm_settings.with(|s| s.enabled)
                                on:change=move |ev| {
                                    let checked = event_target_checked(&ev);
                                    change_llm(&|s| s.enabled = checked);
                                }
                                class="h-4 w-4 accent-amber-500"
                            />
                        </label>

                        <div>
                            <label class="mb-1 block text-zinc-400">"Sağlayıcı"</label>
                            <select
                                on:change=move |ev| {
                                    let value = event_target_value(&ev);
                                    change_llm(
                                        &|s| {
                                            s.provider = value.clone();
                                            s.model = default_model(&value).into();
                                        },
                                    );
                                }
                                class="w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-2 text-zinc-100 outline-none focus:border-amber-500"
                            >
                                {PROVIDERS
                                    .into_iter()
                                    .map(|(value, label)| {
                                        view! {
                                            <option value=value prop:selected=move || provider.with(|p| p == value)>
                                                {label}
                                            </option>
                                        }
                                    })
                                    .collect_view()}
                            </select>
                        </div>

                        <div>
                            <label class="mb-1 block text-zinc-400">"Model"</label>
                            {move || {
                                if is_agy.get() {
                                    view! {
                                        <select
                                            on:change=move |ev| {
                                                let value = event_target_value(&ev);
                                                change_llm(&|s| s.model = value.clone());
                                            }
                                            class="w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-2 text-zinc-100 outline-none focus:border-amber-500"
                                        >
                                            <KeyedFor
                                                each=move || agy_models.get().into_iter().enumerate()
                                                key=Clone::clone
                                                let:entry
                                            >
                                                {
                                                    let name = entry.1;
                                                    let value = name.clone();
                                                    let label = name.clone();
                                                    view! {
                                                        <option
                                                            value=value
                                                            prop:selected=move || llm_settings.with(|s| s.model == name)
                                                        >
                                                            {label}
                                                        </option>
                                                    }
                                                }
                                            </KeyedFor>
                                        </select>
                                    }
                                        .into_any()
                                } else {
                                    view! {
                                        <input
                                            type="text"
                                            prop:value=model
                                            on:input=move |ev| {
                                                let value = event_target_value(&ev);
                                                change_llm(&|s| s.model = value.clone());
                                            }
                                            placeholder=move || {
                                                provider
                                                    .with(|p| match p.as_str() {
                                                        "gemini" => "gemini-2.5-flash",
                                                        "ollama" => "llama3.1",
                                                        _ => "gpt-4o-mini",
                                                    })
                                            }
                                            class="w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-2 text-zinc-100 outline-none focus:border-amber-500"
                                        />
                                    }
                                        .into_any()
                                }
                            }}
                        </div>

                        {move || {
                            needs_key
                                .get()
                                .then(|| {
                                    view! {
                                        <div>
                                            <label class="mb-1 block text-zinc-400">
                                                "LLM API Anahtarı (Yalnızca yerel cihazda saklanır)"
                                            </label>
                                            <input
                                                type="password"
                                                prop:value=move || llm_settings.with(|s| s.api_key.clone())
                                                on:input=move |ev| {
                                                    let value = event_target_value(&ev);
                                                    change_llm(&|s| s.api_key = value.clone());
                                                }
                                                placeholder="API key..."
                                                class="w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-2 text-zinc-100 outline-none focus:border-amber-500"
                                            />
                                        </div>
                                    }
                                })
                        }}

                        {move || {
                            needs_url
                                .get()
                                .then(|| {
                                    view! {
                                        <div>
                                            <label class="mb-1 block text-zinc-400">"Özel Base URL (Opsiyonel)"</label>
                                            <input
                                                type="text"
                                                prop:value=move || llm_settings.with(|s| s.base_url.clone())
                                                on:input=move |ev| {
                                                    let value = event_target_value(&ev);
                                                    change_llm(&|s| s.base_url = value.clone());
                                                }
                                                placeholder=move || {
                                                    if provider.with(|p| p == "ollama") {
                                                        "http://localhost:11434/v1"
                                                    } else {
                                                        "https://api.openai.com/v1"
                                                    }
                                                }
                                                class="w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-2 text-zinc-100 outline-none focus:border-amber-500"
                                            />
                                        </div>
                                    }
                                })
                        }}
                    </div>

                    <div class="mt-5 flex justify-end">
                        <button
                            type="button"
                            on:click=move |_| on_close.run(())
                            class="rounded-lg bg-amber-500 px-4 py-2 text-xs font-bold text-zinc-950 hover:bg-amber-400"
                        >
                            "Kaydet ve Kapat"
                        </button>
                    </div>
                </div>
            </div>
        }
    };

    move || open.get().then(modal)
}
