use super::augments::recommend_augments;
use super::build_styles::manual_path;
use super::threats::{active_player, champion_of, is_enemy, list_enemies, observed_build, player_items};
use super::v5::engine::champ_playstyles;
use super::v5::runtime;
use super::v5::types::{get_augment, get_champion, CardResult, RankInput};
use crate::data::champions::lookup_champion;
use crate::data::items::{find_item, StatKey};
use crate::data::opgg::OpggData;
use crate::js::{clamp, desc, num, unique};
use crate::types::*;
use std::collections::{BTreeMap, HashMap, HashSet};
use unicode_normalization::UnicodeNormalization;

/// augmentId -> bağlı tuş.
pub type BoundSlots = BTreeMap<i64, AbilitySlot>;

fn normalize(s: &str) -> String {
    s.nfkd()
        .filter(|c| !('\u{0300}'..='\u{036f}').contains(c))
        .flat_map(char::to_lowercase)
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        .collect()
}

fn champ_key_of(key: &str) -> Option<&'static str> {
    get_champion(key).map(|c| c.key.as_str())
}

fn champion_key(champ: &str) -> Option<&'static str> {
    const PREFIX: &str = "game_character_displayname_";
    champ_key_of(&lookup_champion(&[champ]).key).or_else(|| {
        let bare = match champ.get(..PREFIX.len()) {
            Some(head) if head.eq_ignore_ascii_case(PREFIX) => &champ[PREFIX.len()..],
            _ => champ,
        };
        champ_key_of(&normalize(bare))
    })
}

pub fn live_v5_paths(champ: &str) -> Vec<String> {
    champion_key(champ).map_or_else(Vec::new, |key| unique(champ_playstyles(key).into_iter().map(|p| p.path.clone())))
}

fn matches(card: &AugmentCatalogEntry) -> bool {
    if card.kind.is_some_and(|k| k != CardKind::Augment) {
        return false;
    }
    let Some(target) = get_augment(card.id) else { return false };
    // IDs from Arena and Şamata can collide. Never join these pools by ID alone.
    if card.mode.as_deref() == Some("arena") {
        return false;
    }
    if !card.api_name.is_empty() && !target.api_name.is_empty() {
        return normalize(&card.api_name) == normalize(&target.api_name);
    }
    (!card.name_en.is_empty() && normalize(&card.name_en) == normalize(&target.name_en))
        || (!card.name_tr.is_empty() && normalize(&card.name_tr) == normalize(&target.name_tr))
}

fn observed_path(player: &LivePlayer) -> Option<&'static str> {
    use StatKey::*;
    let (mut ap, mut ad, mut tank, mut support) = (0.0, 0.0, 0.0, 0.0);
    for i in player.items.iter().filter_map(|i| find_item(i.item_id)) {
        let v = |key| i.stats.val(key);
        ap += v(Ap) * 21.75;
        ad += v(Ad) * 35.0 + v(As) * 25.0 + v(Crit) * 40.0;
        tank += v(Hp) * 2.67 + (v(Armor) + v(Mr)) * 20.0;
        support += v(HealPower) * 150.0;
    }
    let mut stats = [
        ("Full AP", ap),
        ("Full AD", ad),
        ("Full Tank", tank),
        ("Aşırı İyileştirme / Destek", support),
    ];
    stats.sort_by(|a, b| desc(a.1, b.1));
    let (path, value) = stats[0];
    (value >= 600.0).then_some(path)
}

/// Canlı maçtan motor girdisi; şampiyon ya da yol çözülemezse None.
fn rank_input(
    offers: Vec<i64>,
    snapshot: &LiveGameSnapshot,
    picked: &[AugmentCatalogEntry],
    slots: &BoundSlots,
    path_override: Option<&str>,
) -> Option<RankInput> {
    let player = active_player(snapshot)?;
    let champ = champion_key(&champion_of(player).key)?;
    let paths = champ_playstyles(champ);
    let path = manual_path(snapshot.build_style, &champion_of(player))
        .or_else(|| path_override.filter(|p| !p.is_empty()).or_else(|| observed_path(player)))
        .or_else(|| paths.iter().find(|p| p.role_type == "Oncelikli").map(|p| p.path.as_str()))
        .or_else(|| paths.first().map(|p| p.path.as_str()))
        .filter(|p| !p.is_empty())?;
    let enemies = list_enemies(snapshot);
    Some(RankInput {
        champ: champ.to_string(),
        path: Some(path.to_string()),
        build_style: snapshot.build_style,
        level: player.level,
        minutes: snapshot.game_time / 60.0,
        gold: snapshot.current_gold,
        items: player.items.iter().map(|i| i.item_id).collect(),
        owned_augments: picked.iter().filter(|p| matches(p)).map(|p| p.id).collect(),
        bound_slots: slots.iter().map(|(id, slot)| (*id, slot.as_str().to_string())).collect(),
        offers,
        allies: snapshot
            .players
            .iter()
            .filter(|p| !p.is_active_player && !is_enemy(&enemies, p))
            .map(|p| champion_of(p).key)
            .collect(),
        enemies: enemies
            .iter()
            .map(|p| champion_key(&champion_of(p).key).unwrap_or("").to_string())
            .collect(),
        enemy_builds: enemies
            .iter()
            .map(|p| match observed_build(&player_items(Some(p))).label.as_deref() {
                None | Some("") => "Bilinmiyor".to_string(),
                Some("Destek") => "Aşırı İyileştirme / Destek".to_string(),
                Some("Karma") => "Karma".to_string(),
                Some(label) => format!("Full {label}"),
            })
            .collect(),
        bonus_stats: Default::default(),
    })
}

fn mark_fallback(mut r: AugmentRecommendation) -> AugmentRecommendation {
    r.reasons.push("Bu puan yedek öneri motoruyla hesaplandı.".into());
    r
}

/// V5 sonucunu kart önerisine çevirir.
fn from_v5(old: AugmentRecommendation, r: &CardResult, slots: &BoundSlots) -> AugmentRecommendation {
    let slot = slots.get(&r.id).map(|s| s.as_str());
    let mut augment = old.augment;
    let text = if r.desc_tr.is_empty() { &augment.desc_tr } else { &r.desc_tr };
    augment.desc_tr = text.replace("[Bağlı Yetenek]", slot.unwrap_or("Bağlı yetenek"));
    let card = |augment, score, grade: &str, evidence: Option<&str>, reasons| AugmentRecommendation {
        evidence: evidence.map(str::to_string),
        augment,
        score,
        grade: grade.into(),
        reasons,
        versus: None,
        spell_warning: None,
        reroll_hint: None,
        resolved_slot: None,
    };
    if !r.eligible {
        let why = if r.summary.is_empty() {
            "Bu şampiyon veya yetenek yuvasıyla çalışmaz"
        } else {
            &r.summary
        };
        return card(augment, 0.0, "D", None, vec![format!("V5 · {why}")]);
    }
    let score = clamp(r.score, 0.0, 100.0);
    let grade = if ["S+", "S", "A", "B", "C", "D"].contains(&r.grade.as_str()) {
        r.grade.as_str()
    } else {
        "C"
    };
    let unbound = augment.spell_bound.as_deref() == Some("spell") && slot.is_none();
    let abilities: Vec<&str> = r
        .working_abilities
        .iter()
        .map(String::as_str)
        .filter(|a| *a != "Genel Kit / Normal Saldırı")
        .collect();
    let summary = if r.summary.is_empty() {
        "Canlı maç değerlendirmesi"
    } else {
        &r.summary
    };
    let mut reasons = vec![format!(
        "V5 · {}",
        if unbound {
            "Puan tahmini. Karttaki Q, W, E veya R'yi seç."
        } else {
            summary
        }
    )];
    let evidence = if unbound {
        "Yuva eksik"
    } else if r.formula_mode == "bilgisi_yetersiz" || r.confidence == "belirsiz" {
        "Veri sınırlı"
    } else if r.confidence == "kaynakla_dogrulanmis" && r.formula_mode == "gercek_formul" {
        "Kaynaklı formül"
    } else {
        "Tahmini"
    };
    let [low, high] = r.score_range;
    if !unbound && low <= score && score <= high {
        reasons.push(format!("Model aralığı {}–{} · kazanma olasılığı değildir.", num(low), num(high)));
    }
    for pair in &r.active_combos {
        let kind = if pair.evidence == "kaynakla_dogrulanmis" {
            "Sinerji"
        } else {
            "Olası sinerji"
        };
        reasons.push(format!("{kind} · {}", pair.label));
    }
    reasons.extend(r.anti_hits.iter().map(|pair| format!("Çakışma · {}", pair.label)));
    if unbound {
        reasons.push(summary.to_string());
    } else if !abilities.is_empty() {
        reasons.push(format!("İlgili yetenekler · {}", abilities.join(", ")));
    }
    for line in &r.math_lines {
        if line.is_empty() || line == "AramHex verisinde yok." {
            continue;
        }
        reasons.push(line.replacen("Rakip savunması bilinmiyor; sv ", "Direnç tahmini, seviye ", 1));
    }
    card(augment, score, grade, Some(evidence), unique(reasons))
}

/// Desteklenmeyen her kart önceki öneri motorunda kalır.
#[allow(clippy::too_many_arguments)]
pub fn recommend_live_v5(
    offered: &[i64],
    snapshot: &LiveGameSnapshot,
    picked: &[AugmentCatalogEntry],
    catalog: &[AugmentCatalogEntry],
    threats: &ThreatProfile,
    opgg: Option<&OpggData>,
    slots: &BoundSlots,
    path_override: Option<&str>,
) -> Vec<AugmentRecommendation> {
    let original = || recommend_augments(offered, snapshot, picked, catalog, threats, opgg);
    let legacy = || original().into_iter().map(mark_fallback).collect();
    if snapshot.game_mode != GameMode::AramMayhem {
        return original();
    }
    let ids: HashSet<i64> = catalog.iter().filter(|card| matches(card)).map(|card| card.id).collect();
    let offers = unique(offered.iter().copied().filter(|id| ids.contains(id)));
    if offers.is_empty() {
        return legacy();
    }
    let Some(input) = rank_input(offers, snapshot, picked, slots, path_override) else {
        return legacy();
    };
    let ranked = runtime::rank(&input);
    let missing = |id: &i64| !ranked.results.iter().any(|r| r.id == *id && r.score.is_finite());
    if ranked.champ != input.champ || input.offers.iter().any(missing) {
        return legacy();
    }
    let by_id: HashMap<i64, &CardResult> = ranked.results.iter().map(|r| (r.id, r)).collect();
    let mut out: Vec<AugmentRecommendation> = original()
        .into_iter()
        .map(|old| {
            let id = old.augment.id;
            match by_id.get(&id).filter(|_| ids.contains(&id)) {
                Some(r) => from_v5(old, r, slots),
                None => mark_fallback(old),
            }
        })
        .collect();
    out.sort_by(|a, b| desc(a.score, b.score).then(a.augment.id.cmp(&b.augment.id)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::augments::augment_catalog;
    use crate::data::mock::mock_scenarios;

    /// liveV5.test.ts "passes live items, time, level, owned cards and bindings without inventing enemy builds".
    #[test]
    fn passes_live_context_without_inventing_enemy_builds() {
        let card = augment_catalog()
            .iter()
            .find(|c| c.mode.as_deref() == Some("aram") && matches(c))
            .unwrap()
            .clone();
        let mut game = mock_scenarios()[0].snapshot.clone();
        game.game_mode = GameMode::AramMayhem;
        game.players.iter_mut().for_each(|p| p.items.clear());
        let binding = BoundSlots::from([(card.id, AbilitySlot::Q)]);
        let input = rank_input(vec![card.id], &game, std::slice::from_ref(&card), &binding, Some("Full Tank")).unwrap();
        assert_eq!(input.path.as_deref(), Some("Full Tank"));
        assert!(input.items.is_empty());
        assert_eq!(input.minutes, game.game_time / 60.0);
        assert_eq!(input.level, active_player(&game).unwrap().level);
        assert_eq!(input.owned_augments, [card.id]);
        assert_eq!(input.bound_slots, HashMap::from([(card.id, "Q".to_string())]));
        let enemies = game.players.iter().filter(|p| p.team != game.active_team).count();
        assert_eq!(input.enemy_builds, vec!["Bilinmiyor"; enemies]);
    }
}
