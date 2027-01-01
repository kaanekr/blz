//! check-pairs.cjs: bağımsız okuyucu. Öneri motorunu çağırmaz.
use crate::util::*;
use blz_core::data::items::{all_items, CatalogItem, StatKey};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::path::Path;

fn read(dir: &Path, total: usize, suffix: &str) -> Outcome<Vec<Value>> {
    let stem = format!("pairs-{total}{suffix}");
    let raw = read_text(&dir.join(format!("{stem}.jsonl")))?;
    let summary = read_json(&dir.join(format!("{stem}.json")))?;
    let digest = format!("{:x}", Sha256::digest(raw.as_bytes()));
    ensure!(summary["sha256"] == digest.as_str(), "{stem}: dosya özeti uyuşmuyor");
    let rows = raw
        .trim()
        .split('\n')
        .map(serde_json::from_str)
        .collect::<Result<Vec<Value>, _>>()?;
    ensure!(rows.len() == total / 2, "{stem}: {} satır", rows.len());
    Ok(rows)
}

fn ints(v: &Value) -> Vec<i64> {
    v.as_array().map_or_else(Vec::new, |a| a.iter().filter_map(Value::as_i64).collect())
}

fn cards(r: &Value) -> Vec<(i64, f64)> {
    r["cards"].as_array().map_or_else(Vec::new, |a| {
        a.iter()
            .map(|c| (c[0].as_i64().unwrap_or(-1), c[1].as_f64().unwrap_or(f64::NAN)))
            .collect()
    })
}

fn verify(ids: &[i64], r: &Value) -> Outcome {
    ensure!(ids.iter().collect::<HashSet<_>>().len() == 3, "üç farklı kart değil");
    let list = cards(r);
    let offered: Vec<i64> = list.iter().map(|c| c.0).collect();
    ensure!(sorted_join(&offered) == sorted_join(ids), "kartlar teklifle uyuşmuyor");
    let items = ints(&r["items"]);
    ensure!(items.iter().collect::<HashSet<_>>().len() == items.len(), "yinelenen eşya");
    ensure!(!items.is_empty(), "boş eşya yolu");
    for (k, (_, score)) in list.iter().enumerate() {
        ensure!(
            score.is_finite() && *score >= 0.0 && *score <= 100.0 && (k == 0 || *score <= list[k - 1].1),
            "geçersiz puan sırası"
        );
    }
    Ok(())
}

/// Bozuk çıktıların reddedildiğini gösterir; kontrollerin her şeyi kabul etmediğinden emin olur.
fn fault_injection(ids: &[i64], good: &Value) -> Outcome {
    let mutations: [fn(&mut Value); 5] = [
        |r| {
            if let Some(list) = r["cards"].as_array_mut() {
                list.reverse();
                for (i, v) in list.iter_mut().enumerate() {
                    v[1] = i.into();
                }
            }
        },
        |r| {
            r["cards"].as_array_mut().and_then(Vec::pop);
        },
        |r| {
            let first = r["items"][0].clone();
            if let Some(list) = r["items"].as_array_mut() {
                list.push(first);
            }
        },
        |r| r["cards"][0][1] = 101.into(),
        |r| r["cards"][0][0] = 0.into(),
    ];
    for (n, mutate) in mutations.iter().enumerate() {
        let mut bad = good.clone();
        mutate(&mut bad);
        ensure!(verify(ids, &bad).is_err(), "hata enjeksiyonu {n} yakalanmadı");
    }
    Ok(())
}

#[derive(Default)]
struct Tally {
    stats: Map<String, Value>,
    examples: Map<String, Value>,
}

impl Tally {
    fn flag(&mut self, key: &str, i: usize) {
        let count = self.stats.get(key).and_then(Value::as_u64).unwrap_or(0) + 1;
        self.stats.insert(key.into(), count.into());
        if let Value::Array(list) = self.examples.entry(key).or_insert_with(|| json!([])) {
            if list.len() < 5 {
                list.push(i.into());
            }
        }
    }
}

pub fn run(args: &Args) -> Outcome {
    let total = if args.flag("--pilot") { 100 } else { 100_000 };
    let dir = args.audit_dir()?;
    let first = read(&dir, total, "")?;
    let last = if args.flag("--final") {
        read(&dir, total, "-final")?
    } else {
        first.clone()
    };
    let items: HashMap<i64, &CatalogItem> = all_items().iter().map(|i| (i.id, i)).collect();
    let mut tally = Tally::default();
    fault_injection(&ints(&last[0][5]), &last[0][7])?;
    for (i, (row, old)) in last.iter().zip(&first).enumerate() {
        ensure!(row[0] == i, "{i}: satır sırası");
        ensure!((0..7).all(|k| row[k] == old[k]), "{i}: girdiler iki koşuda farklı");
        let kind = row[1].as_str().unwrap_or_default();
        let (team, ids, picked) = (ints(&row[3]), ints(&row[5]), ints(&row[6]));
        ensure!(team.iter().collect::<HashSet<_>>().len() == 10, "{i}: takım");
        ensure!(!picked.iter().any(|x| ids.contains(x)), "{i}: alınmış kart teklif edildi");
        for j in [7, 8] {
            let (v, w) = (&row[j], &old[j]);
            verify(&ids, v).map_err(|e| format!("{i}: {e}"))?;
            let (now, before) = (cards(v), cards(w));
            if ints(&v["items"]) != ints(&w["items"]) {
                tally.flag("itemPathChanged", i);
            }
            if now != before {
                tally.flag("cardChange", i);
            }
            if now[0].0 != before[0].0 {
                tally.flag("winnerChange", i);
            }
            if now[0].1 == now[1].1 {
                tally.flag("tie", i);
            }
            if now[0].1 == 0.0 {
                tally.flag("allZero", i);
            }
        }
        let (a, b) = (&row[7], &row[8]);
        if kind == "order" {
            ensure!(a == b, "{i}: kart sırası sonucu değiştirdi");
            if cards(&old[7])[0].0 != cards(&old[8])[0].0 {
                tally.flag("fixedFlip", i);
            }
        } else if kind == "plan" {
            let (a_items, b_items) = (ints(&a["items"]), ints(&b["items"]));
            ensure!(b_items.first() == a_items.get(1), "{i}: sabitlenen eşya ilk sırada değil");
            ensure!(!b_items.contains(&a_items[0]), "{i}: reddedilen eşya listede");
        } else {
            let (Some(av), Some(bv)) = (a["value"].as_f64(), b["value"].as_f64()) else {
                return Err(format!("{i}: değer yok").into());
            };
            if av > bv {
                tally.flag(&format!("{kind}Regression"), i);
            }
            if av == bv {
                tally.flag(&format!("{kind}Flat"), i);
            }
            if av == 0.0 && bv == 0.0 {
                tally.flag(&format!("{kind}Zero"), i);
            }
            if kind != "peel" {
                ensure!(a["ad"] == b["ad"], "{i}: fiziksel hasar payı değişti");
                let (a_items, b_items) = (ints(&a["items"]), ints(&b["items"]));
                let rank = |list: &[i64]| {
                    list.iter()
                        .position(|id| {
                            let it = items[id];
                            if kind == "armor" {
                                it.stats.val(StatKey::ArmorPen) != 0.0 || it.has_passive("armor_shred")
                            } else {
                                it.stats.val(StatKey::MagicPenPct) != 0.0 || it.has_passive("mr_shred")
                            }
                        })
                        .unwrap_or(usize::MAX)
                };
                let (ra, rb) = (rank(&a_items), rank(&b_items));
                if ra > rb {
                    tally.flag(&format!("{kind}FamilyEarlier"), i);
                }
                if ra < rb {
                    tally.flag(&format!("{kind}FamilyLater"), i);
                }
                if ra != usize::MAX && rb == usize::MAX {
                    tally.flag(&format!("{kind}FamilyLost"), i);
                }
                let target = if kind == "armor" { 3036 } else { 3135 };
                if a_items.contains(&target) && !b_items.contains(&target) {
                    tally.flag(&format!("{kind}Dropped"), i);
                }
                if !a_items.contains(&target) && b_items.contains(&target) {
                    tally.flag(&format!("{kind}Added"), i);
                }
            }
        }
    }
    println!("{}", pretty(Value::Object(tally.stats.clone())));
    write_text(
        &dir.join("independent-review.json"),
        &pretty(json!({ "stats": tally.stats, "examples": tally.examples })),
    )
}
