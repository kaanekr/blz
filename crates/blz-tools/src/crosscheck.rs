//! audit-crosscheck.cjs: offline-audit çıktısı üzerinde bağımsız sayımlar ve ikinci bir rastgele tur.
use crate::util::*;
use blz_core::data::augments::{augment_catalog, catalog_for_mode};
use blz_core::data::champions::{champions, ChampionMeta, DamageClass};
use blz_core::data::items::{shop_pool, Item, ItemKind, StatKey};
use blz_core::engine::build_styles::BuildStyle;
use blz_core::engine::items::{alternative_items, recommend_situational_items};
use blz_core::engine::live_v5::{recommend_live_v5, BoundSlots};
use blz_core::engine::threats::analyze_enemy_threats;
use blz_core::types::*;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};

fn ids(v: &Value) -> Vec<i64> {
    v.as_array().map_or_else(Vec::new, |a| a.iter().filter_map(Value::as_i64).collect())
}

fn cards(x: &Value) -> Vec<i64> {
    x[4].as_array()
        .map_or_else(Vec::new, |a| a.iter().filter_map(|c| c[0].as_i64()).collect())
}

pub fn sorted_cards(x: &Value) -> String {
    sorted_join(&cards(x))
}

fn rows_of(value: &Value) -> Outcome<&Vec<Value>> {
    Ok(value["results"].as_array().ok_or("results yok")?)
}

pub fn run(args: &Args) -> Outcome {
    let mode = GameMode::AramMayhem;
    let all: Vec<&'static ChampionMeta> = champions().iter().collect();
    let shop = shop_pool(mode);
    let deck = catalog_for_mode(augment_catalog(), mode);
    let file = read_json(&args.audit_dir()?.join("audit-next-17300.json"))?;
    let rows = rows_of(&file)?;
    let champs: HashMap<&str, &ChampionMeta> = all.iter().map(|c| (c.key.as_str(), *c)).collect();
    let champ = |x: &Value| -> &ChampionMeta { champs[x[0].as_str().unwrap_or_default()] };
    let full = |x: &Value| -> Vec<Item> {
        let n = x[2].as_u64().unwrap_or(0) as usize;
        gear(champ(x)).into_iter().take(n).chain(ids(&x[3])).map(item).collect()
    };
    let uniq = |f: &dyn Fn(&Value) -> String| rows.iter().map(f).collect::<HashSet<_>>().len();
    let count = |f: &dyn Fn(&Value) -> bool| rows.iter().filter(|x| f(x)).count();
    let possible: usize = ["Prismatic", "Gold", "Silver"]
        .iter()
        .map(|t| {
            let n = deck.iter().filter(|x| x.tier == *t).count();
            n * (n - 1) * (n - 2) / 6
        })
        .sum();
    let mut stats = Map::new();
    let mut put = |key: &str, value: usize| stats.insert(key.into(), value.into());
    put("teams", uniq(&|x| format!("{},{}", x[0], x[5])));
    put("triples", uniq(&sorted_cards));
    put("cards", rows.iter().flat_map(cards).collect::<HashSet<_>>().len());
    put("possible", possible);
    put("paths", uniq(&|x| x[3].to_string()));
    put("first", uniq(&|x| x[3][0].to_string()));
    // Önceki koşuyla kıyas yalnızca --compare verilince yapılır.
    if let Some(path) = args.value("--compare") {
        let before = read_json(path.as_ref())?;
        let old = rows_of(&before)?;
        ensure!(old.len() >= rows.len(), "karşılaştırma dosyası kısa: {}", old.len());
        let versus = |f: &dyn Fn(&Value, &Value) -> bool| rows.iter().zip(old).filter(|(x, o)| f(x, o)).count();
        put(
            "inputs",
            versus(&|x, o| sorted_cards(x) != sorted_cards(o) || [0, 1, 2, 5, 6].iter().any(|&k| x[k] != o[k])),
        );
        put("scores", versus(&|x, o| x[4] != o[4]));
        put("rank", versus(&|x, o| cards(x) != cards(o)));
        put("top", versus(&|x, o| x[4][0][0] != o[4][0][0]));
        put("pathsChanged", versus(&|x, o| x[3] != o[3]));
    }
    put("ties", count(&|x| x[4][0][1] == x[4][1][1]));
    put(
        "duplicateCards",
        count(&|x| cards(x).into_iter().collect::<HashSet<_>>().len() != 3),
    );
    put(
        "unsorted",
        count(&|x| {
            x[4].as_array()
                .is_some_and(|a| a.windows(2).any(|w| w[1][1].as_f64() > w[0][1].as_f64()))
        }),
    );
    put(
        "multipleBoots",
        count(&|x| full(x).iter().filter(|i| i.kind == ItemKind::Boots).count() > 1),
    );
    put(
        "duplicateBase",
        count(&|x| {
            let list = full(x);
            list.iter().map(|i| i.base_id).collect::<HashSet<_>>().len() < list.len()
        }),
    );
    put("over6", count(&|x| full(x).len() > 6));
    put(
        "critOverflow",
        count(&|x| full(x).iter().take(6).map(|i| i.stats.val(StatKey::Crit)).sum::<f64>() > 100.0),
    );
    put(
        "mana",
        count(&|x| !champ(x).uses_mana && ids(&x[3]).into_iter().any(uses_mana_stat)),
    );
    put(
        "unavailable",
        count(&|x| ids(&x[3]).into_iter().any(|id| !shop.iter().any(|i| i.id == id))),
    );
    println!("{}", pretty(Value::Object(stats)));
    for key in ["aatrox", "sett", "urgot", "caitlyn", "ezreal", "ziggs"] {
        let names = blz_core::js::unique(
            rows.iter()
                .filter(|x| x[0] == key && x[2] == 0)
                .filter_map(|x| x[3][0].as_i64())
                .map(|id| item(id).name_tr.clone()),
        );
        println!("{key} {}", stringify(json!(names)));
    }

    let mut rng = Lcg(23071);
    let (mut runs, mut lock, mut reject, mut bad_offer, mut fallback) = (0usize, 0, 0, 0, 0);
    let (mut style_changed, mut first, mut unfit, mut gaps) = (0, 0, 0, 0);
    let mut triples = HashSet::new();
    let slots = BoundSlots::new();
    for &c in &all {
        for j in 0..10 {
            let others: Vec<_> = all.iter().copied().filter(|x| !std::ptr::eq(*x, c)).collect();
            let mut team = vec![c];
            team.extend(rng.sample(&others, 9));
            let n = j % 5;
            let players: Vec<LivePlayer> = team
                .iter()
                .enumerate()
                .map(|(i, x)| {
                    let mut p = scenario_player(x, i, 4 + n * 3);
                    p.kills = rng.below(4 * n + 1) as f64;
                    p.deaths = rng.below(2 * n + 1) as f64;
                    p.assists = rng.below(6 * n + 1) as f64;
                    p.creep_score = rng.below(25 * n + 1) as f64;
                    p.items = gear(x)
                        .into_iter()
                        .filter(|id| x.uses_mana || !uses_mana_stat(*id))
                        .take(n)
                        .map(live_item)
                        .collect();
                    p
                })
                .collect();
            let s = LiveGameSnapshot {
                game_mode: mode,
                game_time: ((2 + n * 4) * 60) as f64,
                current_gold: rng.below(3500) as f64,
                active_team: "ORDER".into(),
                active_champion: c.name.clone(),
                players,
                ..LiveGameSnapshot::default()
            };
            let tier = ["Prismatic", "Silver", "Gold"][runs % 3];
            runs += 1;
            let d: Vec<i64> = deck.iter().filter(|x| x.tier == tier).map(|x| x.id).collect();
            let offered = rng.sample(&d, 3);
            let left: Vec<&AugmentCatalogEntry> = deck.iter().filter(|x| !offered.contains(&x.id)).collect();
            let picked: Vec<AugmentCatalogEntry> = rng.sample(&left, n).into_iter().cloned().collect();
            let t = analyze_enemy_threats(&s, &[]);
            let a = recommend_live_v5(&offered, &s, &picked, &deck, &t, None, &slots, None);
            let key = sorted_join(&offered);
            triples.insert(key.clone());
            if key != sorted_join(&a.iter().map(|r| r.augment.id).collect::<Vec<_>>())
                || a.iter().any(|r| !(r.score >= 0.0 && r.score <= 100.0))
            {
                bad_offer += 1;
            }
            if a.iter().any(|r| r.reasons.iter().any(|y| y.contains("yedek öneri"))) {
                fallback += 1;
            }
            let path = recommend_situational_items(&s, &picked, &t, None);
            if path.len() < 2 {
                gaps += 1;
                continue;
            }
            let (ban, pin) = (item(path[0].item_id).base_id, item(path[1].item_id).base_id);
            let mut next = s.clone();
            next.plan = Some(ItemPlan {
                locked: vec![pin],
                rejected: vec![ban],
            });
            let p = recommend_situational_items(&next, &picked, &t, None);
            if p.first().is_none_or(|r| item(r.item_id).base_id != pin) {
                lock += 1;
            }
            let alternatives = alternative_items(&next, &picked, &t, &p, None, 6);
            if p.iter().chain(&alternatives).any(|r| item(r.item_id).base_id == ban) {
                reject += 1;
            }
            let mut other = s.clone();
            let style = if c.damage == DamageClass::Ap { "tank" } else { "ap" };
            other.build_style = Some(BuildStyle::parse(style).ok_or("bilinmeyen dizilim")?);
            let reroll = recommend_situational_items(&other, &picked, &t, None);
            if path.iter().map(|r| r.item_id).ne(reroll.iter().map(|r| r.item_id)) {
                style_changed += 1;
            }
            if Some(path[0].item_id) != reroll.first().map(|r| r.item_id) {
                first += 1;
            }
            if !c.uses_mana && path.iter().any(|r| uses_mana_stat(r.item_id)) {
                unfit += 1;
            }
        }
    }
    ensure!(runs == 1730, "Senaryo sayısı tutarsız");
    println!(
        "{}",
        pretty(json!({
            "runs": runs, "uniqueTriples": triples.len(), "gaps": gaps, "lock": lock, "reject": reject,
            "badOffer": bad_offer, "fallback": fallback, "styleChanged": style_changed, "first": first, "unfit": unfit,
        }))
    );
    Ok(())
}
