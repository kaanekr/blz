use super::items::{parse, Versioned};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DamageClass {
    #[serde(rename = "AD")]
    Ad,
    #[serde(rename = "AP")]
    Ap,
    Hybrid,
    Tank,
}

/// Rakipken verdiği hasarın türü (tanklar için de gerçek hasar türü).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Deals {
    #[serde(rename = "AD")]
    Ad,
    #[serde(rename = "AP")]
    Ap,
    Mixed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChampRole {
    Marksman,
    Mage,
    Assassin,
    Bruiser,
    Tank,
    Enchanter,
    Skirmisher,
}

impl ChampRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Marksman => "marksman",
            Self::Mage => "mage",
            Self::Assassin => "assassin",
            Self::Bruiser => "bruiser",
            Self::Tank => "tank",
            Self::Enchanter => "enchanter",
            Self::Skirmisher => "skirmisher",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampionMeta {
    pub id: i64,
    pub key: String,
    pub name: String,
    pub damage: DamageClass,
    pub deals: Deals,
    pub role: ChampRole,
    pub traits: Vec<String>,
    pub ranged: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack_range: Option<f64>,
    pub uses_mana: bool,
    /// Elle doğrulanmış profil mi, yoksa Riot etiketlerinden çıkarım mı?
    pub curated: bool,
}

impl ChampionMeta {
    pub fn has(&self, tag: &str) -> bool {
        self.traits.iter().any(|t| t == tag)
    }
}

// anahtar:hasar:rol:özellikler — hasar AD | AP | HY (karma) | TA / TP (tank, fiziksel / büyü hasarı)
const PROFILE_TABLE: &str = "
aatrox:AD:br:hqcHd ahri:AP:mg:bdcqh akali:AP:as:bdi akshan:AD:mm:kodia alistar:TP:tk:chHAd ambessa:AD:br:dqcsh
amumu:TP:tk:cHTtd anivia:AP:mg:cbtm annie:AP:mg:bcsu aphelios:AD:mm:kahc ashe:AD:mm:kapc aurelionsol:AP:mg:tTpnd
aurora:AP:mg:bdcq azir:AP:mg:aoudcs bard:AP:en:chAnp belveth:AD:sk:oadncT blitzcrank:TP:tk:cs brand:AP:mg:tTbqc
braum:TP:tk:csAH briar:AD:br:hacd caitlyn:AD:mm:kpbc camille:AD:sk:dSscTh cassiopeia:AP:mg:tTcqh chogath:TP:tk:HcnTh
corki:AD:mm:Spdb darius:AD:br:htHc diana:AP:as:bdscoa draven:AD:mm:kbhn drmundo:TA:tk:hHT ekko:AP:as:bdchs
elise:AP:as:bcdTh evelynn:AP:as:bicTd ezreal:AD:mm:pSdqo fiddlesticks:AP:mg:chtb fiora:AD:sk:dhTS fizz:AP:as:bdoc
galio:AP:tk:csdH gangplank:AD:sk:kbShq garen:AD:br:Hkbs gnar:AD:br:cTodaH gragas:AP:tk:cbhd graves:AD:mm:kbd
gwen:AP:sk:oaTdhq hecarim:AD:br:hdcSq heimerdinger:AP:mg:upcq hwei:AP:mg:pbtcqs illaoi:AD:br:hHu irelia:AD:sk:oahdcS
ivern:AP:en:sAcu janna:AP:en:sAhc jarvaniv:AD:br:cdsb jax:HY:sk:oadcS jayce:AD:as:pbqd jhin:AD:mm:kbpc
jinx:AD:mm:kapc kaisa:HY:mm:oabdp kalista:AD:mm:oadT karma:AP:en:sApqc karthus:AP:mg:tpqm kassadin:AP:as:bdms
katarina:HY:as:bdoh kayle:HY:mm:oaThA kayn:AD:as:bdqch kennen:AP:mg:bcdo khazix:AD:as:bdi kindred:AD:mm:oadnT
kled:AD:br:dcHT kogmaw:HY:mm:oaTp ksante:TA:tk:cdHsT leblanc:AP:as:bdc leesin:AD:br:dbshc leona:TP:tk:cHd
lillia:AP:br:tTchq lissandra:AP:mg:bcdh locke:AD:as:bd lucian:AD:mm:kdbS lulu:AP:en:sAca lux:AP:mg:bpscA
malphite:TP:tk:csbd malzahar:AP:mg:tcuT maokai:TP:tk:chHTd masteryi:AD:sk:oadh mel:AP:mg:pbcqs milio:AP:en:sAhc
missfortune:AD:mm:kbp monkeyking:AD:br:dcikb mordekaiser:AP:br:sHtTh morgana:AP:en:csthA naafiri:AD:as:bdu nami:AP:en:hAcp
nasus:AD:br:hnSHq nautilus:TP:tk:csHd neeko:AP:mg:bci nidalee:AP:as:pbdhA nilah:AD:sk:kdhac nocturne:AD:as:bdaco
nunu:TP:tk:chHnd olaf:AD:br:haTq orianna:AP:mg:bscqA ornn:TP:tk:cHTds pantheon:AD:as:bcd poppy:TA:tk:cdsT
pyke:AD:as:bdcih qiyana:AD:as:bdci quinn:AD:mm:kbda rakan:AP:en:cdAhs rammus:TP:tk:cH reksai:AD:br:dcbhT
rell:TP:tk:cdsH renata:AP:en:sAcp renekton:AD:br:hcdb rengar:AD:as:bdikhc riven:AD:br:dbcqs rumble:AP:br:tTcs
ryze:AP:mg:mqcsT samira:AD:mm:kdhb sejuani:TP:tk:cdHT senna:AD:mm:khAsnpc seraphine:AP:en:sAhcp sett:AD:br:sHcT
shaco:HY:as:biduc shen:TP:tk:sAcdH shyvana:HY:br:odtTa singed:AP:br:tcHm sion:TA:tk:csHTn sivir:AD:mm:kaqs
skarner:TA:tk:csHT smolder:AD:mm:nktTSd sona:AP:en:hAscp soraka:AP:en:hAcp swain:AP:mg:htHcn sylas:AP:sk:hbdcqs
syndra:AP:mg:bcqn tahmkench:TP:tk:shcHTd taliyah:AP:mg:pbcq talon:AD:as:bdi taric:TP:en:hAscH teemo:AP:mg:otaipu
thresh:TP:tk:csAnd tristana:AD:mm:kadb trundle:AD:br:hTcaS tryndamere:AD:sk:kahd twistedfate:AP:mg:bcoSa twitch:AD:mm:oakiT
udyr:HY:br:hscoTH urgot:AD:br:oTsctd varus:AD:mm:oaTpc vayne:AD:mm:oadTci veigar:AP:mg:bcnq velkoz:AP:mg:pTcbt
vex:AP:mg:bdcs vi:AD:br:csdTb viego:AD:sk:okahdci viktor:AP:mg:bpscq vladimir:AP:mg:hbHqd volibear:HY:br:hscoTaHd
warwick:HY:br:hocaTd xayah:AD:mm:kabc xerath:AP:mg:pbcm xinzhao:AD:br:dhcao yasuo:AD:sk:kadsc yone:AD:sk:kadscT
yorick:AD:br:uhHS yunara:AD:mm:kaod yuumi:AP:en:hAs zaahen:AD:br:hdcqH zac:TP:tk:hcHdT zed:AD:as:bdqu
zeri:AD:mm:kaods ziggs:AP:mg:pbdc zilean:AP:en:cAqp zoe:AP:mg:pbcd zyra:AP:mg:tpcu
";

fn role_code(code: &str) -> ChampRole {
    match code {
        "mm" => ChampRole::Marksman,
        "mg" => ChampRole::Mage,
        "as" => ChampRole::Assassin,
        "br" => ChampRole::Bruiser,
        "tk" => ChampRole::Tank,
        "en" => ChampRole::Enchanter,
        "sk" => ChampRole::Skirmisher,
        _ => unreachable!("bilinmeyen rol kodu {code}"),
    }
}

fn trait_code(code: char) -> &'static str {
    match code {
        'b' => "burst",
        'd' => "dash",
        'c' => "hard_cc",
        'h' => "healing",
        's' => "shielding",
        'A' => "ally_support",
        'H' => "hp_stacker",
        'k' => "crit",
        'o' => "on_hit",
        'a' => "attack_speed",
        'p' => "poke",
        't' => "dot",
        'T' => "anti_tank",
        'q' => "ability_haste",
        'm' => "mana_hungry",
        'i' => "stealth",
        'u' => "summons",
        'S' => "spellblade",
        'n' => "stacking",
        _ => unreachable!("bilinmeyen özellik kodu {code}"),
    }
}

struct Profile {
    damage: DamageClass,
    deals: Deals,
    role: ChampRole,
    traits: Vec<String>,
}

fn curated(row: &str) -> (&str, Profile) {
    let mut parts = row.split(':');
    let (key, damage, role, traits) = (
        parts.next().unwrap(),
        parts.next().unwrap(),
        parts.next().unwrap(),
        parts.next().unwrap(),
    );
    let (damage, deals) = match damage {
        "TA" => (DamageClass::Tank, Deals::Ad),
        "TP" => (DamageClass::Tank, Deals::Ap),
        "HY" => (DamageClass::Hybrid, Deals::Mixed),
        "AD" => (DamageClass::Ad, Deals::Ad),
        _ => (DamageClass::Ap, Deals::Ap),
    };
    (
        key,
        Profile {
            damage,
            deals,
            role: role_code(role),
            traits: traits.chars().map(|c| trait_code(c).to_string()).collect(),
        },
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawChampion {
    id: i64,
    key: String,
    name: String,
    tags: Vec<String>,
    attack: f64,
    magic: f64,
    range: f64,
    uses_mana: bool,
}

/// Tabloda olmayan (yeni çıkmış) şampiyon için Riot etiketlerinden temel profil.
fn infer_from_riot_tags(raw: &RawChampion) -> Profile {
    let role = match raw.tags.first().map(String::as_str) {
        Some("Marksman") => ChampRole::Marksman,
        Some("Mage") => ChampRole::Mage,
        Some("Assassin") => ChampRole::Assassin,
        Some("Tank") => ChampRole::Tank,
        Some("Support") => ChampRole::Enchanter,
        _ => ChampRole::Bruiser,
    };
    let ap = matches!(role, ChampRole::Mage | ChampRole::Enchanter) || raw.magic > raw.attack;
    let (class, deals) = if ap {
        (DamageClass::Ap, Deals::Ap)
    } else {
        (DamageClass::Ad, Deals::Ad)
    };
    Profile {
        damage: if role == ChampRole::Tank { DamageClass::Tank } else { class },
        deals,
        role,
        traits: if role == ChampRole::Assassin {
            vec!["burst".into()]
        } else {
            vec![]
        },
    }
}

pub fn normalize_key(name: &str) -> String {
    let lower = name.to_lowercase();
    let bare = lower.strip_prefix("game_character_displayname_").unwrap_or(&lower);
    bare.chars().filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit()).collect()
}

static CHAMPIONS: LazyLock<Vec<ChampionMeta>> = LazyLock::new(|| {
    let mut profiles: HashMap<&str, Profile> = PROFILE_TABLE.split_whitespace().map(curated).collect();
    let raw: Versioned<RawChampion> = parse(include_str!("../../data/champions.json"));
    raw.rows
        .into_iter()
        .map(|raw| {
            let known = profiles.remove(raw.key.as_str());
            let curated = known.is_some();
            let profile = known.unwrap_or_else(|| infer_from_riot_tags(&raw));
            ChampionMeta {
                id: raw.id,
                key: raw.key,
                name: raw.name,
                damage: profile.damage,
                deals: profile.deals,
                role: profile.role,
                traits: profile.traits,
                ranged: raw.range >= 300.0,
                attack_range: Some(raw.range),
                uses_mana: raw.uses_mana,
                curated,
            }
        })
        .collect()
});

pub fn champions() -> &'static [ChampionMeta] {
    &CHAMPIONS
}

static BY_KEY: LazyLock<HashMap<String, &'static ChampionMeta>> = LazyLock::new(|| {
    let mut map = HashMap::new();
    for champ in champions() {
        map.insert(champ.key.clone(), champ);
        map.insert(normalize_key(&champ.name), champ);
    }
    map
});

pub fn champion_by_id(id: i64) -> Option<&'static ChampionMeta> {
    champions().iter().find(|c| c.id == id)
}

/// Oyun dili Türkçe olabileceği için ham (rawChampionName) ad önce denenir.
pub fn lookup_champion(names: &[&str]) -> ChampionMeta {
    for name in names.iter().filter(|n| !n.is_empty()) {
        if let Some(hit) = BY_KEY.get(&normalize_key(name)) {
            return (*hit).clone();
        }
    }
    ChampionMeta {
        id: 0,
        key: "unknown".into(),
        name: names.iter().find(|n| !n.is_empty()).unwrap_or(&"Bilinmeyen").to_string(),
        damage: DamageClass::Hybrid,
        deals: Deals::Mixed,
        role: ChampRole::Skirmisher,
        traits: vec![],
        ranged: false,
        attack_range: None,
        uses_mana: true,
        curated: false,
    }
}
