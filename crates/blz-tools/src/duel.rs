//! duel-data.cjs: yalnızca belirsiz olmayan, tek biçimli yetenek satırları. Şampiyona özel istisna yok.
use crate::util::*;
use serde_json::{json, Map, Value};

const STATS: [&str; 6] = [
    "health",
    "attackDamage",
    "armor",
    "magicResistance",
    "attackSpeed",
    "attackSpeedRatio",
];

/// Büyük/küçük harf duyarsız tam eşleşmeler.
const KINDS: [(&str, &[&str]); 5] = [
    ("magic", &["magic damage", "minimum magic damage", "total magic damage"]),
    ("physical", &["physical damage", "minimum physical damage", "total physical damage"]),
    ("true", &["true damage"]),
    ("heal", &["heal", "healing", "minimum heal", "minimum healing"]),
    (
        "shield",
        &["shield", "shield strength", "minimum shield", "minimum shield strength"],
    ),
];

fn unit_index(unit: &str) -> Option<usize> {
    if let Some(k) = ["", "% AP", "% AD", "% bonus AD"].iter().position(|u| *u == unit) {
        return Some(k);
    }
    let lower = unit.to_ascii_lowercase();
    ["his", "her", "their", "its"]
        .iter()
        .any(|who| lower == format!("% of {who} bonus health"))
        .then_some(4)
}

/// Bir satırın katsayıları; tanınmayan birim varsa None.
fn modifiers(list: &[Value]) -> Option<Vec<Value>> {
    list.iter()
        .map(|m| {
            let units = m["units"].as_array()?;
            let unit = units.first()?.as_str()?;
            if !units.iter().all(|v| v == unit) {
                return None;
            }
            let index = unit_index(unit)?;
            let values = m["values"].as_array()?;
            (!values.is_empty() && values.iter().all(Value::is_number)).then(|| json!([index, values]))
        })
        .collect()
}

pub fn build(db: &Value) -> Outcome<(Map<String, Value>, usize)> {
    let mut result = Map::new();
    let mut total = 0;
    for c in db.as_object().ok_or("girdi bir nesne olmalı")?.values() {
        let stats: Vec<Value> = STATS
            .iter()
            .map(|k| json!([c["stats"][*k]["flat"], c["stats"][*k]["perLevel"]]))
            .collect();
        let mut skills = Vec::new();
        for slot in ["Q", "W", "E", "R"] {
            let Some([a]) = c["abilities"][slot].as_array().map(Vec::as_slice) else {
                continue;
            };
            let rows: Vec<&Value> = a["effects"]
                .as_array()
                .ok_or("effects yok")?
                .iter()
                .flat_map(|e| e["leveling"].as_array().into_iter().flatten())
                .collect();
            for (kind, names) in KINDS {
                let Some(row) = rows.iter().find(|x| {
                    let attribute = x["attribute"].as_str().unwrap_or_default().to_ascii_lowercase();
                    names.contains(&attribute.as_str())
                }) else {
                    continue;
                };
                let Some(list) = row["modifiers"].as_array() else { continue };
                if !list.iter().any(|m| m["units"][0] == "") {
                    continue;
                }
                let Some(mods) = modifiers(list) else { continue };
                skills.push(json!({ "slot": slot, "kind": kind, "mods": mods }));
                total += 1;
            }
        }
        let id = match &c["id"] {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        };
        result.insert(id, json!({ "stats": stats, "skills": skills }));
    }
    Ok((result, total))
}

pub fn run(args: &Args) -> Outcome {
    let db = read_json(args.positional().unwrap_or("meraki_champions.json").as_ref())?;
    let (result, total) = build(&db)?;
    let count = result.len();
    let value = js_value(Value::Object(result));
    let first: Vec<&String> = value.as_object().into_iter().flat_map(Map::keys).take(4).collect();
    println!("{count} {total} {first:?}");
    write_text(&args.data("duel.json"), &value.to_string())
}
