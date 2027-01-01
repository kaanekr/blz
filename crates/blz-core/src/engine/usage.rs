//! coachUsage.ts ve training.ts'in depodan bağımsız bölümü; tarayıcı deposu arayüz kasasındadır.
use fancy_regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::sync::LazyLock;

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    pub day: String,
    pub requests: f64,
    pub input: f64,
    pub output: f64,
    pub thinking: f64,
    pub total: f64,
    pub unknown: f64,
    pub estimated_input: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TokenCount {
    pub input: f64,
    pub output: f64,
    pub thinking: f64,
    pub total: f64,
}

pub fn count_tokens(usage: &Map<String, Value>) -> Option<TokenCount> {
    // `a ?? b`: a null ya da yoksa b.
    let either = |a: &str, b: &str| usage.get(a).filter(|v| !v.is_null()).or_else(|| usage.get(b));
    // Toplamada null 0 sayılır, olmayan alan NaN yapar.
    let term = |v: Option<&Value>| match v {
        Some(Value::Null) => 0.0,
        v => v.and_then(Value::as_f64).unwrap_or(f64::NAN),
    };
    let input = either("promptTokenCount", "prompt_tokens");
    let output = either("candidatesTokenCount", "completion_tokens");
    let thinking = usage.get("thoughtsTokenCount").and_then(Value::as_f64).unwrap_or(0.0);
    let total = match either("totalTokenCount", "total_tokens").filter(|v| !v.is_null()) {
        Some(v) => v.as_f64()?,
        None => term(input) + term(output) + thinking,
    };
    total.is_finite().then(|| TokenCount {
        input: input.and_then(Value::as_f64).unwrap_or(0.0),
        output: output.and_then(Value::as_f64).unwrap_or(0.0),
        thinking,
        total,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackedPlayer {
    pub puuid: String,
    pub name: String,
}

/// "Ad#TAG" ya da OP.GG profil adresi (…/summoners/tr/Ad-TAG) -> (gameName, tagLine).
pub fn parse_player_input(input: &str) -> Option<(String, String)> {
    static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/summoners/[^/]+/([^/?#]+)").expect("geçerli regex"));
    let text = trim(input);
    let link = LINK.captures(text).ok().flatten().and_then(|c| c.get(1)).map(|m| m.as_str());
    let id = match link {
        Some(link) => decode_uri_component(link)?.replace('+', " "),
        None => text.to_string(),
    };
    let cut = id.rfind(if link.is_some() { '-' } else { '#' }).filter(|cut| *cut > 0)?;
    let game_name = trim(&id[..cut]);
    let tag_line = trim(&id[cut + 1..]);
    (!game_name.is_empty() && !tag_line.is_empty()).then(|| (game_name.to_string(), tag_line.to_string()))
}

/// `String.prototype.trim`.
fn trim(text: &str) -> &str {
    text.trim_matches(|c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}')
}

/// `decodeURIComponent`; bozuk kodlamada None.
fn decode_uri_component(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = |at: usize| bytes.get(at).and_then(|b| (*b as char).to_digit(16));
            out.push((hex(i + 1)? * 16 + hex(i + 2)?) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}
