//! Canlı kart puanlama alanı (augments, v5/runtime, live_v5): kaydedilmiş çıktılar ve *.test.ts beklentileri.
mod common;

use blz_core::data::augments::{augment_catalog, catalog_for_mode};
use blz_core::data::champions::{champions, lookup_champion};
use blz_core::data::mock::mock_scenarios;
use blz_core::data::opgg::{parse_opgg_stats, OpggData};
use blz_core::engine::augments::recommend_augments;
use blz_core::engine::build_profile::build_profile;
use blz_core::engine::build_styles::{style_options, BuildStyle};
use blz_core::engine::combat_fit::CONDITIONS;
use blz_core::engine::learning::{train_model, MatchRecord, MatchRow};
use blz_core::engine::live_v5::{live_v5_paths, recommend_live_v5, BoundSlots};
use blz_core::engine::simulation::start_simulation;
use blz_core::engine::threats::analyze_enemy_threats;
use blz_core::engine::v5::runtime::{rank, rank_all};
use blz_core::engine::v5::types::{get_augment, CardResult, RankInput, DATA};
use blz_core::types::*;
use common::{compare, finish, golden};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

fn from<T: serde::de::DeserializeOwned>(v: &Value) -> T {
    serde_json::from_value(v.clone()).unwrap()
}

// ------------------------------------------------------------- Kayıtlı çıktılar

#[test]
fn golden_v5_final() {
    let rows = golden("v5");
    let rows = rows.as_array().unwrap();
    assert_eq!(rows.len(), 260);
    let mut out = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let input: RankInput = from(&row["input"]);
        compare(&format!("v5[{i}].final"), &row["final"], &rank(&input), &mut out);
    }
    finish(out);
}

/// Kayıtta `augment` yalnız {id, descTr} olarak tutulur.
fn clean(list: &[AugmentRecommendation]) -> Vec<Value> {
    list.iter()
        .map(|r| {
            let mut v = serde_json::to_value(r).unwrap();
            v["augment"] = json!({"id": r.augment.id, "descTr": r.augment.desc_tr});
            v
        })
        .collect()
}

#[test]
fn golden_cases() {
    let cases = golden("cases");
    let cases = cases.as_array().unwrap();
    assert!(!cases.is_empty());
    let mut out = Vec::new();
    for (i, case) in cases.iter().enumerate() {
        let (input, want) = (&case["input"], &case["out"]);
        let mut s: LiveGameSnapshot = from(&input["snapshot"]);
        if !input["learned"].is_null() {
            let matches: Vec<MatchRecord> = from(&input["learned"]["matches"]);
            let tracked: HashSet<String> = from(&input["learned"]["tracked"]);
            s.learned = Some(train_model(&matches, &tracked));
        }
        let deck = catalog_for_mode(augment_catalog(), s.game_mode);
        let by: HashMap<i64, &AugmentCatalogEntry> = deck.iter().map(|a| (a.id, a)).collect();
        let picked: Vec<AugmentCatalogEntry> = from::<Vec<i64>>(&input["picked"])
            .iter()
            .filter_map(|id| by.get(id).map(|a| (*a).clone()))
            .collect();
        let opgg: Option<OpggData> = from(&input["opgg"]);
        let opgg = opgg.as_ref();
        let offers: Vec<i64> = from(&input["offers"]);
        let slots: BoundSlots = from(&input["slots"]);
        let t = analyze_enemy_threats(&s, &from::<Vec<String>>(&input["focus"]));
        let path = |name: &str| format!("case{i}.{name}");

        let old = recommend_augments(&offers, &s, &picked, &deck, &t, opgg);
        compare(&path("augments"), &want["augments"], &clean(&old), &mut out);
        let live = |slots: &BoundSlots, over: Option<&str>| clean(&recommend_live_v5(&offers, &s, &picked, &deck, &t, opgg, slots, over));
        compare(&path("live"), &want["live"], &live(&slots, None), &mut out);
        compare(
            &path("liveNoSlots"),
            &want["liveNoSlots"],
            &live(&BoundSlots::new(), None),
            &mut out,
        );
        compare(
            &path("livePathOverride"),
            &want["livePathOverride"],
            &live(&slots, Some("Full Tank")),
            &mut out,
        );
        compare(&path("livePaths"), &want["livePaths"], &live_v5_paths(&s.active_champion), &mut out);
    }
    finish(out);
}

// ------------------------------------------------------------- Ortak yardımcılar

fn mayhem() -> Vec<AugmentCatalogEntry> {
    catalog_for_mode(augment_catalog(), GameMode::AramMayhem)
}

fn mock() -> LiveGameSnapshot {
    let mut s = mock_scenarios()[0].snapshot.clone();
    s.game_mode = GameMode::AramMayhem;
    s
}

fn old(offers: &[i64], s: &LiveGameSnapshot, catalog: &[AugmentCatalogEntry], opgg: Option<&OpggData>) -> Vec<AugmentRecommendation> {
    recommend_augments(offers, s, &[], catalog, &analyze_enemy_threats(s, &[]), opgg)
}

fn live(offers: &[i64], s: &LiveGameSnapshot, catalog: &[AugmentCatalogEntry]) -> Vec<AugmentRecommendation> {
    let threats = analyze_enemy_threats(s, &[]);
    recommend_live_v5(offers, s, &[], catalog, &threats, None, &BoundSlots::new(), None)
}

fn by_id(list: &[AugmentRecommendation], id: i64) -> &AugmentRecommendation {
    list.iter().find(|r| r.augment.id == id).unwrap()
}

/// Etkin oyuncuyu verilen şampiyona çevirir.
fn play_as(s: &mut LiveGameSnapshot, name: &str, raw: &str) {
    s.active_champion = name.into();
    for p in s.players.iter_mut().filter(|p| p.is_active_player) {
        p.champion_name = name.into();
        p.raw_champion_name = raw.into();
    }
}

fn player(champion: &str, items: &[i64], active: bool) -> LivePlayer {
    LivePlayer {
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
    }
}

type Enemy<'a> = (&'a str, &'a [i64]);

const TANKS: &[Enemy] = &[
    ("Dr. Mundo", &[3084, 3065]),
    ("Ornn", &[3075, 3068]),
    ("Soraka", &[6617]),
    ("Malphite", &[3143]),
];
const AD_BURST: &[Enemy] = &[("Zed", &[6698]), ("Jinx", &[3031, 3085]), ("Kha'Zix", &[6697])];

fn game(champion: &str, items: &[i64], enemies: &[Enemy]) -> LiveGameSnapshot {
    let mut players = vec![player(champion, items, true)];
    players.extend(enemies.iter().map(|(name, owned)| player(name, owned, false)));
    LiveGameSnapshot {
        connected: true,
        game_mode: GameMode::AramMayhem,
        game_time: 600.0,
        current_gold: 3000.0,
        active_champion: champion.into(),
        active_team: "ORDER".into(),
        players,
        ..Default::default()
    }
}

fn augment(name_en: &str) -> AugmentCatalogEntry {
    augment_catalog()
        .iter()
        .find(|a| a.name_en == name_en && a.mode.as_deref() == Some("aram"))
        .unwrap_or_else(|| panic!("Katalogda yok: {name_en}"))
        .clone()
}

// ------------------------------------------------------------- liveV5.test.ts

#[test]
fn honors_every_manual_selection_across_champions() {
    let catalog = mayhem();
    let offers = [1007, 2083, 1030];
    for champ in champions() {
        let mut game = mock();
        game.game_time = 0.0;
        game.current_gold = 0.0;
        play_as(&mut game, &champ.name, &champ.key);
        for p in game.players.iter_mut().filter(|p| p.is_active_player) {
            p.level = 3.0;
            p.items.clear();
        }
        let threats = analyze_enemy_threats(&game, &[]);
        let selections: Vec<_> = style_options(champ).into_iter().filter(|o| o.id != BuildStyle::Auto).collect();
        assert_eq!(selections.len(), if champ.key == "sett" { 9 } else { 8 });
        let mut scores = HashMap::new();
        for option in selections {
            let mut state = game.clone();
            state.build_style = Some(option.id);
            let build = build_profile(&state, &[], &threats);
            assert!(build.direction.starts_with(&option.label), "{}", champ.name);
            let ranked = recommend_live_v5(&offers, &state, &[], &catalog, &threats, None, &BoundSlots::new(), Some("Full AP"));
            let ad = by_id(&ranked, 1007);
            assert!(
                ad.reasons.join(" ").contains(&format!("Seçilen dizilim · {}", option.label)),
                "{}",
                champ.name
            );
            assert!(ad.reasons[0].starts_with("V5 ·"));
            scores.insert(option.id, ad.score);
            if option.id == BuildStyle::Tank {
                assert!(ad.reasons.join(" ").contains("805 can"), "{}: {:?}", champ.name, ad.reasons);
            }
        }
        assert_eq!(scores[&BuildStyle::Lethality], scores[&BuildStyle::Ad], "{}", champ.name);
    }
}

#[test]
fn keeps_physical_power_and_rewards_specialization() {
    let catalog = mayhem();
    let mut game = mock();
    play_as(&mut game, "Sylas", "Sylas");
    for p in game.players.iter_mut().filter(|p| p.is_active_player) {
        p.items = player("Sylas", &[3089], true).items;
    }
    let score = |style: BuildStyle, id: i64| {
        let mut state = game.clone();
        state.build_style = Some(style);
        live(&[id], &state, &catalog)[0].score
    };
    use BuildStyle::*;
    assert!(score(Ap, 1030) > score(Tank, 1030));
    assert!(score(Lethality, 2083) > score(Ad, 2083));
    assert!(score(Crit, 1047) > score(Ad, 1047));
    assert!(score(OnHit, 1022) > score(Ad, 1022));
    assert_eq!(score(Auto, 1030), score(Ap, 1030));
}

#[test]
fn shows_local_description_and_asks_for_missing_bindings() {
    let catalog = mayhem();
    let game = mock();
    let cards = live(&[3059, 1067], &game, &catalog);
    assert!(by_id(&cards, 3059).augment.desc_tr.contains("%15"));
    assert!(by_id(&cards, 1067).reasons[0].contains("Q, W, E"));
    let threats = analyze_enemy_threats(&game, &[]);
    let slots = BoundSlots::from([(1067, AbilitySlot::Q)]);
    let bound = recommend_live_v5(&[1067], &game, &[], &catalog, &threats, None, &slots, None);
    assert!(bound[0].augment.desc_tr.contains('Q'));
    assert!(!bound[0].reasons[0].contains("Q, W, E"));
}

#[test]
fn reacts_to_enemy_reach_in_both_engines() {
    let catalog = mayhem();
    let ids = [2005, 1048, 1030];
    for name in ["Ziggs", "Xerath", "Vel'Koz", "Katarina"] {
        let mut game = mock();
        play_as(&mut game, name, name);
        for p in game.players.iter_mut().filter(|p| p.is_active_player) {
            p.level = 12.0;
            p.items.clear();
        }
        let me = game.players.iter().find(|p| p.is_active_player).unwrap().clone();
        let versus = |names: [&str; 5]| {
            let mut s = game.clone();
            s.active_team = "ORDER".into();
            s.players = std::iter::once(me.clone())
                .chain(names.iter().map(|n| LivePlayer {
                    team: "CHAOS".into(),
                    champion_name: (*n).into(),
                    raw_champion_name: (*n).into(),
                    is_active_player: false,
                    ..me.clone()
                }))
                .collect();
            s
        };
        let far = versus(["Lux", "Jinx", "Xerath", "Ashe", "Ziggs"]);
        let near = versus(["Amumu", "Shen", "Malphite", "Zac", "Sejuani"]);
        for is_live in [true, false] {
            let run = |s: &LiveGameSnapshot| {
                if is_live {
                    live(&ids, s, &catalog)
                } else {
                    old(&ids, s, &catalog, None)
                }
            };
            let ranked = run(&far);
            let card = by_id(&ranked, 2005);
            let close = run(&near);
            if is_live {
                assert!(card.reasons[0].starts_with("V5 ·"));
                assert!(card.reasons.join(" ").contains("10 normal isabet"));
                assert!(!card.reasons.join(" ").contains("Calc_Crit_Damage_Per_Shot"));
            }
            assert!(by_id(&close, 2005).score > card.score, "{name} {is_live}");
            if name != "Katarina" {
                assert_ne!(ranked[0].augment.id, 2005);
            }
            assert!(card.reasons[0].contains("S stiline"), "{:?}", card.reasons);
            assert!(!card.reasons.join(" ").contains("3 tetik"));
        }
    }
}

fn sorted_ids(list: &[AugmentRecommendation]) -> Vec<i64> {
    let mut ids: Vec<i64> = list.iter().map(|r| r.augment.id).collect();
    ids.sort();
    ids
}

#[test]
fn ranks_all_four_jhin_offers() {
    let catalog = mayhem();
    let mut game = mock();
    play_as(&mut game, "Jhin", "Jhin");
    let mut ids: Vec<i64> = catalog.iter().take(4).map(|a| a.id).collect();
    let ranked = live(&ids, &game, &catalog);
    ids.sort();
    assert_eq!(sorted_ids(&ranked), ids);
    assert!(ranked.iter().all(|r| r.reasons[0].starts_with("V5 ·")));
}

#[test]
fn ranks_every_live_card_in_triples_without_fallback() {
    let catalog = mayhem();
    let missing: Vec<&str> = champions()
        .iter()
        .filter(|c| live_v5_paths(&c.name).is_empty())
        .map(|c| c.name.as_str())
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
    let game = &mock_scenarios()
        .iter()
        .find(|s| s.snapshot.game_mode == GameMode::AramMayhem)
        .unwrap()
        .snapshot;
    let graded = |text: &str| {
        ["S+", "S", "A", "B", "C", "D"]
            .iter()
            .any(|g| text.ends_with(&format!(" · {g}")) || text.contains(&format!(" · {g} · ")))
    };
    for offset in (0..catalog.len()).step_by(3) {
        let mut ids: Vec<i64> = (0..3).map(|i| catalog[(offset + i) % catalog.len()].id).collect();
        let ranked = live(&ids, game, &catalog);
        assert!(!ranked.iter().any(|r| graded(&r.reasons[0])));
        ids.sort();
        assert_eq!(sorted_ids(&ranked), ids);
        assert!(ranked.iter().all(|r| r.reasons[0].starts_with("V5 ·") && r.score.is_finite()));
    }
}

#[test]
fn uses_the_bundled_engine_for_a_real_card() {
    let source = get_augment(3086).unwrap();
    let card = AugmentCatalogEntry {
        id: source.id,
        api_name: source.api_name.clone(),
        name_tr: source.name_tr.clone(),
        name_en: source.name_en.clone(),
        mode: Some("aram".into()),
        kind: Some(CardKind::Augment),
        ..augment_catalog()[0].clone()
    };
    let mut game = mock();
    play_as(&mut game, "Zed", "Zed");
    assert!(live_v5_paths("Zed").contains(&"Full AD".to_string()));
    let result = live(&[3086], &game, &[card]);
    assert_eq!(result.len(), 1);
    assert!(result[0].reasons[0].starts_with("V5 ·"));
    assert!(result[0].score > 0.0);
}

fn fallback(offers: &[i64], s: &LiveGameSnapshot, catalog: &[AugmentCatalogEntry]) -> Vec<AugmentRecommendation> {
    let mut list = old(offers, s, catalog, None);
    for r in &mut list {
        r.reasons.push("Bu puan yedek öneri motoruyla hesaplandı.".into());
    }
    list
}

#[test]
fn never_sends_other_game_modes_to_v5() {
    let mut game = mock();
    game.game_mode = GameMode::Aram;
    let ids = [1007, 1030];
    assert_eq!(live(&ids, &game, augment_catalog()), old(&ids, &game, augment_catalog(), None));
    assert!(live(&[], &game, augment_catalog()).is_empty());
}

#[test]
fn does_not_join_colliding_ids_with_different_api_identities() {
    let game = mock();
    let card = AugmentCatalogEntry {
        api_name: "other_pool_card".into(),
        mode: Some("aram".into()),
        ..mayhem().into_iter().find(|c| c.id == 1007).unwrap()
    };
    let cards = [card];
    assert_eq!(live(&[1007], &game, &cards), fallback(&[1007], &game, &cards));
    // Arena kaydı da aynı şekilde yedek motorda kalır.
    let arena = [augment_catalog()
        .iter()
        .find(|a| a.mode.as_deref() == Some("arena"))
        .unwrap()
        .clone()];
    assert_eq!(live(&[arena[0].id], &game, &arena), fallback(&[arena[0].id], &game, &arena));
}

// ------------------------------------------------------------- combatFit.test.ts

const FAR: [&str; 5] = ["lux", "jinx", "xerath", "ashe", "ziggs"];
const NEAR: [&str; 5] = ["amumu", "shen", "malphite", "zac", "sejuani"];
const BASIC: [&str; 5] = ["lux", "jinx", "jax", "garen", "ornn"];

fn strings(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

fn fight(champ: &str, enemies: &[&str], items: &[i64]) -> RankInput {
    RankInput {
        champ: champ.into(),
        enemies: strings(enemies),
        items: items.to_vec(),
        level: 12.0,
        minutes: 10.0,
        ..Default::default()
    }
}

fn card(rows: &[CardResult], id: i64) -> &CardResult {
    rows.iter().find(|r| r.id == id).unwrap()
}

#[test]
fn balances_range_loss_against_contact_and_ally_protection() {
    let sword = |enemies: &[&str], allies: &[&str]| {
        let input = RankInput {
            offers: vec![1134],
            allies: strings(allies),
            ..fight("caitlyn", enemies, &[3031])
        };
        rank(&input).results.remove(0)
    };
    assert!(sword(&NEAR, &[]).score > sword(&FAR, &[]).score);
    assert!(sword(&FAR, &["lulu", "milio"]).score > sword(&FAR, &[]).score);
    assert!(sword(&FAR, &[]).math_lines.join(" ").contains("650 → 200"));
}

#[test]
fn covers_each_live_card_exactly_once() {
    let mut ids: Vec<i64> = CONDITIONS.iter().flat_map(|(_, ids)| ids.iter().copied()).collect();
    assert_eq!(ids.len(), 241);
    ids.sort();
    let mut all: Vec<i64> = DATA.augments.iter().map(|a| a.id).collect();
    all.sort();
    assert_eq!(ids, all);
}

#[test]
fn distinguishes_contact_distance_attacks_and_stats() {
    let run = |champ: &str, enemies: &[&str], items: &[i64]| rank_all(&fight(champ, enemies, items)).results;
    let used = |rows: &[CardResult], id: i64| card(rows, id).realization.unwrap();
    let poke = run("ziggs", &FAR, &[]);
    let dive = run("ziggs", &NEAR, &[]);
    let tank = run("ziggs", &NEAR, &[3084, 3065, 3075]);
    assert!(used(&run("ziggs", &FAR, &[4646]), 3150) > used(&poke, 3150));
    assert!(used(&dive, 2102) > used(&poke, 2102));
    assert!(used(&dive, 1113) < used(&poke, 1113));
    assert!(used(&tank, 2005) > used(&dive, 2005));
    assert!(used(&run("jinx", &FAR, &[]), 1051) > used(&poke, 1051));
    for rows in [&poke, &dive] {
        assert_eq!(card(rows, 1097).current_score, card(rows, 1097).theoretical_score);
    }
}

#[test]
fn projects_ap_before_first_purchase_and_stops_at_full_build() {
    let inferno = |champ: &str, level: f64, minutes: f64, items: &[i64], gold: f64| {
        let input = RankInput {
            level,
            minutes,
            gold,
            ..fight(champ, &NEAR, items)
        };
        card(&rank_all(&input).results, 2005).clone()
    };
    let early = inferno("sylas", 3.0, 0.0, &[], 0.0);
    assert!(early.score > early.current_score.unwrap());
    assert!(early.math_lines[0].contains("Full AP"));
    assert!(early.math_lines.join(" ").contains("W ile kendini iyileştirme"));
    assert!(early.score > inferno("ziggs", 3.0, 0.0, &[], 0.0).score);
    assert_ne!(inferno("sylas", 3.0, 0.0, &[], 3000.0).math_lines[0], early.math_lines[0]);
    assert!(inferno("jinx", 3.0, 0.0, &[], 0.0).math_lines[0].contains("Full AD"));
    let full = inferno("sylas", 18.0, 20.0, &[6655, 4646, 3089, 3157, 3135, 3020], 6000.0);
    assert_eq!(full.current_score, None);
    assert_eq!(
        full.score,
        blz_core::js::round(full.theoretical_score.unwrap() * full.realization.unwrap())
    );
}

#[test]
fn uses_activation_counts_instead_of_unrelated_hits() {
    let offers = [1004, 1006, 1019, 1027, 1030, 1048, 1053, 1310, 1329, 2005, 3071];
    let evaluate = |items: &[i64]| {
        let input = RankInput {
            path: Some("Full AP".into()),
            level: 3.0,
            minutes: 0.0,
            offers: offers.to_vec(),
            ..fight("sylas", &BASIC, items)
        };
        rank(&input).results
    };
    let get = evaluate(&[]);
    let fast = evaluate(&[3006, 3115, 3085]);
    let sim = |rows: &[CardResult], id: i64, group: &str, key: &str| card(rows, id).carbon.as_ref().unwrap()[group][key].as_f64();
    for id in [1006, 1310, 1329, 3071] {
        assert_eq!(sim(&get, id, "sim", "triggers10s"), Some(1.0));
        assert_eq!(sim(&fast, id, "sim", "triggers10s"), Some(1.0));
        assert_eq!(card(&get, id).components.trigger_freq, 0.0);
    }
    assert_eq!(sim(&get, 1006, "sim", "subTicksPerProc"), Some(8.0));
    assert_eq!(sim(&get, 1329, "cdEcon", "castRateGainPct"), Some(0.0));
    assert_eq!(sim(&get, 1027, "sim", "triggers10s"), Some(2.0));
    let lines = |id: i64| card(&get, id).math_lines.join(" ");
    assert!(lines(1019).contains("W, E"));
    assert!(lines(1004).contains("Gasp mühürlenir"));
    assert!(lines(1053).contains("iki biçimden biri"));
    for active in [1006, 1310, 1329] {
        assert!(card(&get, 1030).score > card(&get, active).score);
        assert!(card(&get, 1048).score > card(&get, active).score);
    }
}

#[test]
fn responds_to_attacks_equipment_allies_and_healing() {
    let read = |champ: &str, style: BuildStyle, items: &[i64], bonus: &[(&str, f64)]| {
        let mut q = RankInput {
            build_style: Some(style),
            bonus_stats: bonus.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
            ..fight(champ, &BASIC, items)
        };
        let all = rank_all(&q).results;
        q.offers = vec![3016, 1081, 2010, 2004, 1030, 2005];
        let rows = rank(&q).results;
        for r in &rows {
            assert_eq!(r.score, card(&all, r.id).score);
        }
        rows
    };
    use BuildStyle::*;
    let slow = read("kalista", OnHit, &[], &[]);
    let fast = read("kalista", OnHit, &[], &[("attackSpeed", 0.8)]);
    for id in [3016, 1081] {
        assert!(card(&fast, id).current_score.unwrap() > card(&slow, id).current_score.unwrap());
    }
    assert!(card(&read("kalista", OnHit, &[3153, 3124], &[]), 2010).score > card(&slow, 2010).score);
    let used = |rows: &[CardResult], id: i64| card(rows, id).realization.unwrap();
    assert!(used(&read("thresh", Tank, &[], &[("abilityHaste", 80.0)]), 2004) > used(&read("thresh", Tank, &[], &[]), 2004));
    let mage = read("sylas", Ap, &[6655, 3089], &[]);
    assert!(used(&mage, 1030) > used(&read("garen", Ap, &[6655, 3089], &[]), 1030));
    assert!(card(&mage, 1030).math_lines.join(" ").contains("W ile kendini iyileştirme"));
    assert!(card(&mage, 1030).current_score.unwrap() > card(&read("sylas", Ap, &[], &[]), 1030).current_score.unwrap());
}

#[test]
fn prices_lost_ultimate_damage_and_previous_ultimate_effects() {
    let read = |champ: &str, owned: &[i64]| {
        let input = RankInput {
            owned_augments: owned.to_vec(),
            build_style: Some(BuildStyle::Ap),
            offers: vec![1004, 1134],
            ..fight(champ, &FAR, &[6655, 3089])
        };
        card(&rank(&input).results, 1004).clone()
    };
    let burst = read("syndra", &[]);
    assert!(burst.math_lines.join(" ").contains("koşullu infaz"));
    assert!(read("karthus", &[]).math_lines.join(" ").contains("harita geneli"));
    assert!(read("nidalee", &[]).math_lines.join(" ").contains("ikinci yetenek seti"));
    assert!(read("syndra", &[1088]).score < burst.score);
    assert!(read("karthus", &[1088]).score < read("karthus", &[]).score);
    assert!(read("syndra", &[1349]).score < burst.score);
    assert!(read("karthus", &[]).score < read("ryze", &[]).score);
}

#[test]
fn preserves_ranking_and_valid_scores_across_champions() {
    for champ in champions() {
        let out = rank_all(&fight(&champ.key, &FAR, &[]));
        let results = &out.results;
        assert_eq!(results.len(), 241, "{}", champ.key);
        assert_eq!(out.best_id, Some(results[0].id), "{}", champ.key);
        assert_eq!(out.margin, results[0].score - results[1].score, "{}", champ.key);
        let bad: Vec<i64> = results
            .iter()
            .enumerate()
            .filter(|(i, r)| {
                let (theory, used) = (r.theoretical_score.unwrap_or(f64::NAN), r.realization.unwrap_or(f64::NAN));
                r.eligible
                    && !(r.score.fract() == 0.0
                        && (0.0..=100.0).contains(&r.score)
                        && r.current_score.unwrap_or(r.score) <= theory
                        && theory <= 100.0
                        && (0.0..=1.0).contains(&used)
                        && (*i == 0 || results[i - 1].score >= r.score))
            })
            .map(|(_, r)| r.id)
            .collect();
        assert!(bad.is_empty(), "{}: {bad:?}", champ.key);
    }
}

// ------------------------------------------------------------- recommender.test.ts

#[test]
fn skips_augments_the_champion_cannot_use() {
    let score = |name: &str, s: &LiveGameSnapshot| old(&[augment(name).id], s, augment_catalog(), None)[0].score;
    let ap = game("Kai'Sa", &[3115, 4645], TANKS);
    let ad = game("Kai'Sa", &[3124, 6672], TANKS);
    assert!(score("Eureka", &ap) > score("Eureka", &ad));
    let brand = game("Brand", &[6653], TANKS);
    let jinx = game("Jinx", &[], TANKS);
    assert!(score("Infernal Conduit", &brand) > score("Dual Wield", &brand));
    assert!(score("Dual Wield", &jinx) > score("Infernal Conduit", &jinx));
}

#[test]
fn does_not_treat_own_effect_as_requirement() {
    let aram = catalog_for_mode(augment_catalog(), GameMode::Aram);
    let why = |id: i64, champion: &str| old(&[id], &game(champion, &[], AD_BURST), &aram, None)[0].reasons.join(",");
    for text in [why(3086, "Fiddlesticks"), why(2006, "Lux")] {
        assert!(!text.contains("çalıştıramaz") && !text.contains("az yararlanır"), "{text}");
    }
    assert!(why(1022, "Lux").contains("az yararlanır"));
    assert!(why(1027, "Annie").contains("çalıştıramaz"));
}

#[test]
fn ranks_tooth_fairy_early_against_fragile_enemies() {
    let mode = mayhem();
    let tooth = |enemies: &[Enemy], game_time: f64, champion: &str| {
        let s = LiveGameSnapshot {
            game_time,
            ..game(champion, &[], enemies)
        };
        old(&[2083], &s, &mode, None).remove(0)
    };
    let twitch: &[Enemy] = &[("Twitch", &[])];
    let early = tooth(twitch, 100.0, "Ambessa");
    assert!(["S", "S+"].contains(&early.grade.as_str()));
    assert!(early.versus.as_deref().unwrap().contains("Twitch"));
    assert!(early.score > tooth(twitch, 1000.0, "Ambessa").score);
    let tanks: Vec<Enemy> = TANKS.iter().copied().filter(|e| e.0 != "Soraka").collect();
    assert!(early.score > tooth(&tanks, 100.0, "Ambessa").score);
    assert_eq!(tooth(twitch, 100.0, "Malphite").grade, "C");
}

#[test]
fn reports_enemy_reason_separately() {
    let mode = mayhem();
    let versus = |id: i64, enemies: &[Enemy]| old(&[id], &game("Ambessa", &[], enemies), &mode, None)[0].versus.clone();
    let burst = versus(1013, AD_BURST).unwrap();
    assert!(
        ["Zed", "Jinx", "Kha'Zix"].iter().any(|n| burst.contains(n)) && burst.contains("anlık hasardan korur"),
        "{burst}"
    );
    assert_eq!(versus(1013, TANKS), None);
    assert!(versus(3265, AD_BURST).unwrap().contains("zırh"));
    assert_eq!(versus(1401, AD_BURST), None);
}

#[test]
fn does_not_penalize_the_unused_penetration() {
    let mode = mayhem();
    let tooth = |champion: &str| old(&[2083], &game(champion, &[], AD_BURST), &mode, None).remove(0);
    for champion in ["Ambessa", "Zed", "Lux"] {
        assert!(tooth(champion).score >= 60.0);
        assert!(!tooth(champion).reasons.join(",").contains("boşa gider"));
    }
    assert!(tooth("Soraka").score < tooth("Ambessa").score);
}

#[test]
fn does_not_show_marginal_stats_as_augment_synergy() {
    let s = &mock_scenarios()[0].snapshot;
    let picked: Vec<AugmentCatalogEntry> = augment_catalog().iter().filter(|a| a.id == 81).cloned().collect();
    let threats = analyze_enemy_threats(s, &[]);
    let gargoyle = recommend_augments(&[443193], s, &picked, augment_catalog(), &threats, None);
    assert!(!gargoyle[0].reasons.join(" ").contains("Eklenti sinerjisi"));
}

// ------------------------------------------------------------- learning.test.ts

#[test]
fn learned_value_changes_the_card_score() {
    let catalog = mayhem();
    let liked = catalog
        .iter()
        .find(|a| a.tier == "Silver" && a.kind.unwrap_or_default() == CardKind::Augment)
        .unwrap()
        .id;
    let twitch = lookup_champion(&["Twitch"]);
    let matches: Vec<MatchRecord> = (0..20)
        .map(|i| MatchRecord {
            id: i,
            at: i as f64,
            patch: "16.24".into(),
            mode: GameMode::AramMayhem,
            rows: vec![MatchRow {
                champion: twitch.id,
                result: 1.0,
                augments: vec![liked],
                items: vec![],
                by: Some("dost".into()),
            }],
        })
        .collect();
    let base = start_simulation(GameMode::AramMayhem, "Twitch", &["Zed".to_string()]);
    let mut taught = base.clone();
    taught.learned = Some(train_model(&matches, &HashSet::from(["dost".to_string()])));
    let score = |s: &LiveGameSnapshot| old(&[liked], s, &catalog, None)[0].score;
    assert!(score(&taught) > score(&base));
}

// ------------------------------------------------------------- opgg.test.ts

fn opgg_fixture() -> OpggData {
    let augments = "class LolListAramAugments: data\nclass Data: augments\nclass Augment: id,tier,performance,popular\n\nLolListAramAugments(Data([Augment(1058,3,80,0.2),Augment(1092,5,70,0.01),Augment(1026,4,80,0.1)]))";
    let items = "class LolGetChampionAnalysis: data\nclass Data: summary,boots,last_items,fourth_items,counters_meta\nclass Summary: average_stats\nclass AverageStats: play,win_rate\nclass CoreItems: ids,play,win,pick_rate\nclass CountersMeta: message\n\nLolGetChampionAnalysis(Data(Summary(AverageStats(143530,0.49)),CoreItems([3020],30820,15246,0.9),[CoreItems([6653],4451,2235,0.82),CoreItems([2503],45,40,0.63)],[CoreItems([4645],9378,4547,0.23)],CountersMeta(\"a (b), \\\"c\\\"\")))";
    parse_opgg_stats(augments, items).unwrap()
}

#[test]
fn opgg_data_lowers_a_weak_card() {
    let data = opgg_fixture();
    let s = &mock_scenarios()[1].snapshot;
    let score = |opgg| old(&[1092], s, augment_catalog(), opgg)[0].score;
    assert!(score(Some(&data)) < score(None));
}

#[test]
fn opgg_pushes_back_augments_whose_item_is_not_built() {
    let s = &mock_scenarios()[1].snapshot;
    let sheen = |built: &[i64]| {
        let data = OpggData {
            built: built.to_vec(),
            ..Default::default()
        };
        old(&[1996], s, augment_catalog(), Some(&data)).remove(0)
    };
    let others = [3020, 6653, 4645, 3089];
    let with_sheen = [3020, 6653, 4645, 3089, 3100];
    assert!(sheen(&others).score < sheen(&with_sheen).score);
    assert!(sheen(&others).reasons.join(",").contains("öne çıkan eşyaları arasında yok"));
    // Birkaç eşyalık veri kimsenin almadığını göstermez.
    assert!(!sheen(&[3020]).reasons.join(",").contains("arasında yok"));
}
