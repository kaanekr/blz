//! Komutların ortak parçaları: seçenekler, dosyalar, JS ile aynı JSON yazımı ve senaryo üreteci.
use blz_core::data::champions::ChampionMeta;
use blz_core::data::items::{find_item, Item, StatKey};
use blz_core::types::{LiveItem, LivePlayer};
use serde_json::{Map, Value};
use std::error::Error;
use std::path::{Path, PathBuf};

pub type Outcome<T = ()> = Result<T, Box<dyn Error + Send + Sync>>;

macro_rules! ensure {
    ($cond:expr, $($msg:tt)+) => {
        // NaN içeren karşılaştırmalar da başarısız sayılır.
        if $cond {
        } else {
            return Err(format!($($msg)+).into());
        }
    };
}
pub(crate) use ensure;

pub struct Args(Vec<String>);

impl Args {
    pub fn new(args: Vec<String>) -> Self {
        Self(args)
    }
    pub fn flag(&self, name: &str) -> bool {
        self.0.iter().any(|a| a == name)
    }
    /// `--ad değer` biçimindeki bütün değerler.
    pub fn values(&self, name: &str) -> Vec<&str> {
        self.0.windows(2).filter(|w| w[0] == name).map(|w| w[1].as_str()).collect()
    }
    pub fn value(&self, name: &str) -> Option<&str> {
        self.values(name).first().copied()
    }
    /// İlk seçeneksiz bağımsız değişken.
    pub fn positional(&self) -> Option<&str> {
        let mut args = self.0.iter();
        while let Some(arg) = args.next() {
            if arg == "--root" {
                args.next();
            } else if !arg.starts_with("--") {
                return Some(arg);
            }
        }
        None
    }
    /// Depo kökü: `--root` ya da derlendiği kaynak ağacı.
    pub fn root(&self) -> PathBuf {
        self.value("--root")
            .map_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."), PathBuf::from)
    }
    pub fn data(&self, name: &str) -> PathBuf {
        self.root().join("crates/blz-core/data").join(name)
    }
    /// Git dışında tutulan kayıt klasörü.
    pub fn audit_dir(&self) -> Outcome<PathBuf> {
        let dir = self.root().join(".blz-audit");
        std::fs::create_dir_all(&dir)?;
        Ok(dir)
    }
}

pub fn read_text(path: &Path) -> Outcome<String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()).into())
}

pub fn read_json(path: &Path) -> Outcome<Value> {
    serde_json::from_str(&read_text(path)?).map_err(|e| format!("{}: {e}", path.display()).into())
}

pub fn write_text(path: &Path, text: &str) -> Outcome {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()).into())
}

/// JS sayısı: tam değerler ".0" olmadan, sonlu olmayanlar null yazılır.
pub fn jnum(v: f64) -> Value {
    if v.fract() == 0.0 && v.abs() < 9_007_199_254_740_992.0 {
        Value::from(v as i64)
    } else {
        Value::from(v)
    }
}

fn index_key(key: &str) -> Option<u32> {
    let n: u32 = key.parse().ok()?;
    (n != u32::MAX && n.to_string() == key).then_some(n)
}

/// `JSON.parse` + `JSON.stringify` ile aynı sonucu verecek biçim: tamsayı anahtarlar önce ve artan
/// sırada, sayılar JS yazımıyla.
pub fn js_value(value: Value) -> Value {
    match value {
        Value::Number(n) if n.is_f64() => jnum(n.as_f64().unwrap_or(f64::NAN)),
        Value::Array(list) => Value::Array(list.into_iter().map(js_value).collect()),
        Value::Object(map) => {
            let (mut numeric, mut named) = (Vec::new(), Vec::new());
            for (key, value) in map {
                match index_key(&key) {
                    Some(n) => numeric.push((n, key, js_value(value))),
                    None => named.push((key, js_value(value))),
                }
            }
            numeric.sort_by_key(|(n, _, _)| *n);
            Value::Object(numeric.into_iter().map(|(_, k, v)| (k, v)).chain(named).collect::<Map<_, _>>())
        }
        other => other,
    }
}

pub fn stringify(value: Value) -> String {
    js_value(value).to_string()
}

pub fn pretty(value: Value) -> String {
    format!("{:#}", js_value(value))
}

/// Önceki betiklerin doğrusal eşlik üreteci (u32 taşmalı).
pub struct Lcg(pub u32);

impl Lcg {
    pub fn step(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.0
    }
    /// `floor(seed / 2^32 * n)`
    pub fn below(&mut self, n: usize) -> usize {
        ((f64::from(self.step()) / 4_294_967_296.0) * n as f64).floor() as usize
    }
    /// Havuzdan tekrarsız `n` eleman.
    pub fn sample<T: Clone>(&mut self, pool: &[T], n: usize) -> Vec<T> {
        assert!(n <= pool.len(), "pool");
        let mut left = pool.to_vec();
        (0..n)
            .map(|_| {
                let at = self.below(left.len());
                left.remove(at)
            })
            .collect()
    }
}

/// Senaryolarda şampiyon rolüne göre alınan dört eşya.
pub fn gear(c: &ChampionMeta) -> [i64; 4] {
    match c.role.as_str() {
        "tank" => [3084, 3075, 3065, 3143],
        "mage" => [6655, 4646, 3089, 3135],
        "enchanter" => [6617, 3107, 3504, 6616],
        "marksman" => [3032, 3031, 3036, 3072],
        "assassin" => [6698, 6676, 6694, 3814],
        "bruiser" => [3071, 3053, 6333, 2501],
        _ => [3153, 3124, 3091, 3072],
    }
}

pub fn item(id: i64) -> Item {
    find_item(id).unwrap_or_else(|| panic!("katalogda olmayan eşya: {id}"))
}

pub fn uses_mana_stat(id: i64) -> bool {
    item(id).stats.val(StatKey::Mana) != 0.0
}

pub fn live_item(id: i64) -> LiveItem {
    LiveItem {
        item_id: id,
        count: 1,
        ..LiveItem::default()
    }
}

/// `index` 0 oyuncunun kendisi, 1-5 rakipler, kalanı takım arkadaşları.
pub fn scenario_player(c: &ChampionMeta, index: usize, level: usize) -> LivePlayer {
    LivePlayer {
        champion_name: c.name.clone(),
        raw_champion_name: c.key.clone(),
        team: if index > 0 && index <= 5 { "CHAOS" } else { "ORDER" }.into(),
        is_active_player: index == 0,
        riot_id: index.to_string(),
        level: level as f64,
        ..LivePlayer::default()
    }
}

pub fn join<T: ToString>(list: impl IntoIterator<Item = T>) -> String {
    list.into_iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",")
}

pub fn sorted_join(ids: &[i64]) -> String {
    let mut ids = ids.to_vec();
    ids.sort_unstable();
    join(ids)
}
