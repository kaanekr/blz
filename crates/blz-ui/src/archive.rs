//! Maç kayıtlarının IndexedDB deposu (`replay.ts`). Depo "blz-replay": "matches" (kimlik -> oturum),
//! "ticks" ([kimlik, sıra] -> karar anı). Eski kayıtlarda `Session.stats` JS `Map`/`Set` içerir.
use crate::storage::{from_js, js_message, to_js};
use blz_core::engine::replay::{Session, Tick};
use js_sys::{Array, Promise, Reflect};
use serde::Serialize;
use std::cell::RefCell;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{IdbDatabase, IdbKeyRange, IdbObjectStore, IdbRequest, IdbTransaction, IdbTransactionMode};

thread_local! {
    static DATABASE: RefCell<Option<IdbDatabase>> = const { RefCell::new(None) };
}

async fn read(request: &IdbRequest) -> Result<JsValue, String> {
    let done = Promise::new(&mut |ok, fail| {
        request.set_onsuccess(Some(&ok));
        request.set_onerror(Some(&fail));
    });
    if JsFuture::from(done).await.is_err() {
        return Err(request_error(request.error()));
    }
    request.result().map_err(|e| js_message(&e))
}

fn request_error(error: Result<Option<web_sys::DomException>, JsValue>) -> String {
    match error {
        Ok(Some(e)) => format!("{}: {}", e.name(), e.message()),
        Ok(None) => "IndexedDB hatası".into(),
        Err(e) => js_message(&e),
    }
}

async fn database() -> Result<IdbDatabase, String> {
    if let Some(db) = DATABASE.with_borrow(Clone::clone) {
        return Ok(db);
    }
    let factory = leptos::prelude::window()
        .indexed_db()
        .map_err(|e| js_message(&e))?
        .ok_or("IndexedDB yok")?;
    let request = factory.open_with_u32("blz-replay", 1).map_err(|e| js_message(&e))?;
    let upgrading = request.clone();
    let upgrade = Closure::<dyn FnMut()>::new(move || {
        if let Ok(db) = upgrading.result().map(|r| r.unchecked_into::<IdbDatabase>()) {
            let _ = db.create_object_store("matches");
            let _ = db.create_object_store("ticks");
        }
    });
    request.set_onupgradeneeded(Some(upgrade.as_ref().unchecked_ref()));
    let db: IdbDatabase = read(&request).await?.unchecked_into();
    request.set_onupgradeneeded(None);
    DATABASE.set(Some(db.clone()));
    Ok(db)
}

fn both_stores(db: &IdbDatabase) -> Result<(IdbTransaction, IdbObjectStore, IdbObjectStore), String> {
    let names = Array::of2(&"matches".into(), &"ticks".into());
    let tx = db
        .transaction_with_str_sequence_and_mode(&names, IdbTransactionMode::Readwrite)
        .map_err(|e| js_message(&e))?;
    let matches = tx.object_store("matches").map_err(|e| js_message(&e))?;
    let ticks = tx.object_store("ticks").map_err(|e| js_message(&e))?;
    Ok((tx, matches, ticks))
}

fn store(db: &IdbDatabase, name: &str) -> Result<IdbObjectStore, String> {
    db.transaction_with_str(name)
        .and_then(|tx| tx.object_store(name))
        .map_err(|e| js_message(&e))
}

fn range(id: &str) -> Result<IdbKeyRange, String> {
    const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;
    let id = JsValue::from_str(id);
    IdbKeyRange::bound(&Array::of2(&id, &0.into()), &Array::of2(&id, &MAX_SAFE_INTEGER.into())).map_err(|e| js_message(&e))
}

/// Oturum nesnesi eski biçimde yazılır: istatistik tabloları `Map`, öne çıkan eşyalar `Set`.
fn session_to_js(session: &Session) -> Result<JsValue, String> {
    let serializer = serde_wasm_bindgen::Serializer::new().serialize_missing_as_null(true);
    let value = session.serialize(&serializer).map_err(|e| e.to_string())?;
    if session.stats.is_some() {
        let key = JsValue::from_str("built");
        let stats = Reflect::get(&value, &"stats".into()).map_err(|e| js_message(&e))?;
        let built = Reflect::get(&stats, &key).map_err(|e| js_message(&e))?;
        Reflect::set(&stats, &key, &js_sys::Set::new(&built)).map_err(|e| js_message(&e))?;
    }
    Ok(value)
}

/// İstatistiği okunamayan oturum listeden düşmez; yalnızca istatistiksiz açılır.
fn session_from_js(value: JsValue) -> Option<Session> {
    serde_wasm_bindgen::from_value(value.clone()).ok().or_else(|| {
        Reflect::set(&value, &"stats".into(), &JsValue::NULL).ok()?;
        serde_wasm_bindgen::from_value(value).ok()
    })
}

/// Karar anını yazar; `meta` ise oturum bilgisini de günceller.
pub async fn append_tick(session: &Session, tick: &Tick, serial: u32, meta: bool) -> Result<(), String> {
    let db = database().await?;
    let (tx, matches, ticks) = both_stores(&db)?;
    if meta {
        matches
            .put_with_key(&session_to_js(session)?, &session.id.as_str().into())
            .map_err(|e| js_message(&e))?;
    }
    let key = Array::of2(&session.id.as_str().into(), &serial.into());
    ticks.put_with_key(&to_js(tick)?, &key).map_err(|e| js_message(&e))?;
    let done = Promise::new(&mut |ok, fail| {
        tx.set_oncomplete(Some(&ok));
        tx.set_onabort(Some(&fail));
    });
    match JsFuture::from(done).await {
        Ok(_) => Ok(()),
        Err(_) => Err(tx
            .error()
            .map_or_else(|| "IndexedDB hatası".into(), |e| format!("{}: {}", e.name(), e.message()))),
    }
}

/// Bütün oturumlar, yeniden eskiye.
pub async fn archive() -> Result<Vec<Session>, String> {
    let db = database().await?;
    let request = store(&db, "matches")?.get_all().map_err(|e| js_message(&e))?;
    let rows: Array = read(&request).await?.unchecked_into();
    let mut sessions: Vec<Session> = rows.iter().filter_map(session_from_js).collect();
    sessions.sort_by(|a, b| blz_core::js::desc(a.start, b.start));
    Ok(sessions)
}

/// Bir maçın karar anları, sırayla.
pub async fn load_ticks(id: &str) -> Result<Vec<Tick>, String> {
    let db = database().await?;
    let request = store(&db, "ticks")?
        .get_all_with_key(&range(id)?.into())
        .map_err(|e| js_message(&e))?;
    let rows: Array = read(&request).await?.unchecked_into();
    Ok(rows.iter().filter_map(|row| from_js(&row).ok()).collect())
}

pub async fn forget(id: &str) -> Result<(), String> {
    let db = database().await?;
    let (_tx, matches, ticks) = both_stores(&db)?;
    matches.delete(&id.into()).map_err(|e| js_message(&e))?;
    let request = ticks.delete(&range(id)?.into()).map_err(|e| js_message(&e))?;
    read(&request).await?;
    Ok(())
}
