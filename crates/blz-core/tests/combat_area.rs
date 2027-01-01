//! Çatışma verimi, bağlı tuş, yetenek sözlüğü, düello, büyü, tarama, maç kaydı, sayaç ve simülasyon.
mod common;

use blz_core::data::champions::{lookup_champion, ChampionMeta};
use blz_core::data::items::{find_item, Item};
use blz_core::data::mock::mock_scenarios;
use blz_core::data::opgg::{OpggData, OpggSpells};
use blz_core::engine::ability_bridge::extract_champion_abilities;
use blz_core::engine::bound_slots::*;
use blz_core::engine::combat_fit::{CombatContext, Fight, CONDITIONS};
use blz_core::engine::compare::benchmark;
use blz_core::engine::review::*;
use blz_core::engine::scan_session::scan_session;
use blz_core::engine::simulation::*;
use blz_core::engine::spells::recommend_spells;
use blz_core::engine::threats::{active_player, champion_of, player_items};
use blz_core::engine::usage::{count_tokens, parse_player_input};
use blz_core::engine::v5::types::{get_champion, DATA};
use blz_core::types::*;
use common::*;
use serde_json::{json, Value};

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap()
}
fn strings(v: &Value) -> Vec<String> {
    v.as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_string()).collect()
}
fn ints(v: &Value) -> Vec<i64> {
    v.as_array().unwrap().iter().map(|n| n.as_i64().unwrap()).collect()
}
fn champ(v: &Value) -> ChampionMeta {
    lookup_champion(&[v.as_str().unwrap()])
}
fn champs(v: &Value) -> Vec<ChampionMeta> {
    v.as_array().unwrap().iter().map(champ).collect()
}

#[test]
fn golden_combat_context() {
    let mut out = Vec::new();
    let mut rows = 0;
    for (i, case) in golden("combat").as_array().unwrap().iter().enumerate() {
        let f = &case["f"];
        let context = CombatContext::new(Fight {
            champ: champ(&f["champ"]),
            enemies: champs(&f["enemies"]),
            allies: champs(&f["allies"]),
            abilities: f["abilities"].as_str().map(|key| get_champion(key).unwrap().abilities.clone()),
            level: num(&f["level"]),
            path: f["path"].as_str().map(str::to_string),
            style: f["style"].as_str().map(str::to_string),
            attack_speed: num(&f["attackSpeed"]),
            ability_haste: num(&f["abilityHaste"]),
            ap: f["ap"].as_f64(),
            attack_range: f["attackRange"].as_f64(),
            bonus_hp: num(&f["bonusHp"]),
            armor: num(&f["armor"]),
            mr: num(&f["mr"]),
            crit_chance: num(&f["critChance"]),
            enemy_builds: f["enemyBuilds"].as_array().map(|_| strings(&f["enemyBuilds"])),
            owned: ints(&f["owned"]),
            items: ints(&f["items"]),
            minutes: num(&f["minutes"]),
            sword: serde_json::from_value(f["sword"].clone()).ok(),
            total_ad: f["totalAd"].as_f64(),
            max_hp: f["maxHp"].as_f64(),
        });
        for row in case["rows"].as_array().unwrap() {
            let id = row[0].as_i64().unwrap();
            let got = context.evaluate(id, num(&row[1]), row[2].as_str());
            compare(&format!("combat[{i}] #{id}"), &row[3], &got, &mut out);
            rows += 1;
        }
    }
    assert!(rows >= 3600);
    finish(out);
}

// combatFit.test.ts: canlı V5 motoru gerektirmeyen tek sınama.
#[test]
fn covers_each_of_the_241_live_cards_exactly_once() {
    let mut ids: Vec<i64> = CONDITIONS.iter().flat_map(|(_, ids)| ids.iter().copied()).collect();
    assert_eq!(ids.len(), 241);
    ids.sort();
    let mut unique = ids.clone();
    unique.dedup();
    assert_eq!(unique.len(), ids.len());
    let mut live: Vec<i64> = DATA.augments.iter().map(|a| a.id).collect();
    live.sort();
    assert_eq!(ids, live);
}

#[test]
fn golden_ability_dictionary() {
    let mut out = Vec::new();
    let data = golden("data");
    for row in data["abilities"].as_array().unwrap() {
        let name = row[0].as_str().unwrap();
        compare(name, &row[1], &extract_champion_abilities(name), &mut out);
    }
    finish(out);
}

fn cases() -> Vec<Value> {
    golden("cases").as_array().unwrap().clone()
}

fn snapshot_of(case: &Value) -> LiveGameSnapshot {
    serde_json::from_value(case["input"]["snapshot"].clone()).unwrap()
}

#[test]
fn golden_benchmark() {
    let mut out = Vec::new();
    for (i, case) in cases().iter().enumerate() {
        let s = snapshot_of(case);
        let own = player_items(active_player(&s));
        compare(&format!("[{i}].bench"), &case["out"]["bench"], &benchmark(&s, &own, None), &mut out);
        let first: Option<Item> = case["out"]["items"][0]["itemId"].as_i64().and_then(find_item);
        let with = first.map(|item| benchmark(&s, &own, Some(item)));
        compare(&format!("[{i}].benchWith"), &case["out"]["benchWith"], &with, &mut out);
    }
    finish(out);
}

#[test]
fn golden_spells() {
    let mut out = Vec::new();
    for (i, case) in cases().iter().enumerate() {
        let s = snapshot_of(case);
        let opgg: Option<OpggData> = serde_json::from_value(case["input"]["opgg"].clone()).unwrap();
        let got = recommend_spells(&champion_of(active_player(&s).unwrap()), s.game_mode, opgg.as_ref());
        compare(&format!("[{i}].spells"), &case["out"]["spells"], &got, &mut out);
    }
    finish(out);
}

#[test]
fn golden_match_frame_and_inventory() {
    let mut out = Vec::new();
    for (i, case) in cases().iter().enumerate() {
        let s = snapshot_of(case);
        // Katalog yalnız ad ve kimlik için gerekli; ikisi de kayıttaki karede var.
        let picked: Vec<AugmentCatalogEntry> = case["out"]["frame"]["picked"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| AugmentCatalogEntry {
                id: p["id"].as_i64().unwrap(),
                name_tr: p["name"].as_str().unwrap().to_string(),
                ..Default::default()
            })
            .collect();
        let frame = match_frame(&s, &picked);
        compare(&format!("[{i}].frame"), &case["out"]["frame"], &frame, &mut out);
        compare(
            &format!("[{i}].inventory"),
            &case["out"]["inventory"],
            &inventory_changes(None, &frame),
            &mut out,
        );
    }
    finish(out);
}

#[test]
fn golden_why_not_buy() {
    let mut out = Vec::new();
    for (i, case) in cases().iter().enumerate() {
        let s = snapshot_of(case);
        for row in case["out"]["whyNot"].as_array().unwrap() {
            let id = row[0].as_i64().unwrap();
            let got = why_not_buy(&s, find_item(id).unwrap());
            compare(&format!("[{i}].whyNot #{id}"), &row[1], &got, &mut out);
        }
    }
    finish(out);
}

#[test]
fn golden_advance() {
    let mut out = Vec::new();
    for (i, case) in cases().iter().enumerate() {
        let mut s = snapshot_of(case);
        s.learned = serde_json::from_value(case["out"]["learnedModel"].clone()).unwrap();
        compare(&format!("[{i}].advanced"), &case["out"]["advanced"], &advance(&s, 60.0), &mut out);
    }
    finish(out);
}

fn card(slot_index: i64, matched_id: i64) -> OcrCardDetection {
    OcrCardDetection {
        slot_index,
        matched_id: Some(matched_id),
        body_text: Some("aynı yetenek".into()),
        raw_text: "kart".into(),
        matched_name: Some("kart".into()),
        confidence: 1.0,
        ..Default::default()
    }
}
fn bound_card(slot: AbilitySlot) -> OcrCardDetection {
    OcrCardDetection {
        bound_slot: Some(slot),
        bound_confidence: Some(0.9),
        ..card(0, 11)
    }
}

#[test]
fn preserves_manual_corrections_and_clears_a_changed_card() {
    let first = reconcile_bound_slots(&BoundSlotMap::new(), &[card(0, 11), card(1, 22)], true);
    let manual = set_manual_bound_slot(&first, 0, 11, Some(AbilitySlot::E));
    let same = reconcile_bound_slots(&manual, &[card(0, 11), card(1, 22)], true);
    assert_eq!(same[&0].slot, Some(AbilitySlot::E));
    assert_eq!(reconcile_bound_slots(&manual, &[card(0, 33), card(1, 22)], true)[&0].slot, None);
    assert!(reconcile_bound_slots(&manual, &[], false).is_empty());
}

#[test]
fn keeps_physical_position_independent_of_recommendation_rank() {
    let state = set_manual_bound_slot(&BoundSlotMap::new(), 2, 44, Some(AbilitySlot::Q));
    assert_eq!(find_bound_entry(&state, 44).map(|e| e.slot_index), Some(2));
    assert_eq!(to_augment_bound_map(&state)[&44].slot_index, 2);
}

#[test]
fn drops_a_correction_when_ocr_confidently_reports_a_different_ability() {
    let first = reconcile_bound_slots(&BoundSlotMap::new(), &[bound_card(AbilitySlot::Q)], true);
    let manual = set_manual_bound_slot(&first, 0, 11, Some(AbilitySlot::E));
    let next = reconcile_bound_slots(&manual, &[bound_card(AbilitySlot::W)], true);
    assert_eq!(next[&0].slot, Some(AbilitySlot::W));
}

fn spell_data(ids: [i64; 2], pick_rate: f64, play: f64) -> OpggData {
    OpggData {
        spells: Some(OpggSpells {
            ids: ids.to_vec(),
            pick_rate,
            play,
        }),
        ..Default::default()
    }
}
fn spell_ids(name: &str, opgg: Option<OpggData>, mode: GameMode) -> Vec<i64> {
    let picks = recommend_spells(&lookup_champion(&[name]), mode, opgg.as_ref()).unwrap();
    picks.iter().map(|s| s.id).collect()
}

#[test]
fn gives_snowball_to_melee_and_not_to_marksmen() {
    for name in ["Ambessa", "Malphite", "Zed"] {
        assert_eq!(spell_ids(name, None, GameMode::AramMayhem), [4, 32]);
    }
    for name in ["Jinx", "Lux", "Soraka"] {
        assert!(!spell_ids(name, None, GameMode::AramMayhem).contains(&32));
    }
}

#[test]
fn prefers_the_common_opgg_pair_but_not_a_tiny_sample() {
    let mode = GameMode::AramMayhem;
    assert_eq!(spell_ids("Soraka", Some(spell_data([4, 13], 0.42, 113.0)), mode), [4, 13]);
    assert_eq!(spell_ids("Brand", Some(spell_data([4, 32], 0.49, 317.0)), mode), [4, 32]);
    assert_eq!(spell_ids("Malphite", Some(spell_data([4, 1], 1.0, 2.0)), mode), [4, 32]);
}

#[test]
fn never_suggests_a_spell_the_mode_or_champion_cannot_use() {
    let data = || Some(spell_data([4, 3], 0.9, 900.0));
    assert!(!spell_ids("Soraka", data(), GameMode::AramMayhem).contains(&3));
    assert!(spell_ids("Soraka", data(), GameMode::Aram).contains(&3));
    assert!(!spell_ids("Ambessa", None, GameMode::AramMayhem).contains(&13));
    assert!(recommend_spells(&lookup_champion(&["Ambessa"]), GameMode::Arena, None).is_none());
}

fn live() -> LiveGameSnapshot {
    start_simulation(GameMode::AramMayhem, "Ziggs", &["Lux".to_string()])
}
fn lost() -> LiveGameSnapshot {
    LiveGameSnapshot {
        connected: false,
        active_champion: String::new(),
        players: Vec::new(),
        game_window_open: true,
        ..live()
    }
}

#[test]
fn retains_the_confirmed_card_catalog_when_lcu_and_game_data_drop_separately() {
    let raw = LiveGameSnapshot {
        game_mode: GameMode::Aram,
        game_time: 300.0,
        ..live()
    };
    let confirmed = scan_session(None, raw.clone(), 0.0, Some(GameMode::AramMayhem));
    let stale = scan_session(Some(&confirmed), lost(), 5.0, None);
    let back = scan_session(Some(&stale), raw.clone(), 10.0, Some(GameMode::Unknown));
    assert_eq!(back.game_mode, GameMode::AramMayhem);
    let fresh = LiveGameSnapshot { game_time: 1.0, ..raw };
    assert_eq!(scan_session(Some(&stale), fresh, 15.0, None).game_mode, GameMode::Aram);
}

#[test]
fn keeps_the_last_context_during_an_outage_not_on_startup() {
    assert_eq!(scan_session(None, lost(), 1.0, None), lost());
    let stale = scan_session(Some(&live()), lost(), 100.0, None);
    assert_eq!(stale.stale_since, Some(100.0));
    let later = scan_session(Some(&stale), lost(), 60000.0, None);
    assert_eq!(later.active_champion, live().active_champion);
    assert_eq!(later.game_time, live().game_time);
    assert_eq!(later.stale_since, Some(100.0));
    assert_eq!(scan_session(Some(&later), live(), 60005.0, None), live());
}

#[test]
fn survives_one_missing_window_but_releases_a_closed_match() {
    let ended = LiveGameSnapshot {
        game_window_open: false,
        ..lost()
    };
    let stale = scan_session(Some(&live()), ended.clone(), 10.0, None);
    assert!(stale.connected);
    assert_eq!(scan_session(Some(&stale), ended.clone(), 5010.0, None), ended);
    let next = start_simulation(GameMode::Arena, "Jhin", &["Karma".to_string()]);
    assert_eq!(scan_session(Some(&stale), next.clone(), 20.0, None), next);
}

// review.test.ts'in ikinci sınaması coachChat'e (parseQuestionReply) aittir.
#[test]
fn keeps_purchases_removals_and_decisions_with_their_match_time() {
    let item = |id: i64, name: &str| FrameItem {
        id,
        name: name.into(),
        count: 1,
        price: 0.0,
    };
    let mut log = ReviewLog::default();
    let mut start = match_frame(&mock_scenarios()[0].snapshot, &[]);
    start.second = 260.0;
    start.players[1].items = vec![item(3802, "Kayıp Cilt")];
    log.observe(start.clone());
    log.observe(start.clone());
    assert!(!log.changes.is_empty());
    assert!(log.changes.iter().all(|c| c.event == "ilk görüldü"));
    let mut later = start.clone();
    later.second = 302.0;
    later.players[1].items = vec![item(3118, "Habaset")];
    later.picked = vec![FramePick {
        id: 101,
        name: "Kart".into(),
    }];
    log.observe(later.clone());
    assert!(log
        .changes
        .iter()
        .any(|c| c.second == 302.0 && c.name == "Habaset" && c.event == "envantere girdi"));
    assert!(log.changes.iter().any(|c| c.event == "envanterden çıktı"));
    assert!(log.changes.iter().any(|c| c.event == "eklenti seçildi"));
    log.record(260.0, "item", "1", serde_json::to_value(&start).unwrap());
    log.record(302.0, "item", "1", serde_json::to_value(&later).unwrap());
    assert_eq!(log.decisions.iter().map(|d| d.second).collect::<Vec<_>>(), [260.0]);
    let text = serde_json::to_string(&(&log.last, &log.changes, &log.decisions)).unwrap();
    assert!(!text.contains("riotId"));
}

// coachUsage.test.ts'in günlük sınır kısmı tarayıcı deposuna bağlıdır; burada yalnız jeton sayımı.
#[test]
fn counts_tokens_from_either_provider_shape() {
    let count = |v: Value| count_tokens(v.as_object().unwrap()).map(|t| (t.input, t.output, t.thinking, t.total));
    assert_eq!(
        count(json!({"prompt_tokens": 4, "completion_tokens": 6})),
        Some((4.0, 6.0, 0.0, 10.0))
    );
    assert_eq!(
        count(json!({"promptTokenCount": 3, "candidatesTokenCount": 2, "thoughtsTokenCount": 5, "totalTokenCount": 11})),
        Some((3.0, 2.0, 5.0, 11.0))
    );
    assert_eq!(count(json!({"total_tokens": 7})), Some((0.0, 0.0, 0.0, 7.0)));
    assert_eq!(count(json!({"prompt_tokens": 4})), None);
}

#[test]
fn parses_a_riot_id_or_profile_link() {
    let want = |a: &str, b: &str| Some((a.to_string(), b.to_string()));
    assert_eq!(parse_player_input(" Ad Soyad # TR1 "), want("Ad Soyad", "TR1"));
    assert_eq!(
        parse_player_input("https://op.gg/lol/summoners/tr/%C5%9Eans+%C3%87-TR1?x=1"),
        want("Şans Ç", "TR1")
    );
    assert_eq!(parse_player_input("https://op.gg/summoners/tr/%E0%A4-TR1"), None);
    assert_eq!(parse_player_input("#TR1"), None);
    assert_eq!(parse_player_input("Ad"), None);
}
