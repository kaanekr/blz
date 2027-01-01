//! sync-live-v5.cjs: yalnızca yerel, sınanmış Şamata verisini aktarır.
use crate::util::*;
use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::path::PathBuf;

/// `globalThis.X = JSON.parse("...")` ya da `root.X = {...json...};` biçimindeki atamayı okur.
pub fn assigned_json(source: &str, name: &str) -> Outcome<Value> {
    let key = format!(".{name}");
    let rest = source
        .match_indices(&key)
        .find_map(|(at, _)| {
            let after = source[at + key.len()..].trim_start().strip_prefix('=')?;
            (!after.starts_with('=')).then(|| after.trim_start())
        })
        .ok_or_else(|| format!("{name} ataması bulunamadı"))?;
    let first = |text: &str| -> Outcome<Value> {
        let mut stream = serde_json::Deserializer::from_str(text).into_iter::<Value>();
        Ok(stream.next().ok_or_else(|| format!("{name}: veri yok"))??)
    };
    match rest.strip_prefix("JSON.parse(") {
        Some(inner) => {
            let text = first(inner)?;
            Ok(serde_json::from_str(
                text.as_str().ok_or_else(|| format!("{name}: JSON.parse dizgi bekler"))?,
            )?)
        }
        None => first(rest),
    }
}

fn list<'a>(v: &'a Value, what: &str) -> Outcome<&'a Vec<Value>> {
    Ok(v.as_array().ok_or_else(|| format!("{what} dizi değil"))?)
}

fn dictionary(source: &Value) -> Outcome<Value> {
    let champions = list(&source["sampiyonlar"], "sampiyonlar")?
        .iter()
        .map(|c| -> Outcome<Value> {
            let spells: Vec<Value> = list(&c["yetenekler"], "yetenekler")?
                .iter()
                .filter(|y| y["tus"].as_str().is_some_and(|t| ["Q", "W", "E", "R"].contains(&t)))
                .map(|y| pick(y, &["tus", "adTr", "adEn"]))
                .collect();
            let mut out = pick(c, &["key", "name"]);
            out["yetenekler"] = Value::Array(spells);
            Ok(out)
        })
        .collect::<Outcome<Vec<_>>>()?;
    ensure!(champions.len() == 173, "yetenek sözlüğü: {} şampiyon", champions.len());
    Ok(json!({ "sampiyonlar": champions }))
}

/// Yalnızca var olan alanları, verilen sırayla alır.
fn pick(v: &Value, keys: &[&str]) -> Value {
    Value::Object(
        keys.iter()
            .filter_map(|k| Some(((*k).to_string(), v.get(*k)?.clone())))
            .collect::<Map<_, _>>(),
    )
}

pub fn run(args: &Args) -> Outcome {
    let src = args
        .value("--src")
        .map_or_else(|| args.root().join("../Test/samata-v5"), PathBuf::from);
    let data = assigned_json(&read_text(&src.join("data-v5.js"))?, "SamataV5Data")?;
    let augments = list(&data["augments"], "augments")?;
    let catalog_file = read_json(&args.data("augments.json"))?;
    let catalog = list(&catalog_file["rows"], "augments.json rows")?;
    let unique: HashSet<i64> = augments.iter().filter_map(|a| a["id"].as_i64()).collect();
    ensure!(unique.len() == 241, "241 yerine {} eklenti", unique.len());
    ensure!(list(&data["champions"], "champions")?.len() == 173, "173 şampiyon bekleniyordu");
    ensure!(list(&data["playstyles"], "playstyles")?.len() == 236, "236 oynanış bekleniyordu");
    let mut slots = Map::new();
    for a in augments {
        ensure!(
            catalog.iter().any(|b| b["id"] == a["id"] && b["apiName"] == a["apiName"]),
            "katalogda yok: {}",
            a["nameTr"]
        );
        let slot = match a["fixedSlot"].as_str() {
            Some(s) if !s.is_empty() => json!(s),
            _ if a["spellBound"].as_bool().unwrap_or(false) => json!("spell"),
            _ => Value::Null,
        };
        slots.insert(a["id"].to_string(), slot);
    }
    let bound = slots.values().filter(|v| !v.is_null()).count();
    ensure!(bound == 36, "36 yerine {bound} yuva");
    let abilities = dictionary(&read_json(&src.join("../samata-v3/yetenek-sozlugu/yetenekler.json"))?)?;
    let coeffs = assigned_json(&read_text(&src.join("carbon/coeffs-241.js"))?, "SamataV5CarbonCoeffs")?;
    ensure!(
        augments.iter().all(|a| !coeffs["records"][a["id"].to_string()].is_null()),
        "katsayısı olmayan eklenti var"
    );
    // Bütün denetimler geçmeden hiçbir dosya yazılmaz.
    write_text(&args.data("v5-slots.json"), &(pretty(Value::Object(slots)) + "\n"))?;
    write_text(&args.data("v5-data.json"), &stringify(data))?;
    write_text(&args.data("abilityDictionary.json"), &stringify(abilities))?;
    write_text(&args.data("v5-coeffs.json"), &stringify(coeffs))?;
    println!("v5-data.json, v5-coeffs.json, v5-slots.json ve abilityDictionary.json güncellendi.");
    println!(
        "NOT: motor kodu (engine-v5.js, carbon-math-engine.js, engine-v5-carbon.js) artık JS'den aktarılmaz. \
         Kaynaktaki motor değişikliklerini crates/blz-core/src/engine/v5 altına elle taşıyın."
    );
    Ok(())
}
