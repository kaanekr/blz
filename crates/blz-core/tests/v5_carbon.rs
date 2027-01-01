//! Carbon aşaması: tüm golden durumları + combatFit.test.ts içindeki Carbon'a ait iddialar.
mod common;

use blz_core::engine::v5::carbon::{enrich_stats_with_items, upgrade_with};
use blz_core::engine::v5::types::{CardResult, Components, EffectiveStats, RankInput, RankOutput};
use common::{compare, finish, golden};
use serde::de::DeserializeOwned;
use serde_json::Value;

fn load<T: DeserializeOwned>(v: &Value) -> T {
    serde_json::from_value(v.clone()).unwrap()
}

#[test]
fn enriched_stats_match_golden() {
    let cases = golden("v5");
    let mut out = Vec::new();
    let cases = cases.as_array().unwrap();
    assert_eq!(cases.len(), 260);
    for (i, case) in cases.iter().enumerate() {
        let input: RankInput = load(&case["input"]);
        let stats: EffectiveStats = load(&case["stats"]);
        let got = enrich_stats_with_items(&stats, &input.items, &input.owned_augments);
        compare(&format!("[{i}].enriched"), &case["enriched"], &got, &mut out);
    }
    finish(out);
}

#[test]
fn upgrade_matches_golden() {
    let cases = golden("v5");
    let mut out = Vec::new();
    for (i, case) in cases.as_array().unwrap().iter().enumerate() {
        let input: RankInput = load(&case["input"]);
        let stats: EffectiveStats = load(&case["stats"]);
        let base: RankOutput = load(&case["base"]);
        let got = upgrade_with(base, &input, &stats);
        compare(&format!("[{i}].carbon"), &case["carbon"], &got, &mut out);
    }
    finish(out);
}

fn rank(champ: &str, level: f64, offers: &[i64], owned: &[i64]) -> Vec<CardResult> {
    let enemies = ["lux", "jinx", "jax", "garen", "ornn"];
    let input = RankInput {
        champ: champ.into(),
        owned_augments: owned.to_vec(),
        enemies: enemies.map(String::from).to_vec(),
        ..Default::default()
    };
    let base = RankOutput {
        champ: champ.into(),
        path: "Full AP".into(),
        level,
        results: offers
            .iter()
            .map(|&id| CardResult {
                id,
                eligible: true,
                // Kırpmaya takılmasın diye motorun taban puanı.
                components: Components {
                    base_power: 50.0,
                    ..Default::default()
                },
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    let stats = EffectiveStats {
        level,
        ap: 200.0,
        total_ad: 80.0,
        max_hp: 1500.0,
        armor: 50.0,
        mr: 40.0,
        attack_speed: 0.8,
        crit_damage: 1.75,
        ..Default::default()
    };
    upgrade_with(base, &input, &stats).results
}

fn card(rows: &[CardResult], id: i64) -> &CardResult {
    rows.iter().find(|r| r.id == id).unwrap()
}

#[test]
fn uses_activation_counts_instead_of_unrelated_hits() {
    let rows = rank("sylas", 3.0, &[1004, 1006, 1019, 1027, 1053, 1310, 1329, 3071], &[]);
    let sim = |id: i64, part: &str, key: &str| card(&rows, id).carbon.as_ref().unwrap()[part][key].as_f64().unwrap();
    let text = |id: i64| card(&rows, id).math_lines.join(" ");
    for id in [1006, 1310, 1329, 3071] {
        assert_eq!(sim(id, "sim", "triggers10s"), 1.0);
        assert_eq!(card(&rows, id).components.trigger_freq, 0.0);
    }
    assert_eq!(sim(1006, "sim", "subTicksPerProc"), 8.0);
    assert_eq!(sim(1329, "cdEcon", "castRateGainPct"), 0.0);
    assert_eq!(sim(1027, "sim", "triggers10s"), 2.0);
    assert!(text(1019).contains("W, E"));
    assert!(text(1004).contains("Gasp mühürlenir"));
    assert!(text(1053).contains("iki biçimden biri"));
}

#[test]
fn prices_lost_ultimate_damage_and_utility() {
    let lines = |champ: &str| card(&rank(champ, 12.0, &[1004], &[]), 1004).math_lines.join(" ");
    let score = |champ: &str, owned: &[i64]| card(&rank(champ, 12.0, &[1004], owned), 1004).score;
    assert!(lines("syndra").contains("koşullu infaz"));
    assert!(lines("karthus").contains("harita geneli"));
    assert!(lines("nidalee").contains("ikinci yetenek seti"));
    assert!(score("syndra", &[1088]) < score("syndra", &[]));
    assert!(score("karthus", &[1088]) < score("karthus", &[]));
    assert!(score("syndra", &[1349]) < score("syndra", &[]));
}
