//! Arayüz, motor ve masaüstü arka ucu arasında taşınan veriler. JSON alan adları sabittir:
//! Tauri olayları ve tarayıcı deposundaki eski kayıtlar bunlarla okunur.
use crate::engine::build_styles::BuildStyle;
use crate::engine::learning::LearnedModel;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameMode {
    Arena,
    AramMayhem,
    Aram,
    Classic,
    #[default]
    Unknown,
}

impl GameMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Arena => "arena",
            Self::AramMayhem => "aram_mayhem",
            Self::Aram => "aram",
            Self::Classic => "classic",
            Self::Unknown => "unknown",
        }
    }
    pub fn is_aram(self) -> bool {
        matches!(self, Self::Aram | Self::AramMayhem)
    }
}

/// Q, W, E, R tuşlarından biri.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AbilitySlot {
    Q,
    W,
    E,
    R,
}

impl AbilitySlot {
    pub const ALL: [Self; 4] = [Self::Q, Self::W, Self::E, Self::R];
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Q => "Q",
            Self::W => "W",
            Self::E => "E",
            Self::R => "R",
        }
    }
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.as_str() == text)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampSelectPlayer {
    pub cell_id: i64,
    pub champion_id: i64,
    pub team: i64,
    pub is_local: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampSelectState {
    pub local_champion_id: i64,
    /// İstemcide şu an seçili iki büyü (D, F).
    pub local_spells: [i64; 2],
    pub allies: Vec<ChampSelectPlayer>,
    pub enemies: Vec<ChampSelectPlayer>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LcuStatus {
    pub connected: bool,
    pub port: Option<u16>,
    pub summoner_name: Option<String>,
    pub summoner_id: Option<u64>,
    pub gameflow_phase: String,
    pub game_mode: GameMode,
    pub queue_id: Option<i64>,
    pub champ_select: Option<ChampSelectState>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveItem {
    pub item_id: i64,
    #[serde(default)]
    pub display_name: String,
    pub count: i64,
    #[serde(default)]
    pub price: f64,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LivePlayer {
    pub riot_id: String,
    pub champion_name: String,
    pub raw_champion_name: String,
    pub team: String,
    pub is_active_player: bool,
    pub level: f64,
    pub kills: f64,
    pub deaths: f64,
    pub assists: f64,
    pub creep_score: f64,
    pub items: Vec<LiveItem>,
}

/// Oyuncunun eşya planı: sabitledikleri ve istemedikleri (baseId).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ItemPlan {
    pub locked: Vec<i64>,
    pub rejected: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveGameSnapshot {
    #[serde(default)]
    pub game_window_open: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stale_since: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<ItemPlan>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub skipped_buys: std::collections::BTreeMap<i64, u32>,
    #[serde(default)]
    pub map_id: Option<i64>,
    /// Oyundan gelmez; oyuncunun seçimi motora anlık görüntüyle taşınır.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build_style: Option<BuildStyle>,
    /// Maçlardan öğrenilen model; seçim gibi anlık görüntüyle taşınır.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub learned: Option<LearnedModel>,
    pub connected: bool,
    pub game_mode: GameMode,
    pub raw_game_mode: String,
    pub game_time: f64,
    pub current_gold: f64,
    pub active_champion: String,
    pub active_team: String,
    pub players: Vec<LivePlayer>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardKind {
    #[default]
    Augment,
    PrismaticAnvil,
    LegendaryAnvil,
    StatAnvil,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AugmentCatalogEntry {
    pub id: i64,
    #[serde(default)]
    pub api_name: String,
    pub name_tr: String,
    pub name_en: String,
    #[serde(default)]
    pub desc_tr: String,
    /// "Silver" | "Gold" | "Prismatic"; uzak listede başka değer gelebilir.
    pub tier: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<CardKind>,
    #[serde(default)]
    pub icon_url: String,
    /// Kural çıkarımı İngilizce metin üzerinden yapılır.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desc_en: Option<String>,
    /// "arena" | "aram"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<Vec<String>>,
    /// Örsten çıkan eşya kartlarında gerçek eşya ID'si.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item_id: Option<i64>,
    /// "Q" | "W" | "E" | "R" | "spell"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spell_bound: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaticCatalogResponse {
    pub version: String,
    pub augments: Vec<AugmentCatalogEntry>,
    pub source: String,
}

/// Bağlı tuş bilgisinin nereden geldiği.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BoundSource {
    Ocr,
    Manual,
    Verified,
    #[default]
    Unknown,
}

/// Konumlar oyun penceresine oranlıdır (0-1).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrCardDetection {
    pub slot_index: i64,
    pub raw_text: String,
    pub matched_id: Option<i64>,
    pub matched_name: Option<String>,
    pub confidence: f64,
    pub center_x: f64,
    pub title_y: f64,
    #[serde(default)]
    pub body_text: Option<String>,
    #[serde(default)]
    pub bound_slot: Option<AbilitySlot>,
    #[serde(default)]
    pub bound_confidence: Option<f64>,
    #[serde(default)]
    pub bound_source: Option<BoundSource>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrScanResult {
    pub ok: bool,
    pub manual: bool,
    pub capture_source: String,
    pub width: f64,
    pub height: f64,
    pub latency_ms: f64,
    /// Boşsa kart ekranı kapandı ya da elle taramada bulunamadı.
    pub cards: Vec<OcrCardDetection>,
    /// Kart ekranı kapanırken tıklanmış olan kart.
    pub picked_id: Option<i64>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RiotApiSettings {
    pub api_key: String,
    /// "TR1" | "EUW1" | "EUN1" | "NA1" | "KR"
    pub platform: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerScoutReport {
    pub riot_id: String,
    pub champion_name: String,
    pub team: String,
    pub tier: String,
    pub rank: String,
    pub lp: f64,
    pub winrate: f64,
    pub wins: f64,
    pub losses: f64,
    pub recent_wins: f64,
    pub recent_games: f64,
    pub avg_kda: f64,
    pub tags: Vec<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RiotLobbyScoutResponse {
    pub ok: bool,
    pub players: Vec<PlayerScoutReport>,
    pub error: Option<String>,
}

/// On tehdidin her biri için bir değer (`Record<ThreatKey, T>`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PerThreat<T> {
    pub healing: T,
    pub shielding: T,
    pub tank_hp: T,
    pub armor_stack: T,
    pub mr_stack: T,
    pub ap_damage: T,
    pub ad_damage: T,
    pub hard_cc: T,
    pub burst: T,
    pub auto_attack: T,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ThreatKey {
    Healing,
    Shielding,
    TankHp,
    ArmorStack,
    MrStack,
    ApDamage,
    AdDamage,
    HardCc,
    Burst,
    AutoAttack,
}

impl ThreatKey {
    pub const ALL: [Self; 10] = [
        Self::Healing,
        Self::Shielding,
        Self::TankHp,
        Self::ArmorStack,
        Self::MrStack,
        Self::ApDamage,
        Self::AdDamage,
        Self::HardCc,
        Self::Burst,
        Self::AutoAttack,
    ];
}

impl<T> PerThreat<T> {
    pub fn get(&self, key: ThreatKey) -> &T {
        match key {
            ThreatKey::Healing => &self.healing,
            ThreatKey::Shielding => &self.shielding,
            ThreatKey::TankHp => &self.tank_hp,
            ThreatKey::ArmorStack => &self.armor_stack,
            ThreatKey::MrStack => &self.mr_stack,
            ThreatKey::ApDamage => &self.ap_damage,
            ThreatKey::AdDamage => &self.ad_damage,
            ThreatKey::HardCc => &self.hard_cc,
            ThreatKey::Burst => &self.burst,
            ThreatKey::AutoAttack => &self.auto_attack,
        }
    }
    pub fn get_mut(&mut self, key: ThreatKey) -> &mut T {
        match key {
            ThreatKey::Healing => &mut self.healing,
            ThreatKey::Shielding => &mut self.shielding,
            ThreatKey::TankHp => &mut self.tank_hp,
            ThreatKey::ArmorStack => &mut self.armor_stack,
            ThreatKey::MrStack => &mut self.mr_stack,
            ThreatKey::ApDamage => &mut self.ap_damage,
            ThreatKey::AdDamage => &mut self.ad_damage,
            ThreatKey::HardCc => &mut self.hard_cc,
            ThreatKey::Burst => &mut self.burst,
            ThreatKey::AutoAttack => &mut self.auto_attack,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FedThreat {
    pub champion_name: String,
    pub kda: String,
    pub damage_type: crate::data::champions::DamageClass,
    pub danger_score: f64,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThreatProfile {
    pub scores: PerThreat<f64>,
    /// Her tehdide en çok katkı veren rakiplerin adları.
    pub sources: PerThreat<Vec<String>>,
    /// Can ya da direnç kasmamış, çabuk ölen rakipler.
    pub fragile: Vec<String>,
    pub enemy_count: i64,
    pub fed_threats: Vec<FedThreat>,
    pub summary_tags: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecommendationPriority {
    #[serde(rename = "ZORUNLU KONTRA")]
    MustCounter,
    #[serde(rename = "AUGMENT SINERJISI")]
    AugmentSynergy,
    #[serde(rename = "CEKIRDEK")]
    Core,
    #[serde(rename = "SAVUNMA")]
    Defense,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemRecommendation {
    pub item_id: i64,
    pub name_tr: String,
    pub name_en: String,
    pub cost: f64,
    /// Eldeki bileşenler düşüldükten sonra ödenecek altın.
    pub remaining_cost: f64,
    pub score: f64,
    pub priority: RecommendationPriority,
    pub reasons: Vec<String>,
    pub affordable: bool,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedSlot {
    pub slot: Option<AbilitySlot>,
    pub source: BoundSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ability_name_tr: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AugmentRecommendation {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<String>,
    pub augment: AugmentCatalogEntry,
    pub score: f64,
    /// "S+" | "S" | "A" | "B" | "C" | "D"
    pub grade: String,
    pub reasons: Vec<String>,
    /// Puanı etkileyen rakip nedeni; rakiple özel bir bağı yoksa boştur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub versus: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spell_warning: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reroll_hint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved_slot: Option<ResolvedSlot>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LlmSettings {
    pub enabled: bool,
    /// "agy" | "gemini" | "openai" | "ollama"
    pub provider: String,
    pub api_key: String,
    pub model: String,
    pub base_url: String,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LlmAdviceResponse {
    #[serde(default)]
    pub usage: Option<serde_json::Map<String, serde_json::Value>>,
    pub ok: bool,
    pub advice: String,
    pub error: Option<String>,
}
