use crate::data::champions::{ChampRole, ChampionMeta};
use crate::data::opgg::OpggData;
use crate::js::desc;
use crate::types::GameMode;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SpellPick {
    pub id: i64,
    pub name: String,
    pub reason: String,
}

/// Riot'un Türkçe adları; oyuncuların kullandığı ad farklıysa parantezde.
pub fn spell_name(id: i64) -> Option<&'static str> {
    Some(match id {
        1 => "Arındır",
        3 => "Bitkinlik",
        4 => "Sıçra (Flash)",
        6 => "Hayalet",
        7 => "Şifa",
        13 => "Berrak Zihin",
        14 => "Tutuştur",
        21 => "Bariyer",
        32 => "Tuttur (Kartopu)",
        _ => return None,
    })
}

/// Bitkinlik Şamata'da yoktur. Arena'da büyüler sabittir, seçilecek bir şey yoktur.
fn available(mode: GameMode) -> Option<&'static [i64]> {
    match mode {
        GameMode::Aram => Some(&[1, 3, 4, 6, 7, 13, 14, 21, 32]),
        GameMode::AramMayhem => Some(&[1, 4, 6, 7, 13, 14, 21, 32]),
        _ => None,
    }
}

/// Rolün her büyüden ne kadar yararlandığı. Flash herkese ilk seçimdir.
fn role_value(role: ChampRole, id: i64) -> f64 {
    let table: &[(i64, f64)] = match role {
        ChampRole::Tank => &[(32, 78.0), (6, 42.0), (7, 30.0), (3, 35.0), (14, 25.0), (21, 20.0), (1, 20.0)],
        ChampRole::Bruiser => &[(32, 76.0), (6, 50.0), (14, 40.0), (7, 32.0), (21, 28.0), (3, 30.0), (1, 25.0)],
        ChampRole::Skirmisher => &[(32, 68.0), (6, 55.0), (14, 42.0), (7, 38.0), (21, 36.0), (3, 32.0), (1, 30.0)],
        ChampRole::Assassin => &[(32, 66.0), (14, 54.0), (6, 38.0), (21, 35.0), (3, 28.0), (7, 26.0), (1, 20.0)],
        ChampRole::Marksman => &[(6, 54.0), (21, 52.0), (7, 50.0), (1, 40.0), (3, 40.0), (14, 28.0), (32, 18.0)],
        ChampRole::Mage => &[(21, 52.0), (6, 44.0), (14, 44.0), (7, 36.0), (3, 38.0), (1, 28.0), (32, 24.0)],
        ChampRole::Enchanter => &[(7, 50.0), (3, 50.0), (21, 44.0), (6, 42.0), (14, 30.0), (1, 26.0), (32, 14.0)],
    };
    table.iter().find(|(i, _)| *i == id).map_or(0.0, |(_, v)| *v)
}

fn why(id: i64) -> &'static str {
    match id {
        1 => "kontrolden kurtarır",
        3 => "üstüne atlayanın hasarını keser",
        4 => "kaçış ve giriş için her şampiyonda ilk seçim",
        6 => "uzun süre hız verir, konum almayı ve kovalamayı kolaylaştırır",
        7 => "seni ve bir takım arkadaşını iyileştirir",
        13 => "mana sorununu çözer; ARAM'da üsse dönemezsin",
        14 => "öldürme hasarı ve iyileşme kesme",
        21 => "anlık hasarı karşılar",
        32 => "yakın dövüşçüye menzilli giriş sağlar",
        _ => "",
    }
}

/// İki büyü önerir; mod büyü seçtirmiyorsa None.
pub fn recommend_spells(champ: &ChampionMeta, mode: GameMode, opgg: Option<&OpggData>) -> Option<Vec<SpellPick>> {
    let available = available(mode)?;
    let mut value: Vec<(i64, f64)> = available.iter().map(|id| (*id, role_value(champ.role, *id))).collect();
    let get = |value: &[(i64, f64)], id: i64| value.iter().find(|(i, _)| *i == id).map(|(_, v)| *v);
    let add = |value: &mut Vec<(i64, f64)>, id: i64, amount: f64| {
        if let Some(entry) = value.iter_mut().find(|(i, _)| *i == id) {
            entry.1 += amount;
        }
    };
    let set = |value: &mut Vec<(i64, f64)>, id: i64, to: f64| match value.iter_mut().find(|(i, _)| *i == id) {
        Some(entry) => entry.1 = to,
        None => value.push((id, to)),
    };
    set(&mut value, 4, 90.0);
    // Menzilli tank/dövüşçü kartopuyla girmeye daha az muhtaçtır; nişancı ve büyücüde zaten düşük.
    if champ.ranged && get(&value, 32).unwrap_or(0.0) > 40.0 {
        add(&mut value, 32, -20.0);
    }
    if champ.uses_mana {
        let hungry = champ.has("mana_hungry");
        let caster = matches!(champ.role, ChampRole::Mage | ChampRole::Enchanter);
        add(
            &mut value,
            13,
            (if caster { 40.0 } else { 15.0 }) + (if hungry { 12.0 } else { 0.0 }),
        );
    } else {
        set(&mut value, 13, -100.0);
    }

    // Az maçlı çift kuralları tek başına ezmesin.
    let pair = opgg.and_then(|o| o.spells.as_ref());
    let trust = pair.map_or(0.0, |p| p.play / (p.play + 60.0));
    let popular: &[i64] = pair.map_or(&[], |p| &p.ids);
    for id in available {
        if let Some(pair) = pair {
            if popular.contains(id) {
                add(&mut value, *id, (40.0 + pair.pick_rate * 40.0) * trust);
            }
        }
    }

    value.sort_by(|a, b| desc(a.1, b.1));
    Some(
        value
            .into_iter()
            .take(2)
            .map(|(id, _)| {
                let extra = if popular.contains(&id) && id != 4 {
                    format!("; {} oyuncularının en sık seçimi (OP.GG)", champ.name)
                } else {
                    String::new()
                };
                SpellPick {
                    id,
                    name: spell_name(id).unwrap_or_default().to_string(),
                    reason: format!("{}{extra}", why(id)),
                }
            })
            .collect(),
    )
}
