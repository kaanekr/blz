//! Takip edilen oyuncular ve indirilen maçlar (`training.ts`).
use crate::bridge::{self, is_tauri_runtime};
use crate::{hooks, storage};
use blz_core::engine::learning::{train_model, LearnedModel, MatchRecord};
pub use blz_core::engine::usage::{parse_player_input, TrackedPlayer};
use leptos::prelude::*;
use serde::de::DeserializeOwned;
use serde::Serialize;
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
        matches: read(MATCHES, Vec::new()),
        synced_at: read(SYNCED, 0.0),
    }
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

pub fn add_player(player: TrackedPlayer) {
    let mut players = load().players;
    players.retain(|p| p.puuid != player.puuid);
    players.push(player);
    let _ = write(PLAYERS, &players);
}

/// Oyuncuyu çıkarır, maçlardaki kimliğini de siler.
pub fn remove_player(puuid: &str) {
    let TrainingData {
        mut players, mut matches, ..
    } = load();
    players.retain(|p| p.puuid != puuid);
    let _ = write(PLAYERS, &players);
    for row in matches.iter_mut().flat_map(|m| &mut m.rows) {
        if row.by.as_deref() == Some(puuid) {
            row.by = None;
        }
    }
    let _ = write(MATCHES, &matches);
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
    let known: HashMap<i64, MatchRecord> = load().matches.into_iter().map(|m| (m.id, m)).collect();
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
        if !known.contains_key(&id) {
            *added += 1;
        }
        // `Map.set`: aynı kimlik yerinde güncellenir.
        match fresh.iter_mut().find(|m| m.id == id) {
            Some(slot) => *slot = record,
            None => fresh.push(record),
        }
    }
    // Eşitleme sürerken çıkarılan oyuncunun kimliği geri yazılmasın.
    let current = load();
    if fresh.is_empty() || !current.players.iter().any(|p| p.puuid == player.puuid) {
        return Ok(());
    }
    write(MATCHES, &merge_matches(current.matches, fresh))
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
}
