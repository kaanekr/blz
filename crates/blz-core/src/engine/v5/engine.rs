//! ARAM Şamata V5: ortak mekanik puanlama motoru (engine.js).
//! Hiçbir şampiyon+kart ikilisi için sabit kodlu istisna yoktur; her kart aynı stat, tetik sıklığı,
//! ölçekleme, build dönüşü, rakip bağlamı, kombo ve kanıt belirsizliği değerlendiricilerinden geçer.
mod card;
mod context;
mod kit;
mod mechanics;
mod stats;

use super::types::*;

pub use card::{rank, rank_all, rank_all_output};
pub use stats::compute_effective_stats;

const AP: &str = "Full AP";
const AD: &str = "Full AD";
const TANK: &str = "Full Tank";
const HEAL: &str = "Aşırı İyileştirme / Destek";

pub fn norm_path_name(path: &str) -> String {
    match path.trim() {
        "AP" | AP => AP,
        "AD" | AD => AD,
        "Tank" | TANK => TANK,
        "Support" | HEAL | "Heal" => HEAL,
        other => other,
    }
    .to_string()
}

fn to_v4_path(path: &str) -> &'static str {
    match path {
        AP => "AP",
        AD => "AD",
        TANK => "Tank",
        _ => "Support",
    }
}

pub fn champ_playstyles(champ_key: &str) -> Vec<&'static V5Playstyle> {
    DATA.playstyles.iter().filter(|p| p.champ_key == champ_key).collect()
}

fn resolve_playstyle(champ_key: &str, requested: &str) -> V5Playstyle {
    let list = champ_playstyles(champ_key);
    let wanted = norm_path_name(requested);
    if !wanted.is_empty() {
        if let Some(exact) = list.iter().find(|p| p.path == wanted) {
            return (*exact).clone();
        }
    }
    let primary = list.iter().find(|p| p.role_type == "Oncelikli").or_else(|| list.first());
    // Küratörlü profili olmayan, açıkça seçilmiş geçerli bir yol da kabul edilir.
    // Başka bir yolun dövüş puanları yerine nötr tahminler kullanılır.
    let explicit = [AP, AD, TANK, HEAL].contains(&wanted.as_str());
    if let (false, Some(primary)) = (explicit, primary) {
        return (*primary).clone();
    }
    V5Playstyle {
        id: format!("{champ_key}__default"),
        champ_key: champ_key.to_string(),
        path: if explicit { wanted } else { AD.to_string() },
        role_type: "Oncelikli".into(),
        difficulty: "Orta".into(),
        burst: "Orta".into(),
        dps: "Orta".into(),
        durability: "Düşük".into(),
        scaling: "Orta".into(),
        mechanics_note: String::new(),
        counter_note: String::new(),
        pivot_note: String::new(),
        archive_games: 0.0,
    }
}

fn level_label_score(label: &str) -> f64 {
    match label {
        "Çok Yüksek" => 1.0,
        "Yüksek" => 0.78,
        "Orta" => 0.50,
        "Düşük" => 0.25,
        _ => 0.5,
    }
}

fn norm_level(level: f64) -> f64 {
    if level.is_finite() {
        crate::js::round(crate::js::clamp(level, 1.0, 18.0))
    } else {
        10.0
    }
}

fn norm_minutes(minutes: f64) -> f64 {
    if minutes.is_finite() {
        crate::js::clamp(minutes, 0.0, 35.0)
    } else {
        10.0
    }
}

/// Şampiyon tanınmazsa ilk kayıt kullanılır.
fn champion_or_first(key: &str) -> &'static V5Champion {
    get_champion(key).unwrap_or(&DATA.champions[0])
}
