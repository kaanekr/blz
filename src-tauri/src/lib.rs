pub mod ddragon;
pub mod history;
pub mod lcu;
pub mod live_client;
pub mod llm;
pub mod models;
pub mod ocr_windows;
pub mod opgg;
pub mod overlay;
pub mod riot_api;

use crate::models::{
    AugmentCatalogEntry, ItemSetPayload, LcuStatus, LiveGameSnapshot, LlmAdviceRequest,
    LlmAdviceResponse, OpggStats, RiotApiRequest, RiotLobbyScoutResponse,
    StaticCatalogResponse,
};

#[tauri::command]
async fn get_lcu_status() -> LcuStatus {
    lcu::poll_lcu_status().await
}

#[tauri::command]
async fn get_live_game() -> LiveGameSnapshot {
    live_client::poll_live_game().await
}

#[tauri::command]
async fn get_static_catalog() -> StaticCatalogResponse {
    ddragon::fetch_static_catalog().await
}

#[tauri::command]
async fn export_item_set(payload: ItemSetPayload) -> Result<String, String> {
    lcu::push_item_set_to_lcu(payload).await
}

/// Taramanın arayacağı kartları ve otomatik taramayı ayarlar.
#[tauri::command]
fn configure_scanner(state: tauri::State<overlay::Overlay>, catalog: Vec<AugmentCatalogEntry>, auto: bool) {
    state.configure(&catalog, auto);
}

/// Sonuç `blz:scan` olayıyla gelir.
#[tauri::command]
fn scan_now(state: tauri::State<overlay::Overlay>) {
    state.request_scan();
}

#[tauri::command]
async fn scout_lobby_players(request: RiotApiRequest) -> RiotLobbyScoutResponse {
    riot_api::scout_lobby_players(request).await
}

#[tauri::command]
async fn request_llm_advice(request: LlmAdviceRequest) -> LlmAdviceResponse {
    llm::fetch_llm_advice(request).await
}

#[tauri::command]
async fn get_opgg_stats(champion_id: i64, champion: String) -> Result<OpggStats, String> {
    opgg::fetch_stats(champion_id, &champion).await
}

#[tauri::command]
async fn list_friends() -> Result<Vec<history::TrackedPlayer>, String> {
    history::list_friends().await
}

#[tauri::command]
async fn find_player(game_name: String, tag_line: String) -> Result<history::TrackedPlayer, String> {
    history::find_player(&game_name, &tag_line).await
}

#[tauri::command]
async fn list_player_matches(puuid: String) -> Result<Vec<i64>, String> {
    history::list_matches(&puuid).await
}

#[tauri::command]
async fn get_match_record(id: i64, tracked: Vec<String>) -> Result<Option<history::MatchRecord>, String> {
    history::get_match(id, &tracked).await
}

#[tauri::command]
async fn set_summoner_spells(first: i64, second: i64) -> Result<(), String> {
    lcu::set_summoner_spells([first, second]).await
}

#[tauri::command]
async fn list_agy_models() -> Vec<String> {
    llm::list_agy_models().await
}

#[tauri::command]
fn toggle_overlay(app: tauri::AppHandle) -> bool {
    overlay::toggle_hud(&app)
}

#[tauri::command]
fn set_overlay_locked(app: tauri::AppHandle, locked: bool) {
    overlay::set_hud_locked(&app, locked);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            overlay::start(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_lcu_status,
            get_live_game,
            get_static_catalog,
            export_item_set,
            configure_scanner,
            scan_now,
            scout_lobby_players,
            request_llm_advice,
            list_agy_models,
            get_opgg_stats,
            set_summoner_spells,
            list_friends,
            find_player,
            list_player_matches,
            get_match_record,
            toggle_overlay,
            set_overlay_locked
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
