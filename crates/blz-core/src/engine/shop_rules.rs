use crate::data::items::{find_item, shop_pool, CatalogItem, Item};
use crate::js::lower_tr;
use crate::types::GameMode;
use fancy_regex::Regex;
use std::sync::LazyLock;
use unicode_normalization::UnicodeNormalization;

pub fn aram_shop_rule(mode: GameMode) -> &'static str {
    if mode.is_aram() {
        "Fırsat (Opportunity) ARAM mağazasında yok. Satın almayı önerme."
    } else {
        ""
    }
}

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("geçersiz kural")
}

// Gündelik “fırsat bulunca” gibi ifadeler eşya adıyla karışmamalı.
pub fn suggests_removed_item(text: &str, mode: GameMode) -> bool {
    // Kaynaktaki `\b` yalnız ASCII sözcük karakterlerine bakar; açık sınıflarla yazılır.
    static EVERYDAY: LazyLock<Regex> = LazyLock::new(|| {
        regex(
            r"(?<![A-Za-z0-9_])firsat(?:i|ini)?\s+(?:bul|yakal|kolla|ver|yarat|doğ|çikarsa|olur|bekle|ara|gör|tani|pencere|değerlendir|kaçir|gel)\p{L}*",
        )
    });
    static PHRASE: LazyLock<Regex> =
        LazyLock::new(|| regex(r"(?<![A-Za-z0-9_])(?:bir|bu|her|iyi|güzel) firsat(?:i|ta|tir)?(?![A-Za-z0-9_])"));
    static MENTION: LazyLock<Regex> =
        LazyLock::new(|| regex(r"(?<!\p{L})(?:opportunity|firsat)(?:['’]?(?:i|a|in|la|tan|ta|tir|ini|ina))?(?!\p{L})"));
    static DENIAL: LazyLock<Regex> = LazyLock::new(|| {
        regex(
            r"^\s*(?:\(firsat\)|\(opportunity\))?\s*(?:(?:bu modda|aram['’]?da|aram|mağazada|mağazasinda|mağazadan|artik|bu maçta)\s+)*(?:yok|bulunm|olmadi|alinam|alamaz|alma(?![A-Za-z0-9_])|kaldiril|mevcut değil|aksine|yerine|önermiyorum)",
        )
    });
    if !mode.is_aram() {
        return false;
    }
    let plain: String = lower_tr(text)
        .replace('ı', "i")
        .chars()
        .filter(|c| !matches!(c, '*' | '_' | '`'))
        .collect();
    let plain = EVERYDAY.replace_all(&plain, "");
    let plain = PHRASE.replace_all(&plain, "");
    for m in MENTION.find_iter(&plain).flatten() {
        let rest = &plain[m.end()..];
        let after = rest.strip_prefix(')').unwrap_or(rest);
        if !DENIAL.is_match(after).unwrap_or(false) {
            return true;
        }
    }
    false
}

pub fn conflicts(a: &CatalogItem, b: &CatalogItem) -> bool {
    a.base_id != b.base_id && a.groups.iter().any(|g| b.groups.contains(g))
}

fn fold(s: &str) -> String {
    let mut out = String::new();
    let mut gap = false;
    for c in lower_tr(s).nfd().filter(|c| !('\u{0300}'..='\u{036f}').contains(c)) {
        let c = if c == 'ı' { 'i' } else { c };
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            if gap && !out.is_empty() {
                out.push(' ');
            }
            gap = false;
            out.push(c);
        } else {
            gap = true;
        }
    }
    out
}

/// Serbest metinde yalnız tam eşya adlarıyla karar ver.
pub fn check_purchases(text: &str, mode: GameMode, owned: &[Item], fallback: Option<i64>) -> String {
    static DEATHS_CAP: LazyLock<Regex> = LazyLock::new(|| regex("Ölümlü Hatırat(?:ı)?"));
    static SAME_GROUP: LazyLock<Regex> = LazyLock::new(|| regex("(?i)birlikte alınamaz|birlikte alamaz|aynı grupta"));
    static HEDGED: LazyLock<Regex> =
        LazyLock::new(|| regex("(?i)gerekiyorsa|gerekirse| alma(?![A-Za-z0-9_])|önermiyorum|isteğe bağlı|durumsal|yerine"));
    if !mode.is_aram() {
        return text.to_string();
    }
    let answer = DEATHS_CAP
        .replace_all(text, "Fani Hatıratı")
        .replace("Aytaşı Yenileyici", "Dinçleştirici Aytaşı")
        .replace("Manamune", "Manaveren");
    let words = format!(" {} ", fold(&answer));
    let says = |phrase: String| words.contains(&format!(" {phrase} "));
    let mentioned: Vec<Item> = shop_pool(mode)
        .iter()
        .copied()
        .filter(|i| [&i.name_tr, &i.name_en].into_iter().any(|name| says(fold(name))))
        .collect();
    let next = fallback.filter(|id| *id != 0).and_then(find_item);
    let alternative = next
        .filter(|n| shop_pool(mode).iter().any(|i| i.id == n.id))
        .map_or_else(String::new, |n| format!(" Motorun önerisi {}.", n.name_tr));
    for &item in &mentioned {
        let other = owned
            .iter()
            .find(|i| conflicts(item, i))
            .or_else(|| mentioned.iter().find(|i| conflicts(item, i)));
        let Some(&other) = other else { continue };
        let chooses = |a: Item, b: Item| {
            let (a, b) = (fold(&a.name_tr), fold(&b.name_tr));
            says(format!("{a} yerine {b}")) || ["veya", "ya da"].iter().any(|op| says(format!("{a} {op} {b}")))
        };
        if !SAME_GROUP.is_match(&answer).unwrap_or(false) && !chooses(item, other) && !chooses(other, item) {
            return format!("{} ve {} aynı grupta. Birlikte alınamaz.{alternative}", item.name_tr, other.name_tr);
        }
    }
    if mode != GameMode::AramMayhem {
        return answer;
    }
    let sentence = answer.split(['.', '!', '?']).next().unwrap_or("");
    let first = fold(sentence);
    let primary: Vec<Item> = mentioned
        .iter()
        .copied()
        .filter(|i| first.contains(&fold(&i.name_tr)) || first.contains(&fold(&i.name_en)))
        .collect();
    if primary.iter().any(|i| i.has_passive("cleanse")) {
        return format!("Tek kullanımlık arındırmayı ana sıraya koyma.{alternative}");
    }
    if primary.iter().any(|i| i.has_passive("anti_heal")) && !HEDGED.is_match(sentence).unwrap_or(false) {
        return format!("Ağır Yara’yı takımda kimse uygulamıyorsa ve iyileşme sorun oluyorsa değerlendir.{alternative}");
    }
    answer
}
