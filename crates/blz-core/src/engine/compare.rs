use super::items::is_finished;
use super::threats::{active_player, champion_of, list_enemies, player_items};
use crate::data::items::{find_item, Item, StatKey};
use crate::js::round;
use crate::types::LiveGameSnapshot;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::LazyLock;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SkillSample {
    pub slot: String,
    pub kind: String,
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Benchmark {
    pub skills: Vec<SkillSample>,
    pub aa: f64,
    pub spell: f64,
    pub hp: f64,
    pub ad: f64,
    pub ap: f64,
    pub physical: f64,
    pub magic: f64,
}

#[derive(Deserialize)]
struct ProfileSkill {
    slot: String,
    kind: String,
    mods: Vec<(usize, Vec<f64>)>,
}

#[derive(Deserialize)]
struct Profile {
    stats: Vec<Vec<f64>>,
    skills: Vec<ProfileSkill>,
}

static PROFILES: LazyLock<HashMap<i64, Profile>> = LazyLock::new(|| {
    let raw: HashMap<String, Profile> =
        serde_json::from_str(include_str!("../../data/duel.json")).expect("paketlenmiş düello verisi bozuk");
    raw.into_iter()
        .map(|(id, p)| (id.parse().expect("şampiyon kimliği sayı olmalı"), p))
        .collect()
});

struct Bases {
    hp: f64,
    ad: f64,
    armor: f64,
    mr: f64,
    speed: f64,
    ratio: f64,
    growth: f64,
}

fn bases(id: i64, level: f64) -> Bases {
    let p = PROFILES.get(&id);
    let n = level - 1.0;
    let g = n * (0.7025 + 0.0175 * n);
    let stat = |k: usize, fallback: f64| p.map_or(fallback, |p| p.stats[k][0] + p.stats[k][1] * g);
    Bases {
        hp: stat(0, 580.0 + 95.0 * n),
        ad: stat(1, 60.0 + 3.2 * n),
        armor: stat(2, 28.0 + 4.2 * n),
        mr: stat(3, 30.0 + 1.45 * n),
        speed: p.map_or(0.658, |p| p.stats[4][0]),
        ratio: p.map_or(0.658, |p| if p.stats[5][0] != 0.0 { p.stats[5][0] } else { p.stats[4][0] }),
        growth: p.map_or(3.2 * n, |p| p.stats[4][1] * g),
    }
}

fn consume(remaining: &mut Vec<Item>, id: i64) {
    if let Some(i) = remaining.iter().position(|x| x.id == id && !is_finished(x)) {
        remaining.remove(i);
    } else if let Some(item) = find_item(id) {
        for part in &item.from {
            consume(remaining, *part);
        }
    }
}

fn sum(items: &[Item], key: StatKey) -> f64 {
    items.iter().fold(0.0, |v, i| v + i.stats.val(key))
}

struct Against {
    aa: f64,
    spell: f64,
    phys: f64,
    magic: f64,
}

// Genel büyü ile geçmiş yetenek örnekleri ayrıdır, asla toplanmaz.
pub fn benchmark(snapshot: &LiveGameSnapshot, owned: &[Item], candidate: Option<Item>) -> Benchmark {
    let mut remaining: Vec<Item> = owned.to_vec();
    if let Some(candidate) = candidate {
        for part in &candidate.from {
            consume(&mut remaining, *part);
        }
        remaining.push(candidate);
    }
    let total = |k: StatKey| sum(&remaining, k);
    let has = |id: i64| remaining.iter().any(|i| i.base_id == id);
    let me = active_player(snapshot);
    let level = me.map_or(1.0, |p| p.level);
    let id = me.map_or(0, |p| champion_of(p).id);
    let base = bases(id, level);
    let hp = base.hp + total(StatKey::Hp);
    let ad = base.ad + total(StatKey::Ad) + if has(2501) { total(StatKey::Hp) * 0.025 } else { 0.0 };
    let ap = (total(StatKey::Ap) + if has(4633) { total(StatKey::Hp) * 0.02 } else { 0.0 }) * if has(3089) { 1.3 } else { 1.0 };
    let speed = (base.speed + base.ratio * (base.growth + total(StatKey::As)) / 100.0).min(2.5);
    let physical = ad * speed * 5.0 * (1.0 + 0.75 * (total(StatKey::Crit) / 100.0).min(1.0));
    let against: Vec<Against> = list_enemies(snapshot)
        .into_iter()
        .map(|t| {
            let gear = player_items(Some(t));
            let mitigation = |base: f64, pct: f64, flat: f64| 100.0 / (100.0 + (base * (1.0 - pct / 100.0) - flat).max(0.0));
            let enemy = bases(champion_of(t).id, t.level);
            let armor = enemy.armor + sum(&gear, StatKey::Armor);
            let mr = enemy.mr + sum(&gear, StatKey::Mr);
            let phys = mitigation(armor, total(StatKey::ArmorPen), total(StatKey::Lethality));
            let magic = mitigation(mr, total(StatKey::MagicPenPct), total(StatKey::MagicPen));
            Against {
                aa: physical * phys,
                spell: (200.0 + 0.8 * ap) * magic,
                phys,
                magic,
            }
        })
        .collect();
    let count = (against.len() as f64).max(1.0);
    let avg = |pick: fn(&Against) -> f64| round(against.iter().fold(0.0, |n, t| n + pick(t)) / count);
    let stats = [1.0, ap / 100.0, ad / 100.0, (ad - base.ad) / 100.0, total(StatKey::Hp) / 100.0];
    let skills = PROFILES
        .get(&id)
        .map_or(&[][..], |p| p.skills.as_slice())
        .iter()
        .filter_map(|skill| {
            let ult = skill.slot == "R";
            if ult && level < 6.0 {
                return None;
            }
            let rank = if ult {
                f64::from(u8::from(level >= 11.0) + u8::from(level >= 16.0))
            } else {
                ((level - 1.0) / 4.0).floor()
            };
            let raw = skill
                .mods
                .iter()
                .fold(0.0, |n, (k, v)| n + stats[*k] * v[rank.min(v.len() as f64 - 1.0) as usize]);
            let mult: Option<fn(&Against) -> f64> = match skill.kind.as_str() {
                "physical" => Some(|e| e.phys),
                "magic" => Some(|e| e.magic),
                _ => None,
            };
            let factor = match mult {
                Some(_) if against.is_empty() => return None,
                Some(pick) => against.iter().fold(0.0, |n, e| n + pick(e)) / against.len() as f64,
                None => 1.0,
            };
            Some(SkillSample {
                slot: skill.slot.clone(),
                kind: skill.kind.clone(),
                value: round(raw * factor),
            })
        })
        .collect();
    Benchmark {
        skills,
        aa: avg(|t| t.aa),
        spell: avg(|t| t.spell),
        hp: round(hp),
        ad: round(ad),
        ap: round(ap),
        physical: round(hp * (1.0 + (base.armor + total(StatKey::Armor)) / 100.0)),
        magic: round(hp * (1.0 + (base.mr + total(StatKey::Mr)) / 100.0)),
    }
}
