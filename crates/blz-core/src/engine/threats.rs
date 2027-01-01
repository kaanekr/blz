use crate::data::champions::{lookup_champion, ChampionMeta};
use crate::data::items::{find_item, Item};
use crate::types::{GameMode, LiveGameSnapshot, LivePlayer, ThreatProfile};
use serde::{Deserialize, Serialize};

pub fn champion_of(player: &LivePlayer) -> ChampionMeta {
    lookup_champion(&[&player.raw_champion_name, &player.champion_name])
}

pub fn active_player(snapshot: &LiveGameSnapshot) -> Option<&LivePlayer> {
    snapshot.players.iter().find(|p| p.is_active_player)
}

pub fn player_items(player: Option<&LivePlayer>) -> Vec<Item> {
    player
        .map(|p| p.items.iter().filter_map(|i| find_item(i.item_id)).collect())
        .unwrap_or_default()
}

pub fn list_enemies(snapshot: &LiveGameSnapshot) -> Vec<&LivePlayer> {
    let others: Vec<&LivePlayer> = snapshot.players.iter().filter(|p| !p.is_active_player).collect();
    if snapshot.active_team.is_empty() {
        return others;
    }
    let enemies: Vec<&LivePlayer> = others.iter().copied().filter(|p| p.team != snapshot.active_team).collect();
    // Arena'da istemci herkesi aynı takımda bildirirse analiz boş kalmasın.
    if enemies.is_empty() && snapshot.game_mode == GameMode::Arena {
        others
    } else {
        enemies
    }
}

/// Oyuncu rakip mi? (`list_enemies` içindeki aynı kayıt.)
pub fn is_enemy(enemies: &[&LivePlayer], player: &LivePlayer) -> bool {
    enemies.iter().any(|e| std::ptr::eq(*e, player))
}

pub fn fed_multiplier(p: &LivePlayer) -> f64 {
    let kda = (p.kills + p.assists * 0.5) / p.deaths.max(1.0);
    if p.kills >= 6.0 || (kda >= 3.0 && p.kills >= 3.0) {
        1.4
    } else if p.kills >= 4.0 {
        1.15
    } else if p.deaths >= 5.0 && kda < 0.8 {
        0.75
    } else {
        1.0
    }
}

/// observedBuild sonucu; alanları TS dönüşüyle aynı JSON'u vermeli.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObservedBuild {
    /// "AP" | "AD" | "Tank" | "Destek" | "Karma"; okunamıyorsa None.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// "AD" | "AP" | "Karma"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offense: Option<String>,
    pub confidence: f64,
    pub total: f64,
    pub ad_share: f64,
}

pub fn observed_build(_items: &[Item]) -> ObservedBuild {
    todo!()
}
pub fn analyze_enemy_threats(_snapshot: &LiveGameSnapshot, _focus_ids: &[String]) -> ThreatProfile {
    todo!()
}
