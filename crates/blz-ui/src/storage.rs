//! `localStorage` yardımcıları ve JSON dönüşümleri. Anahtarlar ve biçimler önceki arayüzle aynıdır.
use blz_core::engine::build_styles::BuildStyle;
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;
use wasm_bindgen::{JsError, JsValue};

/// `serde` değeri -> düz JS değeri (JSON üzerinden; sayılar ve null'lar eskisi gibi görünür).
pub fn to_js<T: Serialize + ?Sized>(value: &T) -> Result<JsValue, String> {
    let text = serde_json::to_string(value).map_err(|e| e.to_string())?;
    js_sys::JSON::parse(&text).map_err(|e| js_message(&e))
}

/// Düz JS değeri -> `serde` değeri. `undefined`, `null` sayılır.
pub fn from_js<T: DeserializeOwned>(value: &JsValue) -> Result<T, String> {
    let text = if value.is_undefined() {
        "null".to_string()
    } else {
        String::from(js_sys::JSON::stringify(value).map_err(|e| js_message(&e))?)
    };
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

/// `JSON.stringify` ile aynı metin ("5.0" yerine "5").
pub fn to_json_string<T: Serialize + ?Sized>(value: &T) -> Result<String, String> {
    let js = to_js(value)?;
    js_sys::JSON::stringify(&js).map(String::from).map_err(|e| js_message(&e))
}

/// Yakalanan JS hatasının kullanıcıya gösterilecek metni (`err.message` ya da `String(err)`).
pub fn js_message(error: &JsValue) -> String {
    if let Some(text) = error.as_string() {
        return text;
    }
    if let Ok(message) = js_sys::Reflect::get(error, &JsValue::from_str("message")) {
        if let Some(text) = message.as_string() {
            return text;
        }
    }
    let fallback: JsValue = JsError::new("bilinmeyen hata").into();
    String::from(js_sys::JsString::from(if error.is_object() { error.clone() } else { fallback }))
}

fn store() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

pub fn get(key: &str) -> Option<String> {
    store()?.get_item(key).ok().flatten()
}

/// Depo kapalı ya da doluysa sessizce geçer.
pub fn set(key: &str, value: &str) {
    let _ = try_set(key, value);
}

pub fn try_set(key: &str, value: &str) -> Result<(), String> {
    store()
        .ok_or_else(|| "localStorage yok".to_string())?
        .set_item(key, value)
        .map_err(|e| js_message(&e))
}

pub fn remove(key: &str) {
    if let Some(store) = store() {
        let _ = store.remove_item(key);
    }
}

pub fn get_json<T: DeserializeOwned>(key: &str) -> Option<T> {
    serde_json::from_str(&get(key)?).ok()
}

pub fn set_json<T: Serialize + ?Sized>(key: &str, value: &T) {
    if let Ok(text) = to_json_string(value) {
        set(key, &text);
    }
}

/// `{ ...fallback, ...JSON.parse(raw) }`; okunamazsa `fallback`.
pub fn merge_defaults<T: Serialize + DeserializeOwned + Clone>(fallback: &T, raw: &str) -> T {
    let merged = || -> Option<T> {
        let mut base = serde_json::to_value(fallback).ok()?;
        if let (Value::Object(base), Value::Object(saved)) = (&mut base, serde_json::from_str(raw).ok()?) {
            base.extend(saved);
        }
        serde_json::from_value(base).ok()
    };
    merged().unwrap_or_else(|| fallback.clone())
}

pub fn load_json_storage<T: Serialize + DeserializeOwned + Clone>(key: &str, fallback: T) -> T {
    match get(key) {
        Some(raw) if !raw.is_empty() => merge_defaults(&fallback, &raw),
        _ => fallback,
    }
}

fn build_key(champion_id: i64) -> String {
    format!("blz_build_{champion_id}")
}

/// Seçim şampiyon başına hatırlanır.
pub fn load_build_style(champion_id: i64) -> BuildStyle {
    get(&build_key(champion_id))
        .filter(|saved| !saved.is_empty())
        .and_then(|saved| BuildStyle::parse(&saved))
        .unwrap_or(BuildStyle::Auto)
}

/// Depo kapalıysa seçim bu maç için geçerli kalır.
pub fn save_build_style(champion_id: i64, style: BuildStyle) {
    if style == BuildStyle::Auto {
        remove(&build_key(champion_id));
    } else {
        set(&build_key(champion_id), style.as_str());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use blz_core::types::RiotApiSettings;

    #[test]
    fn saved_settings_override_defaults_field_by_field() {
        let fallback = RiotApiSettings {
            api_key: String::new(),
            platform: "TR1".into(),
        };
        assert_eq!(merge_defaults(&fallback, r#"{"apiKey":"x"}"#).platform, "TR1");
        assert_eq!(merge_defaults(&fallback, r#"{"apiKey":"x"}"#).api_key, "x");
        assert_eq!(merge_defaults(&fallback, "bozuk"), fallback);
        assert_eq!(merge_defaults(&fallback, "3"), fallback);
    }
}
