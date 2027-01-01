//! `src/components/CardBadges.tsx`: oyundaki kartların hemen üstüne oturan şerit; tıklamalar oyuna geçer.
use super::grades::grade_style;
use blz_core::js::num;
use blz_core::types::{AugmentRecommendation, OcrCardDetection};
use leptos::prelude::*;

/// Komşu kart mesafesi; rozetler birbirinin üstüne taşmasın.
fn badge_width(cards: &[OcrCardDetection]) -> f64 {
    if cards.len() < 2 {
        return 21.0;
    }
    cards
        .windows(2)
        .map(|w| w[1].center_x - w[0].center_x)
        .fold(f64::INFINITY, f64::min)
        * 94.0
}

fn badge(card: &OcrCardDetection, cards: &[OcrCardDetection], recommendations: &[AugmentRecommendation]) -> impl IntoView {
    let rec = recommendations.iter().find(|r| Some(r.augment.id) == card.matched_id);
    let content = match rec {
        Some(rec) => {
            let best = rec.score > 0.0 && recommendations.first().is_some_and(|first| first.score == rec.score);
            let rank = if rec.score > 0.0 {
                format!("#{}", 1 + recommendations.iter().filter(|r| r.score > rec.score).count())
            } else {
                "—".into()
            };
            let size = if cards.len() == 4 { "gap-1 px-1 py-1" } else { "gap-2.5 px-3 py-2" };
            let border = if best { "border-amber-400" } else { "border-zinc-700" };
            let name_color = if best { "text-amber-200" } else { "text-zinc-200" };
            view! {
                <div class=format!("flex max-w-full items-center rounded-lg border bg-zinc-950/95 {size} {border}")>
                    <span class=format!("shrink-0 rounded border px-2 py-0.5 text-lg font-bold {}", grade_style(&rec.grade))>
                        {num(rec.score)}
                    </span>
                    <div class="min-w-0">
                        <div class=format!("text-[clamp(11px,1vw,14px)] leading-tight font-semibold [overflow-wrap:anywhere] {name_color}")>
                            {rank} " · " {rec.augment.name_tr.clone()}
                        </div>
                    </div>
                </div>
            }
            .into_any()
        }
        None => view! {
            <div class="rounded-lg border border-zinc-700 bg-zinc-950/95 px-3 py-1.5 text-xs text-zinc-300">"Kart okunamadı"</div>
        }
        .into_any(),
    };
    view! {
        <div
            style=format!("left: {}%; width: {}%", num(card.center_x * 100.0), num(badge_width(cards)))
            class="absolute bottom-1 flex -translate-x-1/2 justify-center"
        >
            {content}
        </div>
    }
}

#[component]
pub fn CardBadges(
    #[prop(into)] cards: Signal<Vec<OcrCardDetection>>,
    #[prop(into)] recommendations: Signal<Vec<AugmentRecommendation>>,
) -> impl IntoView {
    view! {
        <div class="relative h-full w-full overflow-hidden">
            {move || {
                cards.with(|cards| {
                    recommendations.with(|recs| cards.iter().map(|card| badge(card, cards, recs)).collect_view())
                })
            }}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn badge_width_follows_the_closest_neighbours() {
        let card = |center_x| OcrCardDetection {
            center_x,
            ..Default::default()
        };
        assert_eq!(badge_width(&[card(0.5)]), 21.0);
        assert_eq!(badge_width(&[card(0.25), card(0.5), card(0.875)]), 23.5);
    }
}
