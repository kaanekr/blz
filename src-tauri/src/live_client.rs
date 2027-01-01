use crate::models::{GameMode, LiveGameSnapshot, LiveItem, LivePlayer};
use reqwest::Client;
use serde_json::Value;
use std::time::Duration;

const LIVE_CLIENT_URL: &str = "https://127.0.0.1:2999/liveclientdata/allgamedata";

pub fn parse_live_game_json(json: &Value) -> LiveGameSnapshot {
    let raw_mode = json
        .pointer("/gameData/gameMode")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let game_time = json
        .pointer("/gameData/gameTime")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let current_gold = json
        .pointer("/activePlayer/currentGold")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);

    let active_riot_id = json
        .pointer("/activePlayer/riotId")
        .and_then(|v| v.as_str())
        .or_else(|| {
            json.pointer("/activePlayer/summonerName")
                .and_then(|v| v.as_str())
        })
        .unwrap_or("")
        .to_string();

    let mut active_champion = String::new();
    let mut active_team = String::new();
    let mut players = Vec::new();

    if let Some(arr) = json.get("allPlayers").and_then(|v| v.as_array()) {
        for p in arr {
            let riot_id = p
                .get("riotId")
                .and_then(|v| v.as_str())
                .or_else(|| p.get("summonerName").and_then(|v| v.as_str()))
                .unwrap_or("")
                .to_string();
            let champion_name = p
                .get("championName")
                .and_then(|v| v.as_str())
                .unwrap_or("Unknown")
                .to_string();
            let raw_champion_name = p
                .get("rawChampionName")
                .and_then(|v| v.as_str())
                .unwrap_or(&champion_name)
                .to_string();
            let team = p
                .get("team")
                .and_then(|v| v.as_str())
                .unwrap_or("ORDER")
                .to_string();
            let is_active = !active_riot_id.is_empty() && riot_id == active_riot_id;

            if is_active {
                active_champion = champion_name.clone();
                active_team = team.clone();
            }

            let level = p.get("level").and_then(|v| v.as_i64()).unwrap_or(1);
            let kills = p.pointer("/scores/kills").and_then(|v| v.as_i64()).unwrap_or(0);
            let deaths = p.pointer("/scores/deaths").and_then(|v| v.as_i64()).unwrap_or(0);
            let assists = p.pointer("/scores/assists").and_then(|v| v.as_i64()).unwrap_or(0);
            let creep_score = p
                .pointer("/scores/creepScore")
                .and_then(|v| v.as_i64())
                .unwrap_or(0);

            let mut items = Vec::new();
            if let Some(item_arr) = p.get("items").and_then(|v| v.as_array()) {
                for it in item_arr {
                    items.push(LiveItem {
                        item_id: it.get("itemID").and_then(|v| v.as_i64()).unwrap_or(0),
                        display_name: it
                            .get("displayName")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                        count: it.get("count").and_then(|v| v.as_i64()).unwrap_or(1),
                        price: it.get("price").and_then(|v| v.as_i64()).unwrap_or(0),
                    });
                }
            }

            players.push(LivePlayer {
                riot_id,
                champion_name,
                raw_champion_name,
                team,
                is_active_player: is_active,
                level,
                kills,
                deaths,
                assists,
                creep_score,
                items,
            });
        }
    }

    LiveGameSnapshot {
        game_window_open: false,
        map_id: json.pointer("/gameData/mapNumber").and_then(Value::as_i64),
        connected: true,
        game_mode: GameMode::from_riot_mode(&raw_mode, None),
        raw_game_mode: raw_mode,
        game_time,
        current_gold,
        active_champion,
        active_team,
        players,
        error: None,
    }
}

pub async fn poll_live_game() -> LiveGameSnapshot {
    let Ok(client) = Client::builder()
        .danger_accept_invalid_certs(true)
        .timeout(Duration::from_millis(1200))
        .build()
    else {
        return LiveGameSnapshot {
            error: Some("Live Client HTTP istemcisi başlatılamadı.".to_string()),
            ..Default::default()
        };
    };

    let Ok(resp) = client.get(LIVE_CLIENT_URL).send().await else {
        return LiveGameSnapshot {
            error: Some("Aktif maç yok (127.0.0.1:2999 yanıt vermiyor).".to_string()),
            ..Default::default()
        };
    };

    if !resp.status().is_success() {
        return LiveGameSnapshot {
            error: Some(format!("Live Client API durumu: {}", resp.status())),
            ..Default::default()
        };
    }

    match resp.json::<Value>().await {
        Ok(json) => parse_live_game_json(&json),
        Err(e) => LiveGameSnapshot {
            error: Some(format!("Live Client JSON ayrıştırma hatası: {}", e)),
            ..Default::default()
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_arena_live_payload() {
        let sample = serde_json::json!({
            "activePlayer": {
                "riotId": "Avenox#TR1",
                "currentGold": 3250.0
            },
            "gameData": {
                "gameMode": "CHERRY",
                "gameTime": 412.5
            },
            "allPlayers": [
                {
                    "riotId": "Avenox#TR1",
                    "championName": "Kai'Sa",
                    "rawChampionName": "game_character_displayname_Kaisa",
                    "team": "ORDER",
                    "level": 11,
                    "scores": { "kills": 6, "deaths": 2, "assists": 4, "creepScore": 0 },
                    "items": [
                        { "itemID": 3072, "displayName": "Bloodthirster", "count": 1, "price": 3400 }
                    ]
                },
                {
                    "riotId": "Enemy#TR1",
                    "championName": "Dr. Mundo",
                    "rawChampionName": "game_character_displayname_DrMundo",
                    "team": "CHAOS",
                    "level": 12,
                    "scores": { "kills": 9, "deaths": 1, "assists": 2, "creepScore": 0 },
                    "items": [
                        { "itemID": 3084, "displayName": "Heartsteel", "count": 1, "price": 3000 }
                    ]
                }
            ]
        });

        let snap = parse_live_game_json(&sample);
        assert!(snap.connected);
        assert_eq!(snap.game_mode, GameMode::Arena);
        assert_eq!(snap.active_champion, "Kai'Sa");
        assert_eq!(snap.players.len(), 2);
        assert_eq!(snap.players[1].items[0].item_id, 3084);
    }
}
