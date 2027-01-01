use crate::data::augments::augment_catalog;
use crate::data::champions::{champion_by_id, ChampRole, ChampionMeta};
use crate::data::items::{find_item, shop_pool, ItemKind};
use crate::data::opgg::Effect;
use crate::js::{clamp, unique};
use crate::types::{CardKind, GameMode};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MatchRow {
    pub champion: i64,
    /// 0 (kayıp / sonuncu) - 1 (galibiyet / birinci).
    pub result: f64,
    pub augments: Vec<i64>,
    pub items: Vec<i64>,
    /// Takip edilen oyuncunun kimliği; diğer oyuncular kimliksiz saklanır.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MatchRecord {
    pub id: i64,
    pub at: f64,
    pub patch: String,
    pub mode: GameMode,
    pub rows: Vec<MatchRow>,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Tally {
    pub picks: f64,
    pub result: f64,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LearnedModel {
    pub matches: i64,
    pub friend_rows: i64,
    pub table: HashMap<String, Tally>,
}

/// Takip edilen oyuncunun seçimi, aynı maçtaki yabancınınkinden bu kadar ağır sayılır.
const FRIEND_WEIGHT: f64 = 3.0;
/// Meta değiştikçe eski yamanın sözü azalır; her yama geride kaldıkça ağırlık bununla çarpılır.
const PATCH_DECAY: f64 = 0.6;
/// Bundan eski yamalar hiç sayılmaz.
const MAX_PATCH_AGE: f64 = 4.0;
const RESULT_PRIOR: f64 = 25.0;
const PICK_LIMIT: f64 = 8.0;
const RESULT_LIMIT: f64 = 5.0;

/// Yalnızca yaş farkı için; sezon başına yaklaşık 24 yama. Okunamayan yama NaN olur.
fn patch_number(patch: &str) -> f64 {
    let mut parts = patch.split('.').map(|p| {
        let p = p.trim();
        if p.is_empty() {
            0.0
        } else {
            p.parse::<f64>().unwrap_or(f64::NAN)
        }
    });
    let season = parts.next().unwrap_or(f64::NAN);
    let minor = parts.next().unwrap_or(f64::NAN);
    season * 24.0 + minor
}

/// Eklentiler kendi kademesindekilerle, eşyalar mağazadaki eşyalarla kıyaslanır.
static AUGMENT_TIER: LazyLock<HashMap<(&'static str, i64), &'static str>> = LazyLock::new(|| {
    augment_catalog()
        .iter()
        .filter(|a| a.kind.unwrap_or_default() == CardKind::Augment)
        .filter_map(|a| Some(((a.mode.as_deref()?, a.id), a.tier.as_str())))
        .collect()
});

static TIER_SIZE: LazyLock<HashMap<String, f64>> = LazyLock::new(|| {
    let mut sizes = HashMap::new();
    for ((pool, _), tier) in AUGMENT_TIER.iter() {
        *sizes.entry(format!("{pool}:{tier}")).or_insert(0.0) += 1.0;
    }
    sizes
});

fn augment_group(mode: GameMode, id: i64) -> Option<String> {
    let pool = if mode == GameMode::Arena { "arena" } else { "aram" };
    let tier = AUGMENT_TIER.get(&(pool, id)).filter(|t| !t.is_empty())?;
    Some(format!("{pool}:{tier}"))
}

fn item_count(mode: GameMode) -> f64 {
    shop_pool(mode).iter().filter(|i| i.kind == ItemKind::Legendary).count() as f64
}

pub fn train_model(matches: &[MatchRecord], tracked: &HashSet<String>) -> LearnedModel {
    let mut table: HashMap<String, Tally> = HashMap::new();
    let mut add = |key: String, weight: f64, result: f64| {
        let t = table.entry(key).or_default();
        t.picks += weight;
        t.result += weight * (result - 0.5);
    };
    let latest = matches
        .iter()
        .map(|m| patch_number(&m.patch))
        .fold(0.0, |a: f64, b| if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) });
    let mut friend_rows = 0;
    let mut used = 0;
    for game in matches {
        let age = latest - patch_number(&game.patch);
        if age > MAX_PATCH_AGE {
            continue;
        }
        used += 1;
        let mode = game.mode.as_str();
        for row in &game.rows {
            let Some(champ) = champion_by_id(row.champion) else { continue };
            let friend = row.by.as_ref().is_some_and(|by| tracked.contains(by));
            if friend {
                friend_rows += 1;
            }
            let weight = PATCH_DECAY.powf(age) * if friend { FRIEND_WEIGHT } else { 1.0 };
            let mut record = |kind: &str, group: &str, id: i64| {
                for scope in ["all", champ.role.as_str()] {
                    add(format!("{kind}|{mode}|{scope}|{id}"), weight, row.result);
                    add(format!("{kind}|{mode}|{scope}|{group}"), weight, row.result);
                }
            };
            for id in unique(row.augments.iter().copied()) {
                if let Some(group) = augment_group(game.mode, id) {
                    record("a", &group, id);
                }
            }
            let bases = row
                .items
                .iter()
                .filter_map(|&id| find_item(id))
                .filter(|i| i.kind == ItemKind::Legendary)
                .map(|i| i.base_id);
            for id in unique(bases) {
                record("i", "shop", id);
            }
        }
    }
    LearnedModel {
        matches: used,
        friend_rows,
        table,
    }
}

fn effect(model: &LearnedModel, kind: &str, mode: GameMode, role: ChampRole, id: i64, group: &str, size: f64) -> Effect {
    let at = |scope: &str, key: &str| {
        model
            .table
            .get(&format!("{kind}|{}|{scope}|{key}", mode.as_str()))
            .copied()
            .unwrap_or_default()
    };
    let id = id.to_string();
    let all = at("all", &id);
    let own = at(role.as_str(), &id);
    let group_all = at("all", group);
    let group_own = at(role.as_str(), group);
    if group_all.picks == 0.0 {
        return Effect::default();
    }

    // Ortalama bir seçeneğe göre ne kadar sık alınıyor; az veri 1'e (etkisiz) çekilir.
    let lift = (all.picks + 4.0) / (group_all.picks / size + 4.0);
    let expected = (all.picks / group_all.picks) * group_own.picks;
    let role_lift = (own.picks + 4.0) / (expected + 4.0);
    let pick = clamp((lift.log2() + role_lift.log2()) * 3.5, -PICK_LIMIT, PICK_LIMIT);

    // Aynı kademenin ortalama sonucundan sapma; kazanan taraf kendiliğinden artı almaz.
    let baseline = if group_own.picks > 0.0 {
        group_own.result / group_own.picks
    } else {
        0.0
    };
    let outcome = clamp(
        ((own.result - baseline * own.picks) / (own.picks + RESULT_PRIOR)) * 30.0,
        -RESULT_LIMIT,
        RESULT_LIMIT,
    );

    let value = pick + outcome;
    let reason = if value >= 3.0 && pick >= outcome {
        Some("Takip ettiğin oyuncuların maçlarında bu rolde sık seçiliyor")
    } else if value >= 3.0 {
        Some("Takip ettiğin oyuncuların maçlarında bu rolde iyi iş çıkarmış")
    } else if value <= -3.0 && outcome <= pick {
        Some("Takip ettiğin oyuncuların maçlarında bu rolde geride kalmış")
    } else {
        None
    };
    Effect {
        value,
        reason: reason.map(String::from),
    }
}

/// `champ` seçilen build'in rolünü taşır; öğrenme de o role göre okunur.
pub fn learned_augment_effect(model: Option<&LearnedModel>, mode: GameMode, champ: &ChampionMeta, id: i64) -> Effect {
    let (Some(model), Some(group)) = (model, augment_group(mode, id)) else {
        return Effect::default();
    };
    let size = TIER_SIZE.get(&group).copied().unwrap_or(1.0);
    effect(model, "a", mode, champ.role, id, &group, size)
}

pub fn learned_item_effect(model: Option<&LearnedModel>, mode: GameMode, champ: &ChampionMeta, base_id: i64) -> Effect {
    let Some(model) = model else { return Effect::default() };
    effect(model, "i", mode, champ.role, base_id, "shop", item_count(mode))
}
