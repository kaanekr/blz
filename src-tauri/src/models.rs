use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GameMode {
    Arena,
    AramMayhem,
    Aram,
    Classic,
    Unknown,
}

impl GameMode {
    pub fn from_riot_mode(mode: &str, queue_id: Option<i64>) -> Self {
        let upper = mode.to_uppercase();
        if upper == "CHERRY" || upper == "ARENA" || queue_id == Some(1700) || queue_id == Some(1710) {
            return Self::Arena;
        }
        // ARAM Mayhem / Samata mode identifiers
        if upper.contains("MAYHEM")
            || upper.contains("KIWI")
            || upper.contains("CHAOS")
            || queue_id == Some(2400)
            || queue_id == Some(2401)
        {
            return Self::AramMayhem;
        }
        if upper == "ARAM" || queue_id == Some(450) {
            return Self::Aram;
        }
        if upper == "CLASSIC" || matches!(queue_id, Some(400 | 420 | 430 | 440)) {
            return Self::Classic;
        }
        Self::Unknown
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampSelectPlayer {
    pub cell_id: i64,
    pub champion_id: i64,
    pub team: i64,
    pub is_local: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampSelectState {
    pub local_champion_id: i64,
    pub local_spells: [i64; 2],
    pub allies: Vec<ChampSelectPlayer>,
    pub enemies: Vec<ChampSelectPlayer>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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

impl Default for LcuStatus {
    fn default() -> Self {
        Self {
            connected: false,
            port: None,
            summoner_name: None,
            summoner_id: None,
            gameflow_phase: "None".to_string(),
            game_mode: GameMode::Unknown,
            queue_id: None,
            champ_select: None,
            error: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveItem {
    pub item_id: i64,
    pub display_name: String,
    pub count: i64,
    pub price: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LivePlayer {
    pub riot_id: String,
    pub champion_name: String,
    pub raw_champion_name: String,
    pub team: String,
    pub is_active_player: bool,
    pub level: i64,
    pub kills: i64,
    pub deaths: i64,
    pub assists: i64,
    pub creep_score: i64,
    pub items: Vec<LiveItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveGameSnapshot {
    #[serde(default)]
    pub game_window_open: bool,
    pub map_id: Option<i64>,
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

impl Default for LiveGameSnapshot {
    fn default() -> Self {
        Self {
            game_window_open: false,
            map_id: None,
            connected: false,
            game_mode: GameMode::Unknown,
            raw_game_mode: String::new(),
            game_time: 0.0,
            current_gold: 0.0,
            active_champion: String::new(),
            active_team: String::new(),
            players: Vec::new(),
            error: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AugmentCatalogEntry {
    pub id: i64,
    pub api_name: String,
    pub name_tr: String,
    pub name_en: String,
    pub desc_tr: String,
    pub tier: String,
    pub icon_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaticCatalogResponse {
    pub version: String,
    pub augments: Vec<AugmentCatalogEntry>,
    pub source: String,
}

/// Ekranda bulunan tek kart. Konumlar oyun penceresine oranlıdır (0-1).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrCardDetection {
    pub slot_index: usize,
    pub raw_text: String,
    pub matched_id: Option<i64>,
    pub matched_name: Option<String>,
    pub confidence: f64,
    pub center_x: f64,
    pub title_y: f64,
    #[serde(default)]
    pub body_text: Option<String>,
    #[serde(default)]
    pub bound_slot: Option<String>,
    #[serde(default)]
    pub bound_confidence: Option<f64>,
    #[serde(default)]
    pub bound_source: Option<String>,
    #[serde(default)]
    pub body_fingerprint: Option<u64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrScanResult {
    pub ok: bool,
    /// F9 ya da düğmeyle istenen tarama; otomatik taramada false.
    pub manual: bool,
    pub capture_source: String,
    pub width: u32,
    pub height: u32,
    pub latency_ms: u64,
    /// Boşsa kart ekranı kapandı (ya da elle taramada bulunamadı).
    pub cards: Vec<OcrCardDetection>,
    /// Kartlar kapanmadan önce tıklanan kart; belirlenemediyse None.
    pub picked_id: Option<i64>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoutPlayerInput {
    pub riot_id: String,
    pub champion_name: String,
    pub team: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RiotApiRequest {
    pub api_key: String,
    pub platform: String,
    pub players: Vec<ScoutPlayerInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerScoutReport {
    pub riot_id: String,
    pub champion_name: String,
    pub team: String,
    pub tier: String,
    pub rank: String,
    pub lp: i64,
    pub winrate: f64,
    pub wins: u32,
    pub losses: u32,
    pub recent_wins: u32,
    pub recent_games: u32,
    pub avg_kda: f64,
    pub tags: Vec<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RiotLobbyScoutResponse {
    pub ok: bool,
    pub players: Vec<PlayerScoutReport>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemSetPayload {
    pub map_id: i64,
    pub title: String,
    pub champion_id: i64,
    pub item_ids: Vec<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LlmAdviceRequest {
    pub provider: String,
    pub api_key: String,
    pub model: String,
    pub base_url: Option<String>,
    pub prompt: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LlmAdviceResponse {
    pub usage: Option<serde_json::Value>,
    pub ok: bool,
    pub advice: String,
    pub error: Option<String>,
}

/// OP.GG'nin ham metin yanıtları; ayrıştırma arayüz tarafında yapılır.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpggStats {
    pub augments: String,
    pub items: String,
}
