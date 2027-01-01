//! engine.js portu: kaydedilmiş 260 girdinin `stats` ve `base` çıktılarıyla birebir karşılaştırma.
mod common;

use blz_core::engine::v5::engine::{compute_effective_stats, rank};
use blz_core::engine::v5::types::RankInput;
use common::{compare, finish, golden};
use std::collections::HashMap;

#[test]
fn effective_stats_match_golden() {
    let data = golden("v5");
    let cases = data.as_array().unwrap();
    assert_eq!(cases.len(), 260);
    let mut out = Vec::new();
    for (i, case) in cases.iter().enumerate() {
        let input: RankInput = serde_json::from_value(case["input"].clone()).unwrap();
        let got = compute_effective_stats(
            &input.champ,
            input.path.as_deref().unwrap_or(""),
            input.level,
            &input.items,
            &HashMap::new(),
            &input.owned_augments,
        );
        let mut want = case["stats"].clone();
        let valid = want.as_object_mut().unwrap().remove("validItems").unwrap();
        let ids: Vec<i64> = got.valid_items.iter().map(|it| it.id).collect();
        compare(&format!("{i}.validItems"), &valid, &ids, &mut out);
        compare(&format!("{i}.stats"), &want, &got, &mut out);
    }
    finish(out);
}

#[test]
fn rank_matches_golden() {
    let data = golden("v5");
    let mut out = Vec::new();
    for (i, case) in data.as_array().unwrap().iter().enumerate() {
        let input: RankInput = serde_json::from_value(case["input"].clone()).unwrap();
        compare(&format!("{i}.base"), &case["base"], &rank(&input), &mut out);
    }
    finish(out);
}
