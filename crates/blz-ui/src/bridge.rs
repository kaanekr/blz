//! Tauri arka ucu ile köprü (`tauriBridge.ts`). `@tauri-apps/api` yerine `__TAURI_INTERNALS__` kullanılır;
//! komut adları, argüman biçimleri ve olay adları aynıdır.
use crate::storage::{self, from_js, to_js};
use crate::usage;
use blz_core::data::opgg::{opgg_champion_name, parse_opgg_stats, OpggData};
use blz_core::engine::ability_bridge::AbilitySlotName;
use blz_core::engine::bound_slots::BoundSlotMap;
use blz_core::engine::build_styles::BuildStyle;
use blz_core::engine::learning::MatchRecord;
use blz_core::engine::usage::TrackedPlayer;
use blz_core::types::*;
use js_sys::{Promise, Reflect};
use leptos::task::spawn_local;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(catch, js_namespace = ["window", "__TAURI_INTERNALS__"], js_name = invoke)]
    fn tauri_invoke(cmd: &str, args: &JsValue) -> Result<Promise, JsValue>;

    #[wasm_bindgen(js_namespace = ["window", "__TAURI_INTERNALS__"], js_name = transformCallback)]
    fn transform_callback(callback: &JsValue, once: bool) -> f64;

    #[wasm_bindgen(catch, js_namespace = ["window", "__TAURI_EVENT_PLUGIN_INTERNALS__"], js_name = unregisterListener)]
    fn unregister_listener(event: &str, event_id: f64) -> Result<(), JsValue>;
}

pub fn is_tauri_runtime() -> bool {
    web_sys::window().is_some_and(|w| Reflect::has(&w, &JsValue::from_str("__TAURI_INTERNALS__")).unwrap_or(false))
}

async fn invoke_js(cmd: &str, args: &Value) -> Result<JsValue, String> {
    let promise = tauri_invoke(cmd, &to_js(args)?).map_err(|e| storage::js_message(&e))?;
    JsFuture::from(promise).await.map_err(|e| storage::js_message(&e))
}

/// Tauri komutunu çağırır; hata metni arka ucun döndürdüğü dizgidir.
pub async fn invoke<T: DeserializeOwned>(cmd: &str, args: Value) -> Result<T, String> {
    from_js(&invoke_js(cmd, &args).await?)
}

/// Bırakılabilir olay aboneliği.
pub struct Unlisten(Option<Box<dyn FnOnce()>>);

impl Unlisten {
    pub fn noop() -> Self {
        Self(None)
    }

    pub fn stop(self) {
        if let Some(stop) = self.0 {
            stop();
        }
    }
}

async fn listen_target<T: DeserializeOwned + 'static>(
    event: &'static str,
    target: Value,
    mut handler: impl FnMut(T) + 'static,
) -> Unlisten {
    let closure = Closure::<dyn FnMut(JsValue)>::new(move |message: JsValue| {
        let Ok(payload) = Reflect::get(&message, &JsValue::from_str("payload")) else {
            return;
        };
        match from_js::<T>(&payload) {
            Ok(value) => handler(value),
            Err(error) => web_sys::console::warn_1(&format!("[BLZ] {event} okunamadı: {error}").into()),
        }
    });
    let handler_id = transform_callback(closure.as_ref(), false);
    let args = json!({ "event": event, "target": target, "handler": handler_id });
    let Ok(event_id) = invoke::<f64>("plugin:event|listen", args).await else {
        return Unlisten::noop();
    };
    Unlisten(Some(Box::new(move || {
        let _ = unregister_listener(event, event_id);
        spawn_local(async move {
            let _ = invoke_js("plugin:event|unlisten", &json!({ "event": event, "eventId": event_id })).await;
        });
        drop(closure);
    })))
}

async fn listen<T: DeserializeOwned + 'static>(event: &'static str, handler: impl FnMut(T) + 'static) -> Unlisten {
    if !is_tauri_runtime() {
        return Unlisten::noop();
    }
    listen_target(event, json!({ "kind": "Any" }), handler).await
}

async fn emit<T: Serialize>(event: &str, payload: &T) -> Result<(), String> {
    let payload = serde_json::to_value(payload).map_err(|e| e.to_string())?;
    invoke_js("plugin:event|emit", &json!({ "event": event, "payload": payload })).await?;
    Ok(())
}

pub async fn poll_lcu_status() -> Result<LcuStatus, String> {
    if !is_tauri_runtime() {
        return Ok(LcuStatus {
            gameflow_phase: "OfflinePreview".into(),
            error: Some("Tarayıcı önizleme modu — canlı LCU için Tauri masaüstü uygulamasını çalıştırın.".into()),
            ..Default::default()
        });
    }
    invoke("get_lcu_status", json!({})).await
}

pub async fn poll_live_game() -> Result<LiveGameSnapshot, String> {
    if !is_tauri_runtime() {
        return Ok(LiveGameSnapshot {
            error: Some("Tarayıcı önizleme modu — canlı maç verisi için Tauri masaüstü uygulamasını çalıştırın.".into()),
            ..Default::default()
        });
    }
    invoke("get_live_game", json!({})).await
}

/// Ana pencerenin öteki pencerelere yolladığı canlı durum.
pub async fn emit_state(lcu: Option<&LcuStatus>, snapshot: &LiveGameSnapshot) {
    let _ = emit("blz:state", &(lcu, snapshot)).await;
}

pub async fn listen_state(handler: impl FnMut((Option<LcuStatus>, LiveGameSnapshot)) + 'static) -> Unlisten {
    listen("blz:state", handler).await
}

pub async fn fetch_static_catalog() -> Result<StaticCatalogResponse, String> {
    if !is_tauri_runtime() {
        return Ok(StaticCatalogResponse {
            version: "preview".into(),
            augments: Vec::new(),
            source: "fallback".into(),
        });
    }
    invoke("get_static_catalog", json!({})).await
}

/// Arka plandaki taramaya aranacak kartları verir; `auto` kapalıysa yalnızca F9 ile okur.
pub async fn configure_scanner(catalog: &[AugmentCatalogEntry], auto: bool) -> Result<(), String> {
    if !is_tauri_runtime() {
        return Ok(());
    }
    invoke("configure_scanner", json!({ "catalog": catalog, "auto": auto })).await
}

pub async fn set_overlay_abilities(champion_key: &str, abilities: &[AbilitySlotName]) -> Result<(), String> {
    if !is_tauri_runtime() {
        return Ok(());
    }
    invoke(
        "set_overlay_abilities",
        json!({ "championKey": champion_key, "abilities": abilities }),
    )
    .await
}

/// Sonuç `listen_scan` ile gelir.
pub async fn request_scan() -> Result<(), String> {
    if !is_tauri_runtime() {
        return Err("Ekran OCR yalnızca masaüstü uygulamasında çalışır.".into());
    }
    invoke("scan_now", json!({})).await
}

pub async fn listen_scan(handler: impl FnMut(OcrScanResult) + 'static) -> Unlisten {
    listen("blz:scan", handler).await
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoutTarget {
    pub riot_id: String,
    pub champion_name: String,
    pub team: String,
}

pub async fn scout_lobby_players(settings: &RiotApiSettings, players: &[ScoutTarget]) -> Result<RiotLobbyScoutResponse, String> {
    if !is_tauri_runtime() {
        return Ok(RiotLobbyScoutResponse {
            ok: false,
            players: Vec::new(),
            error: Some("Riot LoL API taraması Tauri masaüstü uygulamasında çalışır.".into()),
        });
    }
    let request = json!({ "apiKey": settings.api_key, "platform": settings.platform, "players": players });
    invoke("scout_lobby_players", json!({ "request": request })).await
}

pub async fn export_item_set(title: &str, champion_id: i64, item_ids: &[i64], map_id: i64) -> Result<String, String> {
    if !is_tauri_runtime() {
        return Err("LCU aktarımı sadece masaüstü uygulamasında çalışır.".into());
    }
    let payload = json!({ "title": title, "championId": champion_id, "itemIds": item_ids, "mapId": map_id });
    invoke("export_item_set", json!({ "payload": payload })).await
}

/// Şampiyon seçiminde iki sihirdar büyüsünü ayarlar; tuş yerleri korunur.
pub async fn set_summoner_spells(first: i64, second: i64) -> Result<(), String> {
    invoke("set_summoner_spells", json!({ "first": first, "second": second })).await
}

/// Maç anının raporunu kaydeder, dosya yolunu döner.
pub async fn save_review(report: &Value) -> Result<String, String> {
    invoke("save_review", json!({ "report": report })).await
}

pub async fn list_friends() -> Result<Vec<TrackedPlayer>, String> {
    invoke("list_friends", json!({})).await
}

pub async fn find_player(game_name: &str, tag_line: &str) -> Result<TrackedPlayer, String> {
    invoke("find_player", json!({ "gameName": game_name, "tagLine": tag_line })).await
}

pub async fn list_player_matches(puuid: &str) -> Result<Vec<i64>, String> {
    invoke("list_player_matches", json!({ "puuid": puuid })).await
}

pub async fn get_match_record(id: i64, tracked: &[String]) -> Result<Option<MatchRecord>, String> {
    invoke("get_match_record", json!({ "id": id, "tracked": tracked })).await
}

const OPGG_CACHE_HOURS: f64 = 12.0;

#[derive(Serialize, Deserialize)]
struct OpggRaw {
    augments: String,
    items: String,
}

#[derive(Serialize, Deserialize)]
struct OpggCache {
    at: f64,
    raw: OpggRaw,
}

/// Şampiyonun OP.GG verisi; aynı şampiyon için 12 saat yerelde saklanır.
pub async fn fetch_opgg_data(champion_id: i64, champion_name: &str) -> Result<Option<OpggData>, String> {
    if !is_tauri_runtime() {
        return Ok(None);
    }
    let key = format!("blz_opgg3_{champion_id}");
    if let Some(text) = storage::get(&key) {
        let cached = serde_json::from_str::<Option<OpggCache>>(&text)
            .map_err(|e| e.to_string())
            .and_then(|cached| match cached {
                Some(c) if js_sys::Date::now() - c.at < OPGG_CACHE_HOURS * 3_600_000.0 => {
                    parse_opgg_stats(&c.raw.augments, &c.raw.items).map(Some)
                }
                _ => Ok(None),
            });
        match cached {
            Ok(Some(data)) => return Ok(Some(data)),
            Ok(None) => {}
            Err(_) => storage::remove(&key),
        }
    }
    let args = json!({ "championId": champion_id, "champion": opgg_champion_name(champion_name) });
    let raw: OpggRaw = invoke("get_opgg_stats", args).await?;
    let data = parse_opgg_stats(&raw.augments, &raw.items)?;
    // Depo doluysa önbelleksiz devam et.
    storage::set_json(
        &key,
        &OpggCache {
            at: js_sys::Date::now(),
            raw,
        },
    );
    Ok(Some(data))
}

pub async fn request_llm_advice(settings: &LlmSettings, prompt: &str) -> Result<LlmAdviceResponse, String> {
    if !is_tauri_runtime() {
        return Ok(LlmAdviceResponse {
            ok: false,
            error: Some("LLM isteği Tauri backend üzerinden çalışır.".into()),
            ..Default::default()
        });
    }
    let request = json!({
        "provider": settings.provider,
        "apiKey": settings.api_key,
        "model": settings.model,
        "baseUrl": Some(&settings.base_url).filter(|url| !url.is_empty()),
        "prompt": prompt,
    });
    usage::metered(
        &settings.provider,
        prompt,
        invoke("request_llm_advice", json!({ "request": request })),
    )
    .await
}

pub async fn fetch_agy_models() -> Result<Vec<String>, String> {
    if !is_tauri_runtime() {
        return Ok(vec!["gemini-4-hydrogen-low".into(), "gemini-helium-low".into()]);
    }
    invoke("list_agy_models", json!({})).await
}

pub async fn toggle_overlay_window() -> Result<bool, String> {
    if !is_tauri_runtime() {
        return Ok(false);
    }
    invoke("toggle_overlay", json!({})).await
}

pub async fn set_overlay_locked(locked: bool) -> Result<(), String> {
    if !is_tauri_runtime() {
        return Ok(());
    }
    invoke("set_overlay_locked", json!({ "locked": locked })).await
}

const HUD_WIDTH: f64 = 330.0;
const HUD_POSITION_KEY: &str = "blz_hud_position";

fn window_label() -> Option<String> {
    let mut value: JsValue = web_sys::window()?.into();
    for key in ["__TAURI_INTERNALS__", "metadata", "currentWindow", "label"] {
        value = Reflect::get(&value, &JsValue::from_str(key)).ok()?;
    }
    value.as_string()
}

pub async fn fit_overlay_height(height: f64) {
    if !is_tauri_runtime() {
        return;
    }
    let value = json!({ "Logical": { "width": HUD_WIDTH, "height": height.ceil() } });
    let _ = invoke_js("plugin:window|set_size", &json!({ "label": window_label(), "value": value })).await;
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Dimensions {
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Monitor {
    pub position: Point,
    pub size: Dimensions,
}

/// Kayıtlı HUD konumu bu monitörlerden birinde görünür mü?
fn position_visible(saved: Point, monitors: &[Monitor]) -> bool {
    monitors.iter().any(|Monitor { position: p, size: s }| {
        saved.x >= p.x - 50.0 && saved.x < p.x + s.width - 80.0 && saved.y >= p.y && saved.y < p.y + s.height - 60.0
    })
}

async fn restore_position(label: Option<&str>) -> Result<(), String> {
    let Some(text) = storage::get(HUD_POSITION_KEY) else {
        return Ok(());
    };
    let saved: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    if saved.is_null() {
        return Ok(());
    }
    // Monitör çıkarılmış olabilir; ekran dışına düşecek konum kullanılmaz.
    let monitors: Vec<Monitor> = invoke("plugin:window|available_monitors", json!({})).await?;
    let Ok(point) = serde_json::from_value::<Point>(saved) else {
        return Ok(());
    };
    if position_visible(point, &monitors) {
        let args = json!({ "label": label, "value": { "Physical": point } });
        invoke_js("plugin:window|set_position", &args).await?;
    }
    Ok(())
}

/// HUD'u son bırakılan yere koyar ve taşındıkça konumu saklar.
pub async fn remember_overlay_position() -> Unlisten {
    if !is_tauri_runtime() {
        return Unlisten::noop();
    }
    let label = window_label();
    if restore_position(label.as_deref()).await.is_err() {
        storage::remove(HUD_POSITION_KEY);
    }
    listen_target("tauri://move", json!({ "kind": "Window", "label": label }), |point: Point| {
        storage::set_json(HUD_POSITION_KEY, &point);
    })
    .await
}

/// Ana pencere ile overlay ayrı webview'lardır; seçimler bu olayla eşitlenir.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectionState {
    #[serde(default)]
    pub bound_slots: BoundSlotMap,
    pub offered_ids: Vec<i64>,
    pub picked_ids: Vec<i64>,
    pub focus_ids: Vec<String>,
    pub build_style: BuildStyle,
}

pub fn broadcast_selection(state: SelectionState) {
    if is_tauri_runtime() {
        spawn_local(async move {
            let _ = emit("blz:selection", &state).await;
        });
    }
}

pub async fn listen_selection(handler: impl FnMut(SelectionState) + 'static) -> Unlisten {
    listen("blz:selection", handler).await
}

/// Yaklaşık 2,5 saniyede bir gelir; pencere simge durumundayken de aksamaz.
pub async fn listen_tick(mut on_tick: impl FnMut() + 'static) -> Unlisten {
    listen("blz:tick", move |_: Value| on_tick()).await
}

/// HUD'un F8 (göster/gizle) ve F10 (kilit) durumunu izler.
pub async fn listen_overlay_state(on_visible: impl FnMut(bool) + 'static, on_locked: impl FnMut(bool) + 'static) -> Unlisten {
    if !is_tauri_runtime() {
        return Unlisten::noop();
    }
    let (visible, locked) = futures::join!(listen("blz:overlay-toggled", on_visible), listen("blz:overlay-locked", on_locked));
    Unlisten(Some(Box::new(move || {
        visible.stop();
        locked.stop();
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_hud_position_must_land_on_a_monitor() {
        let monitors = [Monitor {
            position: Point { x: 0.0, y: 0.0 },
            size: Dimensions {
                width: 1920.0,
                height: 1080.0,
            },
        }];
        assert!(position_visible(Point { x: -50.0, y: 0.0 }, &monitors));
        assert!(!position_visible(Point { x: 1840.0, y: 10.0 }, &monitors));
        assert!(!position_visible(Point { x: 10.0, y: 1020.0 }, &monitors));
    }
}
