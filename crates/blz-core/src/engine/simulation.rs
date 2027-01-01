use super::build_styles::BuildStyle;
use super::items::recommend_situational_items;
use super::threats::analyze_enemy_threats;
use crate::data::champions::champions;
use crate::data::items::{find_item, Item, ItemKind};
use crate::js::num;
use crate::types::*;

/// Simülasyonda verilen bir karar ve o an motorun en iyi seçeneği.
#[derive(Debug, Clone, PartialEq)]
pub struct Decision {
    /** "augment" | "item" */
    pub kind: &'static str,
    pub name: String,
    pub score: f64,
    pub best_name: String,
    pub best_score: f64,
}

/// 0 (dahil) - 1 (hariç) arası sayı üreteci; arayüz `js_sys::Math::random` verir.
pub type Random<'a> = &'a mut dyn FnMut() -> f64;

/// 16.23-16.24 yamalarındaki gerçek maçların ortalamasından; tek maçta skora göre değişir.
const START_GOLD: f64 = 1400.0;
pub fn gold_per_second(mode: GameMode) -> f64 {
    if mode == GameMode::Arena {
        8.0
    } else {
        16.0
    }
}
const SLOTS: usize = 6;

fn level_at(mode: GameMode, seconds: f64) -> f64 {
    (3.0 + (seconds / if mode == GameMode::Arena { 125.0 } else { 75.0 }).floor()).min(18.0)
}

fn player(name: &str, own: bool, index: usize) -> LivePlayer {
    LivePlayer {
        riot_id: if own { "Sen".into() } else { format!("Rakip {}", index + 1) },
        champion_name: name.to_string(),
        team: if own { "ORDER" } else { "CHAOS" }.into(),
        is_active_player: own,
        level: level_at(GameMode::Aram, 0.0),
        ..LivePlayer::default()
    }
}

pub fn start_simulation(mode: GameMode, champion: &str, enemies: &[String]) -> LiveGameSnapshot {
    let mut players = vec![player(champion, true, 0)];
    players.extend(enemies.iter().enumerate().map(|(i, name)| player(name, false, i)));
    LiveGameSnapshot {
        connected: true,
        game_mode: mode,
        current_gold: START_GOLD,
        active_champion: champion.to_string(),
        active_team: "ORDER".into(),
        players,
        ..LiveGameSnapshot::default()
    }
}

/// Havuzdan tekrarsız `count` eleman çeker.
fn draw<T>(mut pool: Vec<T>, count: usize, random: Random) -> Vec<T> {
    let mut out = Vec::new();
    for _ in 0..count {
        let at = (random() * pool.len() as f64).floor() as usize;
        if at < pool.len() {
            out.push(pool.remove(at));
        }
    }
    out
}

pub fn random_enemies(own: &str, count: usize, random: Random) -> Vec<String> {
    let pool: Vec<String> = champions().iter().map(|c| c.name.clone()).filter(|n| n != own).collect();
    draw(pool, count, random)
}

fn spent(p: &LivePlayer) -> f64 {
    p.items.iter().fold(0.0, |sum, i| sum + i.price)
}

fn entry(item: Item) -> LiveItem {
    LiveItem {
        item_id: item.id,
        display_name: item.name_tr.clone(),
        count: 1,
        price: item.cost,
    }
}

/// Zamanı ilerletir; rakipler kendi gelirleriyle motorun onlara önereceği eşyaları alır.
pub fn advance(snapshot: &LiveGameSnapshot, seconds: f64) -> LiveGameSnapshot {
    let game_time = snapshot.game_time + seconds;
    let level = level_at(snapshot.game_mode, game_time);
    let mut next = snapshot.clone();
    next.game_time = game_time;
    next.current_gold = snapshot.current_gold + seconds * gold_per_second(snapshot.game_mode);
    for p in &mut next.players {
        p.level = p.level.max(level);
    }
    let players = next
        .players
        .iter()
        .map(|enemy| {
            if enemy.is_active_player || enemy.team == snapshot.active_team || enemy.items.len() >= SLOTS {
                return enemy.clone();
            }
            let gold = START_GOLD + game_time * gold_per_second(snapshot.game_mode) - spent(enemy);
            let mut view = next.clone();
            view.build_style = Some(BuildStyle::Auto);
            view.current_gold = gold;
            view.active_champion = enemy.champion_name.clone();
            view.active_team = enemy.team.clone();
            for p in &mut view.players {
                p.is_active_player = p.riot_id == enemy.riot_id;
            }
            let mut left = gold;
            let mut enemy = enemy.clone();
            // Sıradaki eşyaya para yetmiyorsa biriktirir, ucuzuna atlamaz.
            let threats = analyze_enemy_threats(&view, &[]);
            for rec in recommend_situational_items(&view, &[], &threats, None) {
                let Some(item) = find_item(rec.item_id) else { break };
                if item.cost > left || enemy.items.len() >= SLOTS {
                    break;
                }
                enemy.items.push(entry(item));
                left -= item.cost;
            }
            enemy
        })
        .collect();
    next.players = players;
    next
}

fn with_own_items(s: &LiveGameSnapshot, change: impl Fn(&mut Vec<LiveItem>)) -> LiveGameSnapshot {
    let mut next = s.clone();
    for p in next.players.iter_mut().filter(|p| p.is_active_player) {
        change(&mut p.items);
    }
    next
}

/// Alınamıyorsa nedenini, alınabiliyorsa None döner.
pub fn why_not_buy(snapshot: &LiveGameSnapshot, item: Item) -> Option<String> {
    let owned: Vec<Item> = snapshot
        .players
        .iter()
        .find(|p| p.is_active_player)
        .map(|p| p.items.iter().filter_map(|i| find_item(i.item_id)).collect())
        .unwrap_or_default();
    if owned.len() >= SLOTS {
        return Some("Envanterin dolu; önce bir eşyayı çıkar.".into());
    }
    if owned.iter().any(|i| i.base_id == item.base_id) {
        return Some(format!("{} zaten sende.", item.name_tr));
    }
    if item.kind == ItemKind::Boots && owned.iter().any(|i| i.kind == ItemKind::Boots) {
        return Some("Zaten bir çizmen var.".into());
    }
    let clash = owned
        .iter()
        .find(|i| i.kind != ItemKind::Component && i.groups.iter().any(|g| item.groups.contains(g)));
    if let Some(clash) = clash {
        return Some(format!("{} ile birlikte alınamaz.", clash.name_tr));
    }
    if item.cost > snapshot.current_gold {
        return Some(format!(
            "{} altın eksik; süreyi ilerlet.",
            num((item.cost - snapshot.current_gold).ceil())
        ));
    }
    None
}

pub fn buy_item(snapshot: &LiveGameSnapshot, item: Item) -> LiveGameSnapshot {
    let mut next = with_own_items(snapshot, |items| items.push(entry(item)));
    next.current_gold = snapshot.current_gold - item.cost;
    next
}

/// Denemeyi geri alma: ödenen altın tam döner.
pub fn remove_item(snapshot: &LiveGameSnapshot, item_id: i64) -> LiveGameSnapshot {
    let mut next = snapshot.clone();
    let Some(own) = next.players.iter_mut().find(|p| p.is_active_player) else {
        return next;
    };
    if let Some(at) = own.items.iter().position(|i| i.item_id == item_id) {
        let held = own.items.remove(at);
        next.current_gold += held.price;
    }
    next
}

/// Aynı kademeden, henüz alınmamış eklentiler.
pub fn deal_cards(catalog: &[AugmentCatalogEntry], picked: &[i64], random: Random, count: usize) -> Vec<i64> {
    let free: Vec<&AugmentCatalogEntry> = catalog
        .iter()
        .filter(|a| a.kind.unwrap_or_default() == CardKind::Augment && !picked.contains(&a.id))
        .collect();
    let tiers: Vec<&str> = ["Silver", "Gold", "Prismatic"]
        .into_iter()
        .filter(|t| free.iter().filter(|a| a.tier == *t).count() >= count)
        .collect();
    if tiers.is_empty() {
        return Vec::new();
    }
    let Some(tier) = tiers.get((random() * tiers.len() as f64).floor() as usize) else {
        return Vec::new();
    };
    let pool: Vec<i64> = free.iter().filter(|a| a.tier == *tier).map(|a| a.id).collect();
    draw(pool, count, random)
}
