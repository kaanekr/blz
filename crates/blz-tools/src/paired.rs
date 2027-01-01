//! paired-audit.cjs: her çiftte tek bir şeyi değiştiren senaryolar.
use crate::util::*;
use blz_core::data::augments::{augment_catalog, catalog_for_mode};
use blz_core::data::champions::{champions, ChampionMeta};
use blz_core::data::items::{shop_pool, Item};
use blz_core::engine::items::{alternative_items, rate_item, recommend_situational_items};
use blz_core::engine::live_v5::{recommend_live_v5, BoundSlots};
use blz_core::engine::threats::analyze_enemy_threats;
use blz_core::types::*;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs::OpenOptions;
use std::io::{BufWriter, Write};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const TYPES: [&str; 5] = ["armor", "mr", "peel", "plan", "order"];
const MODE: GameMode = GameMode::AramMayhem;

struct World {
    deck: Vec<AugmentCatalogEntry>,
    choices: Vec<AugmentCatalogEntry>,
    sold: HashSet<i64>,
    /// Karşılaştırılan önceki koşu: indeks -> (a.ad, b.ad)
    drift: Option<HashMap<usize, (f64, f64)>>,
}

#[derive(Default)]
struct Scenario {
    flags: Vec<String>,
    paths: Vec<String>,
    hero: String,
    team: String,
    triple: String,
    line: String,
}

struct Rec {
    items: Vec<i64>,
    cards: Vec<(i64, f64)>,
    value: Option<f64>,
    ad: f64,
}

impl Rec {
    fn json(&self) -> Value {
        let mut out = Map::new();
        out.insert("items".into(), json!(self.items));
        out.insert(
            "cards".into(),
            self.cards.iter().map(|(id, score)| json!([id, jnum(*score)])).collect(),
        );
        if let Some(value) = self.value {
            out.insert("value".into(), jnum(value));
        }
        out.insert("ad".into(), jnum(self.ad));
        Value::Object(out)
    }
}

fn protect(c: &ChampionMeta) -> bool {
    c.has("ally_support")
}

fn plain(c: &ChampionMeta) -> bool {
    !protect(c) && !c.has("hard_cc")
}

fn evaluate(world: &World, kind: &str, x: &LiveGameSnapshot, offers: &[i64], picked: &[AugmentCatalogEntry], out: &mut Scenario) -> Rec {
    let t = analyze_enemy_threats(x, &[]);
    let p = recommend_situational_items(x, picked, &t, None);
    let a = recommend_live_v5(offers, x, picked, &world.deck, &t, None, &BoundSlots::new(), None);
    let value = match kind {
        "armor" => Some(rate_item(item(3036), x, picked, &t, None)),
        "mr" => Some(rate_item(item(3135), x, picked, &t, None)),
        _ => a.iter().find(|r| r.augment.id == 1134).map(|r| r.score),
    };
    let bag: Vec<Item> = x.players[0].items.iter().map(|z| item(z.item_id)).collect();
    let mut seen: HashSet<i64> = bag.iter().map(|z| z.base_id).collect();
    let mut groups: HashSet<&str> = bag.iter().flat_map(|z| z.groups.iter().map(String::as_str)).collect();
    let mut boots = bag.iter().filter(|z| z.kind == blz_core::data::items::ItemKind::Boots).count();
    let offered = sorted_join(offers);
    let returned = sorted_join(&a.iter().map(|z| z.augment.id).collect::<Vec<_>>());
    let unordered = a
        .iter()
        .enumerate()
        .any(|(k, z)| !(z.score >= 0.0 && z.score <= 100.0) || (k > 0 && z.score > a[k - 1].score));
    if p.is_empty() || returned != offered || unordered {
        out.flags.push("invalid".into());
    }
    if a.iter().any(|z| z.reasons.iter().any(|y| y.contains("yedek öneri"))) {
        out.flags.push("fallback".into());
    }
    for r in &p {
        let it = item(r.item_id);
        let second_boots = it.kind == blz_core::data::items::ItemKind::Boots && {
            boots += 1;
            boots > 1
        };
        if !world.sold.contains(&it.id)
            || seen.contains(&it.base_id)
            || it.groups.iter().any(|g| groups.contains(g.as_str()))
            || second_boots
            || it.has_passive("anti_heal")
            || it.has_passive("cleanse")
            || !(r.score >= 0.0 && r.score <= 100.0)
        {
            out.flags.push("shop".into());
        }
        seen.insert(it.base_id);
        groups.extend(it.groups.iter().map(String::as_str));
    }
    if let Some(plan) = &x.plan {
        let first_ok = p.first().is_some_and(|r| Some(&item(r.item_id).base_id) == plan.locked.first());
        let rejected = !first_ok
            || p.iter()
                .cloned()
                .chain(alternative_items(x, picked, &t, &p, None, 6))
                .any(|z| plan.rejected.contains(&item(z.item_id).base_id));
        if rejected {
            out.flags.push("planFailure".into());
        }
    }
    let items: Vec<i64> = p.iter().map(|z| z.item_id).collect();
    out.paths.push(join(&items));
    Rec {
        items,
        cards: a.iter().map(|z| (z.augment.id, z.score)).collect(),
        value,
        ad: t.scores.ad_damage,
    }
}

fn pair(world: &World, i: usize) -> Scenario {
    let mut out = Scenario::default();
    let mut rng = Lcg(((i as u64 + 11) * 334_214_467) as u32);
    let kind = TYPES[i % 5];
    let all: Vec<&'static ChampionMeta> = champions().iter().collect();
    let pool: Vec<&'static ChampionMeta> = if kind == "peel" {
        all.iter().copied().filter(|c| c.ranged).collect()
    } else {
        all.clone()
    };
    let c = pool[(i / 5 * 37 + i % 5) % pool.len()];
    out.hero = c.key.clone();
    let available: Vec<_> = all.iter().copied().filter(|x| !std::ptr::eq(*x, c)).collect();
    let replace: Vec<_> = if kind == "peel" {
        let first = rng.sample(&available.iter().copied().filter(|x| plain(x)).collect::<Vec<_>>(), 2);
        let second = rng.sample(&available.iter().copied().filter(|x| protect(x)).collect::<Vec<_>>(), 2);
        first.into_iter().chain(second).collect()
    } else {
        vec![]
    };
    let rest: Vec<_> = available
        .iter()
        .copied()
        .filter(|x| !replace.iter().any(|r| std::ptr::eq(*r, *x)))
        .collect();
    let mut team = vec![c];
    team.extend(rng.sample(&rest, if replace.is_empty() { 9 } else { 7 }));
    team.extend(replace.iter().take(2));
    let n = rng.below(5);
    let level = 4 + 3 * n + rng.below(3);
    let players: Vec<LivePlayer> = team
        .iter()
        .enumerate()
        .map(|(j, x)| {
            let mut p = scenario_player(x, j, level);
            p.kills = rng.below(4 * n + 1) as f64;
            p.deaths = rng.below(2 * n + 1) as f64;
            p.assists = rng.below(6 * n + 1) as f64;
            p.creep_score = rng.below(25 * n + 1) as f64;
            let ids = if kind == "peel" && j >= 8 { vec![] } else { gear(x).to_vec() };
            p.items = ids
                .into_iter()
                .filter(|id| (x.uses_mana || !uses_mana_stat(*id)) && !([3075, 3065].contains(id) && j > 0 && j <= 5))
                .take(n)
                .map(live_item)
                .collect();
            p
        })
        .collect();
    let game_time = ((2 + n * 4) * 60 + rng.below(120)) as f64;
    let current_gold = rng.below(4200) as f64;
    let s = LiveGameSnapshot {
        game_mode: MODE,
        game_time,
        current_gold,
        active_team: "ORDER".into(),
        active_champion: c.name.clone(),
        players,
        ..LiveGameSnapshot::default()
    };
    let tier = if kind == "peel" {
        "Prismatic"
    } else {
        ["Prismatic", "Gold", "Silver"][rng.below(3)]
    };
    let tier_pool: Vec<i64> = world
        .choices
        .iter()
        .filter(|a| a.tier == tier && (kind != "peel" || a.id != 1134))
        .map(|a| a.id)
        .collect();
    let mut ids = rng.sample(&tier_pool, if kind == "peel" { 2 } else { 3 });
    if kind == "peel" {
        ids.push(1134);
    }
    let picked_pool: Vec<&AugmentCatalogEntry> = world.choices.iter().filter(|x| !ids.contains(&x.id)).collect();
    let picked: Vec<AugmentCatalogEntry> = rng.sample(&picked_pool, n).into_iter().cloned().collect();

    let mut b = s.clone();
    if kind == "armor" || kind == "mr" {
        for p in &mut b.players[1..6] {
            p.items.push(live_item(if kind == "armor" { 1031 } else { 1057 }));
        }
    }
    if kind == "peel" {
        for (j, x) in replace.iter().skip(2).enumerate() {
            b.players[j + 8].champion_name = x.name.clone();
            b.players[j + 8].raw_champion_name = x.key.clone();
        }
    }

    if let Some(old) = &world.drift {
        let (ad_a, ad_b) = (
            analyze_enemy_threats(&s, &[]).scores.ad_damage,
            analyze_enemy_threats(&b, &[]).scores.ad_damage,
        );
        if ad_a != ad_b {
            out.flags.push("offenseDrift".into());
        }
        let Some(&(old_a, old_b)) = old.get(&i) else {
            out.flags.push("missingRow".into());
            return out;
        };
        if old_a != old_b {
            out.flags.push(format!("{kind}OldDrift"));
        }
        if (old_a - old_b).abs() >= 10.0 {
            out.flags.push("tenPoints".into());
        }
        return out;
    }

    let a = evaluate(world, kind, &s, &ids, &picked, &mut out);
    if kind == "plan" {
        b.plan = Some(ItemPlan {
            rejected: vec![item(a.items[0]).base_id],
            locked: vec![item(a.items[1]).base_id],
        });
    }
    let offers: Vec<i64> = if kind == "order" {
        ids.iter().rev().copied().collect()
    } else {
        ids.clone()
    };
    let z = evaluate(world, kind, &b, &offers, &picked, &mut out);
    if (kind == "armor" || kind == "mr") && a.ad != z.ad {
        out.flags.push("offenseDrift".into());
    }
    if kind == "order" {
        let sorted = |r: &Rec| {
            let mut cards = r.cards.clone();
            cards.sort_by_key(|c| c.0);
            cards
        };
        if sorted(&a) != sorted(&z) {
            out.flags.push("orderScore".into());
        }
        if a.cards[0].0 != z.cards[0].0 {
            out.flags
                .push(if a.cards[0].1 == a.cards[1].1 { "tieFlip" } else { "orderFlip" }.into());
        }
    }
    if ["armor", "mr", "peel"].contains(&kind) {
        let change = match (a.value, z.value) {
            (Some(a), Some(z)) if z > a => "Up",
            (Some(a), Some(z)) if z == a => "Same",
            (None, None) => "Same",
            _ => "Down",
        };
        out.flags.push(format!("{kind}{change}"));
    }
    let team_ids: Vec<i64> = team.iter().map(|x| x.id).collect();
    out.team = join(&team_ids);
    out.triple = sorted_join(&ids);
    let picked_ids: Vec<i64> = picked.iter().map(|x| x.id).collect();
    out.line = stringify(json!([i, kind, c.key, team_ids, level, ids, picked_ids, a.json(), z.json()])) + "\n";
    out
}

fn earlier_ad(path: &str) -> Outcome<HashMap<usize, (f64, f64)>> {
    read_text(path.as_ref())?
        .lines()
        .map(|line| {
            let row: Value = serde_json::from_str(line)?;
            let ad = |j: usize| row[j]["ad"].as_f64().ok_or_else(|| format!("{path}: ad alanı yok"));
            let index = row[0].as_u64().ok_or_else(|| format!("{path}: satır numarası yok"))?;
            Ok((index as usize, (ad(7)?, ad(8)?)))
        })
        .collect()
}

pub fn run(args: &Args) -> Outcome {
    let n: usize = if args.flag("--pilot") { 50 } else { 50000 };
    let total = 2 * n;
    let mut suffix = String::new();
    if args.flag("--final") {
        suffix.push_str("-final");
    } else if args.flag("--after") {
        suffix.push_str("-after");
    }
    if args.flag("--fresh") {
        suffix.push_str(&format!("-{}", SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis()));
    }
    let drift = args.value("--drift").map(earlier_ad).transpose()?;
    let dir = args.audit_dir()?;
    let prefix = format!("pairs-{total}{suffix}");
    let file = match drift {
        Some(_) => None,
        // Mevcut kayıt ezilmez.
        None => Some(
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(dir.join(format!("{prefix}.jsonl")))
                .map_err(|e| format!("{prefix}.jsonl: {e}"))?,
        ),
    };
    let deck = catalog_for_mode(augment_catalog(), MODE);
    let world = World {
        choices: deck
            .iter()
            .filter(|a| ["Prismatic", "Gold", "Silver"].contains(&a.tier.as_str()))
            .cloned()
            .collect(),
        deck,
        sold: shop_pool(MODE).iter().map(|i| i.id).collect(),
        drift,
    };
    let start = Instant::now();
    let indices: Vec<usize> = (0..n).filter(|i| world.drift.is_none() || i % 5 <= 1).collect();
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let mut counts = Map::new();
    let mut examples: Map<String, Value> = Map::new();
    let (mut teams, mut triples, mut heroes, mut paths) = (HashSet::new(), HashSet::new(), HashSet::new(), HashSet::new());
    let mut hash = Sha256::new();
    let mut writer = file.map(BufWriter::new);
    // Dilimler paralel hesaplanır, sonuçlar sırayla birleştirilir: çıktı ve özet tek iş parçacığıyla aynıdır.
    for (b, block) in indices.chunks(2500).enumerate() {
        let results: Vec<Scenario> = std::thread::scope(|scope| {
            let workers: Vec<_> = block
                .chunks(block.len().div_ceil(threads).max(1))
                .map(|part| {
                    let world = &world;
                    scope.spawn(move || part.iter().map(|&i| pair(world, i)).collect::<Vec<_>>())
                })
                .collect();
            workers
                .into_iter()
                .flat_map(|w| w.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
                .collect()
        });
        for (&i, result) in block.iter().zip(results) {
            for flag in result.flags {
                let count = counts.get(&flag).and_then(Value::as_u64).unwrap_or(0) + 1;
                counts.insert(flag.clone(), count.into());
                if let Value::Array(list) = examples.entry(flag).or_insert_with(|| json!([])) {
                    if list.len() < 6 {
                        list.push(i.into());
                    }
                }
            }
            if world.drift.is_some() {
                continue;
            }
            heroes.insert(result.hero);
            teams.insert(result.team);
            triples.insert(result.triple);
            paths.extend(result.paths);
            hash.update(result.line.as_bytes());
            if let Some(writer) = &mut writer {
                writer.write_all(result.line.as_bytes())?;
            }
        }
        if world.drift.is_none() && (b + 1) * 2500 <= n {
            println!("{} {}", (b + 1) * 2500, start.elapsed().as_secs_f64().round());
        }
    }
    if world.drift.is_some() {
        counts.entry("offenseDrift").or_insert(0.into());
        println!("{}", pretty(Value::Object(counts)));
        return Ok(());
    }
    if let Some(mut writer) = writer {
        writer.flush()?;
    }
    let summary = json!({
        "scenarios": total,
        "heroes": heroes.len(),
        "teams": teams.len(),
        "triples": triples.len(),
        "paths": paths.len(),
        "counts": counts,
        "examples": examples,
        "ms": start.elapsed().as_secs_f64() * 1000.0,
        "sha256": format!("{:x}", hash.finalize()),
    });
    let text = pretty(summary);
    write_text(&dir.join(format!("{prefix}.json")), &text)?;
    println!("{text}");
    Ok(())
}
