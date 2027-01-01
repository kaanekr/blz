//! fetch-opgg-augments.mjs + audit-augments.test.ts: motorun "çalıştıramaz" dediği şampiyonlarda
//! eklenti gerçekten geride mi? Her yamadan sonra çalıştır.
use crate::util::*;
use blz_core::data::augments::{augment_catalog, augment_profile, catalog_for_mode};
use blz_core::data::champions::champions;
use blz_core::data::opgg::parse_opgg_text;
use blz_core::engine::augments::recommend_augments;
use blz_core::engine::simulation::start_simulation;
use blz_core::engine::threats::analyze_enemy_threats;
use blz_core::types::{AugmentCatalogEntry, CardKind, GameMode};
use serde_json::{json, Map, Value};
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::sync::Mutex;
use std::time::Duration;

fn load(client: &reqwest::blocking::Client, id: i64) -> Outcome<String> {
    let body = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": {
            "name": "lol_list_aram_augments",
            "arguments": { "champion_id": id, "lang": "en_US", "desired_output_fields": ["data.augments[].{id,performance,popular,tier}"] },
        },
    });
    let raw = client
        .post("https://mcp-api.op.gg/mcp")
        .header("Content-Type", "application/json")
        .header("Accept", "application/json, text/event-stream")
        .body(body.to_string())
        .send()?
        .text()?;
    let reply: Value = serde_json::from_str(raw.get(raw.find('{').ok_or("beklenmeyen yanıt")?..).unwrap_or_default())?;
    let text = reply["result"]["content"][0]["text"].as_str().ok_or("beklenmeyen yanıt")?;
    ensure!(text.contains("class "), "beklenmeyen yanıt");
    Ok(text.to_string())
}

/// Bütün şampiyonların OP.GG Şamata eklenti verisini indirir (yaklaşık 40 sn).
fn fetch(args: &Args, cache: &std::path::Path) -> Outcome {
    let file = read_json(&args.data("champions.json"))?;
    let ids: Vec<i64> = file["rows"]
        .as_array()
        .ok_or("champions.json: rows yok")?
        .iter()
        .filter_map(|r| r["id"].as_i64())
        .collect();
    let client = crate::http::client(Some(Duration::from_secs(15)))?;
    let queue = Mutex::new(ids.iter().copied().collect::<VecDeque<_>>());
    let result = Mutex::new(Map::new());
    let failed = Mutex::new(Vec::new());
    // Sunucuyu yormamak için aynı anda en çok 4 istek.
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| loop {
                let Some(id) = queue.lock().unwrap_or_else(|e| e.into_inner()).pop_front() else {
                    break;
                };
                match load(&client, id).or_else(|_| load(&client, id)) {
                    Ok(text) => {
                        result.lock().unwrap_or_else(|e| e.into_inner()).insert(id.to_string(), text.into());
                    }
                    Err(_) => failed.lock().unwrap_or_else(|e| e.into_inner()).push(id),
                }
            });
        }
    });
    let result = result.into_inner().unwrap_or_else(|e| e.into_inner());
    let failed = failed.into_inner().unwrap_or_else(|e| e.into_inner());
    // Yarım veriyle iyi bir listenin üstüne yazılmasın.
    ensure!(
        failed.len() as f64 <= ids.len() as f64 * 0.1,
        "{} şampiyon indirilemedi; dosyalar değiştirilmedi.",
        failed.len()
    );
    let pattern = fancy_regex::Regex::new(r"Augment\(([0-9]+),")?;
    let mut seen = BTreeSet::new();
    for text in result.values().filter_map(Value::as_str) {
        for found in pattern.captures_iter(text) {
            seen.insert(found?[1].parse::<i64>()?);
        }
    }
    let count = result.len();
    write_text(cache, &stringify(Value::Object(result)))?;
    write_text(&args.data("augment-seen.json"), &json!(seen).to_string())?;
    println!("{count} şampiyon indirildi, {} başarısız", failed.len());
    Ok(())
}

pub fn run(args: &Args) -> Outcome {
    let cache = args.audit_dir()?.join("opgg.json");
    if !args.flag("--no-fetch") {
        fetch(args, &cache)?;
    }
    let raw = read_json(&cache)?;
    let mut tiers: HashMap<i64, HashMap<i64, i64>> = HashMap::new();
    for (id, text) in raw.as_object().ok_or("opgg.json nesne değil")? {
        let parsed = parse_opgg_text(text.as_str().unwrap_or_default())?;
        let rows = parsed["data"]["augments"].as_array().ok_or("OP.GG yanıtında augments yok")?;
        let map = rows
            .iter()
            .filter_map(|r| Some((r["id"].as_f64()? as i64, r["tier"].as_f64().unwrap_or(0.0) as i64)))
            .collect();
        tiers.insert(id.parse()?, map);
    }
    let mode = GameMode::AramMayhem;
    let catalog: Vec<AugmentCatalogEntry> = catalog_for_mode(augment_catalog(), mode)
        .into_iter()
        .filter(|a| a.kind == Some(CardKind::Augment))
        .collect();
    // Listede olmayan = en iyi iki kademe ya da verisiz; hiçbir şampiyonda görünmeyen eklenti denetlenemez.
    let listed: HashSet<i64> = tiers.values().flat_map(|t| t.keys().copied()).collect();
    let ids: Vec<i64> = catalog.iter().map(|a| a.id).collect();
    let enemies: Vec<String> = ["Zed", "Lux", "Malphite"].map(String::from).to_vec();
    // (elenen kademeler, serbest kademeler)
    let mut stats: HashMap<i64, (Vec<i64>, Vec<i64>)> = HashMap::new();
    for champ in champions() {
        let Some(mine) = tiers.get(&champ.id).filter(|m| !m.is_empty()) else {
            continue;
        };
        let snapshot = start_simulation(mode, &champ.name, &enemies);
        let threats = analyze_enemy_threats(&snapshot, &[]);
        for r in recommend_augments(&ids, &snapshot, &[], &catalog, &threats, None) {
            if !listed.contains(&r.augment.id) {
                continue;
            }
            let entry = stats.entry(r.augment.id).or_default();
            let side = if r.reasons.iter().any(|x| x.contains("çalıştıramaz")) {
                &mut entry.0
            } else {
                &mut entry.1
            };
            side.push(mine.get(&r.augment.id).copied().unwrap_or(0));
        }
    }
    // 3-4. kademede listelenen kart o şampiyonda oynanıyor demektir; elenmesi kural hatasıdır.
    let suspects: Vec<String> = catalog
        .iter()
        .filter_map(|a| {
            let blocked = stats.get(&a.id).map_or(&[][..], |s| &s.0);
            let played = blocked.iter().filter(|t| **t == 3 || **t == 4).count();
            (blocked.len() >= 5 && played as f64 / blocked.len() as f64 > 0.2).then(|| {
                format!(
                    "{} ({}): elenen {} şampiyonun {played} tanesinde oynanıyor, şart: {}",
                    a.name_en,
                    a.id,
                    blocked.len(),
                    augment_profile(a).needs.join("+")
                )
            })
        })
        .collect();
    let total: usize = stats.values().map(|s| s.0.len()).sum();
    println!(
        "# {} eklenti, {} şampiyon; {total} eleme denetlendi, {} şüpheli kural",
        stats.len(),
        tiers.len(),
        suspects.len()
    );
    ensure!(suspects.is_empty(), "{}", suspects.join("\n"));
    Ok(())
}
