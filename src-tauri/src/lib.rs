pub mod ddragon;
pub mod history;
pub mod lcu;
pub mod live_client;
pub mod llm;
pub mod models;
pub mod ocr_windows;
pub mod opgg;
pub mod overlay;
mod scan_policy;
pub mod riot_api;

use crate::models::{
    AugmentCatalogEntry, ItemSetPayload, LcuStatus, LiveGameSnapshot, LlmAdviceRequest,
    LlmAdviceResponse, OpggStats, RiotApiRequest, RiotLobbyScoutResponse,
    StaticCatalogResponse,
};

#[tauri::command]
fn save_review(app: tauri::AppHandle, report: serde_json::Value) -> Result<String,String> {
    use tauri::Manager;
    use std::io::Write;
    let kind = match report["kind"].as_str() {
        Some("item") => "esya",
        Some("augment") => "eklenti",
        _ => return Err("Geçersiz öneri türü".into()),
    };
    let bytes=serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?;
    if bytes.len()>8_000_000 { return Err("Kayıt çok büyük".into()); }
    let dir=app.path().app_local_data_dir().map_err(|e|e.to_string())?.join("OneriKayitlari");
    std::fs::create_dir_all(&dir).map_err(|e|e.to_string())?;
    let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e|e.to_string())?.as_micros();
    let file=dir.join(format!("{stamp}-{kind}.json"));
    let mut out=std::fs::OpenOptions::new().write(true).create_new(true).open(&file).map_err(|e| e.to_string())?;
    out.write_all(&bytes).map_err(|e|e.to_string())?;
    Ok(file.display().to_string())
}

#[tauri::command]
async fn get_lcu_status() -> LcuStatus {
    lcu::poll_lcu_status().await
}

#[tauri::command]
async fn get_live_game() -> LiveGameSnapshot {
    let mut snapshot = live_client::poll_live_game().await;
    #[cfg(windows)]
    { snapshot.game_window_open = ocr_windows::engine::game_window().is_some(); }
    snapshot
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

/// Aktif şampiyonun Q/W/E/R yetenek adlarını yükler; şampiyon değişince eski yetenek ve kart bilgisini temizler.
#[tauri::command]
fn set_overlay_abilities(
    state: tauri::State<overlay::Overlay>,
    champion_key: String,
    abilities: Vec<ocr_windows::AbilitySlotName>,
) -> bool {
    state.set_abilities_for_champion(&champion_key, abilities)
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
    // Windows oturumuna ait tanıtıcı süreç sonlanınca sistem tarafından bırakılır.
    #[cfg(windows)]
    unsafe {
        use windows::{core::w,Win32::{Foundation::{GetLastError,ERROR_ALREADY_EXISTS},
            System::Threading::CreateMutexW,UI::WindowsAndMessaging::{FindWindowW,ShowWindow,SetForegroundWindow,SW_RESTORE}}};
        let guard=CreateMutexW(None,false,w!("Local\\BLZ.Tactician.Main"));
        if guard.is_ok() && GetLastError()==ERROR_ALREADY_EXISTS {
            if let Ok(hwnd)=FindWindowW(None,w!("BLZ Tactician")) {
                let _=ShowWindow(hwnd,SW_RESTORE);
                let _=SetForegroundWindow(hwnd);
            }
            return;
        }
    }
    tauri::Builder::default()
        .on_window_event(|window,event|{
            if window.label()=="main" && matches!(event,tauri::WindowEvent::CloseRequested{..}) {
                use tauri::Manager;
                window.app_handle().exit(0);
            }
        })
        .setup(|app| {
            overlay::start(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            save_review,
            get_lcu_status,
            get_live_game,
            get_static_catalog,
            export_item_set,
            configure_scanner,
            set_overlay_abilities,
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

#[cfg(test)]
mod tests {
    use crate::ocr_windows::{match_bound_slot, AbilitySlotName};
    use crate::overlay::Overlay;

    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct SetOverlayAbilitiesPayload {
        champion_key: String,
        abilities: Vec<AbilitySlotName>,
    }

    #[test]
    fn replays_real_app_tauri_ipc_payloads_into_overlay() {
        let ipc_path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../Test/samata-v3/ocr-test/captured_tauri_ipc.json");
        let raw = std::fs::read_to_string(&ipc_path)
            .expect("captured_tauri_ipc.json okunamadı (önce node ui-test/run_app_tauri_test.cjs çalıştırın)");
        let payloads: Vec<SetOverlayAbilitiesPayload> =
            serde_json::from_str(&raw).expect("Tauri IPC JSON deserializasyonu başarısız");

        assert!(
            payloads.iter().any(|p| p.champion_key == "zed" && p.abilities.len() == 4),
            "Zed IPC payload bulunmalı"
        );
        assert!(
            payloads.iter().any(|p| p.champion_key == "syndra" && p.abilities.len() == 4),
            "Syndra IPC payload bulunmalı"
        );

        let overlay = Overlay::default();

        for p in payloads {
            overlay.set_abilities_for_champion(&p.champion_key, p.abilities);
            if p.champion_key == "zed" {
                let s = overlay.shared.lock().unwrap();
                let (slot, _, _) = match_bound_slot("Keskin Shuriken yeteneğin 50 Yetenek Hızı kazanır", &s.ability_index);
                assert_eq!(slot.as_deref(), Some("Q"));
            } else if p.champion_key == "syndra" {
                let s = overlay.shared.lock().unwrap();
                let (slot, _, _) = match_bound_slot("İrade Gücü yeteneğin 50 Yetenek Hızı kazanır", &s.ability_index);
                assert_eq!(slot.as_deref(), Some("W"));
            }
        }
    }
}
