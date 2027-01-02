use crate::hooks;
use crate::icons::Bot;
use crate::keyed_for::KeyedFor;
use crate::usage::usage;
use blz_core::engine::coach::CoachAdvice;
use blz_core::engine::coach_chat::{CoachShortcut, Topic, TopicKind, Turn};
use blz_core::js::num;
use leptos::html;
use leptos::prelude::*;

fn verdict(agrees: bool) -> impl IntoView {
    let class = if agrees {
        "rounded border px-1.5 py-0.5 text-[10px] font-semibold border-zinc-700 bg-zinc-800 text-zinc-400"
    } else {
        "rounded border px-1.5 py-0.5 text-[10px] font-semibold border-sky-500/40 bg-sky-500/15 text-sky-300"
    };
    view! { <span class=class>{if agrees { "motorla aynı" } else { "motordan farklı" }}</span> }
}

fn kind_text(kind: TopicKind) -> &'static str {
    match kind {
        TopicKind::Item => "Eşya",
        TopicKind::Augment => "Eklenti",
    }
}

/// Aksanları ve boşlukları atılmış arama metni (`Topic::terms` ile aynı biçim).
fn fold_query(search: &str) -> String {
    let decomposed = String::from(js_sys::JsString::from(search.to_lowercase().as_str()).normalize("NFD"));
    fold_decomposed(&decomposed)
}

fn fold_decomposed(text: &str) -> String {
    // Birleşen aksan işaretleri (U+0300–U+036F) bu süzgeçte zaten düşer.
    text.chars()
        .map(|c| if c == 'ı' { 'i' } else { c })
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        .collect()
}

/// Seçilen konuyu taslağın sonuna ekler; en çok 500 UTF-16 birimi.
fn append_topic(draft: &str, name: &str) -> String {
    let text = format!("{} {name} ", draft.trim());
    let mut units = 0;
    text.trim_start()
        .chars()
        .take_while(|c| {
            units += c.len_utf16();
            units <= 500
        })
        .collect()
}

fn advice_view(advice: CoachAdvice) -> impl IntoView {
    let card = advice.card.map(|card| {
        view! {
            <div>
                <div class="flex flex-wrap items-center gap-2">
                    <span class="text-zinc-500">"Kart:"</span>
                    <strong class="text-amber-200">{card.rec.augment.name_tr}</strong>
                    {verdict(card.agrees)}
                </div>
                <p class="text-zinc-400">{card.why}</p>
            </div>
        }
    });
    let buys = (!advice.buys.is_empty()).then(|| {
        let rows = advice
            .buys
            .into_iter()
            .enumerate()
            .map(|(i, buy)| {
                view! {
                    <li>
                        <div class="flex flex-wrap items-center gap-2">
                            <span class="text-zinc-500">{i + 1} ". alım:"</span>
                            <strong class="text-zinc-100">{buy.rec.name_tr}</strong>
                            <span class="font-mono text-[11px] text-zinc-500">{num(buy.rec.remaining_cost)} "g"</span>
                            {verdict(buy.agrees)}
                        </div>
                        <p class="text-zinc-400">{buy.why}</p>
                    </li>
                }
            })
            .collect_view();
        view! { <ol class="space-y-1.5">{rows}</ol> }
    });
    let play = (!advice.play.is_empty()).then(|| {
        view! {
            <p>
                <span class="font-semibold text-emerald-300">"Nasıl oyna: "</span>
                {advice.play}
            </p>
        }
    });
    let danger = (!advice.danger.is_empty()).then(|| {
        view! {
            <p>
                <span class="font-semibold text-red-300">"Dikkat: "</span>
                {advice.danger}
            </p>
        }
    });
    let dropped = (advice.dropped > 0).then(|| {
        view! {
            <p class="text-[11px] text-zinc-500">
                "Maçta olmayan bir eşya ya da şampiyondan söz eden " {advice.dropped} " cümle çıkarıldı."
            </p>
        }
    });
    view! { <div class="mt-3 space-y-3 text-xs leading-relaxed text-zinc-300">{card} {buys} {play} {danger} {dropped}</div> }
}

/// `on_ask` boş dizgiyle "durum değerlendirmesi" ister. Maç değişince yeniden kurulur.
#[component]
pub fn CoachPanel(
    #[prop(into)] provider: Signal<String>,
    #[prop(into)] source: Signal<String>,
    #[prop(into)] enabled: Signal<bool>,
    #[prop(into)] has_match: Signal<bool>,
    #[prop(into)] loading: Signal<bool>,
    #[prop(into)] advice: Signal<Option<CoachAdvice>>,
    #[prop(into)] error: Signal<String>,
    #[prop(into)] instant: Signal<String>,
    #[prop(into)] topics: Signal<Vec<Topic>>,
    #[prop(into)] history: Signal<Vec<Turn>>,
    #[prop(into)] pending: Signal<String>,
    #[prop(into)] can_compare: Signal<bool>,
    #[prop(into)] current_context_key: Signal<String>,
    #[prop(into)] missing_enemies: Signal<bool>,
    on_ask: Callback<String>,
    on_shortcut: Callback<CoachShortcut>,
    on_clear: Callback<()>,
    on_open_settings: Callback<()>,
) -> impl IntoView {
    let draft = RwSignal::new(String::new());
    let search = RwSignal::new(String::new());
    // Sayaç ya da sınır değişince yeniden okunur.
    let rerender = RwSignal::new(0_u32);
    hooks::window_listener("blz-usage", move |_| rerender.update(|n| *n += 1));
    let provider = Memo::new(move |_| provider.get());
    let counter = Memo::new(move |_| {
        rerender.track();
        loading.track();
        provider.with(|p| usage(p))
    });

    let input = NodeRef::<html::Textarea>::new();
    let log = NodeRef::<html::Div>::new();
    let focus_input = move || {
        if let Some(input) = input.get_untracked() {
            let _ = input.focus();
        }
    };
    Effect::new(move |_| {
        history.track();
        pending.track();
        let Some(element) = log.get() else { return };
        // Yeni satırlar çizildikten sonra en alta kaydır.
        request_animation_frame(move || element.set_scroll_top(element.scroll_height()));
    });

    let has_history = Memo::new(move |_| history.with(|h| !h.is_empty()));
    let has_pending = Memo::new(move |_| pending.with(|p| !p.is_empty()));
    let has_log = Memo::new(move |_| has_history.get() || has_pending.get());
    let can_ask = Memo::new(move |_| enabled.get() && has_match.get());
    let query = Memo::new(move |_| search.with(|s| fold_query(s)));
    let matches = Memo::new(move |_| {
        query.with(|query| {
            if query.is_empty() {
                return Vec::new();
            }
            topics.with(|topics| {
                topics
                    .iter()
                    .filter(|t| t.terms.iter().any(|term| term.contains(query.as_str())))
                    .take(8)
                    .cloned()
                    .collect::<Vec<_>>()
            })
        })
    });
    let send = move || {
        let text = draft.with_untracked(|d| d.trim().to_string());
        if text.is_empty() || loading.get_untracked() || !enabled.get_untracked() || !has_match.get_untracked() {
            return;
        }
        on_ask.run(text);
        draft.set(String::new());
    };

    let topic_button = move |topic: Topic| {
        let name = topic.name.clone();
        view! {
            <button
                class="rounded bg-zinc-800 px-2 py-1 hover:bg-zinc-700"
                on:click=move |_| {
                    draft.update(|d| *d = append_topic(d, &name));
                    search.set(String::new());
                    focus_input();
                }
            >
                {kind_text(topic.kind)}
                " · "
                {topic.name}
            </button>
        }
    };

    view! {
        <div class="rounded-xl border border-zinc-800 bg-zinc-900/80 p-4">
            <div class="flex items-center justify-between gap-2">
                <div class="flex items-center gap-2 text-xs font-semibold tracking-wider text-zinc-300">
                    <Bot class="h-4 w-4 text-amber-400" />
                    <span>"KOÇA SOR (" {move || source.get()} ")"</span>
                </div>
                <button type="button" disabled=move || loading.get() || !can_ask.get() || !can_compare.get()
                    on:click=move |_| on_shortcut.run(CoachShortcut::Augment)
                    class="rounded-lg border border-amber-400/40 px-3 py-1 text-xs text-amber-200 disabled:opacity-50">"Augment"</button>
                <button type="button" disabled=move || loading.get() || !can_ask.get()
                    on:click=move |_| on_shortcut.run(CoachShortcut::Item)
                    class="rounded-lg border border-amber-400/40 px-3 py-1 text-xs text-amber-200 disabled:opacity-50">"Eşya"</button>
                <button
                    type="button"
                    on:click=move |_| {
                        if enabled.get_untracked() { on_ask.run(String::new()) } else { on_open_settings.run(()) }
                    }
                    disabled=move || loading.get() || (enabled.get() && !has_match.get())
                    class="rounded-lg border border-zinc-700 bg-zinc-800 px-3 py-1 text-xs font-medium text-zinc-200 hover:border-amber-400 hover:text-amber-300 disabled:opacity-50"
                >
                    {move || {
                        if loading.get() { "Düşünüyor..." } else if enabled.get() { "Genel öneri" } else { "LLM Ayarla" }
                    }}
                </button>
            </div>

            {move || (enabled.get() && has_match.get() && !can_compare.get()).then(|| view! { <p class="mt-2 text-xs text-zinc-400">"Augment için 3 veya 4 farklı kartın tamamını okut veya seç."</p> })}
            {move || missing_enemies.get().then(|| view! { <p class="mt-2 text-xs text-amber-300">"Rakip verisi yok. Koç şampiyonuna, eşyalarına ve eklentilerine göre yanıt verecek."</p> })}
            <details class="mt-2 text-xs text-zinc-400">
                <summary class="cursor-pointer">
                    "Bugün · " {move || provider.get()} " · "
                    {move || counter.with(|c| format!("{} istek", num(c.requests)))}
                </summary>
                <p>
                    {move || {
                        counter
                            .with(|c| {
                                format!(
                                    "Sağlayıcının bildirdiği token · {} toplam · {} giriş · {} çıkış · {} düşünme",
                                    num(c.total),
                                    num(c.input),
                                    num(c.output),
                                    num(c.thinking),
                                )
                            })
                    }}
                </p>
                {move || {
                    counter
                        .with(|c| {
                            (c.unknown != 0.0 && !c.unknown.is_nan())
                                .then(|| {
                                    let text = format!(
                                        "{} istekte kullanım bilinmiyor. Yaklaşık giriş {} token (4 karakter/token tahmini).",
                                        num(c.unknown),
                                        num(c.estimated_input),
                                    );
                                    view! { <p>{text}</p> }
                                })
                        })
                }}
                <p>"Yerel sayaç başarısız denemeleri de sayar. Hesabın kalan kotasını göstermez."</p>
            </details>
            {move || {
                has_log
                    .get()
                    .then(|| {
                        view! {
                            <div
                                node_ref=log
                                role="log"
                                aria-label="Koç sohbeti"
                                class="mt-3 max-h-64 space-y-3 overflow-y-auto text-sm leading-relaxed [overflow-wrap:anywhere]"
                            >
                                {move || {
                                    history
                                        .get()
                                        .into_iter()
                                        .map(|turn| {
                                            view! {
                                                <div>
                                                    {turn.context_key.as_ref().is_some_and(|k| *k != current_context_key.get()).then(|| view! { <p class="text-xs text-amber-300">"Geçmiş durum · eşya veya seçenekler değişti"</p> })}
                                                    <p class="ml-6 rounded-lg bg-sky-950/70 px-3 py-2 text-sky-100">{turn.question}</p>
                                                    <p class="mt-1.5 whitespace-pre-line text-zinc-200">{turn.answer}</p>
                                                </div>
                                            }
                                        })
                                        .collect_view()
                                }}
                                {move || {
                                    has_pending
                                        .get()
                                        .then(|| {
                                            view! {
                                                <p class="ml-6 rounded-lg bg-sky-950/70 px-3 py-2 text-sky-100">{move || pending.get()}</p>
                                            }
                                        })
                                }}
                            </div>
                            <div class="mt-1 flex justify-end gap-3 text-xs text-zinc-400">
                                {move || {
                                    (!loading.get() && has_pending.get())
                                        .then(|| {
                                            view! {
                                                <button on:click=move |_| {
                                                    draft.set(pending.get_untracked());
                                                    focus_input();
                                                }>"Soruyu düzenle"</button>
                                            }
                                        })
                                }}
                                <button disabled=move || loading.get() on:click=move |_| on_clear.run(())>
                                    "Sohbeti temizle"
                                </button>
                            </div>
                        }
                    })
            }}
            {move || {
                can_ask
                    .get()
                    .then(|| {
                        view! {
                            <div class="mt-3 space-y-2">
                                <details class="text-xs text-zinc-300">
                                    <summary class="cursor-pointer text-teal-300">"Eşya veya eklenti ekle"</summary>
                                    <input
                                        type="search"
                                        aria-label="Eşya veya eklenti ara"
                                        placeholder="Türkçe veya İngilizce ara"
                                        prop:value=move || search.get()
                                        on:input=move |e| search.set(event_target_value(&e))
                                        class="my-2 w-full rounded bg-zinc-950 p-2"
                                    />
                                    <div class="flex flex-wrap gap-1">
                                        <KeyedFor
                                            each=move || matches.get()
                                            key=|t| (kind_text(t.kind), t.id, t.name.clone())
                                            children=topic_button
                                        />
                                        {move || {
                                            (query.with(|q| !q.is_empty()) && matches.with(Vec::is_empty))
                                                .then(|| view! { <span>"Bu modda eşleşme yok."</span> })
                                        }}
                                    </div>
                                </details>
                                <textarea
                                    node_ref=input
                                    rows="2"
                                    maxlength="500"
                                    prop:value=move || draft.get()
                                    aria-label="Koça sor"
                                    on:input=move |e| draft.set(event_target_value(&e))
                                    on:keydown=move |e| {
                                        if e.key() == "Enter" && !e.shift_key() && !e.is_composing() {
                                            e.prevent_default();
                                            send();
                                        }
                                    }
                                    placeholder="Çelikyürek bu maçta iş yapar mı? Evreka mı, Mücevherli Eldiven mi?"
                                    class="w-full resize-y rounded-lg border border-zinc-700 bg-zinc-950 p-2 text-sm text-zinc-100 focus:border-teal-400"
                                ></textarea>
                                <div class="flex items-center justify-between gap-2">
                                    <span class="text-[11px] text-zinc-400">
                                        {move || {
                                            if loading.get() && has_pending.get() {
                                                "Koç sorunu değerlendiriyor…"
                                            } else {
                                                "Enter ile gönder · Shift+Enter ile yeni satır"
                                            }
                                        }}
                                    </span>
                                    <button
                                        on:click=move |_| send()
                                        disabled=move || loading.get() || draft.with(|d| d.trim().is_empty())
                                        class="shrink-0 rounded-lg bg-teal-300 px-3 py-1.5 text-xs font-semibold text-zinc-950 disabled:opacity-40"
                                    >
                                        "Koça sor"
                                    </button>
                                </div>
                            </div>
                        }
                    })
            }}
            {move || {
                let text = instant.get();
                (!text.is_empty()).then(|| view! { <p class="mt-2 text-xs text-emerald-300">"Güncel yerel öneri · " {text}</p> })
            }}
            {move || {
                let text = error.get();
                (!text.is_empty()).then(|| view! { <p class="mt-2 text-xs leading-relaxed text-amber-300">{text}</p> })
            }}

            {move || {
                match advice.get() {
                    Some(advice) => Some(advice_view(advice).into_any()),
                    None => {
                        let quiet = error.with(String::is_empty) && !has_history.get() && !has_pending.get();
                        quiet
                            .then(|| {
                                view! {
                                    <p class="mt-2 text-xs leading-relaxed text-zinc-400">
                                        {move || {
                                            if !has_match.get() {
                                                "Maç başlayınca sorabilirsin."
                                            } else if loading.get() {
                                                "Eşya ve eklenti etkilerini rakiplerle karşılaştırıyor. AGY ile yarım dakikayı bulabilir."
                                            } else {
                                                "Sorunla birlikte maç bilgileri seçili modele gider. Takip sorularında son üç konuşma kullanılır."
                                            }
                                        }}
                                    </p>
                                }
                                    .into_any()
                            })
                    }
                }
            }}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_keeps_ascii_letters_and_digits() {
        assert_eq!(fold_decomposed("c\u{327}elik yu\u{308}rek ı 3!"), "celikyureki3");
    }

    #[test]
    fn picked_topic_is_appended_within_the_limit() {
        assert_eq!(append_topic("  ", "Evreka"), "Evreka ");
        assert_eq!(append_topic("Nasıl ", "Evreka"), "Nasıl Evreka ");
        assert_eq!(append_topic(&"ş".repeat(499), "Evreka").chars().count(), 500);
    }
}
