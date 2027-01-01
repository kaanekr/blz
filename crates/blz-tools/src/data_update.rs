//! update-game-data.mjs: Data Dragon + CommunityDragon verisinden crates/blz-core/data/*.json üretir.
//! Her LoL yamasından sonra çalıştır.
use crate::util::*;
use fancy_regex::{Captures, Regex};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::LazyLock;

const DD: &str = "https://ddragon.leagueoflegends.com";
const CD: &str = "https://raw.communitydragon.org/latest";

/// JS `\s` karakterleri.
const SPACE: &str = "[\\t\\n\\x0B\\x0C\\r \\x{A0}\\x{1680}\\x{2000}-\\x{200A}\\x{2028}\\x{2029}\\x{202F}\\x{205F}\\x{3000}\\x{FEFF}]";

fn is_js_space(c: char) -> bool {
    matches!(c, '\t'..='\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}' | '\u{FEFF}')
}

/// JS `\b` yalnız ASCII harfleri sözcük sayar; fancy-regex'te çevreye bakarak yazılır.
const BOUNDARY: &str = "(?:(?<![A-Za-z0-9_])(?=[A-Za-z0-9_])|(?<=[A-Za-z0-9_])(?![A-Za-z0-9_]))";

fn re(pattern: &str) -> Regex {
    Regex::new(&pattern.replace("\\b", BOUNDARY).replace("\\s", SPACE)).expect("geçersiz kural")
}

macro_rules! regex {
    ($pattern:expr) => {{
        static RE: LazyLock<Regex> = LazyLock::new(|| re($pattern));
        &*RE
    }};
}

fn hit(re: &Regex, text: &str) -> bool {
    re.is_match(text).unwrap_or(false)
}

fn replace(re: &Regex, text: &str, with: &str) -> String {
    re.replace_all(text, with).into_owned()
}

fn strip_tags(s: &str) -> String {
    let s = replace(regex!(r"(?i)<br\s*/?>"), s, " ");
    let s = replace(regex!(r"<[^>]+>"), &s, "");
    replace(regex!(r"\s+"), &s, " ").trim_matches(is_js_space).to_string()
}

const STAT_LABELS: [(&str, &str); 18] = [
    ("Attack Damage", "ad"),
    ("Ability Power", "ap"),
    ("Attack Speed", "as"),
    ("Critical Strike Chance", "crit"),
    ("Ability Haste", "haste"),
    ("Lethality", "lethality"),
    ("Armor Penetration", "armorPen"),
    ("Magic Penetration", "magicPen"),
    ("Life Steal", "lifesteal"),
    ("Omnivamp", "omnivamp"),
    ("Heal and Shield Power", "healPower"),
    ("Magic Resist", "mr"),
    ("Armor", "armor"),
    ("Health", "hp"),
    ("Mana", "mana"),
    ("Move Speed", "ms"),
    ("Tenacity", "tenacity"),
    ("Adaptive Force", "adaptive"),
];

fn parse_stats(description: &str) -> Map<String, Value> {
    let block = regex!(r"<stats>([\s\S]*?)</stats>")
        .captures(description)
        .ok()
        .flatten()
        .and_then(|c| c.get(1))
        .map_or("", |m| m.as_str());
    let mut stats = Map::new();
    let separator = regex!(r"(?i)<br\s*/?>");
    let mut lines = Vec::new();
    let mut from = 0;
    for m in separator.find_iter(block).flatten() {
        lines.push(&block[from..m.start()]);
        from = m.end();
    }
    lines.push(&block[from..]);
    for line in lines {
        let text = strip_tags(line);
        let Some(m) = regex!(r"^([0-9.]+)(%?) ([^\n\r\x{2028}\x{2029}]+)$").captures(&text).ok().flatten() else {
            continue;
        };
        let Some((_, key)) = STAT_LABELS.iter().find(|(label, _)| *label == &m[3]) else {
            continue;
        };
        let key = if *key == "magicPen" && !m[2].is_empty() {
            "magicPenPct"
        } else {
            key
        };
        stats.insert(key.into(), m[1].parse::<f64>().map_or(Value::Null, jnum));
    }
    stats
}

type Rules = LazyLock<Vec<(&'static str, Regex)>>;

fn compile(rules: &[(&'static str, &str)]) -> Vec<(&'static str, Regex)> {
    rules.iter().map(|(key, pattern)| (*key, re(pattern))).collect()
}

static PASSIVE_TAGS: Rules = LazyLock::new(|| {
    compile(&[
        ("anti_heal", r"\bWounds\b"),
        ("anti_shield", r"(?i)Shield Reaver|reduces Shields"),
        ("on_hit", r"(?i)On-Hit"),
        ("dot", r"(?i)\bburns?\b|per second for|magic damage per second"),
        ("spell_shield", r"(?i)Spell Shield"),
        ("stasis", r"(?i)\bStasis\b"),
        ("cleanse", r"(?i)Removes? all crowd control"),
        ("lifeline", r"(?i)Lifeline|Taking (magic )?damage that would reduce your Health"),
        ("anti_burst", r"(?i)damage taken is dealt to you over|Upon taking lethal damage"),
        (
            "anti_tank",
            r"(?i)(max(imum)?|current) Health (magic|physical|bonus)|of enemy's current Health|target's (Current|max(imum)?) Health|bonus damage against champions based on their bonus Health|enemy current Health",
        ),
        ("armor_shred", r"(?i)reduces the target's Armor"),
        ("mr_shred", r"(?i)reduces? (their|the) Magic Resist|take [0-9]+% more magic damage"),
        ("anti_crit", r"(?i)less damage from Critical Strikes"),
        ("as_slow", r"(?i)Reduce the Attack Speed of nearby"),
        ("spellblade", r"(?i)Spellblade"),
        ("shield", r"(?i)\b(grants?|gain)\b[^.]*\bShield\b"),
        ("heal_amp", r"(?i)Heals and Shields on you are increased"),
        ("ally", r"(?i)\ball(y|ies|ied)\b"),
        ("ult_haste", r"(?i)Ultimate Ability Haste"),
    ])
});

static EXCLUSIVE_GROUPS: Rules = LazyLock::new(|| {
    compile(&[
        ("spellblade", r"(?i)<passive>Spellblade"),
        ("lifeline", r"(?i)<passive>Lifeline"),
        ("manaflow", r"(?i)<passive>Manaflow"),
        ("annul", r"(?i)<passive>Annul"),
        ("immolate", r"(?i)<passive>Immolate"),
        ("hydra", r"(?i)<passive>Cleave"),
    ])
});

const MODE_BY_MAP: [(&str, &str); 3] = [("11", "classic"), ("12", "aram"), ("30", "arena")];
/// Görev / çekiliş ödülleri: mağazada doğrudan alınamaz.
const NOT_BUYABLE: [i64; 1] = [4403];

fn base_item_id(id: i64) -> i64 {
    if id >= 100_000 {
        id % 10_000
    } else {
        id
    }
}

fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

fn text<'a>(v: &'a Value, what: &str) -> Outcome<&'a str> {
    Ok(v.as_str().ok_or_else(|| format!("{what} metin değil"))?)
}

/// `Object.entries`: tamsayı anahtarlar artan sırada, diğerleri kaynak sırasında.
fn entries(v: Value, what: &str) -> Outcome<Map<String, Value>> {
    match js_value(v) {
        Value::Object(map) => Ok(map),
        _ => Err(format!("{what} nesne değil").into()),
    }
}

fn has_tag(item: &Value, tag: &str) -> bool {
    list(&item["tags"]).iter().any(|t| t == tag)
}

fn build_items(items_tr: &Value, items_en: &Map<String, Value>) -> Outcome<Vec<Value>> {
    let mut items = Vec::new();
    for (raw_id, en) in items_en {
        let id: i64 = raw_id.parse().map_err(|_| format!("eşya kimliği: {raw_id}"))?;
        let prefix = id / 10_000;
        // 77xxxx: "klasik" etkinlik eşyaları; normal mağaza havuzunda değiller.
        if prefix == 77 || (220_000..=220_007).contains(&id) {
            continue;
        }
        let modes: Vec<&str> = MODE_BY_MAP
            .iter()
            .filter(|(map, _)| truthy(&en["maps"][*map]))
            .map(|(_, mode)| *mode)
            .collect();
        if modes.is_empty() || has_tag(en, "Trinket") || has_tag(en, "Consumable") {
            continue;
        }
        let description = text(&en["description"], "eşya açıklaması")?;
        let plain = strip_tags(description);
        let mut stats = parse_stats(description);
        // Yun Tal kritik şansını savaşta %25'e biriktirir; açıklamada %0 yazar.
        if stats.get("crit").and_then(Value::as_f64) == Some(0.0) {
            stats.insert("crit".into(), 25.into());
        }
        let base_id = base_item_id(id);
        // Terminus delmeyi pasifiyle verir; nitelik satırında görünmez.
        if base_id == 3302 {
            stats.insert("armorPen".into(), 30.into());
            stats.insert("magicPenPct".into(), 30.into());
        }
        let stat = |key: &str| stats.get(key).is_some_and(truthy);
        let spellblade = regex!(r"(?i)Spellblade");
        let passives: Vec<&str> = PASSIVE_TAGS
            .iter()
            .filter(|(_, re)| hit(re, &plain))
            .map(|(tag, _)| *tag)
            // Büyülü Kılıç eşyaları isabet build'i sayılmaz (Dusk and Dawn hariç).
            .filter(|tag| !(*tag == "on_hit" && hit(spellblade, &plain) && base_id != 2510))
            // Voltaic gibi tek vuruşluk oranlar tank eritmez.
            .filter(|tag| !(*tag == "anti_tank" && stat("lethality")))
            .collect();
        let mut groups: Vec<&str> = EXCLUSIVE_GROUPS
            .iter()
            .filter(|(_, re)| hit(re, description))
            .map(|(g, _)| *g)
            .collect();
        if stat("armorPen") || passives.contains(&"armor_shred") || base_id == 3302 {
            groups.push("armor_pen");
        }
        if stat("magicPenPct") || [3302, 4010, 8010].contains(&base_id) {
            groups.push("magic_pen");
        }
        let prismatic = prefix == 44;
        let boots = has_tag(en, "Boots");
        let cost = en["gold"]["total"].as_f64().ok_or("eşya fiyatı yok")?;
        let buyable =
            truthy(&en["gold"]["purchasable"]) && !NOT_BUYABLE.contains(&base_id) && cost < 6000.0 && !truthy(&en["requiredChampion"]);
        let from_boots = list(&en["from"])
            .iter()
            .filter_map(Value::as_str)
            .any(|f| items_en.get(f).is_some_and(|i| has_tag(i, "Boots")) && f != "1001");
        let kind = if !buyable {
            "other"
        } else if boots {
            if cost >= 500.0 && !from_boots && id != 1001 {
                "boots"
            } else {
                "other"
            }
        } else if prismatic {
            "prismatic"
        } else if cost >= 2000.0 && list(&en["into"]).is_empty() {
            "legendary"
        } else {
            "component"
        };
        let tr = &items_tr["data"][raw_id.as_str()];
        let name_en = text(&en["name"], "eşya adı")?;
        let desc_tr = strip_tags(tr["description"].as_str().unwrap_or_default());
        let desc_tr: Vec<u16> = desc_tr.encode_utf16().take(600).collect();
        let from: Vec<i64> = list(&en["from"])
            .iter()
            .filter_map(|f| f.as_str().and_then(|s| s.parse().ok()).or_else(|| f.as_i64()))
            .collect();
        items.push(json!({
            "id": id,
            "baseId": base_id,
            "nameTr": strip_tags(tr["name"].as_str().unwrap_or(name_en)),
            "nameEn": strip_tags(name_en),
            "descTr": String::from_utf16_lossy(&desc_tr),
            "cost": jnum(cost),
            "kind": kind,
            "modes": modes,
            "from": from,
            "stats": stats,
            "passives": passives,
            "groups": blz_core::js::unique(groups),
        }));
    }
    Ok(items)
}

fn strip_all(v: &Value) -> Vec<String> {
    list(v).iter().map(|s| strip_tags(s.as_str().unwrap_or_default())).collect()
}

fn build_champions(champs: Value) -> Outcome<Vec<Value>> {
    entries(champs, "champion.data")?
        .values()
        .map(|c| {
            let key = text(&c["key"], "şampiyon anahtarı")?;
            Ok(json!({
                "id": key.parse::<i64>()?,
                "key": text(&c["id"], "şampiyon id")?.to_lowercase(),
                "name": c["name"],
                "tags": c["tags"],
                "attack": c["info"]["attack"],
                "magic": c["info"]["magic"],
                "range": c["stats"]["attackrange"],
                "usesMana": c["partype"] == "Mana",
            }))
        })
        .collect()
}

fn field(v: &Value) -> String {
    v.as_str().map_or_else(|| v.to_string(), str::to_string)
}

/// AI koç için yetenek metinleri ve Riot'un "karşısında / birlikte" ipuçları.
fn build_abilities(champs: Value) -> Outcome<Vec<Value>> {
    entries(champs, "championFull.data")?
        .values()
        .map(|c| {
            let passive = &c["passive"];
            let mut spells = vec![format!(
                "Pasif {}: {}",
                field(&passive["name"]),
                strip_tags(text(&passive["description"], "pasif açıklaması")?)
            )];
            for (i, s) in list(&c["spells"]).iter().enumerate() {
                let slot = ["Q", "W", "E", "R"].get(i).copied().unwrap_or("undefined");
                spells.push(format!(
                    "{slot} {} ({} sn): {}",
                    field(&s["name"]),
                    field(&s["cooldownBurn"]),
                    strip_tags(text(&s["description"], "yetenek açıklaması")?)
                ));
            }
            Ok(json!({
                "key": text(&c["id"], "şampiyon id")?.to_lowercase(),
                "spells": spells,
                "against": strip_all(&c["enemytips"]),
                "playing": strip_all(&c["allytips"]),
            }))
        })
        .collect()
}

type Table = HashMap<String, String>;

fn lower_keys(strings: Value) -> Outcome<Table> {
    Ok(entries(strings["entries"].clone(), "stringtable entries")?
        .into_iter()
        .map(|(k, v)| (k.to_lowercase(), field(&v)))
        .collect())
}

fn by_id(augments: &Value) -> HashMap<i64, &Value> {
    list(augments).iter().filter_map(|a| Some((a["id"].as_i64()?, a))).collect()
}

fn render(raw: &str, table: &Table, values: &Value, on_hit: &str) -> String {
    let mut out = raw.to_string();
    let placeholder = regex!(r"\{\{\s*([^}]+?)\s*\}\}");
    for _ in 0..3 {
        out = placeholder
            .replace_all(&out, |c: &Captures| {
                let key = &c[1];
                if hit(regex!(r"(?i)onhit"), key) {
                    on_hit.to_string()
                } else {
                    table.get(&key.to_lowercase()).cloned().unwrap_or_default()
                }
            })
            .into_owned();
    }
    let out = replace(regex!(r"%i:[^%]+%"), &out, "");
    let out = regex!(r"@([^@]+)@").replace_all(&out, |c: &Captures| {
        let value = regex!(r"^([A-Za-z0-9_]+)(?:\*([0-9.]+))?$")
            .captures(&c[1])
            .ok()
            .flatten()
            .and_then(|m| {
                let entry = &values[&m[1]];
                let value = entry.get(1).or_else(|| entry.get("1"))?.as_f64()?;
                let factor = m.get(2).map_or(1.0, |f| f.as_str().parse().unwrap_or(f64::NAN));
                Some(value * factor)
            });
        match value {
            Some(v) => {
                let v = blz_core::js::round(v * 100.0) / 100.0;
                if v.is_nan() {
                    "NaN".into()
                } else {
                    blz_core::js::num(v)
                }
            }
            None => "X".into(),
        }
    });
    strip_tags(&out)
}

fn table_text(api_name: &str, table: &Table) -> String {
    let full = api_name.to_lowercase();
    let short = full.strip_prefix("aram_").unwrap_or(&full);
    let short = short.strip_suffix("_active").unwrap_or(short);
    for name in blz_core::js::unique([full.as_str(), short]) {
        for prefix in ["kiwi_", "kiwi_augment_", "cherry_", "cherry_augment_", "augment_", ""] {
            for suffix in ["_summary", "_description", "_desc", "_tooltip"] {
                if let Some(found) = table.get(&format!("{prefix}{name}{suffix}")).filter(|s| !s.is_empty()) {
                    return found.clone();
                }
            }
        }
    }
    String::new()
}

struct AugmentSources {
    tr: Value,
    en: Value,
    arena_tr: Value,
    arena_en: Value,
    table_tr: Table,
    table_en: Table,
}

fn build_augments(src: &AugmentSources) -> Outcome<Vec<Value>> {
    let arena_tr = by_id(&src.arena_tr["augments"]);
    let arena_en = by_id(&src.arena_en["augments"]);
    let aug_tr = by_id(&src.tr);
    let mut augments = Vec::new();
    for a in list(&src.en) {
        let tier = a["rarity"].as_str().and_then(|r| match r.to_lowercase().as_str() {
            "ksilver" => Some("Silver"),
            "kgold" => Some("Gold"),
            "kprismatic" => Some("Prismatic"),
            _ => None,
        });
        let name_en = a["nameTRA"].as_str().unwrap_or_default().trim_matches(is_js_space);
        let Some(tier) = tier else { continue };
        if name_en.is_empty() || a["augmentNameId"] == "NullAugment" {
            continue;
        }
        let id = a["id"].as_i64().ok_or("eklenti kimliği")?;
        let api_name = text(&a["augmentNameId"], "augmentNameId")?;
        let arena = arena_en.get(&id);
        let values = arena.map_or(&Value::Null, |v| &v["dataValues"]);
        let desc = |entry: Option<&&Value>, table: &Table| match entry.and_then(|v| v["desc"].as_str()).filter(|d| !d.is_empty()) {
            Some(d) => d.to_string(),
            None => table_text(api_name, table),
        };
        let raw_en = desc(arena, &src.table_en);
        let raw_tr = desc(arena_tr.get(&id), &src.table_tr);
        let name_tr = aug_tr.get(&id).and_then(|v| v["nameTRA"].as_str()).unwrap_or(name_en);
        let category: Vec<String> = list(&a["augmentDisplayTags"])
            .iter()
            .filter_map(Value::as_str)
            .map(|t| t.strip_prefix('k').unwrap_or(t).to_string())
            .collect();
        augments.push(json!({
            "id": id,
            "apiName": api_name,
            "nameTr": name_tr.trim_matches(is_js_space),
            "nameEn": name_en,
            "descTr": render(&raw_tr, &src.table_tr, values, "İsabet Halinde"),
            "descEn": render(&raw_en, &src.table_en, values, "On-Hit"),
            "tier": tier,
            "mode": if id < 1000 { "arena" } else { "aram" },
            "category": category,
        }));
    }
    // ARAM_ sürümlerinin açıklaması çoğu zaman yalnızca Arena kaydında bulunur.
    let name_key = |a: &Value| a["nameEn"].as_str().unwrap_or_default().to_lowercase();
    let described: HashMap<String, (Value, Value)> = augments
        .iter()
        .filter(|a| truthy(&a["descEn"]))
        .map(|a| (name_key(a), (a["descEn"].clone(), a["descTr"].clone())))
        .collect();
    for a in &mut augments {
        if truthy(&a["descEn"]) {
            continue;
        }
        if let Some((en, tr)) = described.get(&name_key(a)) {
            a["descEn"] = en.clone();
            a["descTr"] = tr.clone();
        }
    }
    Ok(augments)
}

fn save(args: &Args, name: &str, version: &str, rows: &[Value]) -> Outcome {
    let rows: Vec<String> = rows.iter().map(|r| stringify(r.clone())).collect();
    let body = format!("{{\"version\":{},\"rows\":[\n{}\n]}}\n", Value::from(version), rows.join(",\n"));
    write_text(&args.data(name), &body)
}

/// `--from DİZİN` verilirse `DİZİN/<https:// sonrası>` dosyaları okunur; ağ kullanılmaz.
struct Fetcher {
    client: reqwest::blocking::Client,
    from: Option<std::path::PathBuf>,
}

impl Fetcher {
    fn json(&self, url: &str) -> Outcome<Value> {
        if let Some(dir) = &self.from {
            return read_json(&dir.join(url.trim_start_matches("https://")));
        }
        let mut last = String::new();
        for _ in 0..3 {
            match crate::http::get_text(&self.client, url).and_then(|t| Ok(serde_json::from_str(&t)?)) {
                Ok(value) => return Ok(value),
                Err(e) => last = e.to_string(),
            }
        }
        Err(format!("{url}: {last}").into())
    }
}

pub fn run(args: &Args) -> Outcome {
    let fetcher = Fetcher {
        client: crate::http::client(Some(std::time::Duration::from_secs(300)))?,
        from: args.value("--from").map(Into::into),
    };
    let versions = fetcher.json(&format!("{DD}/api/versions.json"))?;
    let version = text(&versions[0], "sürüm")?.to_string();
    let dd = |lang: &str, file: &str| format!("{DD}/cdn/{version}/data/{lang}/{file}.json");
    let plugin = |lang: &str| format!("{CD}/plugins/rcp-be-lol-game-data/global/{lang}/v1/cherry-augments.json");
    let strings = |lang: &str| format!("{CD}/game/{lang}/data/menu/en_us/lol.stringtable.json");
    let urls = [
        dd("tr_TR", "item"),
        dd("en_US", "item"),
        dd("en_US", "champion"),
        dd("tr_TR", "championFull"),
        plugin("tr_tr"),
        plugin("default"),
        format!("{CD}/cdragon/arena/tr_tr.json"),
        format!("{CD}/cdragon/arena/en_us.json"),
        strings("tr_tr"),
        strings("en_us"),
    ];
    let fetched = std::thread::scope(|scope| {
        let workers: Vec<_> = urls
            .iter()
            .map(|url| {
                let fetcher = &fetcher;
                scope.spawn(move || fetcher.json(url))
            })
            .collect();
        workers
            .into_iter()
            .map(|w| w.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .collect::<Outcome<Vec<Value>>>()
    })?;
    let Ok([items_tr, mut items_en, mut champs, mut champs_tr, tr, en, arena_tr, arena_en, str_tr, str_en]) =
        <[Value; 10]>::try_from(fetched)
    else {
        return Err("eksik yanıt".into());
    };

    let items = build_items(&items_tr, &entries(items_en["data"].take(), "item.data")?)?;
    let champions = build_champions(champs["data"].take())?;
    let abilities = build_abilities(champs_tr["data"].take())?;
    let augments = build_augments(&AugmentSources {
        tr,
        en,
        arena_tr,
        arena_en,
        table_tr: lower_keys(str_tr)?,
        table_en: lower_keys(str_en)?,
    })?;

    save(args, "items.json", &version, &items)?;
    save(args, "champions.json", &version, &champions)?;
    save(args, "augments.json", &version, &augments)?;
    save(args, "abilities.json", &version, &abilities)?;

    let count = |kind: &str| items.iter().filter(|i| i["kind"] == kind).count();
    println!(
        "Yama {version}: {} şampiyon, {} eşya ({} efsanevi, {} prizmatik, {} çizme), {} eklenti",
        champions.len(),
        items.len(),
        count("legendary"),
        count("prismatic"),
        count("boots"),
        augments.len()
    );
    let missing: Vec<&str> = augments
        .iter()
        .filter(|a| !truthy(&a["descEn"]))
        .filter_map(|a| a["apiName"].as_str())
        .collect();
    println!("Açıklaması bulunamayan eklenti: {} {}", missing.len(), missing.join(", "));
    Ok(())
}
