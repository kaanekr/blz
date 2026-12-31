use crate::models::{ChampSelectPlayer, ChampSelectState, GameMode, ItemSetPayload, LcuStatus};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use reqwest::Client;
use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct LcuCredentials {
    pub port: u16,
    pub password: String,
}

const LOCKFILE_CANDIDATES: &[&str] = &[
    r"C:\Riot Games\League of Legends\lockfile",
    r"D:\Riot Games\League of Legends\lockfile",
    r"E:\Riot Games\League of Legends\lockfile",
    r"C:\Program Files\Riot Games\League of Legends\lockfile",
];

pub fn parse_lockfile_content(raw: &str) -> Option<LcuCredentials> {
    // Format: LeagueClient:PID:PORT:PASSWORD:PROTOCOL
    let parts: Vec<&str> = raw.trim().split(':').collect();
    if parts.len() < 4 {
        return None;
    }
    let port = parts[2].parse::<u16>().ok()?;
    let password = parts[3].to_string();
    if password.is_empty() {
        return None;
    }
    Some(LcuCredentials { port, password })
}

pub fn discover_lcu_credentials() -> Option<LcuCredentials> {
    for candidate in LOCKFILE_CANDIDATES {
        let path = PathBuf::from(candidate);
        if path.exists() {
            if let Ok(content) = fs::read_to_string(&path) {
                if let Some(creds) = parse_lockfile_content(&content) {
                    return Some(creds);
                }
            }
        }
    }
    None
}

fn build_lcu_client() -> Result<Client, reqwest::Error> {
    Client::builder()
        .danger_accept_invalid_certs(true)
        .timeout(Duration::from_millis(1200))
        .build()
}

pub fn auth_header(password: &str) -> String {
    let token = STANDARD.encode(format!("riot:{}", password));
    format!("Basic {}", token)
}

pub async fn poll_lcu_status() -> LcuStatus {
    let Some(creds) = discover_lcu_credentials() else {
        return LcuStatus {
            error: Some("League Client lockfile bulunamadı. İstemci açık değil.".to_string()),
            ..Default::default()
        };
    };

    let Ok(client) = build_lcu_client() else {
        return LcuStatus {
            error: Some("HTTP istemcisi oluşturulamadı.".to_string()),
            ..Default::default()
        };
    };

    let base = format!("https://127.0.0.1:{}", creds.port);
    let auth = auth_header(&creds.password);

    let phase_res = client
        .get(format!("{}/lol-gameflow/v1/gameflow-phase", base))
        .header("Authorization", &auth)
        .send()
        .await;

    let Ok(resp) = phase_res else {
        return LcuStatus {
            port: Some(creds.port),
            error: Some("LCU bağlantısı yanıt vermedi.".to_string()),
            ..Default::default()
        };
    };

    let gameflow_phase = resp
        .text()
        .await
        .unwrap_or_else(|_| "None".to_string())
        .trim()
        .trim_matches('"')
        .to_string();

    let mut status = LcuStatus {
        connected: true,
        port: Some(creds.port),
        gameflow_phase: gameflow_phase.clone(),
        ..Default::default()
    };

    // Current summoner
    if let Ok(r) = client
        .get(format!("{}/lol-summoner/v1/current-summoner", base))
        .header("Authorization", &auth)
        .send()
        .await
    {
        if let Ok(json) = r.json::<Value>().await {
            let game_name = json.get("gameName").and_then(|v| v.as_str()).unwrap_or("");
            let tag_line = json.get("tagLine").and_then(|v| v.as_str()).unwrap_or("");
            let display = if !game_name.is_empty() && !tag_line.is_empty() {
                format!("{}#{}", game_name, tag_line)
            } else {
                json.get("displayName")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Sihirdar")
                    .to_string()
            };
            status.summoner_name = Some(display);
            status.summoner_id = json.get("summonerId").and_then(|v| v.as_u64());
        }
    }

    // Gameflow session (mode + queueId)
    if let Ok(r) = client
        .get(format!("{}/lol-gameflow/v1/session", base))
        .header("Authorization", &auth)
        .send()
        .await
    {
        if let Ok(json) = r.json::<Value>().await {
            let mode_str = json
                .pointer("/gameData/queue/gameMode")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let queue_id = json
                .pointer("/gameData/queue/id")
                .and_then(|v| v.as_i64());
            status.queue_id = queue_id;
            status.game_mode = GameMode::from_riot_mode(mode_str, queue_id);
        }
    }

    // Champ select state
    if gameflow_phase == "ChampSelect" {
        if let Ok(r) = client
            .get(format!("{}/lol-champ-select/v1/session", base))
            .header("Authorization", &auth)
            .send()
            .await
        {
            if let Ok(json) = r.json::<Value>().await {
                let local_cell = json
                    .get("localPlayerCellId")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(-1);
                let mut local_champ = 0;
                let mut local_spells = [0, 0];
                let mut allies = Vec::new();
                let mut enemies = Vec::new();

                if let Some(arr) = json.get("myTeam").and_then(|v| v.as_array()) {
                    for p in arr {
                        let cell_id = p.get("cellId").and_then(|v| v.as_i64()).unwrap_or(-1);
                        let champ_id = p.get("championId").and_then(|v| v.as_i64()).unwrap_or(0);
                        let is_local = cell_id == local_cell;
                        if is_local {
                            local_champ = champ_id;
                            local_spells = read_spells(p);
                        }
                        allies.push(ChampSelectPlayer {
                            cell_id,
                            champion_id: champ_id,
                            team: 1,
                            is_local,
                        });
                    }
                }
                if let Some(arr) = json.get("theirTeam").and_then(|v| v.as_array()) {
                    for p in arr {
                        let cell_id = p.get("cellId").and_then(|v| v.as_i64()).unwrap_or(-1);
                        let champ_id = p.get("championId").and_then(|v| v.as_i64()).unwrap_or(0);
                        enemies.push(ChampSelectPlayer {
                            cell_id,
                            champion_id: champ_id,
                            team: 2,
                            is_local: false,
                        });
                    }
                }

                status.champ_select = Some(ChampSelectState {
                    local_champion_id: local_champ,
                    local_spells,
                    allies,
                    enemies,
                });
            }
        }
    }

    status
}

fn read_spells(selection: &Value) -> [i64; 2] {
    ["spell1Id", "spell2Id"].map(|key| selection.get(key).and_then(Value::as_i64).unwrap_or(0))
}

/// İstenen iki büyüyü tuşlara yerleştirir. Oyuncunun alıştığı tuş değişmesin diye
/// zaten seçili olan yerinde kalır; Flash hiç seçili değilse F'ye konur.
fn arrange_spells(current: [i64; 2], wanted: [i64; 2]) -> [i64; 2] {
    const FLASH: i64 = 4;
    let swapped = [wanted[1], wanted[0]];
    let kept = |pair: [i64; 2]| (0..2).filter(|&i| pair[i] == current[i]).count();
    match kept(wanted).cmp(&kept(swapped)) {
        std::cmp::Ordering::Greater => wanted,
        std::cmp::Ordering::Less => swapped,
        std::cmp::Ordering::Equal if wanted[0] == FLASH => swapped,
        std::cmp::Ordering::Equal => wanted,
    }
}

/// Şampiyon seçiminde sihirdar büyülerini ayarlar.
pub async fn set_summoner_spells(wanted: [i64; 2]) -> Result<(), String> {
    let creds = discover_lcu_credentials().ok_or_else(|| "League istemcisi açık değil.".to_string())?;
    let client = build_lcu_client().map_err(|e| e.to_string())?;
    let auth = auth_header(&creds.password);
    let url = format!("https://127.0.0.1:{}/lol-champ-select/v1/session/my-selection", creds.port);
    let fail = |e: reqwest::Error| {
        if e.status() == Some(reqwest::StatusCode::NOT_FOUND) {
            "Şampiyon seçimi açık değil.".to_string()
        } else {
            format!("Büyüler ayarlanamadı: {}", e.without_url())
        }
    };
    let selection: Value = client
        .get(&url)
        .header("Authorization", &auth)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(fail)?
        .json()
        .await
        .map_err(fail)?;
    let current = read_spells(&selection);
    let target = arrange_spells(current, wanted);
    if target == current {
        return Ok(());
    }
    client
        .patch(&url)
        .header("Authorization", &auth)
        .json(&serde_json::json!({ "spell1Id": target[0], "spell2Id": target[1] }))
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(fail)?;
    Ok(())
}

/// Aynı başlıklı eski seti yenisiyle değiştirir, diğer tüm setleri olduğu gibi bırakır.
fn merge_item_set(mut existing: Value, new_set: Value) -> Result<Value, String> {
    let sets = existing
        .get_mut("itemSets")
        .and_then(|v| v.as_array_mut())
        .ok_or_else(|| "Mevcut item setleri beklenen biçimde değil.".to_string())?;
    let matches = |s: &Value| s["title"] == new_set["title"]
        && s["associatedChampions"] == new_set["associatedChampions"]
        && (s["associatedMaps"] == new_set["associatedMaps"]
            || s["associatedMaps"].as_array().is_some_and(Vec::is_empty))
        && s.pointer("/blocks/0/type") == new_set.pointer("/blocks/0/type");
    if let Some(index) = sets.iter().position(matches) {
        let old = &mut sets[index];
        for (key,value) in new_set.as_object().ok_or("Geçersiz set")? {
            if matches!(key.as_str(), "preferredItemSlots" | "sortrank") && old.get(key).is_some() {continue;}
            old[key] = value.clone();
        }
    } else {
        sets.push(new_set);
    }
    Ok(existing)
}

fn contains_export(data: &Value, expected: &Value) -> bool {
    data["itemSets"].as_array().is_some_and(|sets| sets.iter().any(|s|
        s["title"] == expected["title"] && s["associatedChampions"] == expected["associatedChampions"]
        && s["associatedMaps"] == expected["associatedMaps"]
        && s.pointer("/blocks/0/items") == expected.pointer("/blocks/0/items")))
}

pub async fn push_item_set_to_lcu(payload: ItemSetPayload) -> Result<String, String> {
    if payload.champion_id <= 0 || payload.map_id <= 0 || payload.item_ids.is_empty()
        || payload.item_ids.iter().any(|id| *id <= 0) {
        return Err("Şampiyon, harita veya eşya listesi eksik. Set değiştirilmedi.".into());
    }
    static EXPORT: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _guard = EXPORT.try_lock().map_err(|_| "Aktarım devam ediyor.")?;
    let creds = discover_lcu_credentials()
        .ok_or_else(|| "League Client açık değil, item seti gönderilemedi.".to_string())?;
    let client = build_lcu_client().map_err(|e| e.to_string())?;
    let base = format!("https://127.0.0.1:{}", creds.port);
    let auth = auth_header(&creds.password);

    let summoner_res = client
        .get(format!("{}/lol-summoner/v1/current-summoner", base))
        .header("Authorization", &auth)
        .send()
        .await
        .map_err(|e| format!("Sihirdar bilgisi alınamadı: {}", e))?;

    let summoner_json: Value = summoner_res
        .json()
        .await
        .map_err(|e| format!("Sihirdar JSON hatası: {}", e))?;

    let summoner_id = summoner_json
        .get("summonerId")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| "summonerId bulunamadı.".to_string())?;

    let items_json: Vec<Value> = payload
        .item_ids
        .iter()
        .map(|id| serde_json::json!({ "id": id.to_string(), "count": 1 }))
        .collect();

    let new_set = serde_json::json!({
        "title": payload.title,
        "type": "custom",
        "map": "any",
        "mode": "any",
        "associatedChampions": if payload.champion_id > 0 { vec![payload.champion_id] } else { vec![] },
        "associatedMaps": [payload.map_id],
        "preferredItemSlots": [], "sortrank": 0, "startedFrom": "blank",
        "blocks": [{
            "hideIfSummonerSpell": "", "showIfSummonerSpell": "",
            "type": "BLZ Duruma Gore Oneriler",
            "items": items_json
        }]
    });

    // PUT tüm listeyi değiştirir. Mevcut setler okunamazsa kullanıcının setlerini
    // silmemek için hiçbir şey yazılmaz.
    let url = format!("{}/lol-item-sets/v1/item-sets/{}/sets", base, summoner_id);
    let existing: Value = client
        .get(&url)
        .header("Authorization", &auth)
        .send()
        .await
        .and_then(|res| res.error_for_status())
        .map_err(|e| format!("Mevcut item setleri okunamadı: {}", e))?
        .json()
        .await
        .map_err(|e| format!("Mevcut item setleri çözülemedi: {}", e))?;
    let body = merge_item_set(existing, new_set.clone())?;

    let put_res = client
        .put(&url)
        .header("Authorization", &auth)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("Item seti gönderilemedi: {}", e))?;

    if put_res.status().is_success() {
        for delay in [150, 550, 1200] {
            tokio::time::sleep(Duration::from_millis(delay)).await;
            if let Ok(res) = client.get(&url).header("Authorization", &auth).send().await {
                if let Ok(data) = res.json::<Value>().await {
                    if contains_export(&data, &new_set) {
                        return Ok(format!("{} · {} eşya istemcide doğrulandı. Açık maçta mağaza yenilenmezse set sonraki maçta görünebilir.", payload.title, items_json.len()));
                    }
                }
            }
        }
        Err("İstemci aktarımı kabul etti ancak set geri okunamadı. Koleksiyon > Eşya Setleri bölümünü kontrol et.".into())
    } else {
        Err(format!("LCU hata kodu: {}", put_res.status()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_lockfile() {
        let raw = "LeagueClient:12345:54321:secretToken_99:https";
        let creds = parse_lockfile_content(raw).expect("should parse lockfile");
        assert_eq!(creds.port, 54321);
        assert_eq!(creds.password, "secretToken_99");
    }

    #[test]
    fn spells_stay_on_the_keys_the_player_uses() {
        assert_eq!(arrange_spells([4, 7], [4, 32]), [4, 32]); // Flash D'de
        assert_eq!(arrange_spells([7, 4], [4, 32]), [32, 4]); // Flash F'de
        assert_eq!(arrange_spells([32, 7], [4, 32]), [32, 4]);
        assert_eq!(arrange_spells([7, 14], [4, 32]), [32, 4]);
        assert_eq!(arrange_spells([32, 4], [4, 32]), [32, 4]);
        assert_eq!(arrange_spells([0, 0], [6, 7]), [6, 7]);
    }

    #[test]
    fn rejects_malformed_lockfile() {
        assert!(parse_lockfile_content("bad:content").is_none());
    }

    #[test]
    fn item_set_export_keeps_the_users_own_sets() {
        let existing = serde_json::json!({
            "accountId": 7,
            "itemSets": [{ "title": "Benim setim" }, { "title": "BLZ - Zed", "old": true }]
        });
        let merged = merge_item_set(existing, serde_json::json!({ "title": "BLZ - Zed" })).unwrap();
        assert_eq!(
            merged,
            serde_json::json!({
                "accountId": 7,
                "itemSets": [{ "title": "Benim setim" }, { "title": "BLZ - Zed", "old": true }]
            })
        );
        assert!(merge_item_set(serde_json::json!({}), serde_json::json!({})).is_err());
    }

    #[test]
    fn retains_shop_identity_and_checks_contents() {
        let old = serde_json::json!({"itemSets":[{"title":"BLZ","associatedChampions":[30],
          "associatedMaps":[],"uid":"stable","blocks":[{"type":"BLZ","items":[]}]}]});
        let next = serde_json::json!({"title":"BLZ","associatedChampions":[30],
          "associatedMaps":[12],"blocks":[{"type":"BLZ","items":[{"id":"3107","count":1}]}]});
        assert!(!contains_export(&old,&next));
        let updated = merge_item_set(old,next.clone()).unwrap();
        assert!(contains_export(&updated,&next));
        assert_eq!(updated["itemSets"][0]["uid"],"stable");
        let mut other=next.clone();
        other["associatedMaps"]=serde_json::json!([11]);
        let both=merge_item_set(updated,other.clone()).unwrap();
        assert!(contains_export(&both,&next) && contains_export(&both,&other));
    }
}
