use super::build_profile::BuildProfile;
use super::items::alternative_items;
use super::shop_rules::{aram_shop_rule, conflicts, suggests_removed_item};
use super::threats::{active_player, champion_of, is_enemy, list_enemies, observed_build, player_items};
use crate::data::augments::card_item;
use crate::data::champions::{champions, Deals};
use crate::data::items::{all_items, can_recommend_item, find_item, CatalogItem};
use crate::data::opgg::OpggData;
use crate::js::{lower_tr, num, round, unique};
use crate::types::*;
use fancy_regex::Regex;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::LazyLock;

// LLM koçu motorun yerine geçmez: adayları motor verir, model etki metinlerini okuyup
// seçer ve nasıl oynanacağını söyler. Seçimler kodla yapıldığından listede olmayan
// bir eşya önerilemez.

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChampionAbilities {
    pub key: String,
    pub spells: Vec<String>,
    /// Riot'un bu şampiyona karşı / bu şampiyonla oynama ipuçları.
    pub against: Vec<String>,
    pub playing: Vec<String>,
}
pub type AbilityBook = IndexMap<String, ChampionAbilities>;

#[derive(Debug, Clone, PartialEq)]
pub struct CoachRequest {
    pub mode: GameMode,
    pub prompt: String,
    pub cards: IndexMap<String, AugmentRecommendation>,
    pub items: IndexMap<String, ItemRecommendation>,
    /// Modele verilen metin; cevaptaki adların gerçekten verildiğini denetlemek için.
    pub facts: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoachPick<T> {
    pub rec: T,
    pub why: String,
    pub agrees: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoachAdvice {
    pub card: Option<CoachPick<AugmentRecommendation>>,
    pub buys: Vec<CoachPick<ItemRecommendation>>,
    pub play: String,
    pub danger: String,
    /// Verilmeyen bir eşya/şampiyon andığı için atılan cümle sayısı.
    pub dropped: usize,
}

/// Paketlenmiş `data/abilities.json`.
pub fn load_abilities() -> &'static AbilityBook {
    #[derive(Deserialize)]
    struct File {
        rows: Vec<ChampionAbilities>,
    }
    static BOOK: LazyLock<AbilityBook> = LazyLock::new(|| {
        let file: File = serde_json::from_str(include_str!("../../data/abilities.json")).expect("paketlenmiş oyun verisi bozuk");
        file.rows.into_iter().map(|row| (row.key.clone(), row)).collect()
    });
    &BOOK
}

/// JavaScript'in `\s` / `trim` boşluk kümesi.
pub(crate) fn is_js_space(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}'
}

pub(crate) fn js_trim(text: &str) -> &str {
    text.trim_matches(is_js_space)
}

/// Riot metinlerinde hesaplanamayan sayılar 0 ya da X gelir; modele uydurma değer gibi gitmesin.
fn clean_effect(text: &str) -> String {
    static UNKNOWN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"%?(?<![A-Za-z0-9_])[X0](?![A-Za-z0-9_])(?![.,][0-9])").expect("geçersiz kural"));
    UNKNOWN
        .replace_all(text, "?")
        .split(is_js_space)
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn or_none(text: String, fallback: &str) -> String {
    if text.is_empty() {
        fallback.to_string()
    } else {
        text
    }
}

fn item_line(item: &CatalogItem) -> String {
    format!("{}: {}", item.name_tr, or_none(clean_effect(&item.desc_tr), "etki metni yok"))
}

#[allow(clippy::too_many_arguments)]
pub fn build_coach_request(
    snapshot: &LiveGameSnapshot,
    picked: &[AugmentCatalogEntry],
    path: &[ItemRecommendation],
    cards: &[AugmentRecommendation],
    threats: &ThreatProfile,
    build: &BuildProfile,
    focus: &[String],
    opgg: Option<&OpggData>,
    abilities: &AbilityBook,
) -> CoachRequest {
    let cards: IndexMap<String, AugmentRecommendation> = cards
        .iter()
        .enumerate()
        .map(|(i, rec)| (format!("K{}", i + 1), rec.clone()))
        .collect();
    let items: IndexMap<String, ItemRecommendation> = path
        .iter()
        .cloned()
        .chain(alternative_items(snapshot, picked, threats, path, opgg, 6))
        .filter(|rec| can_recommend_item(rec.item_id, snapshot.game_mode))
        .enumerate()
        .map(|(i, rec)| (format!("E{}", i + 1), rec))
        .collect();
    let mode = match snapshot.game_mode {
        GameMode::Arena => "Arena",
        GameMode::AramMayhem => "ARAM Şamata",
        _ if !snapshot.raw_game_mode.is_empty() => &snapshot.raw_game_mode,
        _ => "LoL",
    };
    let me = active_player(snapshot);
    let listed = list_enemies(snapshot);
    let traits = |list: &[String]| or_none(list.join(", "), "bilinmiyor");
    let ranged = |r: bool| if r { "menzilli" } else { "yakın" };

    let enemies: Vec<String> = listed
        .iter()
        .filter(|p| focus.is_empty() || focus.contains(&p.riot_id))
        .map(|p| {
            let champ = champion_of(p);
            let gear = player_items(Some(p));
            let owned: Vec<&str> = gear.iter().map(|i| i.name_tr.as_str()).collect();
            let direction = match observed_build(&gear).label.filter(|l| !l.is_empty()) {
                Some(label) => format!("eşya dizilimi {label}"),
                None => format!(
                    "dizilim belirsiz, varsayılan {}",
                    match champ.deals {
                        Deals::Ad => "AD",
                        Deals::Ap => "AP",
                        Deals::Mixed => "Mixed",
                    }
                ),
            };
            let details = abilities.get(&champ.key).map(|kit| {
                let mut lines: Vec<String> = kit.spells.iter().map(|s| format!("    {s}")).collect();
                if !kit.against.is_empty() {
                    lines.push(format!("    Riot ipucu (ona karşı): {}", kit.against.join(" ")));
                }
                lines.join("\n")
            });
            let head = format!(
                "- {} | {direction}, {}, özellikleri: {} | {}/{}/{}, seviye {} | eşyaları: {}",
                champ.name,
                ranged(champ.ranged),
                traits(&champ.traits),
                num(p.kills),
                num(p.deaths),
                num(p.assists),
                num(p.level),
                or_none(owned.join(", "), "yok")
            );
            match details.filter(|d| !d.is_empty()) {
                Some(details) => format!("{head}\n{details}"),
                None => head,
            }
        })
        .collect();
    let allies: Vec<String> = snapshot
        .players
        .iter()
        .filter(|p| !me.is_some_and(|m| std::ptr::eq(m, *p)) && !is_enemy(&listed, p))
        .map(|p| champion_of(p).name)
        .collect();

    let my_kit = abilities.get(&build.champ.key);

    let mut facts: Vec<String> = vec![
        format!(
            "Mod: {mode} | Süre: {} dk | Altın: {}",
            num(round(snapshot.game_time / 60.0)),
            num(round(snapshot.current_gold))
        ),
        format!(
            "BEN: {} | {}, {}, özellikleri: {} | seviye {} | build yönü: {}",
            build.champ.name,
            build.champ.role.as_str(),
            ranged(build.champ.ranged),
            traits(&build.champ.traits),
            me.map_or_else(|| "?".to_string(), |m| num(m.level)),
            build.direction
        ),
    ];
    if let Some(kit) = my_kit {
        facts.extend(kit.spells.iter().map(|s| format!("    {s}")));
        if !kit.playing.is_empty() {
            facts.push(format!("    Riot ipucu (benimle): {}", kit.playing.join(" ")));
        }
    }
    facts.push(format!("Takım arkadaşlarım: {}", or_none(allies.join(", "), "yok")));
    facts.push(String::new());
    facts.push("EŞYALARIM:".into());
    if build.owned.is_empty() {
        facts.push("- yok".into());
    } else {
        facts.extend(build.owned.iter().map(|i| format!("- {}", item_line(i))));
    }
    facts.push(String::new());
    facts.push("EKLENTİLERİM:".into());
    if picked.is_empty() {
        facts.push("- yok".into());
    } else {
        facts.extend(picked.iter().map(|a| format!("- {}: {}", a.name_tr, clean_effect(&a.desc_tr))));
    }
    facts.push(String::new());
    facts.push("RAKİPLER:".into());
    let missing_enemies = enemies.is_empty();
    facts.extend(enemies);
    if missing_enemies {
        facts.push("Rakip verisi yok.".into());
    } else {
        facts.push(format!(
            "Tehditler (0-100 şiddet puanı, oyun içi yüzde değil): {}",
            or_none(threats.summary_tags.join(", ").replace('%', ""), "belirgin tehdit yok")
        ));
    }
    facts.push(String::new());
    facts.push("KART SEÇENEKLERİ (birini seç):".into());
    if cards.is_empty() {
        facts.push("- şu an kart yok".into());
    } else {
        for (code, rec) in &cards {
            let augment = &rec.augment;
            let desc = card_item(augment)
                .map(|i| i.desc_tr.as_str())
                .filter(|d| !d.is_empty())
                .unwrap_or(&augment.desc_tr);
            facts.push(format!(
                "{code} | {} | motor puanı {} ({}) | etkisi: {}",
                augment.name_tr,
                num(rec.score),
                rec.reasons.first().map_or("", String::as_str),
                or_none(clean_effect(desc), "etki metni yok")
            ));
        }
    }
    facts.push(String::new());
    facts.push(format!(
        "EŞYA SEÇENEKLERİ (E1-E{} motorun alım sırası, kalanlar yedek):",
        path.len()
    ));
    for (code, rec) in &items {
        facts.push(format!(
            "{code} | kalan {} altın | motor puanı {} ({}) | {}",
            num(rec.remaining_cost),
            num(rec.score),
            rec.reasons.first().map_or("", String::as_str),
            find_item(rec.item_id).map_or_else(|| rec.name_tr.clone(), item_line)
        ));
    }
    let facts = facts.join("\n");

    let rule = aram_shop_rule(snapshot.game_mode);
    let no_card = if cards.is_empty() {
        r#"; kart olmadığı için "kart" null olsun"#
    } else {
        ""
    };
    let play_rule = if missing_enemies {
        r#"- Rakip verisi yok. Rakip, tehdit veya karşı dizilim uydurma. "oyna" için kendi yeteneklerimle bir uygulama planı, "dikkat" için kendi dizilimimdeki bir riski yaz."#
    } else {
        r#"- "oyna": bu dövüşün planı. Kaçmam gereken rakip yeteneğini adıyla söyle, o boşa gidince hangi yeteneğimle kime gireceğimi anlat. Yetenekler hakkında yalnız yazan metne ve Riot ipuçlarına dayan. En çok 3 kısa cümle.
- "dikkat": bu rakiplere özgü tek en büyük hata; yetenek ya da eşya adıyla. 1 kısa cümle."#
    };
    let prompt = format!(
        r#"Sen League of Legends {mode} koçusun. Oyuncu maçın ortasında; hızlı ve somut karar istiyor. Araç kullanma, dosya okuma, soru sorma.

KURALLAR
{rule}
- Yalnızca aşağıdaki verilere dayan. Bir eşyanın ya da eklentinin etkisini sadece yazan metinden aktar; metinde olmayan etki ekleme. "?" bilinmeyen sayıdır, sayı uydurma.
- Seçimleri yalnızca K ve E kodlarıyla yap; açıklama metinlerinde kod değil ad kullan. Listede olmayan eşyanın adını anma.
- Motor gerekçelerindeki yüzdeler tehdit puanıdır; oyun içi oranmış gibi yazma.
- Motor puanı kaba bir kural hesabıdır. Etki metinleri arasında motorun göremediği bir kombo ya da çelişki varsa farklı seç ve sebebini söyle; yoksa motora uy.
- Gerekçeler bu maça özgü olsun: hangi rakibin neyine karşı ya da hangi eşyam/eklentimle birlikte. "Hasarını artırır" gibi genel laf yazma.
{play_rule}
- Türkçe yaz, emoji ve markdown kullanma, abartma. Her gerekçe en çok 20 kelime.

VERİ
{facts}

Yalnızca şu biçimde JSON döndür, başka hiçbir şey yazma. "al" sıradaki en çok 3 alımdır{no_card}:
{{"kart":{{"kod":"K1","neden":"..."}},"al":[{{"kod":"E1","neden":"..."}}],"oyna":"...","dikkat":"..."}}"#
    );

    CoachRequest {
        mode: snapshot.game_mode,
        prompt,
        cards,
        items,
        facts,
    }
}

fn fold(text: &str) -> String {
    lower_tr(text).replace(['’', '`', '´'], "'")
}

/// `(?<![\p{L}\p{N}])ad(?![\p{L}\p{N}])`
fn names(text: &str, name: &str) -> bool {
    static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\p{L}\p{N}]").expect("geçersiz kural"));
    let word = |c: Option<char>| c.is_some_and(|c| WORD.is_match(c.encode_utf8(&mut [0; 4])).unwrap_or(false));
    let mut from = 0;
    while let Some(at) = text[from..].find(name).map(|i| i + from) {
        if !word(text[..at].chars().next_back()) && !word(text[at + name.len()..].chars().next()) {
            return true;
        }
        match text[at..].chars().next() {
            Some(c) => from = at + c.len_utf8(),
            None => break,
        }
    }
    false
}

// Kısa adlar gündelik kelimelerle çakışır; yalnızca ayırt edici olanlar denetlenir.
static CHECKED_NAMES: LazyLock<Vec<String>> = LazyLock::new(|| {
    let long = |n: &&str, min: usize| n.encode_utf16().count() >= min;
    unique(
        all_items()
            .iter()
            .flat_map(|i| [i.name_tr.as_str(), i.name_en.as_str()])
            .filter(|n| long(n, 8))
            .chain(champions().iter().map(|c| c.name.as_str()).filter(|n| long(n, 4))),
    )
    .into_iter()
    .map(fold)
    .collect()
});

/// `split(/(?<=[.!?])\s+/)`
fn sentences(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut prev = None;
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if is_js_space(c) && matches!(prev, Some('.' | '!' | '?')) {
            out.push(&text[start..i]);
            while chars.peek().is_some_and(|(_, c)| is_js_space(*c)) {
                chars.next();
            }
            start = chars.peek().map_or(text.len(), |(j, _)| *j);
        }
        prev = Some(c);
    }
    out.push(&text[start..]);
    out.retain(|s| !s.is_empty());
    out
}

/// Verilmeyen bir eşya ya da şampiyon adını anan cümleleri atar.
fn keep_grounded(text: Option<&Value>, facts: &str) -> (String, usize) {
    let Some(text) = text.and_then(Value::as_str) else {
        return (String::new(), 0);
    };
    let known = fold(facts);
    let plain = text.replace(['*', '_', '#', '`'], "");
    let all = sentences(js_trim(&plain));
    let total = all.len();
    let kept: Vec<&str> = all
        .into_iter()
        .filter(|sentence| {
            let folded = fold(sentence);
            !CHECKED_NAMES.iter().any(|name| names(&folded, name) && !names(&known, name))
        })
        .collect();
    (kept.join(" "), total - kept.len())
}

/// `String(value)`
fn js_string(value: &Value) -> String {
    match value {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.as_f64().map_or_else(String::new, num),
        Value::String(s) => s.clone(),
        Value::Array(list) => list
            .iter()
            .map(|v| if v.is_null() { String::new() } else { js_string(v) })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => "[object Object]".into(),
    }
}

/// `{kod, neden}`: kod büyük harfe çevrilir.
fn choice(value: Option<&Value>) -> (String, Option<&Value>) {
    let field = |key: &str| value.and_then(|v| v.get(key));
    let code = field("kod").filter(|v| !v.is_null()).map_or_else(String::new, js_string);
    (js_trim(&code).to_uppercase(), field("neden"))
}

/// Geçersiz ya da boş cevapta None döner; kullanıcıya ham model çıktısı gösterilmez.
pub fn parse_coach_reply(raw: &str, request: &CoachRequest) -> Option<CoachAdvice> {
    let start = raw.find('{')?;
    let end = raw.rfind('}')?;
    if end <= start {
        return None;
    }
    let json: Value = serde_json::from_str(&raw[start..=end]).ok()?;

    let mut dropped = 0;
    let clean = |value: Option<&Value>, dropped: &mut usize| {
        if value
            .and_then(Value::as_str)
            .is_some_and(|v| suggests_removed_item(v, request.mode))
        {
            *dropped += 1;
            return String::new();
        }
        let (text, count) = keep_grounded(value, &request.facts);
        *dropped += count;
        text
    };

    let (card_code, card_why) = choice(json.get("kart"));
    let card_rec = request.cards.get(&card_code);
    let mut seen: Vec<String> = Vec::new();
    let mut buys: Vec<CoachPick<ItemRecommendation>> = Vec::new();
    for entry in json.get("al").and_then(Value::as_array).into_iter().flatten() {
        let (code, why) = choice(Some(entry));
        let Some((index, _, rec)) = request.items.get_full(&code) else {
            continue;
        };
        if seen.contains(&code) || buys.len() >= 3 {
            continue;
        }
        if let Some(candidate) = find_item(rec.item_id) {
            if buys
                .iter()
                .any(|b| find_item(b.rec.item_id).is_some_and(|i| conflicts(i, candidate)))
            {
                dropped += 1;
                continue;
            }
        }
        seen.push(code);
        // Yalnızca sıra farkı ayrılık sayılmaz; motorun ilk üç alımında olması yeter.
        buys.push(CoachPick {
            rec: rec.clone(),
            why: clean(why, &mut dropped),
            agrees: index < 3,
        });
    }
    let card = card_rec.map(|rec| CoachPick {
        rec: rec.clone(),
        why: clean(card_why, &mut dropped),
        agrees: card_code == "K1",
    });
    let play = clean(json.get("oyna"), &mut dropped);
    let danger = clean(json.get("dikkat"), &mut dropped);
    if card.is_none() && buys.is_empty() && play.is_empty() {
        return None;
    }
    Some(CoachAdvice {
        card,
        buys,
        play,
        danger,
        dropped,
    })
}
