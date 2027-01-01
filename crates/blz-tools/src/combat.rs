//! audit-combat.cjs: her şampiyon, dizilim ve aşama için bütün eklenti puanları.
use crate::util::*;
use blz_core::engine::build_styles::BuildStyle;
use blz_core::engine::v5::runtime::rank;
use blz_core::engine::v5::types::{RankInput, RankOutput, DATA};
use serde_json::{json, Value};
use std::collections::HashSet;

pub const BUILDS: [(&str, &[i64]); 8] = [
    ("ad", &[3072]),
    ("crit", &[3031, 3006]),
    ("on_hit", &[3153, 3006, 3124]),
    ("lethality", &[3142]),
    ("ap", &[6655, 3089, 3020]),
    ("bruiser", &[3071]),
    ("tank", &[3190, 3111, 3109]),
    ("support", &[6617]),
];

/// (seviye, dakika, rakipler)
pub const SCENARIOS: [(f64, f64, [&str; 5]); 3] = [
    (12.0, 10.0, ["lux", "jinx", "jax", "garen", "ornn"]),
    (3.0, 0.0, ["lux", "jinx", "xerath", "ashe", "ziggs"]),
    (18.0, 20.0, ["amumu", "shen", "malphite", "zac", "sejuani"]),
];

/// Bütün eklentileri sıralar (`rankAll`).
pub fn rank_everything(champ: &str, style: &str, level: f64, minutes: f64, enemies: &[&str], items: &[i64]) -> Outcome<RankOutput> {
    Ok(rank(&RankInput {
        champ: champ.into(),
        build_style: Some(BuildStyle::parse(style).ok_or("bilinmeyen dizilim")?),
        level,
        minutes,
        enemies: enemies.iter().map(|e| (*e).to_string()).collect(),
        items: items.to_vec(),
        offers: DATA.augments.iter().map(|a| a.id).collect(),
        ..RankInput::default()
    }))
}

pub fn champion_rows(args: &Args) -> Outcome<Vec<(String, String)>> {
    let file = read_json(&args.data("champions.json"))?;
    let rows = file["rows"].as_array().ok_or("champions.json: rows yok")?;
    let text = |r: &Value, key: &str| r[key].as_str().unwrap_or_default().to_string();
    Ok(rows.iter().map(|r| (text(r, "key"), text(r, "name"))).collect())
}

/// Bir şampiyonun bütün dizilimlerini denetler; her dizilimin en iyi prizmatiğini döndürür.
fn check(champ: &str, level: f64, minutes: f64, enemies: &[&str]) -> Outcome<(usize, Vec<String>)> {
    let (mut count, mut winners) = (0, Vec::new());
    for (style, items) in BUILDS {
        let held = if minutes != 0.0 { items } else { &[] };
        let out = rank_everything(champ, style, level, minutes, enemies, held)?;
        let results = &out.results;
        ensure!(
            results.iter().map(|r| r.id).collect::<HashSet<_>>().len() == 241,
            "{champ} {style}: 241 kart değil"
        );
        ensure!(Some(results[0].id) == out.best_id, "{champ} {style}: bestId ilk sırada değil");
        let pris: Vec<_> = results.iter().filter(|r| r.tier == "Prismatic").collect();
        ensure!(pris.len() == 72, "{champ} {style}: {} prizmatik", pris.len());
        winners.push(pris.iter().find(|r| r.eligible).ok_or("uygun prizmatik yok")?.name_tr.clone());
        let mut prior = 100.0;
        for r in results {
            ensure!(
                r.score.fract() == 0.0 && r.score >= 0.0 && r.score <= prior,
                "{champ} {style} {} {}",
                r.id,
                r.score
            );
            prior = r.score;
            count += 1;
        }
    }
    Ok((count, winners))
}

pub fn run(args: &Args) -> Outcome {
    let rows = champion_rows(args)?;
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    for (level, minutes, enemies) in SCENARIOS {
        // Şampiyonlar paralel denetlenir, sonuçlar sırayla toplanır.
        let results: Vec<Outcome<(usize, Vec<String>)>> = std::thread::scope(|scope| {
            let workers: Vec<_> = rows
                .chunks(rows.len().div_ceil(threads).max(1))
                .map(|part| scope.spawn(move || part.iter().map(|(c, _)| check(c, level, minutes, &enemies)).collect::<Vec<_>>()))
                .collect();
            workers
                .into_iter()
                .flat_map(|w| w.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
                .collect()
        });
        let mut count = 0;
        let mut winners: Vec<(String, u32)> = Vec::new();
        for result in results {
            let (n, names) = result?;
            count += n;
            for winner in names {
                match winners.iter_mut().find(|(name, _)| *name == winner) {
                    Some((_, n)) => *n += 1,
                    None => winners.push((winner, 1)),
                }
            }
        }
        winners.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        winners.truncate(5);
        println!(
            "{}",
            stringify(json!({ "level": jnum(level), "minutes": jnum(minutes), "count": count, "frequent": winners }))
        );
    }
    Ok(())
}
