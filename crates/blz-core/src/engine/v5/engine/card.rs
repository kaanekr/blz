//! Tek bir (şampiyon, kart, bağlam) değerlendirmesi ve sıralama.
use super::context::{build_fit, combos_and_blocks, evaluate_enemies, stat_support};
use super::kit::{ability, resolve_eligibility, summarize, trigger_profile, Kit};
use super::mechanics::{contribution, Input};
use super::stats::effective_stats;
use super::{champ_playstyles, champion_or_first, norm_level, norm_minutes, resolve_playstyle, to_v4_path};
use crate::engine::v5::types::*;
use crate::js::{clamp, num, round, round1, unique};
use indexmap::IndexMap;

struct Evidence {
    label: &'static str,
    spread: f64,
    adj: f64,
}

fn evidence_meta(key: &str) -> Evidence {
    let (label, spread, adj) = match key {
        "oyun_ici_dogrulanmis" => ("Oyun İçi Doğrulanmış", 2.0, 1.5),
        "kaynakla_dogrulanmis" => ("Kaynakla Doğrulanmış", 3.5, 0.8),
        "oyuncu_gozlemi" => ("Oyuncu Gözlemi", 6.0, 0.0),
        "belirsiz" => ("Belirsiz Etkileşim", 13.0, -2.0),
        "calismadigi_dogrulanmis" => ("Çalışmadığı Doğrulanmış", 0.0, 0.0),
        _ => ("Mekanik Kuvvetle Muhtemel", 5.5, 0.0),
    };
    Evidence { label, spread, adj }
}

fn grade(score: f64) -> &'static str {
    match score {
        s if s >= 88.0 => "S+",
        s if s >= 78.0 => "S",
        s if s >= 66.0 => "A",
        s if s >= 52.0 => "B",
        s if s >= 38.0 => "C",
        _ => "D",
    }
}

struct Shared<'a> {
    input: &'a RankInput,
    champ: &'static V5Champion,
    playstyle_count: usize,
    path: String,
    minutes: f64,
    level: f64,
    time_left: f64,
    owned: Vec<i64>,
    stats: EffectiveStats,
    kit: Kit,
}

fn shared_context(input: &RankInput) -> Shared<'_> {
    let key = if input.champ.is_empty() { "jax" } else { &input.champ };
    let champ = champion_or_first(key);
    let path = resolve_playstyle(&champ.key, input.path.as_deref().unwrap_or("")).path;
    let minutes = norm_minutes(input.minutes);
    let level = norm_level(input.level);
    let owned = unique(input.owned_augments.iter().copied());
    let stats = effective_stats(champ, &path, level, &input.items, &input.bonus_stats, &owned);
    Shared {
        input,
        champ,
        playstyle_count: champ_playstyles(&champ.key).len(),
        path,
        minutes,
        level,
        time_left: clamp((22.0 - minutes) / 18.0, 0.08, 1.0),
        owned,
        stats,
        kit: summarize(champ),
    }
}

/// Kartın şampiyonda hangi yeteneklerle çalıştığını gösteren rozetler.
fn working_abilities(aug: &V5Augment, champ: &'static V5Champion, effective_slot: Option<&str>) -> Vec<String> {
    if aug.spell_bound {
        if let Some((slot, ab)) = effective_slot.and_then(|s| Some((s, ability(champ, s)?))) {
            return vec![format!("{slot} ({})", ab.name_tr)];
        }
    }
    let family = aug.trigger_family.as_str();
    let mut out = Vec::new();
    for s in ["P", "Q", "W", "E", "R"] {
        let Some(ab) = ability(champ, s) else { continue };
        let named = || format!("{s} ({})", ab.name_tr);
        let badge = match family {
            "spin_amplification" if ab.spin_status != "none" => Some(format!("{s} (Dönüş)")),
            "heal_to_damage" | "heal_event" if ab.heal_type != "none" => Some(format!("{s} (İyileştirme)")),
            "shield_event" if ab.shield_type != "none" => Some(format!("{s} (Kalkan)")),
            "dash_blink" if ab.mobility_type == "dash" || ab.mobility_type == "blink" => Some(format!("{s} (Hareket)")),
            "cc_apply" if ab.cc_type != "none" => Some(format!("{s} (KK)")),
            "ultimate_reset_or_haste" | "ultimate_cast" if s == "R" => Some(format!("R ({})", ab.name_tr)),
            "hive_stack_on_hit" if ab.is_multi_hit || ab.uses_shadow || ab.uses_clone || ab.is_dot => Some(named()),
            "on_attack_ap" if ab.is_empowered_attack || ab.applies_on_attack => Some(format!("{s} (Saldırı)")),
            "on_hit_cd_refund" if ab.applies_on_hit || ab.is_recast_or_loop => Some(named()),
            _ => None,
        };
        out.extend(badge);
    }
    if out.is_empty() && ["Q", "W", "E", "R"].iter().any(|k| champ.abilities.contains_key(*k)) {
        out.push("Genel Kit / Normal Saldırı".into());
    }
    out.truncate(5);
    out
}

fn evaluate_card(aug: &'static V5Augment, shared: &Shared) -> CardResult {
    let Shared {
        input,
        champ,
        ref path,
        ref stats,
        ref kit,
        ref owned,
        minutes,
        time_left,
        playstyle_count,
        ..
    } = *shared;
    let enemy = evaluate_enemies(&input.enemies, &input.enemy_builds, path, aug);
    let raw_bound = input.bound_slots.get(&aug.id).filter(|s| !s.is_empty()).map(|s| s.to_uppercase());
    let elig = resolve_eligibility(champ, aug, raw_bound.as_deref(), kit);
    let meta = evidence_meta(&elig.evidence);
    let slot = elig.effective_slot.as_deref();
    let stat_info = stat_support(&champ.key, aug, playstyle_count);
    let card = CardResult {
        id: aug.id,
        name_tr: aug.name_tr.clone(),
        name_en: aug.name_en.clone(),
        tier: aug.tier.clone(),
        desc_tr: aug.desc_tr.clone(),
        trigger_family: aug.trigger_family.clone(),
        formula_mode: aug.formula_mode.clone(),
        spell_bound: aug.spell_bound,
        bound_slot: elig.effective_slot.clone(),
        valid_slots: elig.valid_slots.clone(),
        eligible: elig.eligible,
        confidence: elig.evidence.clone(),
        confidence_label: meta.label.into(),
        ..Default::default()
    };

    if !elig.eligible {
        return CardResult {
            score: 12.0,
            score_range: [12.0, 12.0],
            grade: "D".into(),
            components: Components {
                mechanic_fit: -25.0,
                incompatibilities: -25.0,
                ..Default::default()
            },
            trigger_profile: TriggerProfile {
                multi_target_factor: 1.0,
                copy_mult: 1.0,
                ..Default::default()
            },
            math_lines: vec![elig.reason.clone()],
            stat_info,
            summary: format!("Çalışmaz / uyumsuz: {}", elig.reason),
            ..card
        };
    }

    let trig = trigger_profile(aug, champ, kit, stats, owned, slot);
    let mech = contribution(&Input {
        aug,
        champ,
        kit,
        stats,
        trig: &trig,
        path,
        minutes,
        enemy: &enemy,
        effective_slot: slot,
        owned,
        evidence: &elig.evidence,
    });
    let (fit, pivot) = build_fit(aug, path, stats, minutes);
    let combo = combos_and_blocks(aug, owned, time_left);

    let components = Components {
        base_power: mech.base_power,
        mechanic_fit: mech.mech,
        trigger_freq: mech.trigger,
        build_fit: round1(fit),
        item_contribution: mech.item,
        enemy_impact: enemy.score_delta,
        game_phase: mech.phase,
        completed_combo: combo.completed,
        future_potential: round1(mech.future + combo.potential),
        stat_support: stat_info.score,
        incompatibilities: round1(mech.penalty + pivot + combo.block_penalty),
        evidence_confidence: meta.adj,
    };

    let total = components.base_power
        + components.mechanic_fit
        + components.trigger_freq
        + components.build_fit
        + components.item_contribution
        + components.enemy_impact
        + components.game_phase
        + components.completed_combo
        + components.future_potential
        + components.stat_support
        + components.incompatibilities
        + components.evidence_confidence;

    let score = round(clamp(total, 0.0, 100.0));
    let min = round(clamp(score - meta.spread, 0.0, 100.0));
    let max = round(clamp(score + meta.spread, 0.0, 100.0));
    let grade = grade(score);

    let mut parts = Vec::new();
    if mech.mech >= 12.0 {
        parts.push(format!("güçlü mekanik uyum (+{})", num(mech.mech)));
    } else if mech.mech <= -6.0 {
        parts.push(format!("zayıf mekanik uyum ({})", num(mech.mech)));
    }
    if let Some(first) = combo.active.first() {
        parts.push(format!("tamamlanan kombo: {}", first.label));
    }
    if mech.item >= 7.0 {
        parts.push(format!("mevcut eşyalar destekliyor (+{})", num(mech.item)));
    }
    if pivot <= -4.0 {
        parts.push(format!("yatırım ters yönde ({})", num(pivot)));
    }
    if let Some(first) = combo.anti_hits.first() {
        parts.push(format!("anti-sinerji: {}", first.label));
    }
    if elig.evidence == "belirsiz" {
        parts.push(format!("belirsiz etkileşim [{}–{}]", num(min), num(max)));
    }
    let summary = if parts.is_empty() {
        format!("{} ({path}) için standart katkı ({grade}).", champ.name)
    } else {
        format!("{} ({path}) için {}.", champ.name, parts.join(", "))
    };

    let formula_mode = match (mech.has_math_formula, aug.formula_mode.as_str()) {
        (true, "exact") => "exact",
        (true, _) => "estimated",
        (false, _) => "decision_rule",
    };
    let mut math_lines = mech.lines;
    math_lines.push(enemy.note);
    math_lines.push(stat_info.note.clone());
    math_lines.retain(|line| !line.is_empty());

    CardResult {
        formula_mode: formula_mode.into(),
        score,
        score_range: [min, max],
        grade: grade.into(),
        components,
        trigger_profile: trig,
        working_abilities: working_abilities(aug, champ, slot),
        active_combos: combo.active,
        potential_combos: combo.potentials,
        anti_hits: combo.anti_hits,
        math_lines,
        stat_info,
        summary,
        ..card
    }
}

fn sorted_cards(shared: &Shared, augments: impl Iterator<Item = &'static V5Augment>) -> Vec<CardResult> {
    let mut results: Vec<CardResult> = augments.map(|a| evaluate_card(a, shared)).collect();
    results.sort_by(|a, b| crate::js::desc(a.score, b.score).then(a.id.cmp(&b.id)));
    results
}

pub fn rank(input: &RankInput) -> RankOutput {
    let shared = shared_context(input);
    let offered = unique(input.offers.iter().copied());
    let results = sorted_cards(&shared, offered.into_iter().filter_map(get_augment));
    output(shared, results)
}

/// `rank` ile aynı çıktı, bütün eklentiler için.
pub fn rank_all_output(input: &RankInput) -> RankOutput {
    let shared = shared_context(input);
    let results = sorted_cards(&shared, DATA.augments.iter());
    output(shared, results)
}

fn output(shared: Shared, results: Vec<CardResult>) -> RankOutput {
    let best_id = results.first().map(|r| r.id);
    let margin = match results.as_slice() {
        [best, second, ..] => best.score - second.score,
        _ => 0.0,
    };

    let s = &shared.stats;
    let effective_stats: IndexMap<String, f64> = [
        ("ap", s.ap),
        ("bonusAd", s.bonus_ad),
        ("totalAd", s.total_ad),
        ("bonusHp", s.bonus_hp),
        ("maxHp", s.max_hp),
        ("armor", s.armor),
        ("mr", s.mr),
        ("itemMana", s.item_mana),
        ("critChance", s.crit_chance * 100.0),
        ("attackSpeed", s.attack_speed),
        ("abilityHaste", s.ability_haste),
        ("investmentDepth", s.investment_depth * 100.0),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), round1(v)))
    .collect();

    RankOutput {
        champ: shared.champ.key.clone(),
        champ_name: shared.champ.name.clone(),
        v4_path: to_v4_path(&shared.path).into(),
        path: shared.path,
        minutes: shared.minutes,
        level: shared.level,
        effective_stats,
        best_id,
        margin,
        results,
        ..Default::default()
    }
}

/// Bütün eklentileri puanlar.
pub fn rank_all(input: &RankInput) -> Vec<CardResult> {
    sorted_cards(&shared_context(input), DATA.augments.iter())
}
