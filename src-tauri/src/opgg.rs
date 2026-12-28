//! OP.GG'nin herkese açık MCP kapısından ARAM / Şamata istatistiği okur.
//! Yalnızca şampiyon kimliği gönderilir; oyuncu ya da maç bilgisi gönderilmez.

use crate::models::OpggStats;
use reqwest::Client;
use serde_json::{json, Value};
use std::time::Duration;

const ENDPOINT: &str = "https://mcp-api.op.gg/mcp";

/// Yanıt düz JSON ya da SSE ("data: {...}") olabilir; metin içeriğini döndürür.
fn extract_tool_text(body: &str) -> Result<String, String> {
    let json: Value = body
        .lines()
        .map(|line| line.strip_prefix("data:").unwrap_or(line).trim())
        .filter(|line| line.starts_with('{'))
        .find_map(|line| serde_json::from_str(line).ok())
        .or_else(|| serde_json::from_str(body).ok())
        .ok_or_else(|| "OP.GG yanıtı çözülemedi.".to_string())?;
    if let Some(message) = json.pointer("/error/message").and_then(Value::as_str) {
        return Err(format!("OP.GG hatası: {}", message));
    }
    if json.pointer("/result/isError").and_then(Value::as_bool) == Some(true) {
        return Err("OP.GG isteği reddetti.".to_string());
    }
    json.pointer("/result/content/0/text")
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| "OP.GG boş yanıt döndürdü.".to_string())
}

async fn call_tool(client: &Client, name: &str, arguments: Value) -> Result<String, String> {
    let body = client
        .post(ENDPOINT)
        .header("Accept", "application/json, text/event-stream")
        .json(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": { "name": name, "arguments": arguments }
        }))
        .send()
        .await
        .and_then(|res| res.error_for_status())
        .map_err(|e| format!("OP.GG'ye ulaşılamadı: {}", e))?
        .text()
        .await
        .map_err(|e| format!("OP.GG yanıtı okunamadı: {}", e))?;
    extract_tool_text(&body)
}

pub async fn fetch_stats(champion_id: i64, champion: &str) -> Result<OpggStats, String> {
    let client = Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())?;
    let augments = call_tool(
        &client,
        "lol_list_aram_augments",
        json!({
            "champion_id": champion_id,
            "desired_output_fields": ["data.augments[].{id,tier,performance,popular}"]
        }),
    );
    let items = call_tool(
        &client,
        "lol_get_champion_analysis",
        json!({
            "game_mode": "aram",
            "champion": champion,
            // Zorunlu alan; ARAM sonucunu değiştirmiyor.
            "position": "mid",
            "desired_output_fields": [
                "data.summary.average_stats.{play,win_rate}",
                "data.boots.{ids[],pick_rate,play,win}",
                "data.summoner_spells.{ids[],pick_rate,play}",
                "data.core_items.{ids[],pick_rate,play,win}",
                "data.fourth_items[].{ids[],pick_rate,play,win}",
                "data.fifth_items[].{ids[],pick_rate,play,win}",
                "data.last_items[].{ids[],pick_rate,play,win}"
            ]
        }),
    );
    let (augments, items) = tokio::try_join!(augments, items)?;
    Ok(OpggStats { augments, items })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_plain_and_sse_replies_and_reports_errors() {
        let ok = r#"{"result":{"content":[{"type":"text","text":"veri"}]}}"#;
        assert_eq!(extract_tool_text(ok).unwrap(), "veri");
        assert_eq!(extract_tool_text(&format!("event: message\ndata: {}\n", ok)).unwrap(), "veri");
        assert!(extract_tool_text(r#"{"error":{"message":"olmadi"}}"#).unwrap_err().contains("olmadi"));
        assert!(extract_tool_text("<html>").is_err());
    }

    /// Ağa çıkar: `cargo test -- --ignored live_opgg`
    #[tokio::test]
    #[ignore]
    async fn live_opgg_reply_has_both_parts() {
        let stats = fetch_stats(63, "BRAND").await.unwrap();
        assert!(stats.augments.contains("Augment("));
        assert!(stats.items.contains("AverageStats("));
    }
}
