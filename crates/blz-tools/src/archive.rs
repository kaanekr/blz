//! archive-crosscheck.cjs: yerel maç dışa aktarımında seçilen kartlar aynı nadirlikteki kartlarla kıyaslanır.
use crate::util::*;
use blz_core::data::augments::{augment_catalog, catalog_for_mode};
use blz_core::data::champions::champions;
use blz_core::engine::v5::runtime::rank;
use blz_core::engine::v5::types::RankInput;
use blz_core::types::GameMode;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap};

pub fn run(args: &Args) -> Outcome {
    let input = args.positional().ok_or("Kullanım: archive-crosscheck <girdi.json>")?;
    let file = read_json(input.as_ref())?;
    let games = file["games"].as_array().ok_or("games yok")?;
    let mode = GameMode::AramMayhem;
    let deck = catalog_for_mode(augment_catalog(), mode);
    let by_id: HashMap<i64, &str> = champions().iter().map(|c| (c.id, c.key.as_str())).collect();
    let tiers: HashMap<i64, &str> = deck.iter().map(|x| (x.id, x.tier.as_str())).collect();
    let offers: Vec<i64> = deck.iter().map(|x| x.id).collect();
    let (mut players, mut unknown, mut known, mut blocked, mut top, mut bottom) = (0, 0, 0, 0, 0, 0);
    let mut missing: BTreeMap<i64, u32> = BTreeMap::new();
    let mut flags: Vec<(bool, Value)> = Vec::new();
    for g in games {
        ensure!(g["mode"] == mode.as_str(), "mode");
        for row in g["rows"].as_array().ok_or("rows yok")? {
            players += 1;
            let key = |v: &Value| v.as_i64().and_then(|id| by_id.get(&id)).map(|k| (*k).to_string());
            let champ = key(&row["champion"]).ok_or("profile")?;
            let enemies: Vec<String> = row["enemies"]
                .as_array()
                .ok_or("enemies yok")?
                .iter()
                .map(|v| key(v).ok_or("profile"))
                .collect::<Result<_, _>>()?;
            // Sabit, yapay erken oyun bağlamı. Girdi yalnızca kimliklerdir; son alımlar ve sonuç sızmaz.
            let results = rank(&RankInput {
                champ: champ.clone(),
                enemies,
                level: 3.0,
                minutes: 0.0,
                offers: offers.clone(),
                ..RankInput::default()
            })
            .results;
            for id in row["augments"].as_array().ok_or("augments yok")? {
                let id = id.as_i64().ok_or("augment kimliği")?;
                let Some((r, tier)) = results.iter().find(|z| z.id == id).zip(tiers.get(&id)) else {
                    unknown += 1;
                    *missing.entry(id).or_default() += 1;
                    continue;
                };
                known += 1;
                let peers: Vec<_> = results.iter().filter(|z| z.eligible && tiers.get(&z.id) == Some(tier)).collect();
                let beaten: f64 = peers
                    .iter()
                    .map(|z| {
                        if r.score > z.score {
                            1.0
                        } else if r.score == z.score {
                            0.5
                        } else {
                            0.0
                        }
                    })
                    .sum();
                let pct = beaten / peers.len() as f64;
                if !r.eligible {
                    blocked += 1;
                } else if pct >= 0.75 {
                    top += 1;
                } else if pct < 0.25 {
                    bottom += 1;
                }
                if !r.eligible || pct < 0.25 {
                    flags.push((
                        r.eligible,
                        json!({ "champ": champ, "id": id, "eligible": r.eligible, "score": jnum(r.score), "tier": tier }),
                    ));
                }
            }
        }
    }
    let counts = json!({
        "games": games.len(), "players": players, "unknown": unknown, "known": known,
        "blocked": blocked, "topQuarter": top, "bottomQuarter": bottom,
    });
    let missing: Map<String, Value> = missing.into_iter().map(|(id, n)| (id.to_string(), n.into())).collect();
    let blocked_examples: Vec<Value> = flags.iter().filter(|(e, _)| !e).take(3).map(|(_, v)| v.clone()).collect();
    println!(
        "{} {} {}",
        pretty(counts.clone()),
        stringify(Value::Object(missing.clone())),
        stringify(Value::Array(blocked_examples))
    );
    let flags: Vec<Value> = flags.into_iter().map(|(_, v)| v).collect();
    write_text(
        &args.audit_dir()?.join("archive-check.json"),
        &pretty(json!({ "counts": counts, "missing": missing, "flags": flags })),
    )
}
