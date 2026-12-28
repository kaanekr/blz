//! Takip edilen oyuncuların maç geçmişini League istemcisinden okur.
//! Yalnızca eğitimde kullanılan alanlar döner; diğer oyuncular kimliksiz kalır.

use crate::lcu::{auth_header, discover_lcu_credentials};
use reqwest::Client;
use serde::Serialize;
use serde_json::Value;
use std::time::Duration;

/// Erken biten ya da yeniden başlatılan maçlar öğretici değildir.
const MIN_DURATION: i64 = 400;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct TrackedPlayer {
    pub puuid: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct MatchRow {
    pub champion: i64,
    pub result: f64,
    pub augments: Vec<i64>,
    pub items: Vec<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct MatchRecord {
    pub id: i64,
    pub at: i64,
    pub patch: String,
    pub mode: String,
    pub rows: Vec<MatchRow>,
}

struct Lcu {
    client: Client,
    base: String,
    auth: String,
}

impl Lcu {
    fn open() -> Result<Self, String> {
        let creds = discover_lcu_credentials().ok_or_else(|| "League istemcisi açık değil.".to_string())?;
        let client = Client::builder()
            .danger_accept_invalid_certs(true)
            // Başkasının geçmişi Riot sunucusundan gelir; ilk istek yavaş olabilir.
            .timeout(Duration::from_secs(20))
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            client,
            base: format!("https://127.0.0.1:{}", creds.port),
            auth: auth_header(&creds.password),
        })
    }

    async fn get(&self, path: &str, query: &[(&str, &str)]) -> Result<Value, String> {
        let fail = |e: reqwest::Error| {
            if e.is_timeout() {
                "İstemci zamanında yanıt vermedi.".to_string()
            } else {
                format!("İstemci isteği reddetti: {}", e.without_url())
            }
        };
        self.client
            .get(format!("{}{}", self.base, path))
            .query(query)
            .header("Authorization", &self.auth)
            .send()
            .await
            .and_then(|r| r.error_for_status())
            .map_err(fail)?
            .json()
            .await
            .map_err(fail)
    }
}

fn valid_puuid(puuid: &str) -> bool {
    !puuid.is_empty() && puuid.len() <= 100 && puuid.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

pub async fn list_friends() -> Result<Vec<TrackedPlayer>, String> {
    let raw = Lcu::open()?.get("/lol-chat/v1/friends", &[]).await?;
    let mut friends: Vec<TrackedPlayer> = raw
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| {
            let puuid = f["puuid"].as_str().filter(|p| valid_puuid(p))?;
            let name = f["gameName"].as_str().filter(|n| !n.is_empty())?;
            Some(TrackedPlayer {
                puuid: puuid.to_string(),
                name: format!("{}#{}", name, f["gameTag"].as_str().unwrap_or("")),
            })
        })
        .collect();
    friends.sort_by_key(|f| f.name.to_lowercase());
    Ok(friends)
}

pub async fn find_player(game_name: &str, tag_line: &str) -> Result<TrackedPlayer, String> {
    let raw = Lcu::open()?
        .get("/lol-summoner/v1/alias/lookup", &[("gameName", game_name), ("tagLine", tag_line)])
        .await
        .map_err(|e| format!("{game_name}#{tag_line} bulunamadı. {e}"))?;
    let puuid = raw["puuid"]
        .as_str()
        .filter(|p| valid_puuid(p))
        .ok_or_else(|| format!("{game_name}#{tag_line} bulunamadı."))?;
    Ok(TrackedPlayer {
        puuid: puuid.to_string(),
        name: format!("{game_name}#{tag_line}"),
    })
}

fn mode_of(game: &Value) -> Option<&'static str> {
    match game["gameMode"].as_str()? {
        "KIWI" => Some("aram_mayhem"),
        "ARAM" => Some("aram"),
        "CHERRY" => Some("arena"),
        _ => None,
    }
}

/// Eğitime uygun mu: desteklenen mod, eşleştirmeli (özel oyun değil) ve yarıda kalmamış.
fn is_useful(game: &Value) -> bool {
    mode_of(game).is_some()
        && game["gameType"] == "MATCHED_GAME"
        && game["gameDuration"].as_i64().unwrap_or(0) >= MIN_DURATION
}

/// Son maçların kimlikleri. İstemci kişi başına en çok 20 maç verir.
pub async fn list_matches(puuid: &str) -> Result<Vec<i64>, String> {
    if !valid_puuid(puuid) {
        return Err("Geçersiz oyuncu kimliği.".to_string());
    }
    let raw = Lcu::open()?
        .get(
            &format!("/lol-match-history/v1/products/lol/{puuid}/matches"),
            &[("begIndex", "0"), ("endIndex", "19")],
        )
        .await?;
    Ok(raw["games"]["games"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|g| is_useful(g))
        .filter_map(|g| g["gameId"].as_i64())
        .collect())
}

pub async fn get_match(id: i64, tracked: &[String]) -> Result<Option<MatchRecord>, String> {
    let raw = Lcu::open()?.get(&format!("/lol-match-history/v1/games/{id}"), &[]).await?;
    Ok(parse_match(&raw, tracked))
}

fn parse_match(game: &Value, tracked: &[String]) -> Option<MatchRecord> {
    if !is_useful(game) {
        return None;
    }
    let mode = mode_of(game)?;
    let players = game["participants"].as_array()?;
    let placement = |p: &Value| p["stats"]["subteamPlacement"].as_i64().unwrap_or(0);
    let last = players.iter().map(placement).max().unwrap_or(0);
    let numbers = |stats: &Value, prefix: &str, range: std::ops::RangeInclusive<u8>| -> Vec<i64> {
        range
            .filter_map(|i| stats[format!("{prefix}{i}")].as_i64())
            .filter(|&id| id > 0)
            .collect()
    };
    let rows = players
        .iter()
        .filter_map(|p| {
            let stats = &p["stats"];
            let result = if mode == "arena" {
                let place = placement(p);
                if place < 1 || last < 2 {
                    return None;
                }
                1.0 - (place - 1) as f64 / (last - 1) as f64
            } else if stats["win"].as_bool()? {
                1.0
            } else {
                0.0
            };
            let by = game["participantIdentities"]
                .as_array()?
                .iter()
                .find(|i| i["participantId"] == p["participantId"])
                .and_then(|i| i["player"]["puuid"].as_str())
                .filter(|id| tracked.iter().any(|t| t == id))
                .map(str::to_string);
            Some(MatchRow {
                champion: p["championId"].as_i64()?,
                result,
                augments: numbers(stats, "playerAugment", 1..=6),
                items: numbers(stats, "item", 0..=6),
                by,
            })
        })
        .collect();
    let version = game["gameVersion"].as_str()?;
    Some(MatchRecord {
        id: game["gameId"].as_i64()?,
        at: game["gameCreation"].as_i64().unwrap_or(0),
        patch: version.split('.').take(2).collect::<Vec<_>>().join("."),
        mode: mode.to_string(),
        rows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn game(mode: &str) -> Value {
        json!({
            "gameId": 7, "gameCreation": 5, "gameMode": mode, "gameType": "MATCHED_GAME",
            "gameDuration": 900, "gameVersion": "16.24.1.2",
            "participantIdentities": [
                { "participantId": 1, "player": { "puuid": "dost", "gameName": "X" } },
                { "participantId": 2, "player": { "puuid": "yabanci", "gameName": "Y" } }
            ],
            "participants": [
                { "participantId": 1, "championId": 799, "stats": { "win": true, "subteamPlacement": 2, "item0": 3089, "item1": 0, "playerAugment1": 1996, "playerAugment2": 0 } },
                { "participantId": 2, "championId": 29, "stats": { "win": false, "subteamPlacement": 3 } }
            ]
        })
    }

    #[test]
    fn keeps_only_tracked_identities() {
        let m = parse_match(&game("KIWI"), &["dost".to_string()]).unwrap();
        assert_eq!((m.mode.as_str(), m.patch.as_str()), ("aram_mayhem", "16.24"));
        assert_eq!(m.rows[0].by.as_deref(), Some("dost"));
        assert_eq!((m.rows[0].result, &m.rows[0].items, &m.rows[0].augments), (1.0, &vec![3089], &vec![1996]));
        assert_eq!((m.rows[1].by.clone(), m.rows[1].result), (None, 0.0));
        let text = serde_json::to_string(&m).unwrap();
        assert!(!text.contains("yabanci") && !text.contains("gameName"));
    }

    #[test]
    fn arena_result_is_the_placement() {
        let m = parse_match(&game("CHERRY"), &[]).unwrap();
        assert_eq!((m.rows[0].result, m.rows[1].result), (0.5, 0.0));
    }

    #[test]
    fn skips_customs_remakes_and_other_modes() {
        let with = |key: &str, value: Value| {
            let mut g = game("KIWI");
            g[key] = value;
            parse_match(&g, &[])
        };
        assert!(with("gameType", json!("CUSTOM_GAME")).is_none());
        assert!(with("gameDuration", json!(120)).is_none());
        assert!(with("gameMode", json!("CLASSIC")).is_none());
        assert!(!valid_puuid("../x") && !valid_puuid("") && valid_puuid("aB-1_c"));
    }

    /// Açık League istemcisi ister: cargo test --lib live_history -- --ignored --nocapture
    #[tokio::test]
    #[ignore]
    async fn live_history() {
        let friends = list_friends().await.unwrap();
        println!("arkadas {}", friends.len());
        let mut read = 0;
        for friend in friends.iter().take(8) {
            let Ok(ids) = list_matches(&friend.puuid).await else { continue };
            println!("uygun mac {}", ids.len());
            if let Some(&id) = ids.first() {
                let m = get_match(id, &[friend.puuid.clone()]).await.unwrap().unwrap();
                println!("{} {} satir {} takip {}", m.mode, m.patch, m.rows.len(), m.rows.iter().filter(|r| r.by.is_some()).count());
                read += 1;
            }
            if read == 2 {
                break;
            }
        }
        assert!(read > 0);
    }
}
