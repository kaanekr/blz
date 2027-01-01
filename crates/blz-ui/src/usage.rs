//! Günlük model çağrısı sayacı ve sınırı (`coachUsage.ts`).
use crate::storage;
pub use blz_core::engine::usage::{count_tokens, Usage};
use blz_core::types::LlmAdviceResponse;
use std::future::Future;

fn day() -> String {
    String::from(js_sys::Date::new_0().to_locale_date_string("sv-SE", &wasm_bindgen::JsValue::UNDEFINED))
}

fn key(provider: &str) -> String {
    format!("blz.calls.{provider}")
}

pub fn cap_key(provider: &str) -> String {
    format!("blz.limit.{provider}")
}

/// Sağlayıcının günlük soru sınırı (varsayılan 30).
pub fn cap(provider: &str) -> f64 {
    match storage::get(&cap_key(provider)) {
        // `Number(..)` kuralları: "" -> 0, sayı değilse NaN.
        Some(text) => wasm_bindgen::JsValue::from_str(&text).unchecked_into_f64(),
        None => 30.0,
    }
}

/// Bugünün sayacı; kayıt başka güne aitse sıfırdan başlar.
fn for_day(saved: Option<Usage>, day: String) -> Usage {
    match saved {
        Some(v) if v.day == day => v,
        _ => Usage { day, ..Default::default() },
    }
}

pub fn usage(provider: &str) -> Usage {
    for_day(storage::get_json(&key(provider)), day())
}

fn write(provider: &str, v: &Usage) -> Result<(), String> {
    storage::try_set(&key(provider), &storage::to_json_string(v)?)?;
    if let Ok(event) = web_sys::Event::new("blz-usage") {
        let _ = leptos::prelude::window().dispatch_event(&event);
    }
    Ok(())
}

/// `send` çağrısını sayar; sınır dolduysa hiç çalıştırmaz.
pub async fn metered(
    provider: &str,
    prompt: &str,
    send: impl Future<Output = Result<LlmAdviceResponse, String>>,
) -> Result<LlmAdviceResponse, String> {
    let mut v = usage(provider);
    if v.requests >= cap(provider) {
        return Err("Bu sağlayıcının günlük soru sınırı doldu.".into());
    }
    let estimate = (prompt.encode_utf16().count() as f64 / 4.0).ceil();
    v.requests += 1.0;
    v.unknown += 1.0;
    v.estimated_input += estimate;
    write(provider, &v)?;
    let r = send.await?;
    if let Some(t) = r.usage.as_ref().and_then(count_tokens) {
        if day() == v.day {
            v = usage(provider);
            v.input += t.input;
            v.output += t.output;
            v.thinking += t.thinking;
            v.total += t.total;
            v.unknown -= 1.0;
            v.estimated_input -= estimate;
            write(provider, &v)?;
        }
    }
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counter_resets_on_a_new_day() {
        let old = Usage {
            day: "2026-01-01".into(),
            requests: 4.0,
            ..Default::default()
        };
        assert_eq!(for_day(Some(old.clone()), "2026-01-01".into()), old);
        assert_eq!(for_day(Some(old), "2026-01-02".into()).requests, 0.0);
    }
}
