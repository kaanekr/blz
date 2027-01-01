use crate::types::GameMode;
use indexmap::IndexMap;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::HashMap;
use std::ops::{Index, IndexMut};
use std::sync::LazyLock;

macro_rules! stat_keys {
    ($($name:ident => $text:literal, $gold:literal;)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum StatKey { $(#[serde(rename = $text)] $name),* }
        pub const STAT_KEYS: [StatKey; 18] = [$(StatKey::$name),*];
        impl StatKey {
            pub fn as_str(self) -> &'static str { match self { $(Self::$name => $text),* } }
            pub fn parse(text: &str) -> Option<Self> { match text { $($text => Some(Self::$name),)* _ => None } }
            /// Bir birim niteliğin yaklaşık altın değeri; farklı nitelikleri kıyaslamak için.
            pub fn gold(self) -> f64 { match self { $(Self::$name => $gold),* } }
        }
    };
}
stat_keys! {
    Ad => "ad", 35.0;
    Ap => "ap", 20.0;
    As => "as", 25.0;
    Crit => "crit", 40.0;
    Haste => "haste", 45.0;
    Lethality => "lethality", 40.0;
    ArmorPen => "armorPen", 45.0;
    MagicPen => "magicPen", 45.0;
    MagicPenPct => "magicPenPct", 35.0;
    Lifesteal => "lifesteal", 50.0;
    Omnivamp => "omnivamp", 55.0;
    HealPower => "healPower", 60.0;
    Mr => "mr", 20.0;
    Armor => "armor", 20.0;
    Hp => "hp", 2.67;
    Mana => "mana", 1.0;
    Ms => "ms", 60.0;
    Tenacity => "tenacity", 25.0;
}

/// Her nitelik için bir sayı (`Record<StatKey, number>`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct StatMap([f64; 18]);

impl StatMap {
    pub fn of(pairs: &[(StatKey, f64)]) -> Self {
        let mut out = Self::default();
        for (key, value) in pairs {
            out[*key] = *value;
        }
        out
    }
    pub fn iter(&self) -> impl Iterator<Item = (StatKey, f64)> + '_ {
        STAT_KEYS.iter().map(|k| (*k, self[*k]))
    }
}
impl Index<StatKey> for StatMap {
    type Output = f64;
    fn index(&self, key: StatKey) -> &f64 {
        &self.0[key as usize]
    }
}
impl IndexMut<StatKey> for StatMap {
    fn index_mut(&mut self, key: StatKey) -> &mut f64 {
        &mut self.0[key as usize]
    }
}
impl Serialize for StatMap {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_map(self.iter().map(|(k, v)| (k.as_str(), v)))
    }
}

/// Eşyanın yazılı nitelikleri, kaynak sırasıyla. `adaptive` bir `StatKey` değildir.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RawStats(pub IndexMap<String, f64>);

impl RawStats {
    pub fn of(pairs: &[(StatKey, f64)]) -> Self {
        Self(pairs.iter().map(|(k, v)| (k.as_str().to_string(), *v)).collect())
    }
    pub fn get(&self, key: StatKey) -> Option<f64> {
        self.0.get(key.as_str()).copied()
    }
    /// Nitelik yoksa 0.
    pub fn val(&self, key: StatKey) -> f64 {
        self.get(key).unwrap_or(0.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ItemKind {
    Legendary,
    Prismatic,
    Boots,
    Component,
    Other,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogItem {
    pub id: i64,
    /// Arena (22xxxx) ve Şamata (12xxxx) sürümlerini tek eşyada birleştiren ID.
    pub base_id: i64,
    pub name_tr: String,
    pub name_en: String,
    pub desc_tr: String,
    pub cost: f64,
    pub kind: ItemKind,
    pub modes: Vec<String>,
    pub from: Vec<i64>,
    pub stats: RawStats,
    pub passives: Vec<String>,
    /// Aynı gruptan yalnızca bir eşya alınabilir / işe yarar.
    pub groups: Vec<String>,
}

impl CatalogItem {
    pub fn has_passive(&self, key: &str) -> bool {
        self.passives.iter().any(|p| p == key)
    }
}

/// Katalogdaki eşyalar süreç boyunca yaşar; her yerde bu başvuru taşınır.
pub type Item = &'static CatalogItem;

#[derive(Deserialize)]
pub(crate) struct Versioned<T> {
    #[serde(default)]
    pub version: String,
    pub rows: Vec<T>,
}

pub(crate) fn parse<T: DeserializeOwned>(text: &str) -> T {
    serde_json::from_str(text).expect("paketlenmiş oyun verisi bozuk")
}

static RAW: LazyLock<Versioned<CatalogItem>> = LazyLock::new(|| {
    let mut raw: Versioned<CatalogItem> = parse(include_str!("../../data/items.json"));
    for item in &mut raw.rows {
        // Üretilen verideki harita etiketi mağazadan kaldırılan eşyalarda kalabiliyor: Fırsat / Opportunity.
        if item.base_id == 6701 {
            item.modes.retain(|m| m != "aram");
        }
    }
    raw
});

pub fn game_data_version() -> &'static str {
    &RAW.version
}

pub fn all_items() -> &'static [CatalogItem] {
    &RAW.rows
}

static BY_ID: LazyLock<HashMap<i64, Item>> = LazyLock::new(|| all_items().iter().map(|i| (i.id, i)).collect());

pub fn find_item(id: i64) -> Option<Item> {
    BY_ID
        .get(&id)
        .or_else(|| BY_ID.get(&if id >= 100_000 { id % 10_000 } else { id }))
        .copied()
}

static POOLS: LazyLock<[Vec<Item>; 3]> = LazyLock::new(|| ["arena", "aram", "classic"].map(build_pool));

fn build_pool(key: &str) -> Vec<Item> {
    let mut by_base: IndexMap<i64, Item> = IndexMap::new();
    for item in all_items() {
        if !item.modes.iter().any(|m| m == key) || !matches!(item.kind, ItemKind::Legendary | ItemKind::Boots) {
            continue;
        }
        // Aynı eşyanın iki sürümü listelenmişse ARAM/klasikte standart ID kullanılır.
        match by_base.get(&item.base_id) {
            Some(known) if key == "arena" || item.id >= known.id => {}
            _ => {
                by_base.insert(item.base_id, item);
            }
        }
    }
    by_base.into_values().collect()
}

/// Verilen modun mağazasında satılan tamamlanmış eşyalar ve çizmeler.
pub fn shop_pool(mode: GameMode) -> &'static [Item] {
    &POOLS[match mode {
        GameMode::Arena => 0,
        GameMode::Aram | GameMode::AramMayhem => 1,
        _ => 2,
    }]
}

pub fn can_recommend_item(id: i64, mode: GameMode) -> bool {
    shop_pool(mode).iter().any(|i| i.id == id)
}
