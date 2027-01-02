//! Koç, soru-cevap ve tekrar alanı: kaydedilmiş çıktılar ve davranış beklentileri.
mod common;

use blz_core::data::augments::{augment_catalog, catalog_for_mode};
use blz_core::data::items::{find_item, ItemKind};
use blz_core::data::mock::mock_scenarios;
use blz_core::data::opgg::OpggData;
use blz_core::engine::augments::recommend_augments;
use blz_core::engine::build_profile::build_profile;
use blz_core::engine::build_styles::BuildStyle;
use blz_core::engine::coach::*;
use blz_core::engine::coach_chat::*;
use blz_core::engine::compare::{benchmark, Benchmark};
use blz_core::engine::items::{alternative_items, recommend_situational_items};
use blz_core::engine::learning::{train_model, MatchRecord};
use blz_core::engine::live_v5::BoundSlots;
use blz_core::engine::replay::*;
use blz_core::engine::simulation::start_simulation;
use blz_core::engine::threats::analyze_enemy_threats;
use blz_core::engine::usage::count_tokens;
use blz_core::types::*;
use common::{compare, finish, golden};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

// ------------------------------------------------------------- Kayıtlı çıktılar

fn from<T: serde::de::DeserializeOwned>(v: &Value) -> T {
    serde_json::from_value(v.clone()).unwrap()
}

struct Case {
    snapshot: LiveGameSnapshot,
    deck: Vec<AugmentCatalogEntry>,
    picked: Vec<AugmentCatalogEntry>,
    offers: Vec<i64>,
    slots: BoundSlots,
    opgg: Option<OpggData>,
    focus: Vec<String>,
}

fn load(input: &Value) -> Case {
    let mut snapshot: LiveGameSnapshot = from(&input["snapshot"]);
    if !input["learned"].is_null() {
        let matches: Vec<MatchRecord> = from(&input["learned"]["matches"]);
        let tracked: HashSet<String> = from(&input["learned"]["tracked"]);
        snapshot.learned = Some(train_model(&matches, &tracked));
    }
    let deck = catalog_for_mode(augment_catalog(), snapshot.game_mode);
    let by: HashMap<i64, &AugmentCatalogEntry> = deck.iter().map(|a| (a.id, a)).collect();
    let picked = from::<Vec<i64>>(&input["picked"])
        .iter()
        .filter_map(|id| by.get(id).map(|a| (*a).clone()))
        .collect();
    Case {
        snapshot,
        picked,
        offers: from(&input["offers"]),
        slots: from(&input["slots"]),
        opgg: from(&input["opgg"]),
        focus: from(&input["focus"]),
        deck,
    }
}

/// Kaydedilen canlı öneriler (eklenti yalnız id ve descTr taşır) tam kayda çevrilir.
fn recorded_cards(want: &Value, deck: &[AugmentCatalogEntry]) -> Vec<AugmentRecommendation> {
    want.as_array()
        .unwrap()
        .iter()
        .map(|row| {
            let id = row["augment"]["id"].as_i64().unwrap();
            let mut augment = deck.iter().find(|a| a.id == id).unwrap().clone();
            augment.desc_tr = from(&row["augment"]["descTr"]);
            let mut row = row.clone();
            row["augment"] = serde_json::to_value(augment).unwrap();
            from(&row)
        })
        .collect()
}

#[test]
fn golden_coach_and_tick() {
    let cases = golden("cases");
    let cases = cases.as_array().unwrap();
    let mut out = Vec::new();
    let mut coached = 0;
    for (i, case) in cases.iter().enumerate() {
        let want = &case["out"];
        let c = load(&case["input"]);
        let (s, picked, opgg) = (&c.snapshot, &c.picked, c.opgg.as_ref());
        let path = |name: &str| format!("case{i}.{name}");
        let t = analyze_enemy_threats(s, &c.focus);
        let build = build_profile(s, picked, &t);
        let items = recommend_situational_items(s, picked, &t, opgg);
        let live = recorded_cards(&want["live"], &c.deck);

        if !want["coach"].is_null() {
            coached += 1;
            let request = build_coach_request(s, picked, &items, &live, &t, &build, &c.focus, opgg, load_abilities());
            compare(&path("coach.facts"), &want["coach"]["facts"], &request.facts, &mut out);
            compare(&path("coach.prompt"), &want["coach"]["prompt"], &request.prompt, &mut out);
            let cards: serde_json::Map<String, Value> = request.cards.iter().map(|(k, v)| (k.clone(), json!(v.augment.id))).collect();
            compare(&path("coach.cards"), &want["coach"]["cards"], &cards, &mut out);
            let ids: serde_json::Map<String, Value> = request.items.iter().map(|(k, v)| (k.clone(), json!(v.item_id))).collect();
            compare(&path("coach.items"), &want["coach"]["items"], &ids, &mut out);
        }

        let q = want["question"]["q"].as_str().unwrap();
        let topics = coach_topics(s.game_mode, &c.deck);
        let matched: Vec<Value> = matched_topics(&topics, q).iter().map(|t| json!([t.kind, t.id])).collect();
        compare(&path("question.matched"), &want["question"]["matched"], &matched, &mut out);

        let tick = freeze_decision(s, picked, &c.offers, &c.slots, &c.focus, &items, &live, opgg);
        let mut got = serde_json::to_value(&tick).unwrap();
        got["picked"] = json!(tick.picked.iter().map(|a| a.id).collect::<Vec<_>>());
        compare(&path("tick"), &want["tick"], &got, &mut out);
    }
    assert!(coached > 20);
    finish(out);
}

/// Canlı öneri motorunu kullanan alanlar: soru metni ve tekrar.
#[test]
fn golden_question_prompt_and_replay() {
    let cases = golden("cases");
    let mut out = Vec::new();
    let mut prompts = 0;
    for (i, case) in cases.as_array().unwrap().iter().enumerate() {
        let want = &case["out"];
        let c = load(&case["input"]);
        let (s, picked, opgg) = (&c.snapshot, &c.picked, c.opgg.as_ref());
        let path = |name: &str| format!("case{i}.{name}");
        let t = analyze_enemy_threats(s, &c.focus);

        if let Some(prompt) = want["question"]["prompt"].as_str() {
            prompts += 1;
            let history = [Turn {
                question: "Ne almalıyım?".into(),
                answer: "Bekle.".into(),
                second: None,
                context_key: None,
            }];
            let topics = coach_topics(s.game_mode, &c.deck);
            let q = want["question"]["q"].as_str().unwrap();
            let got = question_prompt(
                q,
                &history,
                &topics,
                s,
                picked,
                &c.offers,
                &c.deck,
                &t,
                &c.slots,
                load_abilities(),
                &c.focus,
            );
            compare(&path("question.prompt"), &json!(prompt), &got, &mut out);
        }

        let items = recommend_situational_items(s, picked, &t, opgg);
        let live = recorded_cards(&want["live"], &c.deck);
        let tick = freeze_decision(s, picked, &c.offers, &c.slots, &c.focus, &items, &live, opgg);
        compare(&path("replay"), &want["replay"], &replay(&tick, opgg), &mut out);
    }
    assert!(prompts > 20);
    finish(out);
}

// ------------------------------------------------------------- coachChat

fn chat() -> (&'static LiveGameSnapshot, Vec<AugmentCatalogEntry>, Vec<Topic>) {
    let s = &mock_scenarios()[1].snapshot;
    let catalog = catalog_for_mode(augment_catalog(), s.game_mode);
    let topics = coach_topics(s.game_mode, &catalog);
    (s, catalog, topics)
}

fn reply(raw: &str, mode: GameMode, alternative: Option<i64>) -> String {
    parse_question_reply(raw, mode, alternative, &[]).unwrap()
}

#[test]
fn removed_item_is_replaced_in_aram() {
    use blz_core::data::items::can_recommend_item;
    for mode in [GameMode::Aram, GameMode::AramMayhem] {
        for answer in [
            "Fırsat al.",
            "**Fırsat**’ı öneririm.",
            "Önce Opportunity.",
            "İlk eşyan Firsat olsun.",
            "Youmuu → Fırsat → Serylda",
        ] {
            assert_eq!(
                reply(&json!({ "cevap": answer }).to_string(), mode, Some(3071)),
                "Fırsat ARAM mağazasında yok. Bu maç için sıradaki büyük eşya önerim Kara Balta."
            );
        }
        assert_eq!(reply("Fırsat bulunca gir.", mode, None), "Fırsat bulunca gir.");
        assert_eq!(reply("Fırsat al.", mode, Some(226701)), "Fırsat ARAM mağazasında yok.");
        assert!(!can_recommend_item(6701, mode));
        assert!(!can_recommend_item(226701, mode));
    }
    assert!(can_recommend_item(226701, GameMode::Arena));
    assert_eq!(reply("Fırsat al.", GameMode::Arena, None), "Fırsat al.");
}

#[test]
fn resolves_turkish_and_english_comparisons() {
    let (_, _, topics) = chat();
    let ids = |q: &str| matched_topics(&topics, q).iter().map(|t| t.id).collect::<Vec<_>>();
    assert_eq!(ids("Çelik Yürek mi Liandry mi?"), [3084, 6653]);
    assert_eq!(ids("Heartsteel"), [3084]);
    assert_eq!(ids("Luden mi Morello mu"), [6655, 3165]);
    assert_eq!(ids("Evreka mı Mücevherli Eldiven mi?"), [1030, 1048]);
}

#[test]
fn shortcuts_use_current_offer_and_inventory_without_inventing_opponents() {
    let mut s = start_simulation(GameMode::AramMayhem, "Jhin", &[]);
    s.skipped_buys.insert(3508, 2);
    let deck = catalog_for_mode(augment_catalog(), s.game_mode);
    let topics = coach_topics(s.game_mode, &deck);
    let threats = analyze_enemy_threats(&s, &[]);
    let items = recommend_situational_items(&s, &[], &threats, None);
    let history = [Turn {
        question: "Evreka mı?".into(),
        answer: "Duruma bağlı.".into(),
        second: None,
        context_key: None,
    }];
    let facts = |shortcut, offers: &[i64]| {
        let prompt = question_prompt_with_options(
            "",
            &history,
            &topics,
            &s,
            &[],
            offers,
            &deck,
            &threats,
            &BoundSlots::new(),
            &AbilityBook::new(),
            &[],
            &items,
            Some(shortcut),
        );
        assert!(prompt.contains("Rakip verisi yok"));
        let row = prompt.lines().find_map(|line| line.strip_prefix("Güncel maç: ")).unwrap();
        serde_json::from_str::<Value>(row).unwrap()
    };
    let ids = [1180, 1048, 1092, 3086];
    for n in [3, 4] {
        let data = facts(CoachShortcut::Augment, &ids[..n]);
        let cards = data["eklentiler"].as_array().unwrap();
        assert_eq!(cards.len(), n);
        assert!(cards.iter().all(|c| c["sunuldu"] == true));
    }
    let data = facts(CoachShortcut::Item, &ids);
    assert_eq!(data["eklentiler"], json!([]));
    assert_eq!(data["öncekiAlımlardaErtelenen"][0][1], 2);
    assert_eq!(data["güncelAlımSırası"][0], items[0].name_tr);
    assert_eq!(data["eşyaGerekçeleri"][0][0], items[0].name_tr);
}

#[test]
fn follow_up_uses_match_facts_without_riot_ids() {
    let (s, catalog, topics) = chat();
    let history = [Turn {
        question: "Çelikyürek ve Evreka olur mu?".into(),
        answer: "Duruma bağlı.".into(),
        second: None,
        context_key: None,
    }];
    let prompt = question_prompt(
        "İkinci eşya olarak?",
        &history,
        &topics,
        s,
        &[],
        &[],
        &catalog,
        &analyze_enemy_threats(s, &[]),
        &BoundSlots::new(),
        &AbilityBook::new(),
        &[],
    );
    for text in ["Çelikyürek", "Evreka!", "\"sunuldu\":false", "Brand"] {
        assert!(prompt.contains(text), "{text}");
    }
    assert!(!prompt.contains("KART SEÇENEKLERİ"));
    for p in &s.players {
        assert!(p.riot_id.is_empty() || !prompt.contains(&p.riot_id));
    }
}

#[test]
fn handles_plain_and_json_replies() {
    let read = |raw: &str| reply(raw, GameMode::Unknown, None);
    assert_eq!(read(r#"{"cevap":"İkinci al."}"#), "İkinci al.");
    assert_eq!(read("İkinci al."), "İkinci al.");
    assert_eq!(read(r#"{"kart":null,"al":[]}"#), "");
}

// ------------------------------------------------------------- review

#[test]
fn preserves_refusals_and_checks_conflicts() {
    let answer = |text: &str| reply(text, GameMode::AramMayhem, Some(3748));
    for text in [
        "Fırsat ARAM mağazasında olmadığı için alamazsın. Youmuu al.",
        "Opportunity (Fırsat) ARAM mağazasında bulunmadığı için alınamaz. Youmuu al.",
    ] {
        assert_eq!(answer(text), text);
    }
    assert!(answer("Kara Balta al. Sonra Fani Hatıratı veya Çivili Zırh al.").contains("Birlikte alınamaz"));
    assert!(!answer("Kara Balta veya Fani Hatıratı al.").contains("Birlikte alınamaz"));
    let owned = [find_item(3071).unwrap()];
    let got = parse_question_reply("Fani Hatıratı al.", GameMode::AramMayhem, Some(3748), &owned).unwrap();
    assert!(got.contains("Birlikte alınamaz"));
    assert!(answer("Habaset sonrası Morellonomikon almalısın.").contains("Haşmetli Hydra"));
    assert!(!answer("Çelikyürek olmaz, Çivili Zırh al.").contains("Çelikyürek ile başla"));
}

// ------------------------------------------------------------- recommender

fn mock_request() -> CoachRequest {
    let mock = &mock_scenarios()[0];
    let s = &mock.snapshot;
    let picked: Vec<AugmentCatalogEntry> = augment_catalog()
        .iter()
        .filter(|a| mock.picked_augment_ids.contains(&a.id))
        .cloned()
        .collect();
    let t = analyze_enemy_threats(s, &[]);
    build_coach_request(
        s,
        &picked,
        &recommend_situational_items(s, &picked, &t, None),
        &recommend_augments(&mock.offered_augment_ids, s, &picked, augment_catalog(), &t, None),
        &t,
        &build_profile(s, &picked, &t),
        &[],
        None,
        &AbilityBook::new(),
    )
}

fn parse(request: &CoachRequest, body: Value) -> Option<CoachAdvice> {
    parse_coach_reply(&format!("```json\n{body}\n```"), request)
}

#[test]
fn coach_gets_effect_texts() {
    let request = mock_request();
    for text in ["Dr. Mundo", "Ağır Yara uygular", "Hareket hızının %10 kadarına"] {
        assert!(request.prompt.contains(text), "{text}");
    }
    assert!(!request.prompt.contains("#TR1"));
    assert!(request.items.len() > 6);
}

#[test]
fn coach_codes_become_recommendations() {
    let request = mock_request();
    let advice = parse(
        &request,
        json!({
            "kart": { "kod": "K1", "neden": "Dr. Mundo eritilir." },
            "al": [{ "kod": "E3", "neden": "İyileşmeyi keser." }, { "kod": "E8", "neden": "Can eritir." }],
            "oyna": "Önce Soraka'yı düşür.",
            "dikkat": "Aatrox'a yaklaşma.",
        }),
    )
    .unwrap();
    assert_eq!(advice.card.as_ref().map(|c| &c.rec), request.cards.get("K1"));
    assert_eq!(advice.buys.iter().map(|b| b.agrees).collect::<Vec<_>>(), [true, false]);
    assert_eq!(advice.dropped, 0);
}

#[test]
fn coach_drops_unknown_codes_and_invented_names() {
    let request = mock_request();
    let advice = parse(
        &request,
        json!({
            "kart": { "kod": "K9", "neden": "yok" },
            "al": [{ "kod": "E99", "neden": "yok" }, { "kod": "E1", "neden": "Zırhı deler." }],
            "oyna": "Rabadon'un Şapkası al. Soraka'ya odaklan. Teemo'dan kaç.",
            "dikkat": "",
        }),
    )
    .unwrap();
    assert!(advice.card.is_none());
    assert_eq!(advice.buys.len(), 1);
    assert_eq!(advice.play, "Soraka'ya odaklan.");
    assert_eq!(advice.dropped, 2);
}

#[test]
fn coach_hides_broken_replies() {
    let request = mock_request();
    assert!(parse_coach_reply("Mahvolmuş al, bas geç.", &request).is_none());
    assert!(parse_coach_reply(r#"{"kart":"#, &request).is_none());
    assert!(parse(&request, json!({})).is_none());
}

#[test]
fn coach_follows_observed_enemy_build() {
    let player = |champion: &str, items: &[i64], active: bool| LivePlayer {
        riot_id: format!("{champion}#TR1"),
        champion_name: champion.into(),
        team: if active { "ORDER" } else { "CHAOS" }.into(),
        is_active_player: active,
        level: 12.0,
        kills: 4.0,
        deaths: 4.0,
        assists: 4.0,
        items: items
            .iter()
            .map(|&item_id| LiveItem {
                item_id,
                count: 1,
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    let s = LiveGameSnapshot {
        connected: true,
        game_mode: GameMode::AramMayhem,
        game_time: 600.0,
        current_gold: 3000.0,
        active_champion: "Caitlyn".into(),
        active_team: "ORDER".into(),
        players: vec![
            player("Caitlyn", &[], true),
            player("Ezreal", &[3118, 1052, 1001, 2022], false),
            player("Lux", &[3031], false),
        ],
        ..Default::default()
    };
    let t = analyze_enemy_threats(&s, std::slice::from_ref(&s.players[1].riot_id));
    let build = build_profile(&s, &[], &t);
    let request = build_coach_request(&s, &[], &[], &[], &t, &build, &[], None, &AbilityBook::new());
    assert!(request.prompt.contains("Ezreal | eşya dizilimi AP"));
}

// ------------------------------------------------------------- offline

fn start(champion: &str) -> LiveGameSnapshot {
    let enemies = ["Lux", "Ornn", "Jinx", "Riven", "Karma"].map(String::from);
    start_simulation(GameMode::AramMayhem, champion, &enemies)
}

#[test]
fn replays_saved_focus_inventory_and_choice() {
    let mut s = start("Caitlyn");
    let focus = vec![s.players[1].riot_id.clone()];
    let items = recommend_situational_items(&s, &[], &analyze_enemy_threats(&s, &focus), None);
    let tick = freeze_decision(&s, &[], &[], &BoundSlots::new(), &focus, &items, &[], None);
    s.current_gold = 0.0;
    s.players[1].items.clear();
    assert_eq!(tick.focus, ["1"]);
    assert_eq!(replay(&tick, None).items, tick.items);
}

/// Yol ve yedekler reddedilen eşyayı vermez.
#[test]
fn rejected_item_stays_out_of_alternatives() {
    let mut s = start("Caitlyn");
    let t = analyze_enemy_threats(&s, &[]);
    let base = recommend_situational_items(&s, &[], &t, None);
    let legendary: Vec<_> = base
        .iter()
        .filter(|x| find_item(x.item_id).is_some_and(|i| i.kind == ItemKind::Legendary))
        .collect();
    let (a, b) = (legendary[0].item_id, legendary[1].item_id);
    s.plan = Some(ItemPlan {
        locked: vec![b],
        rejected: vec![a],
    });
    let path = recommend_situational_items(&s, &[], &t, None);
    assert_eq!(path[0].item_id, b);
    let all = alternative_items(&s, &[], &t, &path, None, 200);
    assert!(path.iter().chain(&all).all(|x| x.item_id != a));
}

#[test]
fn equal_targets_and_components_consumed_once() {
    let s = start("Caitlyn");
    let item = |id| find_item(id).unwrap();
    let a = benchmark(&s, &[], Some(item(3084)));
    assert_eq!(a, benchmark(&s, &[item(1011)], Some(item(3084))));
    assert!(a.physical > benchmark(&s, &[], None).physical);
    assert!(benchmark(&s, &[], Some(item(3031))).aa > a.aa);
    assert!(benchmark(&s, &[], Some(item(6655))).spell > a.spell);
}

#[test]
fn isolates_shadow_observations() {
    let ticks: Vec<Tick> = (0..22)
        .map(|i| {
            let mut s = start("Caitlyn");
            s.game_time = f64::from(i) * 10.0;
            let me = s.players.iter_mut().find(|p| p.is_active_player).unwrap();
            me.items = if i < 10 {
                Vec::new()
            } else {
                vec![LiveItem {
                    item_id: 3031,
                    count: 1,
                    ..Default::default()
                }]
            };
            freeze_decision(&s, &[], &[], &BoundSlots::new(), &[], &[], &[], None)
        })
        .collect();
    assert!(shadow_samples(&ticks[..13]).is_empty());
    let rows = shadow_samples(&ticks);
    assert_eq!(rows.iter().map(|r| r.delta).collect::<Vec<_>>(), [0.0]);
    let mut gap = ticks.clone();
    gap.remove(5);
    assert!(shadow_samples(&gap).is_empty());
    let mut changed = ticks.clone();
    changed[16].snapshot.build_style = Some(BuildStyle::Tank);
    assert!(shadow_samples(&changed).is_empty());
    let mut temporary = ticks.clone();
    temporary[16]
        .snapshot
        .players
        .iter_mut()
        .find(|p| p.is_active_player)
        .unwrap()
        .items
        .clear();
    assert!(shadow_samples(&temporary).is_empty());
    assert!(ticks.iter().all(|t| t.snapshot.learned.is_none()));
}

#[test]
fn measures_skills_and_target_resistance_separately() {
    let mut s = start("Sylas");
    let w = |b: &Benchmark, kind: &str| b.skills.iter().find(|r| r.slot == "W" && r.kind == kind).unwrap().value;
    let read = |s: &LiveGameSnapshot| benchmark(s, &[], find_item(6655));
    let base = benchmark(&s, &[], None);
    let geared = read(&s);
    assert!(w(&geared, "heal") > w(&base, "heal"));
    assert!(w(&geared, "magic") > w(&base, "magic"));
    let own = s.active_team.clone();
    for p in s.players.iter_mut().filter(|p| p.team != own) {
        p.items.push(LiveItem {
            item_id: 1057,
            count: 1,
            ..Default::default()
        });
    }
    assert!(w(&read(&s), "magic") < w(&geared, "magic"));
    assert_eq!(w(&read(&s), "heal"), w(&geared, "heal"));
}

#[test]
fn counts_provider_totals_once() {
    let count = |v: Value| count_tokens(v.as_object().unwrap()).map(|c| c.total);
    assert_eq!(
        count(json!({"promptTokenCount": 50, "candidatesTokenCount": 20, "thoughtsTokenCount": 10, "totalTokenCount": 80})),
        Some(80.0)
    );
    assert_eq!(count(json!({"prompt_tokens": 40, "completion_tokens": 10})), Some(50.0));
    assert_eq!(count(json!({})), None);
}
