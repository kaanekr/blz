//! offline-audit.cjs: 17.300 sabit senaryo.
use crate::util::*;
use blz_core::data::augments::{augment_catalog, catalog_for_mode};
use blz_core::data::champions::{champions, ChampionMeta};
use blz_core::data::items::{find_item, shop_pool};
use blz_core::engine::items::recommend_situational_items;
use blz_core::engine::live_v5::{recommend_live_v5, BoundSlots};
use blz_core::engine::threats::analyze_enemy_threats;
use blz_core::types::*;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::time::Instant;

const SETS: [&str; 6] = ["tank", "marksman", "mage", "bruiser", "assassin", "enchanter"];

pub fn run(args: &Args) -> Outcome {
    let size: usize = if args.flag("--pilot") { 100 } else { 17300 };
    let before = args.value("--compare").map(|p| read_json(p.as_ref())).transpose()?;
    let mode = GameMode::AramMayhem;
    let all: Vec<&'static ChampionMeta> = champions().iter().collect();
    let catalog = catalog_for_mode(augment_catalog(), mode);
    let shop: HashSet<i64> = shop_pool(mode).iter().map(|i| i.id).collect();
    let deck: Vec<Vec<&AugmentCatalogEntry>> = ["Prismatic", "Gold", "Silver"]
        .iter()
        .map(|t| catalog.iter().filter(|a| a.tier == *t).collect())
        .collect();
    ensure!(all.len() == 173 && deck.iter().all(|d| d.len() >= 4), "catalog");
    let start = Instant::now();
    let mut results: Vec<Value> = Vec::new();
    let mut errors: Vec<Value> = Vec::new();
    let mut timings: Vec<f64> = Vec::new();
    let mut seed = Lcg(22091);
    let mut rand = |n: usize| (seed.step() as usize) % n;
    'outer: for j in 0..173 {
        let champ = all[(j * 37) % 173];
        for k in 0..20 {
            let mut pool: Vec<_> = all.iter().copied().filter(|c| !std::ptr::eq(*c, champ)).collect();
            let mut team = vec![champ];
            for i in 0..9 {
                let subset: Vec<_> = if i < 5 && k < 12 && i < if k < 6 { 5 } else { 3 } {
                    pool.iter().copied().filter(|c| c.role.as_str() == SETS[k % 6]).collect()
                } else {
                    vec![]
                };
                let c = if subset.is_empty() {
                    pool[rand(pool.len())]
                } else {
                    subset[rand(subset.len())]
                };
                pool.retain(|x| !std::ptr::eq(*x, c));
                team.push(c);
            }
            for n in 0..5 {
                let players: Vec<LivePlayer> = team
                    .iter()
                    .enumerate()
                    .map(|(i, c)| {
                        let mut p = scenario_player(c, i, 4 + n * 3);
                        p.kills = if i == 1 { n * 3 } else { n } as f64;
                        p.deaths = n as f64;
                        p.assists = (2 * n) as f64;
                        p.creep_score = (n * 11) as f64;
                        p.items = gear(c).into_iter().take(n).map(live_item).collect();
                        p
                    })
                    .collect();
                let own: Vec<i64> = players[0].items.iter().map(|i| i.item_id).collect();
                let s = LiveGameSnapshot {
                    game_mode: mode,
                    game_time: ((2 + n * 4) * 60) as f64,
                    current_gold: (1450 + n * 300) as f64,
                    active_team: "ORDER".into(),
                    active_champion: champ.name.clone(),
                    players,
                    ..LiveGameSnapshot::default()
                };
                let tier = (j + k + n) % 3;
                let d = &deck[tier];
                let offset = rand(d.len());
                let mut ids: Vec<i64> = (0..3).map(|z| d[(offset + z) % d.len()].id).collect();
                if k == 0 && tier == 0 && !ids.contains(&1134) {
                    ids[0] = 1134;
                }
                let picked: Vec<AugmentCatalogEntry> = if n > 1 {
                    let a = d[(offset + 4) % d.len()];
                    if ids.contains(&a.id) {
                        vec![]
                    } else {
                        vec![a.clone()]
                    }
                } else {
                    vec![]
                };
                let begin = Instant::now();
                let t = analyze_enemy_threats(&s, &[]);
                let p = recommend_situational_items(&s, &picked, &t, None);
                let a = recommend_live_v5(&ids, &s, &picked, &catalog, &t, None, &BoundSlots::new(), None);
                timings.push(begin.elapsed().as_secs_f64() * 1000.0);
                let mut seen: HashSet<i64> = own.iter().copied().collect();
                let mut groups: HashSet<&str> = own
                    .iter()
                    .filter_map(|id| find_item(*id))
                    .flat_map(|i| i.groups.iter().map(String::as_str))
                    .collect();
                let mut fail = |why: &str| errors.push(json!([champ.name, k, n, why]));
                if p.is_empty()
                    || a.len() != 3
                    || a.iter()
                        .any(|x| !ids.contains(&x.augment.id) || !(x.score >= 0.0 && x.score <= 100.0))
                {
                    fail("cards/path");
                }
                if a.iter().any(|x| x.reasons.iter().any(|y| y.contains("yedek öneri"))) {
                    fail("fallback");
                }
                for r in &p {
                    let i = item(r.item_id);
                    if !shop.contains(&i.id)
                        || seen.contains(&i.id)
                        || i.groups.iter().any(|g| groups.contains(g.as_str()))
                        || i.has_passive("anti_heal")
                        || i.has_passive("cleanse")
                        || !(r.score >= 0.0 && r.score <= 100.0)
                    {
                        fail(&i.name_tr);
                    }
                    seen.insert(i.id);
                    groups.extend(i.groups.iter().map(String::as_str));
                }
                results.push(json!([
                    champ.key,
                    k,
                    n,
                    p.iter().map(|r| r.item_id).collect::<Vec<_>>(),
                    a.iter().map(|x| json!([x.augment.id, jnum(x.score)])).collect::<Vec<_>>(),
                    team.iter().skip(1).map(|c| c.id).collect::<Vec<_>>(),
                    picked.iter().map(|x| x.id).collect::<Vec<_>>(),
                ]));
                if results.len() == size {
                    break 'outer;
                }
            }
        }
    }
    let ms = start.elapsed().as_secs_f64() * 1000.0;
    timings.sort_by(f64::total_cmp);
    let mut summary = json!({
        "size": size,
        "ms": ms,
        "p95": timings[(size as f64 * 0.95).floor() as usize],
        "max": timings.last(),
        "errors": errors.len(),
    });
    if let Some(before) = before {
        let old = before["results"].as_array().ok_or("karşılaştırma dosyasında results yok")?;
        ensure!(old.len() >= results.len(), "karşılaştırma dosyası kısa: {}", old.len());
        let count = |f: &dyn Fn(&Value, &Value) -> bool| results.iter().zip(old).filter(|(a, b)| f(a, b)).count();
        summary["changedInputs"] = count(&|a, b| {
            [0, 1, 2, 5, 6].iter().any(|&k| a[k] != b[k]) || crate::crosscheck::sorted_cards(a) != crate::crosscheck::sorted_cards(b)
        })
        .into();
        summary["changedFirstItem"] = count(&|a, b| a[3][0] != b[3][0]).into();
        summary["changedTopCard"] = count(&|a, b| a[4][0][0] != b[4][0][0]).into();
    }
    let first_errors: Vec<Value> = errors.iter().take(4).cloned().collect();
    println!("{} {}", pretty(summary.clone()), stringify(Value::Array(first_errors)));
    write_text(
        &args.audit_dir()?.join(format!("audit-next-{size}.json")),
        &stringify(json!({ "summary": summary, "errors": errors, "results": results })),
    )
}
