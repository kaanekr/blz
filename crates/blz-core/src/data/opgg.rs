use super::items::{find_item, parse};
use crate::js::clamp;
use fancy_regex::Regex;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OpggAugment {
    pub tier: f64,
    pub performance: f64,
    pub popular: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpggItem {
    pub pick_rate: f64,
    pub play: f64,
    pub delta: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpggSpells {
    pub ids: Vec<i64>,
    pub pick_rate: f64,
    pub play: f64,
}

/// Bir şampiyonun OP.GG'deki ARAM eşya ve Şamata eklenti verisi.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct OpggData {
    /// OP.GG yalnızca 3. ve daha düşük kademeleri verir; en iyi iki kademe listede yoktur.
    pub augments: IndexMap<i64, OpggAugment>,
    /// Anahtar: taban eşya ID'si.
    pub items: IndexMap<i64, OpggItem>,
    /// Şampiyonun öne çıkan bütün eşyaları (ilk üçlü dahil); az maçlılar da buradadır.
    pub built: Vec<i64>,
    /// En sık seçilen sihirdar büyüsü çifti.
    pub spells: Option<OpggSpells>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Effect {
    pub value: f64,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    Top,
    Fine,
    Weak,
    Unknown,
}

const HALF: &str = "OP.GG verisi yarım";
/// Bozuk yanıtta yığın taşmasın diye iç içe geçme sınırı.
const MAX_DEPTH: usize = 256;

struct Parser<'a> {
    tokens: Vec<&'a str>,
    at: usize,
    depth: usize,
    schemas: HashMap<&'a str, Vec<&'a str>>,
}

impl<'a> Parser<'a> {
    fn list(&mut self, close: &str) -> Result<Vec<Value>, String> {
        let mut out = Vec::new();
        while self.tokens.get(self.at) != Some(&close) {
            if self.at >= self.tokens.len() {
                return Err(HALF.into());
            }
            out.push(self.value()?);
            if self.tokens.get(self.at) == Some(&",") {
                self.at += 1;
            }
        }
        self.at += 1;
        Ok(out)
    }

    fn value(&mut self) -> Result<Value, String> {
        let token = *self.tokens.get(self.at).ok_or(HALF)?;
        self.at += 1;
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(HALF.into());
        }
        let out = self.node(token);
        self.depth -= 1;
        out
    }

    fn node(&mut self, token: &'a str) -> Result<Value, String> {
        if token == "[" {
            return Ok(Value::Array(self.list("]")?));
        }
        if token.starts_with('"') {
            return serde_json::from_str::<String>(token).map(Value::String).map_err(|e| e.to_string());
        }
        let digits = token.strip_prefix('-').unwrap_or(token);
        if digits.starts_with(|c: char| c.is_ascii_digit()) {
            if let Ok(n) = token.parse::<i64>() {
                return Ok(Value::from(n));
            }
            return Ok(token.parse::<f64>().map(Value::from).unwrap_or(Value::Null));
        }
        if self.tokens.get(self.at) == Some(&"(") {
            self.at += 1;
            let args = self.list(")")?;
            let fields = self.schemas.get(token);
            let mut object = Map::new();
            for (i, arg) in args.into_iter().enumerate() {
                let name = fields.and_then(|f| f.get(i)).map_or_else(|| format!("_{i}"), |f| f.to_string());
                object.insert(name, arg);
            }
            return Ok(Value::Object(object));
        }
        Ok(match token {
            "true" | "True" => Value::Bool(true),
            "false" | "False" => Value::Bool(false),
            _ => Value::Null,
        })
    }
}

/// OP.GG yanıtı "class X: a,b" başlıkları ve `X(1,"ad",[...])` ifadesidir.
/// Alan sırası istekten isteğe değiştiği için başlıklardan okunur.
pub fn parse_opgg_text(text: &str) -> Result<Value, String> {
    static HEADER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^class ([A-Za-z0-9_]+): (.*)$").unwrap());
    static START: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^(?!class )[A-Za-z0-9_]+\(").unwrap());
    static TOKEN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#""(?:[^"\\]|\\.)*"|-?[0-9]+(?:\.[0-9]+)?(?:[eE][-+]?[0-9]+)?|[A-Za-z_][A-Za-z0-9_]*|[()\[\],]"#).unwrap()
    });
    let mut schemas = HashMap::new();
    for found in HEADER.captures_iter(text) {
        let found = found.map_err(|e| e.to_string())?;
        if let (Some(name), Some(fields)) = (found.get(1), found.get(2)) {
            schemas.insert(name.as_str(), fields.as_str().split(',').map(str::trim).collect());
        }
    }
    // `search` bulamazsa -1 döner, `slice(-1)` son karakteri bırakır.
    let start = match START.find(text).map_err(|e| e.to_string())? {
        Some(m) => m.start(),
        None => text.char_indices().next_back().map_or(0, |(i, _)| i),
    };
    let tokens = TOKEN
        .find_iter(&text[start..])
        .map(|m| m.map(|m| m.as_str()).map_err(|e| e.to_string()))
        .collect::<Result<Vec<_>, _>>()?;
    Parser {
        tokens,
        at: 0,
        depth: 0,
        schemas,
    }
    .value()
}

fn field<'a>(node: &'a Value, name: &str) -> &'a Value {
    node.as_object().and_then(|o| o.get(name)).unwrap_or(&Value::Null)
}

fn array(node: &Value) -> &[Value] {
    node.as_array().map_or(&[], Vec::as_slice)
}

fn num(node: &Value) -> f64 {
    node.as_f64().filter(|v| v.is_finite()).unwrap_or(0.0)
}

fn base_of(node: &Value) -> Option<i64> {
    let id = num(node);
    if id.fract() != 0.0 {
        return None;
    }
    find_item(id as i64).map(|i| i.base_id)
}

/// Bu kadar maçın altındaki eşya istatistiği yok sayılır.
const MIN_PLAYS: f64 = 300.0;
/// Kazanma farkını ortalamaya çeken sanal maç sayısı.
const PRIOR_PLAYS: f64 = 1000.0;

pub fn parse_opgg_stats(augments_text: &str, items_text: &str) -> Result<OpggData, String> {
    let mut augments = IndexMap::new();
    let parsed = parse_opgg_text(augments_text)?;
    for node in array(field(field(&parsed, "data"), "augments")) {
        let (id, tier) = (num(field(node, "id")), num(field(node, "tier")));
        if id != 0.0 && tier != 0.0 {
            augments.insert(
                id as i64,
                OpggAugment {
                    tier,
                    performance: num(field(node, "performance")),
                    popular: num(field(node, "popular")),
                },
            );
        }
    }

    let mut items: IndexMap<i64, OpggItem> = IndexMap::new();
    let parsed = parse_opgg_text(items_text)?;
    let data = field(&parsed, "data");
    let average = num(field(field(field(data, "summary"), "average_stats"), "win_rate"));
    let mut rows = vec![field(data, "boots")];
    for name in ["fourth_items", "fifth_items", "last_items"] {
        rows.extend(array(field(data, name)));
    }
    let built = crate::js::unique(
        std::iter::once(field(data, "core_items"))
            .chain(rows.iter().copied())
            .flat_map(|row| array(field(row, "ids")))
            .filter_map(base_of),
    );
    for row in rows {
        let ids = array(field(row, "ids"));
        let base = if ids.len() == 1 { base_of(&ids[0]) } else { None };
        let play = num(field(row, "play"));
        let Some(base) = base.filter(|b| *b != 0) else { continue };
        if play < MIN_PLAYS || average <= 0.0 {
            continue;
        }
        let known = items.get(&base);
        let delta = (num(field(row, "win")) + PRIOR_PLAYS * average) / (play + PRIOR_PLAYS) - average;
        // Aynı eşya birkaç sırada görünebilir: en yaygın hali ile maç ağırlıklı fark tutulur.
        let merged = OpggItem {
            pick_rate: known.map_or(0.0, |k| k.pick_rate).max(num(field(row, "pick_rate"))),
            play: known.map_or(0.0, |k| k.play) + play,
            delta: known.map_or(delta, |k| (k.delta * k.play + delta * play) / (k.play + play)),
        };
        items.insert(base, merged);
    }
    if augments.is_empty() && items.is_empty() {
        return Err("OP.GG bu şampiyon için veri vermedi".into());
    }
    let pair = field(data, "summoner_spells");
    let ids: Vec<i64> = array(field(pair, "ids")).iter().map(|v| num(v) as i64).collect();
    let spells = (ids.len() == 2).then(|| OpggSpells {
        ids,
        pick_rate: num(field(pair, "pick_rate")),
        play: num(field(pair, "play")),
    });
    Ok(OpggData {
        augments,
        items,
        built,
        spells,
    })
}

/// "Dr. Mundo" -> "DR_MUNDO", "Kai'Sa" -> "KAISA", "Nunu & Willump" -> "NUNU_WILLUMP"
pub fn opgg_champion_name(name: &str) -> String {
    let mut out = String::new();
    let mut gap = false;
    for c in name.chars().filter(|c| !matches!(c, '\'' | '’' | '.')) {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_uppercase());
            gap = false;
        } else if !gap {
            out.push('_');
            gap = true;
        }
    }
    out
}

/// OP.GG'nin en az bir şampiyonda listelediği eklentiler; diğerleri hakkında bir şey bilinmez.
static SEEN: LazyLock<HashSet<i64>> = LazyLock::new(|| {
    parse::<Vec<i64>>(include_str!("../../data/augment-seen.json"))
        .into_iter()
        .collect()
});
/// Bundan kısa liste, listede olmamayı anlamlandırmaya yetmez.
const FULL_LIST: usize = 40;

/// "top": OP.GG yalnızca 3-5. kademeleri verir; tanıdığı hâlde listelemediği eklenti ya en iyi iki
/// kademededir ya da o şampiyonda hiç çıkmaz. 59 gerçek maçta bu grup ortalamanın 1,4-2,1 katı,
/// 5. kademe ise 0,04 katı sıklıkta seçilmişti.
pub fn opgg_standing(data: Option<&OpggData>, id: i64) -> Standing {
    let Some(data) = data else { return Standing::Unknown };
    if let Some(row) = data.augments.get(&id) {
        return if row.tier >= 5.0 { Standing::Weak } else { Standing::Fine };
    }
    if data.augments.len() >= FULL_LIST && SEEN.contains(&id) {
        Standing::Top
    } else {
        Standing::Unknown
    }
}

pub fn opgg_augment_effect(data: Option<&OpggData>, id: i64, champion: &str) -> Effect {
    let standing = opgg_standing(data, id);
    let Some(data) = data.filter(|_| standing != Standing::Unknown) else {
        return Effect::default();
    };
    let Some(row) = data.augments.get(&id).filter(|_| standing != Standing::Top) else {
        return Effect {
            value: 6.0,
            reason: Some(format!("OP.GG'ye göre {champion} ile gözde seçeneklerden")),
        };
    };
    let rows = data.augments.values();
    let weight: f64 = rows.clone().fold(0.0, |s, r| s + r.popular);
    let mean = if weight > 0.0 {
        rows.fold(0.0, |s, r| s + r.performance * r.popular) / weight
    } else {
        row.performance
    };
    let sure = row.popular / (row.popular + 0.04);
    let base = if row.tier <= 3.0 {
        2.0
    } else if row.tier == 4.0 {
        -2.0
    } else {
        -9.0
    };
    let value = base + clamp((row.performance - mean) / 10.0, -1.0, 1.0) * 3.0 * sure;
    let reason = if value >= 3.0 {
        Some(format!("OP.GG maçlarında {champion} ile iyi iş çıkarıyor"))
    } else if value <= -5.0 {
        Some(format!("OP.GG maçlarında {champion} ile geride kalıyor"))
    } else {
        None
    };
    Effect { value, reason }
}

pub fn opgg_item_effect(data: Option<&OpggData>, base_id: i64, champion: &str) -> Effect {
    let Some(row) = data.and_then(|d| d.items.get(&base_id)) else {
        return Effect::default();
    };
    let value = 2.0 + (row.pick_rate / 0.3).min(1.0) * 5.0 + clamp(row.delta * 150.0, -4.0, 4.0);
    let reason = (value >= 4.0).then(|| format!("ARAM'da {champion} oyuncularının sık seçimi (OP.GG)"));
    Effect { value, reason }
}
