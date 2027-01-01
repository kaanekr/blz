use super::items::{all_items, find_item, parse, CatalogItem, Item, ItemKind, RawStats, StatKey, Versioned};
use crate::types::{AugmentCatalogEntry, CardKind, GameMode};
use fancy_regex::Regex;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock, Mutex};

/// Metinden çıkarılan eklenti profili. Değerler önceki motorun anahtarlarıdır
/// (needs: "attacks", stats: StatKey adı, wants: StatKey adı | "on_hit" | "dot" | "stasis" | "spellblade" | "adaptive" ...).
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AugmentProfile {
    pub known: bool,
    pub needs: Vec<&'static str>,
    /// true: ihtiyaçlardan biri yeter.
    pub either: bool,
    pub stats: Vec<crate::data::items::StatKey>,
    pub effects: Vec<&'static str>,
    pub wants: Vec<&'static str>,
    pub counters: Vec<&'static str>,
    pub item_ids: Vec<i64>,
}

type Rules<T> = LazyLock<Vec<(T, Regex)>>;

/// JS `/i`; `\w` ve `\d` yalnız ASCII olduğu için açık sınıflarla yazılır.
fn regex(pattern: &str) -> Regex {
    let ascii = pattern.replace(r"\w", "[A-Za-z0-9_]").replace(r"\d", "[0-9]");
    Regex::new(&format!("(?i){ascii}")).expect("geçersiz kural")
}

fn compile<T: Copy>(rules: &[(T, &str)]) -> Vec<(T, Regex)> {
    rules.iter().map(|(key, pattern)| (*key, regex(pattern))).collect()
}

fn hit(re: &Regex, text: &str) -> bool {
    re.is_match(text).unwrap_or(false)
}

static NEED_RULES: Rules<&str> = LazyLock::new(|| {
    compile(&[
        (
            "attacks",
            r"your (basic )?attacks?\b|when you attack|on-hit|every \w+ (consecutive )?attack|attacks? (against|deal|fire)|attacking enemy|\d attacks,",
        ),
        (
            "abilities",
            r"your (non-ultimate |basic )?abilit|(using|casting|cast) an ability|with an? (non-ultimate )?ability|(damaging|hitting enemies with|enemies with) abilit|ability hit|spell cast|attacks? (and|or) abilit",
        ),
        ("ultimate", r"your ultimate"),
        (
            "dash",
            r"(your|using a|after using a|after a) (dash|blink|leap)|dashing (or|with)|a dash, blink|\bdash or blink",
        ),
        ("immobilize", r"immobiliz\w+"),
        (
            "ally_heal",
            r"heal(ing|s)? (and|or) shield(ing|s)? (an? all|all|applies|increases|your)|(your|when) heals and shields|shielding an ally|on an ally|healing or shielding(?! yourself)|heal or prevent \d+ damage to allies",
        ),
        ("self_heal", r"healing and health regen|healing or shielding yourself"),
        (
            "crit",
            r"critical strike chance is capped|when you critically strike|your critical strikes|by critical strikes|on critical strikes|% of your critical strike chance|of your crit chance|critically defend",
        ),
        ("mana", r"your (max )?mana\b|mana costs|mana from your items|mana you spend"),
        ("dot", r"burn effects|damage over time effects|damage-over-time"),
        (
            "ranged",
            r"far range|far away|close to your max attack range|you are now melee|more damage with distance",
        ),
        ("stealth", r"exit(ing)? stealth"),
        ("summons", r"your summons|your clones and traps"),
        ("stacking", r"permanent stacks"),
    ])
});

/// Metnin yalnızca eklentinin kendi yaptığını anlatan parçaları şart değildir:
/// "Arılar isabet etkilerini uygular" düz vuruş, "sert kontrolü engeller" sert kontrol istemez.
static OWN_EFFECTS: LazyLock<Regex> =
    LazyLock::new(|| regex(r"\b(and )?(also )?(apply|applies|applying) (your )?on-hit( effects)?|\bblocks [^.]*"));

/// Birlikte geçtiklerinde genelde "ya da" anlamına gelen ihtiyaçlar.
const ALTERNATIVES: [[&str; 2]; 3] = [["attacks", "abilities"], ["dash", "stealth"], ["stealth", "summons"]];
/// Sırayla ikisini de isteyen metin: "yetenek kullandıktan sonra bir sonraki saldırın".
static IN_SEQUENCE: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"after (casting|using) an ability, your next (basic )?attack|when you deal damage with an attack, your next ability")
});

static STAT_RULES: Rules<StatKey> = LazyLock::new(|| {
    use StatKey::*;
    compile(&[
        (
            Haste,
            r"gain[^.]*ability haste|ability haste (equal|based|per)|cooldown reduction|item haste|reduces? (its|the|your)[^.]*cooldowns?",
        ),
        (As, r"(gain|and|grants?)[^.]*attack speed"),
        (Ad, r"(gain|grants?|and)[^.]*(?<!attack )attack damage"),
        (Ap, r"(gain|grants?|into|increase)[^.]*ability power"),
        (Crit, r"gain[^.]*crit(ical)?( strike)? chance"),
        (Lethality, r"lethality"),
        (ArmorPen, r"armor penetration"),
        (MagicPen, r"magic penetration"),
        (
            Hp,
            r"(gain|grants?|increase)[^.]*(bonus|max|percent bonus|x|\d%?)? health\b(?! regen)",
        ),
        (Armor, r"(gain|grants?)[^.]*\barmor\b(?! penetration)"),
        (Mr, r"(gain|grants?)[^.]*magic resist"),
        (Omnivamp, r"omnivamp|lifesteal|life steal"),
        (HealPower, r"heal and shield power"),
        (Ms, r"(gain|grants?)[^.]*move(ment)? speed"),
        (Tenacity, r"tenacity"),
    ])
});

static EFFECT_RULES: Rules<&str> = LazyLock::new(|| {
    compile(&[
        (
            "damage",
            r"(magic|physical|true|additional|bonus|extra|massive|adaptive) damage|damage over time|more damage|execute|keystone runes|\bburn\b",
        ),
        (
            "survive",
            r"invulnerable|untargetable|stasis|\bshield\b|damage reduction|less damage|revive|can't die|no unit can die|unkillable",
        ),
        (
            "sustain",
            r"(heal|heals|healing) (you|for|based)|restores? (x|\d+)? ?health|constantly heal|health regen",
        ),
        ("mobility", r"move(ment)? speed|teleport|flash"),
        ("control", r"\b(slow(s|ing)?|root|stun|knock|polymorph|taunts?)\b"),
        ("random", r"random"),
        ("economy", r"\bgold\b|anvils?\b"),
    ])
});

static COUNTER_RULES: Rules<&str> = LazyLock::new(|| {
    compile(&[
        ("healing", r"grievous|grevious|wounds"),
        ("shielding", r"reduces (any|their) shields"),
        (
            "tankHp",
            r"(percent |% )?(of )?(their |target )?(max|current) health[^.]*(damage)|larger they are than you|infinitely stacking burn",
        ),
        ("resist", r"penetration|shred"),
        ("fragile", r"(gain|grants?)[^.]*(?<!based on )lethality"),
        (
            "burst",
            r"invulnerable|untargetable|stasis|damage reduction|\bshield (after|for|at|upon)|gain a (massive|max)[^.]*shield",
        ),
        (
            "hardCc",
            r"immune to crowd control|spell shield|black shield|blocks the next|tenacity",
        ),
        ("apDamage", r"blocks magic damage|magic resist"),
    ])
});

#[derive(Default)]
struct Override {
    needs: Option<&'static [&'static str]>,
    either: Option<bool>,
    stats: Option<&'static [StatKey]>,
    effects: Option<&'static [&'static str]>,
    wants: Option<&'static [&'static str]>,
    counters: Option<&'static [&'static str]>,
}

macro_rules! o {
    ($($field:ident: $value:expr),*) => {{
        #[allow(clippy::needless_update)]
        let out = Override { $($field: Some($value),)* ..Override::default() };
        Some(out)
    }};
}

/// Metinden çıkarılamayan ya da özel ele alınması gereken eklentiler (İngilizce ada göre).
fn override_for(name: &str) -> Option<Override> {
    use StatKey::*;
    match name {
        "jeweledgauntlet" | "jeweledbracelet" => o!(needs: &["abilities"], stats: &[Crit], effects: &["damage"], wants: &["crit"]),
        "vulnerability" => o!(needs: &["dot"], wants: &["crit", "dot"]),
        "eureka" => o!(needs: &["abilities", "ap"], stats: &[Haste], wants: &["ap"]),
        "marksmage" => o!(needs: &["attacks", "ap"], stats: &[Ap], effects: &["damage"], wants: &["ap", "as"]),
        "masterofduality" => o!(needs: &["attacks", "abilities"], either: true, stats: &[Ap, Ad], wants: &["as", "haste", "on_hit"]),
        "mysticpunch" => o!(needs: &["attacks"], stats: &[Haste], wants: &["as", "on_hit"]),
        "tapdancer" => o!(needs: &["attacks"], stats: &[As], wants: &["on_hit", "as", "ms"]),
        "dualwield" => o!(needs: &["attacks"], wants: &["on_hit", "as"]),
        "doubletap" => o!(needs: &["attacks", "crit"], wants: &["on_hit", "crit"]),
        "fanthehammer" => o!(needs: &["attacks", "ranged"], effects: &["damage"], wants: &["on_hit"]),
        "typhoon" | "twicethrice" => o!(wants: &["on_hit", "as"]),
        "firebrand" => o!(wants: &["as", "on_hit", "dot"]),
        "lightningstrikes" => o!(wants: &["as", "on_hit"]),
        "etherealweapon" => o!(needs: &["abilities"], effects: &["damage"], wants: &["on_hit"]),
        "infernalconduit" => o!(needs: &["abilities", "spell_damage"], stats: &[Haste], effects: &["damage"], wants: &["dot", "haste"]),
        "slowcooker" => o!(needs: &["melee_hp"], effects: &["damage"], stats: &[], wants: &["hp", "dot"]),
        "heavyhitter" => o!(needs: &["attacks", "melee_hp"], effects: &["damage"], stats: &[], wants: &["hp", "as"]),
        "mindtomatter" => o!(needs: &["mana"], stats: &[Hp], wants: &["mana"]),
        "overflow" => o!(needs: &["mana"], effects: &["damage"], stats: &[], wants: &["mana"]),
        "apexinventor" => o!(needs: &[], stats: &[Haste], wants: &["stasis"]),
        "spellwake" => o!(needs: &["abilities"], effects: &["damage"], wants: &["haste"]),
        "magicmissile" => o!(needs: &["abilities"], effects: &["damage"], wants: &["haste"], counters: &["tankHp"]),
        "phenomenalevil" => o!(needs: &["abilities"], stats: &[Ap], wants: &["haste"]),
        "adapt" => o!(needs: &[], stats: &[Ap], effects: &[], wants: &["ap"]),
        "escapade" | "bluntforce" => o!(needs: &[], stats: &[Ad], effects: &[], wants: &["ad"]),
        "witchfulthinking" => o!(needs: &[], stats: &[Ap], effects: &[], wants: &["ap"]),
        "deft" => o!(needs: &["attacks"], stats: &[As], wants: &["on_hit"]),
        "withhaste" => o!(needs: &[], stats: &[Ms], wants: &["haste"]),
        "tankitorleaveit" => o!(needs: &[], stats: &[Crit], effects: &["survive"], wants: &["crit"]),
        "slowandsteady" => o!(needs: &["attacks"], stats: &[Ad], effects: &[], wants: &["ad", "crit"]),
        "symphonyofwar" => o!(needs: &["attacks"], stats: &[As], effects: &["damage", "sustain"], wants: &["as", "on_hit"]),
        "cerberus" => o!(needs: &["attacks"], stats: &[As], effects: &["damage"], wants: &["as", "on_hit"]),
        "goliath" => o!(needs: &["melee_hp"], stats: &[Hp, Ad, Ap], effects: &[], wants: &["hp"], counters: &[]),
        "celestialbody" => o!(needs: &["melee_hp"], stats: &[Hp], effects: &["survive"], wants: &["armor", "mr"], counters: &["burst"]),
        "tankengine" => o!(needs: &["melee_hp"], stats: &[Hp], effects: &["survive"], wants: &["armor", "mr"], counters: &[]),
        "giantslayer" => o!(needs: &[], stats: &[Ms], effects: &["damage"], wants: &[], counters: &["tankHp"]),
        "drawyoursword" => o!(needs: &["ranged", "attacks"], stats: &[Ad, As, Hp, Omnivamp], effects: &[], wants: &["ad", "as"]),
        "courageofthecolossus" => o!(needs: &["immobilize"], stats: &[], effects: &["survive"], wants: &["hp"], counters: &["burst"]),
        "soulsiphon" => o!(needs: &["crit"], stats: &[Crit], effects: &["sustain"], wants: &["crit"]),
        "scopedweapons" | "scopierweapons" | "scopiestweapons" => {
            o!(needs: &["attacks", "ranged"], stats: &[], effects: &["damage"], counters: &["hardCc"])
        }
        "holyfire" => o!(needs: &["ally_heal"], effects: &["damage"], stats: &[], wants: &["healPower", "dot"], counters: &["tankHp"]),
        "critncast" => o!(needs: &["crit", "abilities"], stats: &[Haste], wants: &["crit"]),
        "bigshot" => o!(needs: &["crit", "attacks"], stats: &[Ad, Crit], wants: &["crit", "as"]),
        "nomananoproblem" => o!(needs: &["mana", "abilities"], stats: &[Ap], wants: &["mana", "ap"]),
        "giftofthedrowned" => o!(needs: &[], stats: &[Lethality], wants: &["hp"], effects: &[]),
        "gash" => o!(needs: &["attacks"], stats: &[As], effects: &["damage"], wants: &["armor", "as"]),
        "puristcaster" => o!(needs: &["abilities"], stats: &[Haste], effects: &[], wants: &[]),
        "bloodrazor" => o!(effects: &["damage"], counters: &["tankHp"]),
        "numbtopain" => o!(needs: &[], stats: &[], effects: &["survive"], counters: &["burst"]),
        "upgradesheen" => o!(wants: &["spellblade"], effects: &["damage", "sustain"], stats: &[], needs: &[]),
        "grievousvenom" => o!(needs: &[], stats: &[], effects: &[], counters: &["healing", "shielding"]),
        "toothfairy" => o!(needs: &[], stats: &[Lethality, MagicPen], effects: &["damage"], counters: &["fragile"]),
        "erosion" => o!(needs: &[], stats: &[], effects: &["damage"], counters: &["resist"]),
        "threadtheneedle" => o!(needs: &[], stats: &[ArmorPen, MagicPen], effects: &[], wants: &[], counters: &["resist"]),
        _ => None,
    }
}

fn item_links(name: &str) -> &'static [i64] {
    match name {
        "collector" => &[6676],
        "cutlass" => &[4004],
        "hubris" => &[6697],
        "infinityedge" => &[3031],
        "immolate" => &[6664, 3068],
        "zhonyas" => &[3157],
        "deathsdance" => &[6333],
        "mikaelsblessing" => &[3222],
        "ravenoushydra" => &[3074],
        "stormsurge" => &[4646],
        "sunderedsky" => &[6610],
        "swordofblossomingdawn" => &[4011],
        "thornmail" => &[3075],
        "sheen" => &[3078, 3100, 6662, 2510, 3508],
        _ => &[],
    }
}

fn normalize(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        .collect()
}

fn linked_items(name: &str, text: &str) -> Vec<i64> {
    static HEARTSTEEL: LazyLock<Regex> = LazyLock::new(|| regex("heartsteel"));
    if let Some(upgrade) = name.strip_prefix("upgrade").filter(|u| !u.is_empty()) {
        return item_links(upgrade).to_vec();
    }
    if hit(&HEARTSTEEL, text) || name.contains("heartsteel") {
        return vec![3084];
    }
    if name.contains("woogletswitchcap") {
        return vec![3089, 3157];
    }
    if name.contains("threesacredtreasures") {
        return vec![3031, 4015, 3146];
    }
    match name {
        "ultrahydra" => vec![3074, 6698, 3748],
        "dontstopcleavin" => vec![3071],
        "trueeternity" => vec![6657],
        _ => vec![],
    }
}

fn matches<T: Copy>(rules: &[(T, Regex)], text: &str) -> Vec<T> {
    rules.iter().filter(|(_, re)| hit(re, text)).map(|(key, _)| *key).collect()
}

fn compute_profile(name_en: &str, text: &str) -> AugmentProfile {
    static ADAPTIVE: LazyLock<Regex> = LazyLock::new(|| regex("adaptive force"));
    static ON_HIT: LazyLock<Regex> = LazyLock::new(|| regex("on-hit"));
    static MAX_HEALTH: LazyLock<Regex> = LazyLock::new(|| regex("your max health|based on your (max|bonus) health"));

    let name = normalize(name_en);
    let over = override_for(&name);
    let item_ids = linked_items(&name, text);
    let demands = OWN_EFFECTS.replace_all(text, " ");
    let needs = matches(&NEED_RULES, &demands);
    let either = !hit(&IN_SEQUENCE, text)
        && ALTERNATIVES
            .iter()
            .any(|pair| needs.len() == 2 && pair.iter().all(|n| needs.contains(n)));
    let mut profile = AugmentProfile {
        known: !text.is_empty() || over.is_some() || !item_ids.is_empty(),
        needs,
        either,
        stats: matches(&STAT_RULES, text),
        effects: matches(&EFFECT_RULES, text),
        wants: vec![],
        counters: matches(&COUNTER_RULES, text),
        item_ids,
    };
    let mut fixed_wants = false;
    if let Some(o) = over {
        if let Some(needs) = o.needs {
            profile.needs = needs.to_vec();
            profile.either = false;
        }
        if let Some(either) = o.either {
            profile.either = either;
        }
        if let Some(stats) = o.stats {
            profile.stats = stats.to_vec();
        }
        if let Some(effects) = o.effects {
            profile.effects = effects.to_vec();
        }
        if let Some(wants) = o.wants {
            profile.wants = wants.to_vec();
            fixed_wants = true;
        }
        if let Some(counters) = o.counters {
            profile.counters = counters.to_vec();
        }
    }
    if hit(&ADAPTIVE, text) {
        profile.wants.push("adaptive");
        profile.stats = crate::js::unique(profile.stats.iter().copied().chain([StatKey::Ad, StatKey::Ap]));
    }
    if !fixed_wants {
        if hit(&ON_HIT, text) {
            profile.wants.extend(["on_hit", "as"]);
        }
        if profile.needs.contains(&"crit") {
            profile.wants.push("crit");
        }
        if profile.needs.contains(&"dot") {
            profile.wants.push("dot");
        }
        if profile.needs.contains(&"ally_heal") {
            profile.wants.push("healPower");
        }
        if hit(&MAX_HEALTH, text) {
            profile.wants.push("hp");
        }
    }
    profile
}

/// Profil yalnızca İngilizce ada ve metne bağlıdır; önbellek anahtarı bu ikisidir.
type ProfileCache = Mutex<HashMap<(String, String), Arc<AugmentProfile>>>;

/// Sonuç önbelleğe alınır; aynı kart için tekrar çağırmak ucuzdur.
pub fn augment_profile(entry: &AugmentCatalogEntry) -> std::sync::Arc<AugmentProfile> {
    static CACHE: LazyLock<ProfileCache> = LazyLock::new(Default::default);
    let key = (entry.name_en.clone(), entry.desc_en.clone().unwrap_or_default());
    if let Some(hit) = CACHE.lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
        return hit.clone();
    }
    let profile = Arc::new(compute_profile(&key.0, &key.1));
    CACHE.lock().unwrap_or_else(|e| e.into_inner()).insert(key, profile.clone());
    profile
}

// ------------------------------------------------- Arena nitelik kristalleri
type Shard = (&'static str, &'static str, &'static str, &'static [StatKey]);

const SHARDS: [Shard; 19] = {
    use StatKey::*;
    [
        ("AttackDamage", "Saldırı Gücü Kristali", "Attack Damage Shard", &[Ad]),
        ("AbilityPower", "Yetenek Gücü Kristali", "Ability Power Shard", &[Ap]),
        ("AttackSpeed", "Saldırı Hızı Kristali", "Attack Speed Shard", &[As]),
        ("AbilityHaste", "Yetenek Hızı Kristali", "Ability Haste Shard", &[Haste]),
        ("Crit", "Kritik Vuruş Kristali", "Critical Strike Shard", &[Crit]),
        ("CritDamage", "Kritik Vuruş Hasarı Kristali", "Critical Damage Shard", &[Crit]),
        ("ArmorPen", "Zırh Delme Kristali", "Armor Penetration Shard", &[ArmorPen]),
        ("Lethality", "Zırh Deşme Kristali", "Lethality Shard", &[Lethality]),
        ("MagicPen", "Büyü Nüfuzu Kristali", "Magic Penetration Shard", &[MagicPen]),
        ("Health", "Can Kristali", "Health Shard", &[Hp]),
        ("Armor", "Zırh Kristali", "Armor Shard", &[Armor]),
        ("MagicResist", "Büyü Direnci Kristali", "Magic Resist Shard", &[Mr]),
        ("Resists", "Kırılmaz Kristal", "Unbreakable Shard", &[Armor, Mr]),
        ("HasteSpeed", "Atiklik Kristali", "Swiftness Shard", &[As, Haste]),
        ("Power", "Kudret Kristali", "Power Shard", &[Ad, Ap]),
        ("Omnivamp", "Mutlak Sömürü Kristali", "Omnivamp Shard", &[Omnivamp]),
        (
            "HealShield",
            "İyileştirme ve Kalkan Gücü Kristali",
            "Heal and Shield Power Shard",
            &[HealPower],
        ),
        ("Tenacity", "Sıvışma Kristali", "Tenacity Shard", &[Tenacity]),
        ("MoveSpeed", "Hareket Hızı Kristali", "Move Speed Shard", &[Ms]),
    ]
};

const SHARD_BASE_ID: i64 = 900001;

fn shard_entries() -> impl Iterator<Item = AugmentCatalogEntry> {
    SHARDS
        .iter()
        .enumerate()
        .map(|(i, (key, name_tr, name_en, _))| AugmentCatalogEntry {
            id: SHARD_BASE_ID + i as i64,
            api_name: format!("StatShard_{key}"),
            name_tr: (*name_tr).into(),
            name_en: (*name_en).into(),
            desc_tr: "Arena nitelik örsü seçeneği.".into(),
            tier: "Silver".into(),
            kind: Some(CardKind::StatAnvil),
            mode: Some("arena".into()),
            ..Default::default()
        })
}

pub fn shard_stats(id: i64) -> Option<&'static RawStats> {
    static STATS: LazyLock<Vec<RawStats>> = LazyLock::new(|| {
        SHARDS
            .iter()
            .map(|(_, _, _, keys)| RawStats::of(&keys.iter().map(|k| (*k, 1.0)).collect::<Vec<_>>()))
            .collect()
    });
    usize::try_from(id.checked_sub(SHARD_BASE_ID)?).ok().and_then(|i| STATS.get(i))
}

// ------------------------------------------- Arena örslerinden çıkan eşyalar
fn item_card(item: &CatalogItem) -> AugmentCatalogEntry {
    let prismatic = item.kind == ItemKind::Prismatic;
    AugmentCatalogEntry {
        id: item.id,
        api_name: format!("Item_{}", item.id),
        name_tr: item.name_tr.clone(),
        name_en: item.name_en.clone(),
        desc_tr: item.desc_tr.clone(),
        tier: if prismatic { "Prismatic" } else { "Gold" }.into(),
        kind: Some(if prismatic {
            CardKind::PrismaticAnvil
        } else {
            CardKind::LegendaryAnvil
        }),
        mode: Some("arena".into()),
        item_id: Some(item.id),
        ..Default::default()
    }
}

static CATALOG: LazyLock<Vec<AugmentCatalogEntry>> = LazyLock::new(|| {
    let raw: Versioned<AugmentCatalogEntry> = parse(include_str!("../../data/augments.json"));
    let mut out = raw.rows;
    for entry in &mut out {
        entry.kind = Some(CardKind::Augment);
        entry.icon_url = String::new();
    }
    out.extend(
        all_items()
            .iter()
            .filter(|i| i.modes.iter().any(|m| m == "arena") && matches!(i.kind, ItemKind::Prismatic | ItemKind::Legendary))
            .map(item_card),
    );
    out.extend(shard_entries());
    out
});

pub fn augment_catalog() -> &'static [AugmentCatalogEntry] {
    &CATALOG
}

pub fn card_item(entry: &AugmentCatalogEntry) -> Option<Item> {
    entry.item_id.filter(|id| *id != 0).and_then(find_item)
}

/// Uygulama açılışında çekilen güncel listeden, pakette olmayan yeni eklentileri ekler.
pub fn merge_remote_catalog(remote: &[AugmentCatalogEntry]) -> Vec<AugmentCatalogEntry> {
    let known: HashSet<i64> = augment_catalog().iter().map(|a| a.id).collect();
    let fresh = remote
        .iter()
        .filter(|r| !known.contains(&r.id) && !r.name_tr.is_empty())
        .map(|r| AugmentCatalogEntry {
            kind: Some(CardKind::Augment),
            mode: Some(if r.id < 1000 { "arena" } else { "aram" }.into()),
            ..r.clone()
        });
    augment_catalog().iter().cloned().chain(fresh).collect()
}

/// Aynı ada sahip Arena/Şamata kayıtları karışmasın diye katalog moda göre süzülür.
pub fn catalog_for_mode(catalog: &[AugmentCatalogEntry], mode: GameMode) -> Vec<AugmentCatalogEntry> {
    static MAYHEM_SLOTS: LazyLock<HashMap<String, Option<String>>> = LazyLock::new(|| parse(include_str!("../../data/v5-slots.json")));
    let without = |other: &str| catalog.iter().filter(|a| a.mode.as_deref() != Some(other)).cloned().collect();
    match mode {
        GameMode::Arena => without("aram"),
        GameMode::AramMayhem => catalog
            .iter()
            .filter(|a| a.mode.as_deref() != Some("arena"))
            .filter_map(|a| {
                let slot = MAYHEM_SLOTS.get(&a.id.to_string())?;
                Some(AugmentCatalogEntry {
                    spell_bound: slot.clone(),
                    ..a.clone()
                })
            })
            .collect(),
        GameMode::Aram => without("arena"),
        _ => catalog.to_vec(),
    }
}
