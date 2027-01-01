//! extra-validation.cjs: dört kart, eşya istatistikleri, mana dönüşümü ve ulti etkileşimleri.
use crate::util::*;
use blz_core::data::augments::{augment_catalog, catalog_for_mode};
use blz_core::data::champions::{champions, DamageClass};
use blz_core::data::items::shop_pool;
use blz_core::engine::build_styles::BuildStyle;
use blz_core::engine::compare::{benchmark, Benchmark};
use blz_core::engine::items::rate_item;
use blz_core::engine::live_v5::{recommend_live_v5, BoundSlots};
use blz_core::engine::simulation::start_simulation;
use blz_core::engine::threats::analyze_enemy_threats;
use blz_core::engine::v5::types::get_champion;
use blz_core::types::*;
use serde_json::{json, Value};

#[derive(Default)]
struct Totals {
    comparisons: u32,
    skill_champions: u32,
    mana_up: u32,
    mana_same: u32,
    mana_down: u32,
    four_cards: u32,
    mismatched_classes: u32,
    sealed_ult_leaks: u32,
    combo_displayed: u32,
}

fn sane(v: &Benchmark) -> bool {
    [v.hp, v.ap, v.ad, v.physical, v.magic, v.aa, v.spell]
        .into_iter()
        .chain(v.skills.iter().map(|x| x.value))
        .all(|n| n.is_finite() && n >= 0.0)
}

pub fn run(args: &Args) -> Outcome {
    let mode = GameMode::AramMayhem;
    let all = champions();
    let shop = shop_pool(mode);
    let deck = catalog_for_mode(augment_catalog(), mode);
    let slots = BoundSlots::new();
    let mut totals = Totals::default();
    let eligible: Vec<&str> = all
        .iter()
        .filter(|c| c.ranged && !get_champion(&c.key).is_some_and(|v| v.is_melee))
        .map(|c| c.key.as_str())
        .collect();
    let mut rows: Vec<Value> = Vec::new();
    for (i, c) in all.iter().enumerate() {
        let enemies: Vec<String> = (0..5).map(|k| all[(i + k + 1) % all.len()].name.clone()).collect();
        let mut s = start_simulation(mode, &c.name, &enemies);
        s.game_time = 720.0;
        s.players.iter_mut().for_each(|p| p.level = 12.0);
        let t = analyze_enemy_threats(&s, &[]);
        let card = |id: i64| -> Outcome<AugmentCatalogEntry> {
            Ok(deck.iter().find(|a| a.id == id).cloned().ok_or_else(|| format!("kart yok: {id}"))?)
        };
        let sealed = recommend_live_v5(&[1088, 1349], &s, &[card(1004)?], &deck, &t, None, &slots, None);
        ensure!(sealed.len() == 2, "{}: mühürlü ulti testinde {} kart", c.key, sealed.len());
        if sealed.iter().any(|a| a.score > 0.0) {
            totals.sealed_ult_leaks += 1;
        }
        let combo = recommend_live_v5(&[1030], &s, &[card(1041)?], &deck, &t, None, &slots, None);
        ensure!(!combo.is_empty(), "{}: kombo kartı dönmedi", c.key);
        if combo[0].reasons.iter().any(|x| x.to_lowercase().contains("sinerji ·")) {
            totals.combo_displayed += 1;
        }
        let offers: Vec<i64> = deck
            .iter()
            .filter(|a| a.tier == "Prismatic" && a.id != 1134)
            .map(|a| a.id)
            .collect();
        let ids: Vec<i64> = (0..4).map(|k| offers[(i + k * 7) % offers.len()]).collect();
        let rank = |arr: &[i64]| -> Vec<(i64, f64)> {
            recommend_live_v5(arr, &s, &[], &deck, &t, None, &slots, None)
                .iter()
                .map(|x| (x.augment.id, x.score))
                .collect()
        };
        let a = rank(&ids);
        ensure!(a.len() == 4, "{}: dört kart yerine {}", c.key, a.len());
        let mut reversed = ids.clone();
        reversed.reverse();
        ensure!(a == rank(&reversed), "{}: kart sırası sonucu değiştirdi", c.key);
        totals.four_cards += 1;
        let initial = benchmark(&s, &[], None);
        if !initial.skills.is_empty() {
            totals.skill_champions += 1;
        }
        for &candidate in shop {
            let v = benchmark(&s, &[], Some(candidate));
            ensure!(sane(&v), "{} / {}: geçersiz karşılaştırma", c.key, candidate.name_en);
            if candidate.stats.val(blz_core::data::items::StatKey::Hp) != 0.0 {
                ensure!(v.hp >= initial.hp, "{} / {}: can azaldı", c.key, candidate.name_en);
            }
            totals.comparisons += 1;
        }
        if c.uses_mana && c.damage == DamageClass::Ap {
            s.build_style = Some(BuildStyle::parse("ap").ok_or("ap dizilimi yok")?);
            let score = |p: &[AugmentCatalogEntry]| rate_item(item(6655), &s, p, &t, None);
            let x = score(&[]);
            let y = score(&[card(3059)?]);
            if y > x {
                totals.mana_up += 1;
            } else if y == x {
                totals.mana_same += 1;
            } else {
                totals.mana_down += 1;
                rows.push(json!([c.key, jnum(x), jnum(y)]));
            }
        }
        if c.ranged && !eligible.contains(&c.key.as_str()) {
            totals.mismatched_classes += 1;
        }
    }
    let totals = json!({
        "comparisons": totals.comparisons,
        "skillChampions": totals.skill_champions,
        "manaUp": totals.mana_up,
        "manaSame": totals.mana_same,
        "manaDown": totals.mana_down,
        "fourCards": totals.four_cards,
        "mismatchedClasses": totals.mismatched_classes,
        "sealedUltLeaks": totals.sealed_ult_leaks,
        "comboDisplayed": totals.combo_displayed,
    });
    rows.truncate(5);
    println!("{} {}", pretty(totals), stringify(Value::Array(rows)));
    args.audit_dir()?;
    Ok(())
}
