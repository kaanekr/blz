use crate::models::{PlayerScoutReport, RiotApiRequest, RiotLobbyScoutResponse};
use reqwest::Client;
use serde_json::Value;
use std::time::Duration;

pub fn platform_to_regional(platform: &str) -> &'static str {
    match platform.to_uppercase().as_str() {
        "NA1" | "BR1" | "LA1" | "LA2" => "americas",
        "KR" | "JP1" => "asia",
        "OC1" | "PH2" | "SG2" | "TH2" | "TW2" | "VN2" => "sea",
        _ => "europe", // TR1, EUW1, EUN1, RU
    }
}

pub fn split_riot_id(raw: &str) -> Option<(String, String)> {
    let trimmed = raw.trim();
    let (name, tag) = trimmed.split_once('#')?;
    if name.trim().is_empty() || tag.trim().is_empty() {
        return None;
    }
    Some((name.trim().to_string(), tag.trim().to_string()))
}

pub fn compute_scout_tags(
    winrate: f64,
    recent_wins: u32,
    recent_games: u32,
    tier: &str,
) -> Vec<String> {
    let mut tags = Vec::new();
    if recent_games >= 4 && recent_wins >= 4 {
        tags.push("Seri Galibiyet".to_string());
    } else if recent_games >= 4 && recent_wins <= 1 {
        tags.push("Düşüşte".to_string());
    }
    if winrate >= 58.0 {
        tags.push("Yüksek Kazanma Oranı".to_string());
    } else if winrate > 0.0 && winrate <= 44.0 {
        tags.push("Zayıf Halka".to_string());
    }
    if matches!(
        tier.to_uppercase().as_str(),
        "DIAMOND" | "MASTER" | "GRANDMASTER" | "CHALLENGER"
    ) {
        tags.push("Yüksek Elo Tehdidi".to_string());
    }
    tags
}

async fn scout_single_player(
    client: &Client,
    api_key: &str,
    platform: &str,
    regional: &str,
    riot_id: &str,
    champion_name: &str,
    team: &str,
) -> PlayerScoutReport {
    let Some((game_name, tag_line)) = split_riot_id(riot_id) else {
        return PlayerScoutReport {
            riot_id: riot_id.to_string(),
            champion_name: champion_name.to_string(),
            team: team.to_string(),
            tier: "UNRANKED".to_string(),
            rank: String::new(),
            lp: 0,
            winrate: 0.0,
            wins: 0,
            losses: 0,
            recent_wins: 0,
            recent_games: 0,
            avg_kda: 0.0,
            tags: Vec::new(),
            error: Some("Geçersiz Riot ID (Ad#Etiket bekleniyor).".to_string()),
        };
    };

    // 1. Account-V1: Riot ID -> PUUID
    let acc_url = format!(
        "https://{}.api.riotgames.com/riot/account/v1/accounts/by-riot-id/{}/{}",
        regional,
        urlencoding_simple(&game_name),
        urlencoding_simple(&tag_line)
    );
    let acc_res = client
        .get(&acc_url)
        .header("X-Riot-Token", api_key)
        .send()
        .await;

    let puuid = match acc_res {
        Ok(r) if r.status().is_success() => match r.json::<Value>().await {
            Ok(v) => v
                .get("puuid")
                .and_then(|p| p.as_str())
                .unwrap_or("")
                .to_string(),
            Err(_) => String::new(),
        },
        Ok(r) => {
            return PlayerScoutReport {
                riot_id: riot_id.to_string(),
                champion_name: champion_name.to_string(),
                team: team.to_string(),
                tier: "UNRANKED".to_string(),
                rank: String::new(),
                lp: 0,
                winrate: 0.0,
                wins: 0,
                losses: 0,
                recent_wins: 0,
                recent_games: 0,
                avg_kda: 0.0,
                tags: Vec::new(),
                error: Some(format!("Account-V1 HTTP {}", r.status())),
            };
        }
        Err(e) => {
            return PlayerScoutReport {
                riot_id: riot_id.to_string(),
                champion_name: champion_name.to_string(),
                team: team.to_string(),
                tier: "UNRANKED".to_string(),
                rank: String::new(),
                lp: 0,
                winrate: 0.0,
                wins: 0,
                losses: 0,
                recent_wins: 0,
                recent_games: 0,
                avg_kda: 0.0,
                tags: Vec::new(),
                error: Some(format!("Bağlantı hatası: {}", e)),
            };
        }
    };

    if puuid.is_empty() {
        return PlayerScoutReport {
            riot_id: riot_id.to_string(),
            champion_name: champion_name.to_string(),
            team: team.to_string(),
            tier: "UNRANKED".to_string(),
            rank: String::new(),
            lp: 0,
            winrate: 0.0,
            wins: 0,
            losses: 0,
            recent_wins: 0,
            recent_games: 0,
            avg_kda: 0.0,
            tags: Vec::new(),
            error: Some("PUUID bulunamadı.".to_string()),
        };
    }

    // 2. League-V4 by PUUID (Ranked Solo/Flex tier + winrate)
    let mut tier = "UNRANKED".to_string();
    let mut rank = String::new();
    let mut lp = 0i64;
    let mut wins = 0u32;
    let mut losses = 0u32;

    let league_url = format!(
        "https://{}.api.riotgames.com/lol/league/v4/entries/by-puuid/{}",
        platform.to_lowercase(),
        puuid
    );
    if let Ok(resp) = client
        .get(&league_url)
        .header("X-Riot-Token", api_key)
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(entries) = resp.json::<Vec<Value>>().await {
                // Prefer RANKED_SOLO_5x5, fallback to first entry
                let chosen = entries
                    .iter()
                    .find(|e| e.get("queueType").and_then(|v| v.as_str()) == Some("RANKED_SOLO_5x5"))
                    .or_else(|| entries.first());
                if let Some(e) = chosen {
                    tier = e
                        .get("tier")
                        .and_then(|v| v.as_str())
                        .unwrap_or("UNRANKED")
                        .to_string();
                    rank = e
                        .get("rank")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    lp = e.get("leaguePoints").and_then(|v| v.as_i64()).unwrap_or(0);
                    wins = e.get("wins").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                    losses = e.get("losses").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                }
            }
        }
    }

    // 3. Match-V5: last 5 matches for recent form & average KDA
    let mut recent_wins = 0u32;
    let mut recent_games = 0u32;
    let mut total_kda = 0.0f64;

    let ids_url = format!(
        "https://{}.api.riotgames.com/lol/match/v5/matches/by-puuid/{}/ids?start=0&count=5",
        regional, puuid
    );
    if let Ok(resp) = client
        .get(&ids_url)
        .header("X-Riot-Token", api_key)
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(match_ids) = resp.json::<Vec<String>>().await {
                for mid in match_ids.into_iter().take(5) {
                    let m_url = format!(
                        "https://{}.api.riotgames.com/lol/match/v5/matches/{}",
                        regional, mid
                    );
                    if let Ok(mr) = client
                        .get(&m_url)
                        .header("X-Riot-Token", api_key)
                        .send()
                        .await
                    {
                        if let Ok(mj) = mr.json::<Value>().await {
                            if let Some(parts) =
                                mj.pointer("/info/participants").and_then(|v| v.as_array())
                            {
                                if let Some(me) = parts
                                    .iter()
                                    .find(|p| p.get("puuid").and_then(|v| v.as_str()) == Some(&puuid))
                                {
                                    recent_games += 1;
                                    if me.get("win").and_then(|v| v.as_bool()).unwrap_or(false) {
                                        recent_wins += 1;
                                    }
                                    let k = me.get("kills").and_then(|v| v.as_f64()).unwrap_or(0.0);
                                    let d = me.get("deaths").and_then(|v| v.as_f64()).unwrap_or(0.0);
                                    let a = me.get("assists").and_then(|v| v.as_f64()).unwrap_or(0.0);
                                    total_kda += (k + a) / d.max(1.0);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let total_ranked = wins + losses;
    let winrate = if total_ranked > 0 {
        ((wins as f64 / total_ranked as f64) * 1000.0).round() / 10.0
    } else if recent_games > 0 {
        ((recent_wins as f64 / recent_games as f64) * 1000.0).round() / 10.0
    } else {
        0.0
    };
    let avg_kda = if recent_games > 0 {
        ((total_kda / recent_games as f64) * 100.0).round() / 100.0
    } else {
        0.0
    };

    let tags = compute_scout_tags(winrate, recent_wins, recent_games, &tier);

    PlayerScoutReport {
        riot_id: riot_id.to_string(),
        champion_name: champion_name.to_string(),
        team: team.to_string(),
        tier,
        rank,
        lp,
        winrate,
        wins,
        losses,
        recent_wins,
        recent_games,
        avg_kda,
        tags,
        error: None,
    }
}

fn urlencoding_simple(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

pub async fn scout_lobby_players(req: RiotApiRequest) -> RiotLobbyScoutResponse {
    if req.api_key.trim().is_empty() {
        return RiotLobbyScoutResponse {
            ok: false,
            players: Vec::new(),
            error: Some("Riot Developer API anahtarı (RGAPI-...) girilmemiş.".to_string()),
        };
    }

    let Ok(client) = Client::builder().timeout(Duration::from_secs(8)).build() else {
        return RiotLobbyScoutResponse {
            ok: false,
            players: Vec::new(),
            error: Some("HTTP istemcisi başlatılamadı.".to_string()),
        };
    };

    let platform = if req.platform.trim().is_empty() {
        "TR1".to_string()
    } else {
        req.platform.trim().to_uppercase()
    };
    let regional = platform_to_regional(&platform);

    let mut reports = Vec::with_capacity(req.players.len());
    for target in req.players.iter().take(10) {
        let rep = scout_single_player(
            &client,
            req.api_key.trim(),
            &platform,
            regional,
            &target.riot_id,
            &target.champion_name,
            &target.team,
        )
        .await;
        reports.push(rep);
    }

    RiotLobbyScoutResponse {
        ok: true,
        players: reports,
        error: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_platform_to_regional_route() {
        assert_eq!(platform_to_regional("TR1"), "europe");
        assert_eq!(platform_to_regional("EUW1"), "europe");
        assert_eq!(platform_to_regional("NA1"), "americas");
        assert_eq!(platform_to_regional("KR"), "asia");
    }

    #[test]
    fn splits_valid_riot_id_and_computes_tags() {
        let (name, tag) = split_riot_id("Faker#KR1").expect("valid riot id");
        assert_eq!(name, "Faker");
        assert_eq!(tag, "KR1");

        let tags = compute_scout_tags(62.5, 4, 5, "DIAMOND");
        assert!(tags.contains(&"Seri Galibiyet".to_string()));
        assert!(tags.contains(&"Yüksek Kazanma Oranı".to_string()));
        assert!(tags.contains(&"Yüksek Elo Tehdidi".to_string()));
    }
}
