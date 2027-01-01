use crate::models::{LlmAdviceRequest, LlmAdviceResponse};
use reqwest::Client;
use serde_json::Value;
use std::time::Duration;
use tokio::process::Command;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

/// Extracts the assistant reply text from `agy --output-format json` stdout.
pub fn parse_agy_json_output(stdout: &str) -> Option<String> {
    let trimmed = stdout.trim();
    if trimmed.is_empty() {
        return None;
    }

    // Try full JSON parse first, then last JSON line (in case stderr/status leaked)
    let candidates = [
        trimmed,
        trimmed
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with('{'))
            .unwrap_or(""),
    ];

    for raw in candidates {
        if raw.is_empty() {
            continue;
        }
        if let Ok(json) = serde_json::from_str::<Value>(raw) {
            for ptr in ["/result", "/response", "/text", "/message/content", "/output"] {
                if let Some(s) = json.pointer(ptr).and_then(|v| v.as_str()) {
                    let clean = s.trim();
                    if !clean.is_empty() {
                        return Some(clean.to_string());
                    }
                }
            }
        }
    }

    Some(trimmed.to_string())
}

pub async fn list_agy_models() -> Vec<String> {
    let mut cmd = Command::new("agy");
    cmd.arg("models").kill_on_drop(true).current_dir(std::env::temp_dir());
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let Ok(output) = tokio::time::timeout(Duration::from_secs(10), cmd.output()).await else {
        return default_agy_models();
    };

    let Ok(out) = output else {
        return default_agy_models();
    };

    let text = String::from_utf8_lossy(&out.stdout);
    let mut models = Vec::new();
    for line in text.lines() {
        let first = line.split_whitespace().next().unwrap_or("").trim();
        if !first.is_empty()
            && !first.starts_with('-')
            && first.starts_with(|c: char| c.is_ascii_lowercase())
            && (first.contains('-') || first.contains('/'))
        {
            models.push(first.to_string());
        }
    }
    if models.is_empty() {
        default_agy_models()
    } else {
        models
    }
}

fn default_agy_models() -> Vec<String> {
    vec![
        "gemini-4-hydrogen-low".to_string(),
        "gemini-helium-low".to_string(),
    ]
}

async fn run_agy_bridge(model: &str, prompt: &str) -> LlmAdviceResponse {
    let selected_model = if model.trim().is_empty() {
        "gemini-4-hydrogen-low"
    } else {
        model.trim()
    };

    let mut cmd = Command::new("agy");
    cmd.args([
        "-p",
        prompt,
        "--model",
        selected_model,
        "--output-format",
        "json",
        "--disable-slash-commands",
        "--print-timeout", "40s",
        // Salt okunur: maçta araç gezintisi değil cevap gerekir.
        "--mode",
        "plan",
    ])
    .kill_on_drop(true)
    .current_dir(std::env::temp_dir());

    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let timed = tokio::time::timeout(Duration::from_secs(45), cmd.output()).await;
    let output = match timed {
        Ok(Ok(o)) => o,
        Ok(Err(e)) => {
            return LlmAdviceResponse {
                ok: false,
                usage: None,
                advice: String::new(),
                error: Some(format!("agy CLI calistirilamadi (PATH'te mi?): {}", e)),
            };
        }
        Err(_) => {
            return LlmAdviceResponse {
                ok: false,
                usage: None,
                advice: String::new(),
                error: Some("Koç 45 saniyede yanıt vermedi. Yerel öneriler geçerli.".to_string()),
            };
        }
    };

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();

    if !output.status.success() {
        return LlmAdviceResponse {
            ok: false,
            usage: None,
            advice: String::new(),
            error: Some(format!(
                "agy CLI hata kodu {}: {}",
                output.status,
                stderr.lines().last().unwrap_or("bilinmeyen hata")
            )),
        };
    }

    match parse_agy_json_output(&stdout) {
        Some(advice) => LlmAdviceResponse {
            ok: true,
            usage: None,
            advice,
            error: None,
        },
        None => LlmAdviceResponse {
            ok: false,
            usage: None,
            advice: String::new(),
            error: Some("AGY Bridge bos yanit dondurdu.".to_string()),
        },
    }
}

pub async fn fetch_llm_advice(req: LlmAdviceRequest) -> LlmAdviceResponse {
    if req.provider == "agy" {
        return run_agy_bridge(&req.model, &req.prompt).await;
    }

    if req.api_key.trim().is_empty() && req.provider != "ollama" {
        return LlmAdviceResponse {
            ok: false,
            usage: None,
            advice: String::new(),
            error: Some("LLM API anahtari girilmemis.".to_string()),
        };
    }

    let Ok(client) = Client::builder().timeout(Duration::from_secs(40)).build() else {
        return LlmAdviceResponse {
            ok: false,
            usage: None,
            advice: String::new(),
            error: Some("HTTP istemcisi olusturulamadi.".to_string()),
        };
    };

    if req.provider == "gemini" {
        let model = if req.model.trim().is_empty() {
            "gemini-2.5-flash"
        } else {
            req.model.trim()
        };
        let url = format!(
            "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent?key={}",
            model,
            req.api_key.trim()
        );
        let body = serde_json::json!({
            "contents": [{
                "parts": [{
                    "text": req.prompt
                }]
            }],
            "generationConfig": {
                "temperature": 0.2,
                // Düşünen modeller bu bütçeyi paylaşır; düşük sınır cevabı yarıda keser.
                "maxOutputTokens": 4096,
                "responseMimeType": "application/json"
            }
        });

        match client.post(&url).json(&body).send().await {
            Ok(resp) => {
                if !resp.status().is_success() {
                    return LlmAdviceResponse {
                        ok: false,
                        usage: None,
                        advice: String::new(),
                        error: Some(format!("Gemini API hatasi: {}", resp.status())),
                    };
                }
                match resp.json::<Value>().await {
                    Ok(json) => {
                        let text = json
                            .pointer("/candidates/0/content/parts/0/text")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .trim()
                            .to_string();
                        LlmAdviceResponse {
                            ok: !text.is_empty(),
                            usage: json.get("usageMetadata").or_else(||json.get("usage")).cloned(),
                            advice: text,
                            error: None,
                        }
                    }
                    Err(e) => LlmAdviceResponse {
                        ok: false,
                        usage: None,
                        advice: String::new(),
                        error: Some(format!("Gemini JSON hatasi: {}", e)),
                    },
                }
            }
            Err(e) => LlmAdviceResponse {
                ok: false,
                usage: None,
                advice: String::new(),
                error: Some(format!("Gemini baglanti hatasi: {}", e)),
            },
        }
    } else {
        let base = req
            .base_url
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| {
                if req.provider == "ollama" {
                    "http://localhost:11434/v1".to_string()
                } else {
                    "https://api.openai.com/v1".to_string()
                }
            });
        let url = format!("{}/chat/completions", base.trim_end_matches('/'));
        let model = if req.model.trim().is_empty() {
            if req.provider == "ollama" {
                "llama3.1"
            } else {
                "gpt-4o-mini"
            }
        } else {
            req.model.trim()
        };

        let body = serde_json::json!({
            "model": model,
            "temperature": 0.2,
            "max_tokens": 1500,
            "messages": [
                {
                    "role": "user",
                    "content": req.prompt
                }
            ]
        });

        let mut builder = client.post(&url).json(&body);
        if !req.api_key.trim().is_empty() {
            builder = builder.header("Authorization", format!("Bearer {}", req.api_key.trim()));
        }

        match builder.send().await {
            Ok(resp) => {
                if !resp.status().is_success() {
                    return LlmAdviceResponse {
                        ok: false,
                        usage: None,
                        advice: String::new(),
                        error: Some(format!("LLM API hatasi: {}", resp.status())),
                    };
                }
                match resp.json::<Value>().await {
                    Ok(json) => {
                        let text = json
                            .pointer("/choices/0/message/content")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .trim()
                            .to_string();
                        LlmAdviceResponse {
                            ok: !text.is_empty(),
                            usage: json.get("usageMetadata").or_else(||json.get("usage")).cloned(),
                            advice: text,
                            error: None,
                        }
                    }
                    Err(e) => LlmAdviceResponse {
                        ok: false,
                        usage: None,
                        advice: String::new(),
                        error: Some(format!("LLM JSON hatasi: {}", e)),
                    },
                }
            }
            Err(e) => LlmAdviceResponse {
                ok: false,
                usage: None,
                advice: String::new(),
                error: Some(format!("LLM baglanti hatasi: {}", e)),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_agy_cli_json_result() {
        let sample = r#"{"status":"SUCCESS","result":"Fani Hatirat ve Azrail'in Bedeli al."}"#;
        assert_eq!(
            parse_agy_json_output(sample).as_deref(),
            Some("Fani Hatirat ve Azrail'in Bedeli al.")
        );
    }
}
