//! ultimate-data.cjs: yerel Meraki anlık görüntüsünden (25.08) tahmini ulti profilleri.
use crate::util::*;
use serde_json::{json, Map, Value};

/// Adında bunlar geçen satırlar asıl hasar sayılmaz.
const EXCLUDED: [&str; 10] = [
    "monster",
    "minion",
    "reduction",
    "cap",
    "increase",
    "per tick",
    "per sphere",
    "per mine",
    "ratio",
    "reduced",
];

fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

fn attribute(l: &Value) -> String {
    l["attribute"].as_str().unwrap_or_default().to_ascii_lowercase()
}

fn is_damage(l: &Value) -> bool {
    let name = attribute(l);
    name.contains("damage")
        && !EXCLUDED.iter().any(|x| name.contains(x))
        && list(&l["modifiers"])
            .iter()
            .any(|m| m["units"][0] == "" && list(&m["values"]).iter().any(|v| v.as_f64().is_some_and(|v| v > 0.0)))
}

fn flags(spell: &Value, text: &str) -> Outcome<Value> {
    let test = |pattern: &str| -> Outcome<bool> { Ok(fancy_regex::Regex::new(&format!("(?i){pattern}"))?.is_match(text)?) };
    Ok(json!({
        "global": test(r"all (targetable )?enemy champions")?,
        "targeted": spell["targeting"] == "Unit",
        "execute": test(r"(?<![A-Za-z0-9_])executes?(?![A-Za-z0-9_])")?,
        "copy": test(r"copy of their ultimate")?,
        "form": test(r"switches between|access to (its|her|his) .*abilities")?,
        "save": test(r"invulnerable|resurrect|cannot die|prevent.*death")?,
    }))
}

pub fn build(db: &Value) -> Outcome<Map<String, Value>> {
    let mut profiles = Map::new();
    for (key, c) in db.as_object().ok_or("girdi bir nesne olmalı")? {
        let mut profile = Map::new();
        for slot in ["Q", "W", "E", "R"] {
            let spell = &c["abilities"][slot][0];
            if spell.is_null() {
                continue;
            }
            let effects = list(&spell["effects"]);
            if slot == "R" {
                let text: Vec<&str> = effects.iter().map(|e| e["description"].as_str().unwrap_or_default()).collect();
                profile.insert("flags".into(), flags(spell, &text.join(" "))?);
            }
            let damage: Vec<&Value> = effects.iter().flat_map(|e| list(&e["leveling"])).filter(|l| is_damage(l)).collect();
            let low = damage.iter().find(|l| attribute(l).contains("minimum"));
            let high = damage.iter().find(|l| attribute(l).contains("maximum"));
            let regular = damage
                .iter()
                .find(|l| attribute(l).starts_with("total "))
                .or_else(|| damage.iter().find(|l| !attribute(l).starts_with("maximum")));
            let selected: Vec<&&Value> = match (low, high) {
                (Some(low), Some(high)) => vec![low, high],
                _ => regular.or(high).into_iter().collect(),
            };
            if selected.is_empty() {
                continue;
            }
            let rows: Vec<Value> = selected
                .iter()
                .map(|l| {
                    list(&l["modifiers"])
                        .iter()
                        .filter(|m| {
                            m["units"][0]
                                .as_str()
                                .is_some_and(|u| ["", "% AP", "% AD", "% bonus AD"].contains(&u))
                        })
                        .map(|m| json!([m["units"][0], m["values"]]))
                        .collect()
                })
                .collect();
            profile.insert(slot.into(), Value::Array(rows));
        }
        profiles.insert(key.to_lowercase(), Value::Object(profile));
    }
    Ok(profiles)
}

pub fn run(args: &Args) -> Outcome {
    let db = read_json(args.positional().unwrap_or("meraki_champions.json").as_ref())?;
    let profiles = build(&db)?;
    write_text(&args.data("ultimateProfiles.json"), &stringify(Value::Object(profiles)))
}
