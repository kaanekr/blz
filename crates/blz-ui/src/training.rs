//! Takip edilen oyuncular ve indirilen maçlar.
use crate::bridge::{self, is_tauri_runtime};
use crate::{hooks, storage};
use blz_core::engine::learning::{train_model, LearnedModel, MatchRecord};
pub use blz_core::engine::usage::{parse_player_input, TrackedPlayer};
use leptos::prelude::*;
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use wasm_bindgen::JsCast;

pub use bridge::{find_player, list_friends};

#[derive(Debug, Clone, PartialEq)]
pub struct TrainingData {
    pub enabled: bool,
    pub players: Vec<TrackedPlayer>,
    pub matches: Vec<MatchRecord>,
    /// Son başarılı eşitleme (ms).
    pub synced_at: f64,
}

const ENABLED: &str = "blz_train_on";
const PLAYERS: &str = "blz_train_players";
const MATCHES: &str = "blz_train_matches";
const SYNCED: &str = "blz_train_synced";
/// Maç başına yaklaşık 1 KB; tarayıcı deposunun sınırının çok altında kalır.
const MAX_MATCHES: usize = 1500;
const CHANGED: &str = "blz:training";

fn read<T: DeserializeOwned>(key: &str, fallback: T) -> T {
    storage::get_json::<Option<T>>(key).flatten().unwrap_or(fallback)
}

pub fn load() -> TrainingData {
    TrainingData {
        enabled: read(ENABLED, true),
        players: read(PLAYERS, Vec::new()),
        matches: stored_matches().map(|s| s.records).unwrap_or_default(),
        synced_at: read(SYNCED, 0.0),
    }
}

const UNREADABLE: &str = "Kayıtlı maçlar okunamadı; verinin üzerine yazılmadı.";

/// Depodaki maçlar. Okunamayan kayıtlar ham halleriyle saklanır ve geri yazılır.
#[derive(Debug, Default)]
struct StoredMatches {
    records: Vec<MatchRecord>,
    unreadable: Vec<Value>,
}

impl StoredMatches {
    /// Kayıt yoksa (ya da "null") boş. Metnin tamamı okunamıyorsa hata: çağıran üzerine yazmamalı.
    fn parse(raw: Option<&str>) -> Result<Self, String> {
        let rows = match raw {
            Some(text) => serde_json::from_str::<Option<Vec<Value>>>(text).map_err(|_| UNREADABLE.to_string())?,
            None => None,
        };
        let mut stored = Self::default();
        for row in rows.into_iter().flatten() {
            match MatchRecord::deserialize(&row) {
                Ok(record) => stored.records.push(record),
                Err(_) => stored.unreadable.push(row),
            }
        }
        Ok(stored)
    }

    fn has_unreadable(&self, id: i64) -> bool {
        self.unreadable.iter().any(|row| row["id"].as_i64() == Some(id))
    }

    /// Yeniden indirilen maç, aynı kimlikli okunamayan kaydın da yerine geçer.
    fn merge(&mut self, fresh: Vec<MatchRecord>) {
        let ids: HashSet<i64> = fresh.iter().map(|m| m.id).collect();
        self.unreadable
            .retain(|row| !row["id"].as_i64().is_some_and(|id| ids.contains(&id)));
        self.records = merge_matches(std::mem::take(&mut self.records), fresh);
    }

    /// Oyuncunun kimliğini okunamayan kayıtlar dahil hepsinden siler.
    fn forget_player(&mut self, puuid: &str) {
        for row in self.records.iter_mut().flat_map(|m| &mut m.rows) {
            if row.by.as_deref() == Some(puuid) {
                row.by = None;
            }
        }
        for record in &mut self.unreadable {
            let Some(rows) = record.get_mut("rows").and_then(Value::as_array_mut) else {
                continue;
            };
            for row in rows.iter_mut().filter_map(Value::as_object_mut) {
                if row.get("by").and_then(Value::as_str) == Some(puuid) {
                    row.remove("by");
                }
            }
        }
    }

    /// Depoya yazılacak dizi: okunabilenler, ardından ham kayıtlar.
    fn to_rows(&self) -> Result<Vec<Value>, String> {
        let mut rows = self
            .records
            .iter()
            .map(|m| serde_json::to_value(m).map_err(|e| e.to_string()))
            .collect::<Result<Vec<_>, _>>()?;
        rows.extend(self.unreadable.iter().cloned());
        Ok(rows)
    }
}

fn stored_matches() -> Result<StoredMatches, String> {
    StoredMatches::parse(storage::get(MATCHES).as_deref())
}

fn write<T: Serialize + ?Sized>(key: &str, value: &T) -> Result<(), String> {
    storage::try_set(key, &storage::to_json_string(value)?)?;
    if let Ok(event) = web_sys::Event::new(CHANGED) {
        let _ = window().dispatch_event(&event);
    }
    Ok(())
}

#[derive(Debug, Clone, Copy)]
pub struct Training {
    pub data: Signal<TrainingData>,
    pub model: Signal<Option<LearnedModel>>,
}

/// Veriyi ve ondan eğitilen modeli verir; başka pencerede değişince de güncellenir.
pub fn use_training() -> Training {
    let data = RwSignal::new(load());
    hooks::window_listener(CHANGED, move |_| data.set(load()));
    hooks::window_listener("storage", move |event| {
        let key = event.unchecked_into::<web_sys::StorageEvent>().key();
        if key.is_some_and(|k| k.starts_with("blz_train_")) {
            data.set(load());
        }
    });
    let model = Memo::new(move |_| {
        data.with(|d| {
            (d.enabled && !d.matches.is_empty()).then(|| {
                let tracked: HashSet<String> = d.players.iter().map(|p| p.puuid.clone()).collect();
                train_model(&d.matches, &tracked)
            })
        })
    });
    Training {
        data: data.into(),
        model: model.into(),
    }
}

pub fn set_training_enabled(on: bool) {
    let _ = write(ENABLED, &on);
}

const PLAYERS_UNREADABLE: &str = "Takip edilen oyuncular okunamadı; listenin üzerine yazılmadı.";

/// Depodaki oyuncular. Metin okunamıyorsa hata: çağıran üzerine yazmamalı.
fn parse_players(raw: Option<&str>) -> Result<Vec<TrackedPlayer>, String> {
    let players = raw.map(serde_json::from_str::<Option<Vec<TrackedPlayer>>>).transpose();
    Ok(players.map_err(|_| PLAYERS_UNREADABLE.to_string())?.flatten().unwrap_or_default())
}

fn stored_players() -> Result<Vec<TrackedPlayer>, String> {
    parse_players(storage::get(PLAYERS).as_deref())
}

pub fn add_player(player: TrackedPlayer) -> Result<(), String> {
    let mut players = stored_players()?;
    players.retain(|p| p.puuid != player.puuid);
    players.push(player);
    write(PLAYERS, &players)
}

/// Oyuncuyu çıkarır, maçlardaki kimliğini de siler.
pub fn remove_player(puuid: &str) -> Result<(), String> {
    let mut players = stored_players()?;
    players.retain(|p| p.puuid != puuid);
    write(PLAYERS, &players)?;
    let mut matches = stored_matches()?;
    matches.forget_player(puuid);
    write(MATCHES, &matches.to_rows()?)
}

thread_local! {
    static RUNNING: Cell<bool> = const { Cell::new(false) };
}

struct Running;

impl Drop for Running {
    fn drop(&mut self) {
        RUNNING.set(false);
    }
}

/// Yeni maçları eskilerin yerine koyar, yeniden eskiye sıralar ve sınırda keser.
fn merge_matches(current: Vec<MatchRecord>, fresh: Vec<MatchRecord>) -> Vec<MatchRecord> {
    let ids: HashSet<i64> = fresh.iter().map(|m| m.id).collect();
    let mut merged: Vec<MatchRecord> = current.into_iter().filter(|m| !ids.contains(&m.id)).collect();
    merged.extend(fresh);
    merged.sort_by(|a, b| blz_core::js::desc(a.at, b.at));
    merged.truncate(MAX_MATCHES);
    merged
}

async fn sync_player(player: &TrackedPlayer, tracked: &[String], added: &mut usize) -> Result<(), String> {
    let ids = bridge::list_player_matches(&player.puuid).await?;
    let mut stored = stored_matches()?;
    let known: HashMap<i64, MatchRecord> = std::mem::take(&mut stored.records).into_iter().map(|m| (m.id, m)).collect();
    let mut fresh: Vec<MatchRecord> = Vec::new();
    for id in ids {
        // Oyuncu sonradan eklendiyse eski kayıtta işaretli değildir; maç yeniden okunur.
        if known
            .get(&id)
            .is_some_and(|m| m.rows.iter().any(|r| r.by.as_deref() == Some(player.puuid.as_str())))
        {
            continue;
        }
        let Some(record) = bridge::get_match_record(id, tracked).await? else {
            continue;
        };
        if !known.contains_key(&id) && !stored.has_unreadable(id) {
            *added += 1;
        }
        // `Map.set`: aynı kimlik yerinde güncellenir.
        match fresh.iter_mut().find(|m| m.id == id) {
            Some(slot) => *slot = record,
            None => fresh.push(record),
        }
    }
    // Eşitleme sürerken çıkarılan oyuncunun kimliği geri yazılmasın.
    if fresh.is_empty() || !load().players.iter().any(|p| p.puuid == player.puuid) {
        return Ok(());
    }
    let mut current = stored_matches()?;
    current.merge(fresh);
    write(MATCHES, &current.to_rows()?)
}

/// Takip edilenlerin yeni maçlarını indirir. İstemci yalnızca son 20 maçı verdiği için birikenler saklanır.
pub async fn sync_matches(on_progress: impl Fn(String)) -> Result<String, String> {
    if !is_tauri_runtime() {
        return Err("Maç geçmişi yalnızca masaüstü uygulamasında okunur.".into());
    }
    if RUNNING.get() {
        return Ok("Eşitleme zaten sürüyor.".into());
    }
    RUNNING.set(true);
    let _running = Running;
    let players = load().players;
    if players.is_empty() {
        return Err("Önce en az bir oyuncu ekle.".into());
    }
    // Depo okunamıyorsa hiç indirme; `write` da üzerine yazmaz.
    stored_matches()?;
    let tracked: Vec<String> = players.iter().map(|p| p.puuid.clone()).collect();
    let mut failed: Vec<&str> = Vec::new();
    let mut added = 0;
    for (i, player) in players.iter().enumerate() {
        on_progress(format!("{}/{} oyuncu okunuyor: {}", i + 1, players.len(), player.name));
        if let Err(error) = sync_player(player, &tracked, &mut added).await {
            web_sys::console::warn_2(&"[BLZ] geçmiş okunamadı".into(), &error.into());
            failed.push(&player.name);
        }
    }
    if failed.len() < players.len() {
        write(SYNCED, &js_sys::Date::now())?;
    }
    let miss = if failed.is_empty() {
        String::new()
    } else {
        format!(" Okunamayan: {}.", failed.join(", "))
    };
    Ok(format!("{added} yeni maç eklendi.{miss}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use blz_core::types::GameMode;

    fn record(id: i64, at: f64) -> MatchRecord {
        MatchRecord {
            id,
            at,
            patch: String::new(),
            mode: GameMode::Aram,
            rows: Vec::new(),
        }
    }

    #[test]
    fn fresh_matches_replace_old_ones_newest_first() {
        let merged = merge_matches(vec![record(1, 10.0), record(2, 20.0)], vec![record(1, 30.0), record(3, 5.0)]);
        assert_eq!(merged.iter().map(|m| m.id).collect::<Vec<_>>(), [1, 2, 3]);
        assert_eq!(merged[0].at, 30.0);
    }

    #[test]
    fn unreadable_players_are_not_treated_as_empty() {
        assert!(parse_players(Some("{bozuk")).is_err());
        assert!(parse_players(None).unwrap().is_empty());
        assert!(parse_players(Some("null")).unwrap().is_empty());
    }

    const GOOD: &str = r#"{"id":1,"at":10,"patch":"16.24","mode":"aram","rows":[]}"#;
    const BAD: &str = r#"{"id":2,"at":20,"mode":"yeni_mod","rows":[{"champion":1,"by":"p1"},{"by":"p2"}],"extra":true}"#;

    fn stored(raw: &str) -> StoredMatches {
        StoredMatches::parse(Some(raw)).expect("dizi okunur")
    }

    fn value(text: &str) -> Value {
        serde_json::from_str(text).expect("geçerli JSON")
    }

    #[test]
    fn records_are_read_one_by_one() {
        let s = stored(&format!("[{GOOD},{BAD},7]"));
        assert_eq!(s.records.iter().map(|m| m.id).collect::<Vec<_>>(), [1]);
        assert_eq!(s.unreadable, [value(BAD), value("7")]);
        assert!(s.has_unreadable(2) && !s.has_unreadable(1));
    }

    #[test]
    fn unreadable_records_are_written_back_untouched() {
        let mut s = stored(&format!("[{BAD},{GOOD}]"));
        s.merge(vec![record(3, 30.0)]);
        let rows = s.to_rows().expect("yazılır");
        assert_eq!(rows.len(), 3);
        assert_eq!(rows.last(), Some(&value(BAD)));
        let again = stored(&serde_json::to_string(&rows).expect("metin"));
        assert_eq!(again.records.iter().map(|m| m.id).collect::<Vec<_>>(), [3, 1]);
        assert_eq!(again.unreadable, [value(BAD)]);
    }

    #[test]
    fn a_downloaded_match_replaces_its_unreadable_copy() {
        let mut s = stored(&format!("[{BAD}]"));
        s.merge(vec![record(2, 20.0)]);
        assert!(s.unreadable.is_empty());
        assert_eq!(s.records, [record(2, 20.0)]);
    }

    #[test]
    fn removing_a_player_also_clears_unreadable_records() {
        let mut s = stored(&format!("[{BAD}]"));
        s.forget_player("p1");
        assert_eq!(s.unreadable[0]["rows"], value(r#"[{"champion":1},{"by":"p2"}]"#));
        assert_eq!(s.unreadable[0]["extra"], value("true"));
    }

    #[test]
    fn missing_storage_is_empty_but_unreadable_text_is_an_error() {
        for raw in [None, Some("null"), Some("[]")] {
            let s = StoredMatches::parse(raw).expect("boş");
            assert!(s.records.is_empty() && s.unreadable.is_empty());
        }
        for raw in ["", "[{\"id\":1", "{}", "3", "\"x\""] {
            assert!(StoredMatches::parse(Some(raw)).is_err(), "{raw}");
        }
    }
}
