//! Bileşenler SSR ile HTML'e çevrilir.
//! HUD (`OverlayView`) burada çizilemez: gövdesi tarayıcının `window` nesnesini ister.
use blz_core::data::augments::augment_catalog;
use blz_core::types::{AugmentRecommendation, OcrCardDetection};
use blz_ui::components::augment_advisor::AugmentAdvisor;
use blz_ui::components::card_badges::CardBadges;
use leptos::prelude::*;

fn recommendation(index: usize, score: f64, grade: &str, reasons: &[&str]) -> AugmentRecommendation {
    AugmentRecommendation {
        evidence: None,
        augment: augment_catalog()[index].clone(),
        score,
        grade: grade.into(),
        reasons: reasons.iter().map(|r| r.to_string()).collect(),
        versus: None,
        spell_warning: None,
        reroll_hint: None,
        resolved_slot: None,
    }
}

fn card(index: usize, center_x: f64) -> OcrCardDetection {
    let augment = &augment_catalog()[index];
    OcrCardDetection {
        slot_index: index as i64,
        matched_id: Some(augment.id),
        matched_name: Some(augment.name_tr.clone()),
        confidence: 1.0,
        center_x,
        title_y: 0.4,
        ..Default::default()
    }
}

fn render<V: IntoView>(view: impl FnOnce() -> V) -> String {
    // Bileşen etkileri kuyruğa alınır, hiç çalıştırılmaz.
    let _ = any_spawner::Executor::init_futures_executor();
    let owner = Owner::new();
    owner.with(|| view().into_view().to_html())
}

/// Yorum düğümleri metni bölmesin.
fn text(html: String) -> String {
    html.replace("<!>", "")
}

#[test]
fn shares_first_place_ignores_unmatched_ocr_and_never_highlights_a_zero() {
    let cards: Vec<_> = (0..4).map(|i| card(i, 0.2 * (i as f64 + 1.0))).collect();
    let strip = |score: f64| {
        let recommendations: Vec<_> = (0..3)
            .map(|i| recommendation(i, if i == 2 { 0.0 } else { score }, "C", &[]))
            .collect();
        let cards = cards.clone();
        text(render(move || {
            let cards = Signal::stored(cards);
            let recommendations = Signal::stored(recommendations);
            view! { <CardBadges cards=cards recommendations=recommendations /> }
        }))
    };
    assert_eq!(strip(80.0).matches("#1 ·").count(), 2);
    assert!(!strip(0.0).contains("border-amber-400"));
    assert!(!strip(0.0).contains("#1 ·"));
}

#[test]
fn renders_the_numeric_score_and_preserves_long_details() {
    let augment = augment_catalog()[0].clone();
    let recommendations = vec![recommendation(0, 59.0, "B", &["Özet", "A", "B", "C", "Son hesap satırı"])];
    let strip = {
        let recommendations = recommendations.clone();
        text(render(move || {
            let cards = Signal::stored(vec![card(0, 0.5)]);
            let recommendations = Signal::stored(recommendations);
            view! { <CardBadges cards=cards recommendations=recommendations /> }
        }))
    };
    let main = text(render(move || {
        view! {
            <AugmentAdvisor
                card_count=Signal::stored(3_usize)
                on_resize_offer=Callback::new(|_| {})
                catalog=Signal::stored(vec![augment.clone()])
                offered_ids=Signal::stored(vec![augment.id])
                picked_augments=Signal::stored(Vec::new())
                recommendations=Signal::stored(recommendations)
                scanning=Signal::stored(false)
                auto_scan=Signal::stored(false)
                last_scan=Signal::stored(None::<blz_core::types::OcrScanResult>)
                scan_error=Signal::stored(None::<String>)
                on_scan_now=Callback::new(|()| {})
                on_toggle_auto_scan=Callback::new(|()| {})
                on_set_offered_slot=Callback::new(|_| {})
                on_pick_augment=Callback::new(|_| {})
                on_remove_picked=Callback::new(|_| {})
            />
        }
    }));
    assert!(main.contains("Son hesap satırı"), "{main}");
    for html in [&strip, &main] {
        assert!(html.contains(">59<"), "{html}");
    }
}
