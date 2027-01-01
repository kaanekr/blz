//! V5 motorunun veri dosyaları ve aşamalar arasında taşınan sonuçları.
//! İki motor (engine.rs, carbon.rs) ve runtime.rs yalnızca bu türlerle konuşur.
use crate::data::items::{parse, Item};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::LazyLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct V5Augment {
    pub id: i64,
    pub api_name: String,
    pub name_tr: String,
    pub name_en: String,
    pub tier: String,
    pub desc_tr: String,
    pub spell_bound: bool,
    pub fixed_slot: Option<String>,
    pub trigger_family: String,
    #[serde(rename = "tetikTuru")]
    pub tetik_turu: String,
    pub needs: Vec<String>,
    pub wants: Vec<String>,
    pub given_stats: Vec<String>,
    pub scaling_tags: Vec<String>,
    pub multi_hit_note: String,
    pub icd_note: String,
    pub formula_mode: String,
    /// Sayısal katsayılar; değeri null olan alanlar "yok" demektir. `grantsStats` bir dizidir.
    pub coeffs: Map<String, Value>,
}

impl V5Augment {
    pub fn coeff(&self, key: &str) -> Option<f64> {
        self.coeffs.get(key).and_then(Value::as_f64)
    }
    pub fn wants(&self, key: &str) -> bool {
        self.wants.iter().any(|v| v == key)
    }
    pub fn needs(&self, key: &str) -> bool {
        self.needs.iter().any(|v| v == key)
    }
    pub fn gives(&self, key: &str) -> bool {
        self.given_stats.iter().any(|v| v == key)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct V5Ability {
    /// P, Q, W, E ya da R.
    pub slot: String,
    pub name_tr: String,
    pub cooldowns: Vec<f64>,
    pub damage_types: Vec<String>,
    pub scalings: Vec<String>,
    pub is_spell_cast: bool,
    pub is_basic_attack: bool,
    pub is_empowered_attack: bool,
    pub applies_on_hit: bool,
    pub applies_on_attack: bool,
    pub is_multi_hit: bool,
    #[serde(rename = "isDoT")]
    pub is_dot: bool,
    #[serde(rename = "isAoE")]
    pub is_aoe: bool,
    pub is_projectile: bool,
    pub multi_projectile: bool,
    pub uses_shadow: bool,
    pub uses_clone: bool,
    pub uses_summon: bool,
    pub is_recast_or_loop: bool,
    pub cooldown_reset_type: String,
    pub mobility_type: String,
    pub spin_status: String,
    pub heal_type: String,
    pub heal_minion: bool,
    pub shield_type: String,
    pub cc_type: String,
    pub is_ammo_ult: bool,
    pub is_channel: bool,
    pub is_permanent_stack: bool,
    pub perm_stack_details: Vec<String>,
    pub raw_range: f64,
}

/// Kaynak sırasıyla (P, Q, W, E, R) yetenekler.
pub type Abilities = IndexMap<String, V5Ability>;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct V5Champion {
    pub id: i64,
    pub key: String,
    pub name: String,
    pub tags: Vec<String>,
    pub range: f64,
    pub is_melee: bool,
    pub uses_mana: bool,
    pub stack_types: Vec<String>,
    pub has_perm_hp_stack: bool,
    pub future_tags: Vec<String>,
    pub abilities: Abilities,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct V5Playstyle {
    pub id: String,
    pub champ_key: String,
    pub path: String,
    pub role_type: String,
    pub difficulty: String,
    pub burst: String,
    pub dps: String,
    pub durability: String,
    pub scaling: String,
    pub mechanics_note: String,
    pub counter_note: String,
    pub pivot_note: String,
    pub archive_games: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct V5Combo {
    pub id: String,
    pub cards: Vec<i64>,
    pub label: String,
    pub source: String,
    pub evidence: String,
    pub kind: String,
    pub why: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct V5AntiSynergy {
    pub cards: Vec<i64>,
    pub label: String,
    pub evidence: String,
    pub reason: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct V5Data {
    pub augments: Vec<V5Augment>,
    pub champions: Vec<V5Champion>,
    pub playstyles: Vec<V5Playstyle>,
    pub combos: Vec<V5Combo>,
    pub anti_synergies: Vec<V5AntiSynergy>,
    pub pair_overrides: Map<String, Value>,
    pub bound_candidates: Map<String, Value>,
    /// "şampiyon|kart" -> [fark, maç, üst küme farkı]
    pub stats_compact: Map<String, Value>,
    pub item_aug_by_pair: Map<String, Value>,
}

pub static DATA: LazyLock<V5Data> = LazyLock::new(|| parse(include_str!("../../../data/v5-data.json")));

static CHAMP_BY_KEY: LazyLock<HashMap<&'static str, &'static V5Champion>> =
    LazyLock::new(|| DATA.champions.iter().map(|c| (c.key.as_str(), c)).collect());
static AUG_BY_ID: LazyLock<HashMap<i64, &'static V5Augment>> = LazyLock::new(|| DATA.augments.iter().map(|a| (a.id, a)).collect());

pub fn get_champion(key: &str) -> Option<&'static V5Champion> {
    CHAMP_BY_KEY.get(key.to_lowercase().as_str()).copied()
}

pub fn get_augment(id: i64) -> Option<&'static V5Augment> {
    AUG_BY_ID.get(&id).copied()
}

#[derive(Debug, Deserialize)]
struct CoeffFile {
    records: HashMap<String, Value>,
}
static COEFFS: LazyLock<CoeffFile> = LazyLock::new(|| parse(include_str!("../../../data/v5-coeffs.json")));

/// coeffs kaydının ham JSON'u; carbon.rs kendi tipli görünümünü bundan kurar.
pub fn get_coeff_record(id: i64) -> Option<&'static Value> {
    COEFFS.records.get(&id.to_string())
}

/// `rank` girdisi.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RankInput {
    pub champ: String,
    pub path: Option<String>,
    pub build_style: Option<crate::engine::build_styles::BuildStyle>,
    pub level: f64,
    pub minutes: f64,
    pub gold: f64,
    pub items: Vec<i64>,
    pub owned_augments: Vec<i64>,
    pub bound_slots: HashMap<i64, String>,
    pub offers: Vec<i64>,
    pub allies: Vec<String>,
    /// Tanınmayan rakip boş dizgidir; enemyBuilds ile aynı sıradadır.
    pub enemies: Vec<String>,
    pub enemy_builds: Vec<String>,
    /// ap, bonusAd, bonusHp, armor, mr, lethality, abilityHaste, attackSpeed, critChance...
    pub bonus_stats: HashMap<String, f64>,
}

/// computeEffectiveStats sonucu. `magic_pen_flat` ve sonrası yalnızca carbon::enrich_stats_with_items ile dolar.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EffectiveStats {
    pub level: f64,
    pub item_count: f64,
    pub empty_slots: f64,
    #[serde(skip)]
    pub valid_items: Vec<Item>,
    pub on_hit_item_count: f64,
    pub ap: f64,
    pub base_ad: f64,
    pub bonus_ad: f64,
    pub total_ad: f64,
    pub base_hp: f64,
    pub bonus_hp: f64,
    pub max_hp: f64,
    pub armor: f64,
    pub mr: f64,
    pub crit_chance: f64,
    pub crit_damage: f64,
    pub attack_speed: f64,
    pub ability_haste: f64,
    pub lethality: f64,
    pub magic_pen: f64,
    pub heal_shield_power: f64,
    pub item_mana: f64,
    pub total_mana: f64,
    pub move_speed_flat: f64,
    pub invested_ap_gold: f64,
    pub invested_ad_gold: f64,
    pub invested_tank_gold: f64,
    pub investment_depth: f64,
    pub route_expected_ap_gain: f64,
    pub route_expected_bonus_ad_gain: f64,
    pub route_expected_hp_gain: f64,
    pub route_expected_mana_item_gain: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub armor_pen_pct: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub magic_pen_flat: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub magic_pen_pct: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_haste: Option<f64>,
    #[serde(rename = "hasRabadon", skip_serializing_if = "Option::is_none")]
    pub has_rabadon: Option<bool>,
    #[serde(rename = "hasIE", skip_serializing_if = "Option::is_none")]
    pub has_ie: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Components {
    pub base_power: f64,
    pub mechanic_fit: f64,
    pub trigger_freq: f64,
    pub build_fit: f64,
    pub item_contribution: f64,
    pub enemy_impact: f64,
    pub game_phase: f64,
    pub completed_combo: f64,
    pub future_potential: f64,
    pub stat_support: f64,
    pub incompatibilities: f64,
    pub evidence_confidence: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TriggerProfile {
    pub eff_avg_cd: f64,
    pub eff_min_cd: f64,
    pub eff_ult_cd: f64,
    pub per_cast_triggers: f64,
    pub combo_triggers: f64,
    pub window3s_triggers: f64,
    pub window10s_triggers: f64,
    pub multi_target_factor: f64,
    pub copy_mult: f64,
    pub icd_sec: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActiveCombo {
    pub id: String,
    pub label: String,
    pub why: String,
    pub evidence: String,
    pub bonus: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PotentialCombo {
    pub id: String,
    pub label: String,
    pub why: String,
    pub missing_cards: Vec<i64>,
    pub bonus: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AntiHit {
    pub label: String,
    pub reason: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StatInfo {
    pub score: f64,
    pub delta_pp: Option<f64>,
    pub games: f64,
    pub high_delta_pp: Option<f64>,
    pub note: String,
}

/// Bir kartın değerlendirmesi; her aşama öncekinin üstüne yazar.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CardResult {
    pub id: i64,
    pub name_tr: String,
    pub name_en: String,
    pub tier: String,
    pub desc_tr: String,
    pub trigger_family: String,
    pub formula_mode: String,
    pub spell_bound: bool,
    pub bound_slot: Option<String>,
    pub valid_slots: Vec<String>,
    pub eligible: bool,
    pub score: f64,
    pub score_range: [f64; 2],
    pub grade: String,
    pub confidence: String,
    pub confidence_label: String,
    pub components: Components,
    pub trigger_profile: TriggerProfile,
    pub working_abilities: Vec<String>,
    pub active_combos: Vec<ActiveCombo>,
    pub potential_combos: Vec<PotentialCombo>,
    pub anti_hits: Vec<AntiHit>,
    pub math_lines: Vec<String>,
    pub stat_info: StatInfo,
    pub summary: String,
    /// Carbon ayrıntıları (JSON); yalnızca carbon aşamasından geçen uygun kartlarda doludur.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub carbon: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theoretical_score: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub realization: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_score: Option<f64>,
}

/// `rank` çıktısı. `effective_stats` ekranda gösterilen yuvarlanmış özettir.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RankOutput {
    pub champ: String,
    pub champ_name: String,
    pub path: String,
    #[serde(rename = "v4Path")]
    pub v4_path: String,
    pub minutes: f64,
    pub level: f64,
    pub effective_stats: IndexMap<String, f64>,
    pub best_id: Option<i64>,
    pub margin: f64,
    pub results: Vec<CardResult>,
    /// Yalnızca carbon aşaması doldurur; engine::rank `None` bırakır (`..Default::default()`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}
