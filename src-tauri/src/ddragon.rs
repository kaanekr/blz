use crate::models::{AugmentCatalogEntry, StaticCatalogResponse};
use reqwest::Client;
use serde_json::Value;
use std::collections::HashMap;
use std::time::Duration;

const DDRAGON_VERSIONS_URL: &str = "https://ddragon.leagueoflegends.com/api/versions.json";
const CHERRY_AUGMENTS_TR: &str =
    "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/tr_tr/v1/cherry-augments.json";
const CHERRY_AUGMENTS_EN: &str =
    "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/v1/cherry-augments.json";
const CDRAGON_ARENA_TR: &str = "https://raw.communitydragon.org/latest/cdragon/arena/tr_tr.json";

fn strip_html_tags(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn rarity_str_to_tier(rarity: &str) -> String {
    match rarity.to_lowercase().as_str() {
        "kprismatic" | "prismatic" => "Prismatic".to_string(),
        "kgold" | "gold" => "Gold".to_string(),
        _ => "Silver".to_string(),
    }
}

fn rarity_num_to_tier(rarity: i64) -> String {
    match rarity {
        2 => "Prismatic".to_string(),
        1 => "Gold".to_string(),
        _ => "Silver".to_string(),
    }
}

fn cdragon_icon_url(path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }
    let clean = path
        .trim_start_matches("/lol-game-data/assets/")
        .trim_start_matches('/')
        .to_lowercase();
    format!(
        "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/{}",
        clean.replace(".tex", ".png")
    )
}

pub async fn fetch_static_catalog() -> StaticCatalogResponse {
    let client = match Client::builder().timeout(Duration::from_secs(10)).build() {
        Ok(c) => c,
        Err(_) => {
            return StaticCatalogResponse {
                version: "offline".to_string(),
                augments: Vec::new(),
                source: "offline".to_string(),
            };
        }
    };

    let version = match client.get(DDRAGON_VERSIONS_URL).send().await {
        Ok(r) => r
            .json::<Vec<String>>()
            .await
            .ok()
            .and_then(|v| v.into_iter().next())
            .unwrap_or_else(|| "15.1.1".to_string()),
        Err(_) => "15.1.1".to_string(),
    };

    // 1. Fetch English cherry-augments (600+ Arena + ARAM Mayhem augments)
    let mut en_by_id: HashMap<i64, String> = HashMap::new();
    if let Ok(r) = client.get(CHERRY_AUGMENTS_EN).send().await {
        if let Ok(arr) = r.json::<Vec<Value>>().await {
            for a in arr {
                if let (Some(id), Some(name)) = (
                    a.get("id").and_then(|v| v.as_i64()),
                    a.get("nameTRA").and_then(|v| v.as_str()),
                ) {
                    if !name.is_empty() {
                        en_by_id.insert(id, name.to_string());
                    }
                }
            }
        }
    }

    // 2. Fetch Arena TR JSON for rich Turkish descriptions & any extra augments
    let mut desc_by_id: HashMap<i64, String> = HashMap::new();
    let mut arena_extra: Vec<AugmentCatalogEntry> = Vec::new();
    if let Ok(r) = client.get(CDRAGON_ARENA_TR).send().await {
        if let Ok(json) = r.json::<Value>().await {
            if let Some(arr) = json.get("augments").and_then(|v| v.as_array()) {
                for a in arr {
                    let id = a.get("id").and_then(|v| v.as_i64()).unwrap_or(0);
                    let desc = strip_html_tags(a.get("desc").and_then(|v| v.as_str()).unwrap_or(""));
                    if id > 0 && !desc.is_empty() {
                        desc_by_id.insert(id, desc.clone());
                    }
                    let name_tr = a.get("name").and_then(|v| v.as_str()).unwrap_or("");
                    if id > 0 && !name_tr.is_empty() {
                        arena_extra.push(AugmentCatalogEntry {
                            id,
                            api_name: a
                                .get("apiName")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string(),
                            name_tr: name_tr.to_string(),
                            name_en: en_by_id
                                .get(&id)
                                .cloned()
                                .unwrap_or_else(|| name_tr.to_string()),
                            desc_tr: desc,
                            tier: rarity_num_to_tier(
                                a.get("rarity").and_then(|v| v.as_i64()).unwrap_or(0),
                            ),
                            icon_url: String::new(),
                        });
                    }
                }
            }
        }
    }

    // 3. Fetch Turkish cherry-augments.json (complete 600+ Arena + ARAM Samata/Mayhem list!)
    let mut by_id: HashMap<i64, AugmentCatalogEntry> = HashMap::new();
    if let Ok(r) = client.get(CHERRY_AUGMENTS_TR).send().await {
        if let Ok(arr) = r.json::<Vec<Value>>().await {
            for a in arr {
                let id = a.get("id").and_then(|v| v.as_i64()).unwrap_or(0);
                let name_tr = a
                    .get("nameTRA")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if id == 0 || name_tr.is_empty() {
                    continue;
                }
                let api_name = a
                    .get("augmentNameId")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let name_en = en_by_id
                    .get(&id)
                    .cloned()
                    .unwrap_or_else(|| name_tr.clone());

                let summary_raw = a
                    .get("summaryDescription")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let display_tags = a
                    .get("augmentDisplayTags")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|t| t.as_str())
                            .map(|s| s.trim_start_matches('k'))
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .unwrap_or_default();

                let desc_tr = desc_by_id
                    .get(&id)
                    .cloned()
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| {
                        let cleaned = strip_html_tags(summary_raw);
                        if !cleaned.is_empty() {
                            cleaned
                        } else if !display_tags.is_empty() {
                            format!("Kategori: {}", display_tags)
                        } else {
                            "Resmi Arena / ARAM Şamata eklentisi".to_string()
                        }
                    });

                let rarity_str = a
                    .get("rarity")
                    .and_then(|v| v.as_str())
                    .unwrap_or("kSilver");
                let icon_raw = a
                    .get("augmentLargeIconPath")
                    .or_else(|| a.get("augmentSmallIconPath"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");

                by_id.insert(
                    id,
                    AugmentCatalogEntry {
                        id,
                        api_name,
                        name_tr,
                        name_en,
                        desc_tr,
                        tier: rarity_str_to_tier(rarity_str),
                        icon_url: cdragon_icon_url(icon_raw),
                    },
                );
            }
        }
    }

    for extra in arena_extra {
        by_id.entry(extra.id).or_insert(extra);
    }

    let augments: Vec<AugmentCatalogEntry> = by_id.into_values().collect();

    StaticCatalogResponse {
        version,
        source: if augments.is_empty() {
            "fallback".to_string()
        } else {
            format!("communitydragon ({} kart)", augments.len())
        },
        augments,
    }
}
