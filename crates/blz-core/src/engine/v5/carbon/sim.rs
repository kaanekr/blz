//! Kit özeti, 3 sn / 10 sn savaş pencereleri, yük, bekleme süresi ve kritik hesapları.
use super::coeffs::Record;
use crate::engine::v5::types::{EffectiveStats, V5Ability, V5Champion};
use crate::js::{clamp, num, round, round1, round2};
use serde::Serialize;

/// `a || b`: 0 ve NaN "yok" sayılır.
pub fn or(v: f64, fallback: f64) -> f64 {
    if v == 0.0 || v.is_nan() {
        fallback
    } else {
        v
    }
}

pub fn eval_level_curve(levels: &[f64], level: f64) -> f64 {
    if levels.is_empty() {
        return 0.0;
    }
    let idx = clamp(round(or(level, 1.0)) - 1.0, 0.0, (levels.len() - 1) as f64);
    or(levels[idx as usize], 0.0)
}

#[derive(Default)]
pub struct Kit {
    pub basic: Vec<&'static V5Ability>,
    pub ult: Option<&'static V5Ability>,
    multi_hit: u32,
    dot: u32,
    aoe: u32,
    proj: u32,
    shadow: u32,
    pub clone: u32,
    pub summon: u32,
    pub on_hit: u32,
    empowered: u32,
    pub self_heal: u32,
    pub ally_heal: u32,
    minion_heal: bool,
    pub self_shield: u32,
    pub ally_shield: u32,
    hard_cc: u32,
    soft_cc: u32,
    full_reset: u32,
    partial_cdr: u32,
    pub ap_scalings: u32,
    pub verified_spin: bool,
    pub wiki_spin: bool,
    avg_basic_cd: f64,
    min_basic_cd: f64,
    ult_cd: f64,
    is_ammo_ult: bool,
}

impl Kit {
    pub fn has_heal_or_shield(&self) -> bool {
        self.self_heal + self.ally_heal + self.self_shield + self.ally_shield > 0
    }
    pub fn hard_cc(&self) -> u32 {
        self.hard_cc
    }
}

fn first_cd(ab: &V5Ability) -> f64 {
    ab.cooldowns.first().copied().unwrap_or(0.0)
}

pub fn summarize_kit(champ: &'static V5Champion) -> Kit {
    let mut kit = Kit {
        basic: ["Q", "W", "E"].iter().filter_map(|k| champ.abilities.get(*k)).collect(),
        ult: champ.abilities.get("R"),
        ..Kit::default()
    };
    for ab in ["P", "Q", "W", "E", "R"].iter().filter_map(|k| champ.abilities.get(*k)) {
        kit.ap_scalings += ab.scalings.iter().any(|s| s.contains("ap") || s.contains("yetenek")) as u32;
        kit.multi_hit += ab.is_multi_hit as u32;
        kit.dot += ab.is_dot as u32;
        kit.aoe += ab.is_aoe as u32;
        kit.proj += ab.is_projectile as u32;
        kit.shadow += ab.uses_shadow as u32;
        kit.clone += ab.uses_clone as u32;
        kit.summon += ab.uses_summon as u32;
        kit.on_hit += ab.applies_on_hit as u32;
        kit.empowered += ab.is_empowered_attack as u32;
        kit.self_heal += (ab.heal_type == "self" || ab.heal_type == "both") as u32;
        kit.ally_heal += (ab.heal_type == "ally" || ab.heal_type == "both") as u32;
        kit.minion_heal |= ab.heal_minion;
        kit.self_shield += (ab.shield_type == "self" || ab.shield_type == "both") as u32;
        kit.ally_shield += (ab.shield_type == "ally" || ab.shield_type == "both") as u32;
        match ab.cc_type.as_str() {
            "hard_cc" => kit.hard_cc += 1,
            "soft_cc" => kit.soft_cc += 1,
            _ => {}
        }
        match ab.cooldown_reset_type.as_str() {
            "full_reset" => kit.full_reset += 1,
            "partial_cdr" => kit.partial_cdr += 1,
            _ => {}
        }
        match ab.spin_status.as_str() {
            "verified_spin" => kit.verified_spin = true,
            "wiki_candidate_spin" => kit.wiki_spin = true,
            _ => {}
        }
    }
    kit.avg_basic_cd = if kit.basic.is_empty() {
        8.0
    } else {
        kit.basic.iter().fold(0.0, |a, b| a + or(first_cd(b), 8.0).max(1.0)) / kit.basic.len() as f64
    };
    kit.min_basic_cd = kit
        .basic
        .iter()
        .map(|b| or(first_cd(b), 5.0).max(0.8))
        .reduce(f64::min)
        .unwrap_or(5.0);
    kit.ult_cd = kit.ult.map_or(80.0, |u| or(first_cd(u), 80.0).max(6.0));
    kit.is_ammo_ult = kit.ult.is_some_and(|u| u.is_ammo_ult);
    kit
}

pub fn ability_cd_at_level(ab: Option<&V5Ability>, level: f64, haste: f64) -> f64 {
    let Some(ab) = ab.filter(|a| !a.cooldowns.is_empty()) else {
        return 10.0;
    };
    let frac = clamp((level - 1.0) / 17.0, 0.0, 1.0);
    let last = (ab.cooldowns.len() - 1) as f64;
    let idx = last.min(round(frac * last)) as usize;
    let base = or(ab.cooldowns[idx], or(ab.cooldowns[0], 8.0)).max(0.5);
    base / (1.0 + or(haste, 0.0).max(0.0) / 100.0)
}

pub fn is_snowball(id: i64) -> bool {
    [1329, 1358, 1392, 2080, 2088].contains(&id)
}

/// Hazır aktifle tek fırsat; vuruş başına bir kullanım değil.
fn is_active(id: i64) -> bool {
    [1006, 1187, 1310, 1386, 1401, 3004, 3071, 3079, 2134].contains(&id)
}

pub fn dash_basics(kit: &Kit) -> Vec<&'static V5Ability> {
    kit.basic
        .iter()
        .copied()
        .filter(|a| a.mobility_type == "dash" || a.mobility_type == "blink")
        .collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sim {
    pub event_kind: &'static str,
    pub eff_avg_cd: f64,
    pub eff_min_cd: f64,
    pub eff_ult_cd: f64,
    pub multi_target_factor: f64,
    pub copy_mult: f64,
    pub multi_hit_mult: f64,
    pub raw_events3s: f64,
    pub raw_events10s: f64,
    pub triggers3s: f64,
    pub triggers10s: f64,
    pub global_icd: Option<f64>,
    pub per_target_icd: Option<f64>,
    pub icd_gated: bool,
    pub sub_ticks_per_proc: f64,
}

/// 3 sn ve 10 sn savaş pencereleri + sıkı ICD kapısı.
#[allow(clippy::too_many_arguments)]
pub fn simulate_combat_windows(
    rec: &Record,
    champ: &'static V5Champion,
    kit: &Kit,
    stats: &EffectiveStats,
    level: f64,
    owned: &[i64],
    slot: Option<&str>,
) -> Sim {
    let haste = or(stats.ability_haste, 0.0);
    let eff_avg_cd = (kit.avg_basic_cd / (1.0 + haste / 100.0)).max(0.75);
    let eff_min_cd = (kit.min_basic_cd / (1.0 + haste / 100.0)).max(0.55);
    let eff_ult_cd = (kit.ult_cd / (1.0 + haste / 100.0)).max(4.0);

    let attack_speed = clamp(or(stats.attack_speed, 0.8), 0.5, 2.5);
    let empowered = kit.empowered > 0;
    let attacks3s = clamp(attack_speed * 3.0 * if empowered { 1.14 } else { 1.0 }, 1.0, 9.0);
    let attacks10s = clamp(attack_speed * 10.0 * if empowered { 1.10 } else { 1.0 }, 3.0, 26.0);

    let reset_boost = if kit.full_reset > 0 {
        1.25
    } else if kit.partial_cdr > 0 {
        1.12
    } else {
        1.0
    };
    let casts3s = clamp(
        (1.2 + (3.0 / eff_min_cd) * 0.45 + (3.0 / eff_avg_cd) * 0.65) * reset_boost,
        1.0,
        8.0,
    );
    let casts10s = clamp(
        (2.0 + (10.0 / eff_min_cd) * 0.72 + (10.0 / eff_avg_cd) * 1.15) * reset_boost,
        2.0,
        22.0,
    );

    let pick = |on: bool, mult: f64| if on { mult } else { 1.0 };
    let copy_mult = (pick(kit.shadow > 0, 1.60) * pick(kit.clone > 0, 1.38) * pick(kit.summon > 0, 1.25)).min(2.15);
    let multi_hit_mult = 1.0 + (kit.multi_hit as f64 * 0.55 + kit.dot as f64 * 0.35).min(2.0);
    let multi_target_factor = clamp(1.0 + kit.aoe as f64 * 0.24 + if kit.proj >= 2 { 0.14 } else { 0.0 }, 1.0, 2.25);

    let has_ethereal = owned.contains(&1029) || rec.id == 1029;
    let fam = rec.trigger_family.as_str();
    let id = rec.id;

    let (event_kind, raw3, raw10) = if is_snowball(id) || is_active(id) {
        (if is_snowball(id) { "snowball" } else { "active" }, 1.0, 1.0)
    } else if id == 1027 || id == 1315 || fam == "dash_blink" {
        let mobility = dash_basics(kit);
        let bonus = if owned.contains(&1019) { 175.0 } else { 0.0 };
        let uses = |seconds: f64| {
            mobility.iter().fold(0.0, |sum, a| {
                sum + 1.0 + ((seconds - 0.01) / ability_cd_at_level(Some(a), level, haste + bonus)).floor()
            })
        };
        ("dash", uses(3.0), uses(10.0))
    } else if id == 1079 {
        let cap = rec.value("StackCap").unwrap_or(f64::NAN);
        ("stacked_attack", (attacks3s - cap).max(0.0), (attacks10s - cap).max(0.0))
    } else if [1025, 2032, 2098, 2139, 3150].contains(&id) {
        ("conditional", 1.0, 1.0)
    } else if id == 1051 {
        ("fourth_attack", attacks3s / 4.0, attacks10s / 4.0)
    } else if fam == "spell_trigger" || fam == "long_range_poke" {
        ("spell_cast", casts3s, casts10s)
    } else if id == 2005 {
        // Tek bir tamamlanmış stil zincirinin teorik getirisi. Sık isabet
        // otomatik olarak yeni zincir değildir. Erişim canlı bağlamda tartılır.
        ("style_chain", 0.0, 1.0)
    } else if fam == "on_attack_ap" {
        ("on_attack", attacks3s * pick(empowered, 1.18), attacks10s * pick(empowered, 1.15))
    } else if fam == "on_hit_cd_refund" || fam == "on_hit_or_attack" {
        let per_cast = if has_ethereal { 1.0 } else { 0.0 } + if kit.on_hit > 0 { 0.4 } else { 0.0 };
        ("on_hit", attacks3s + casts3s * per_cast, attacks10s + casts10s * per_cast)
    } else if fam == "heal_event" || fam == "heal_to_damage" {
        let src = kit.self_heal as f64 + kit.ally_heal as f64 * 1.15;
        let minion = if kit.minion_heal { 1.4 } else { 0.0 };
        if src > 0.0 {
            ("heal", clamp(0.9 + src * 0.65, 0.5, 4.0), clamp(2.0 + src * 1.7 + minion, 0.8, 9.0))
        } else {
            ("heal", 0.1, 0.25)
        }
    } else if fam == "shield_event" {
        let src = kit.self_shield as f64 + kit.ally_shield as f64 * 1.1;
        if src > 0.0 {
            ("shield", clamp(0.8 + src * 0.6, 0.5, 3.0), clamp(1.6 + src * 1.3, 0.6, 6.0))
        } else {
            ("shield", 0.05, 0.15)
        }
    } else if fam == "cc_apply" {
        if kit.hard_cc > 0 {
            ("cc", kit.hard_cc as f64 * 0.8, kit.hard_cc as f64 * 1.6)
        } else {
            ("cc", kit.soft_cc as f64 * 0.45, kit.soft_cc as f64 * 0.9)
        }
    } else if fam == "ultimate_cast" || fam == "ultimate_reset_or_haste" {
        if kit.is_ammo_ult {
            ("ult", 1.4, 2.0)
        } else {
            ("ult", 1.0, clamp(10.0 / eff_ult_cd, 0.2, 1.5))
        }
    } else if fam == "bound_slot" || fam == "spell_crit_bound" || fam == "bound_haste_to_dmg_lock" {
        let ab = slot.and_then(|s| champ.abilities.get(s));
        let cd = ability_cd_at_level(ab, level, haste);
        let multi = pick(ab.is_some_and(|a| a.is_multi_hit), 1.8);
        ("bound_slot", clamp(3.0 / cd, 0.4, 3.5) * multi, clamp(10.0 / cd, 0.8, 10.0) * multi)
    } else if fam == "hive_stack_on_hit" {
        // #3086 BEES!!! yetenek isabetinde tetiklenir, 15-10 sn ICD kapılı.
        (
            "ability_hit_proc",
            casts3s * multi_hit_mult.min(2.2) * copy_mult,
            casts10s * multi_hit_mult.min(2.2) * copy_mult,
        )
    } else {
        (
            "mixed_hit",
            (casts3s * multi_hit_mult.min(2.2) * copy_mult) + attacks3s * 0.5,
            (casts10s * multi_hit_mult.min(2.2) * copy_mult) + attacks10s * 0.5,
        )
    };

    let icd = rec.icd.as_ref();
    let level_icd = icd.and_then(|i| i.level_curve_sec.as_deref()).map(|c| eval_level_curve(c, level));
    let global_icd = level_icd.or_else(|| icd.and_then(|i| i.global_sec));
    let per_target_icd = icd.and_then(|i| i.per_target_sec);

    let (mut triggers3s, mut triggers10s, mut icd_gated) = (raw3, raw10, false);
    let cap = if let Some(g) = global_icd.filter(|g| *g > 0.0) {
        Some((1.0 + (3.0 / g).floor(), 1.0 + (10.0 / g).floor()))
    } else {
        per_target_icd.filter(|p| *p > 0.0).map(|p| {
            (
                multi_target_factor * (1.0 + (3.0 / p).floor()),
                multi_target_factor * (1.0 + (10.0 / p).floor()),
            )
        })
    };
    if let Some((max3, max10)) = cap {
        icd_gated = raw3 > max3 || raw10 > max10;
        triggers3s = raw3.min(max3);
        triggers10s = raw10.min(max10);
    }

    let sub_ticks = if id == 2005 {
        10.0
    } else {
        match (rec.value("TotalHits"), rec.ticks_per_second, rec.damage_duration_sec) {
            (Some(hits), _, _) if hits != 0.0 => hits,
            (_, Some(tps), Some(dur)) if tps != 0.0 && dur != 0.0 => round(tps * dur).max(1.0),
            _ => 1.0,
        }
    };

    Sim {
        event_kind,
        eff_avg_cd: round1(eff_avg_cd),
        eff_min_cd: round1(eff_min_cd),
        eff_ult_cd: round1(eff_ult_cd),
        multi_target_factor: round2(multi_target_factor),
        copy_mult: round2(copy_mult),
        multi_hit_mult: round2(multi_hit_mult),
        raw_events3s: round2(raw3),
        raw_events10s: round2(raw10),
        triggers3s: round2(triggers3s),
        triggers10s: round2(triggers10s),
        global_icd: global_icd.map(round2),
        per_target_icd: per_target_icd.map(round2),
        icd_gated,
        sub_ticks_per_proc: sub_ticks,
    }
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Stack {
    pub active: bool,
    pub mode: String,
    pub max_stacks: Option<f64>,
    pub stack_duration_sec: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub burst_window_sec: Option<f64>,
    pub stacks_gained3s: f64,
    pub stacks_gained10s: f64,
    pub avg_active_stacks3s: f64,
    pub avg_active_stacks10s: f64,
    pub expired_between_hits: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decay_retention: Option<f64>,
    pub threshold_reached10s: bool,
    pub cycle_procs10s: f64,
}

/// Süreye duyarlı yük benzetimi (sona erme, yenileme, tüketim döngüsü, hedef değişimi).
pub fn simulate_stacking(rec: &Record, sim: &Sim) -> Stack {
    let Some(st) = rec.stacking.as_ref().filter(|s| s.mode != "none") else {
        return Stack {
            mode: "none".into(),
            max_stacks: Some(0.0),
            ..Stack::default()
        };
    };

    let per_hit = or(st.stacks_per_hit.unwrap_or(0.0), 1.0);
    let max_s = st.max_stacks;
    let dur = st.stack_duration_sec;
    let hit_rate = (sim.triggers10s / 10.0).max(0.05);
    let gap = 1.0 / hit_rate;
    let base = Stack {
        active: true,
        mode: st.mode.clone(),
        max_stacks: max_s,
        stack_duration_sec: dur,
        ..Stack::default()
    };

    // Anlık patlama denetimi (#2083 Diş Perisi: 2.5 sn patlama, hedef başı 4 sn ICD)
    if let Some(window) = st.burst_window_sec {
        let burst_hits = sim.raw_events3s.min(sim.multi_target_factor * 1.2);
        let procs = sim.triggers10s * clamp(burst_hits / 3.2, 0.25, 1.0);
        return Stack {
            mode: "burst_permanent_stack".into(),
            burst_window_sec: Some(window),
            stacks_gained3s: round2(sim.triggers3s.min(1.2)),
            stacks_gained10s: round2(procs),
            avg_active_stacks3s: round2(sim.triggers3s.min(1.2) * 0.5),
            avg_active_stacks10s: round2(procs * 0.5),
            threshold_reached10s: procs >= 1.0,
            cycle_procs10s: round2(procs),
            ..base
        };
    }

    // Tüketim döngüsü (her N. yük tetikler ve sıfırlanır)
    if st.mode == "consume_cycle" {
        let req = or(max_s.unwrap_or(0.0), 3.0);
        let total10 = sim.triggers10s * per_hit;
        let procs = (total10 / req).floor();
        let avg = (req - 1.0) / 2.0;
        return Stack {
            max_stacks: Some(req),
            stacks_gained3s: round2(req.min(sim.triggers3s * per_hit)),
            stacks_gained10s: round2(total10),
            avg_active_stacks3s: round2(avg.min(sim.triggers3s * per_hit * 0.5)),
            avg_active_stacks10s: round2(avg),
            expired_between_hits: dur.is_some_and(|d| gap > d),
            threshold_reached10s: procs >= 1.0,
            cycle_procs10s: procs,
            ..base
        };
    }

    // Vuruş arası yük süresinden uzunsa yükler sonraki vuruştan önce düşer.
    if let Some(d) = dur.filter(|d| *d > 0.0 && gap > *d) {
        let avg = round2(per_hit * clamp(d / gap, 0.05, 1.0));
        return Stack {
            stacks_gained3s: round2(per_hit),
            stacks_gained10s: round2(per_hit),
            avg_active_stacks3s: avg,
            avg_active_stacks10s: avg,
            expired_between_hits: true,
            ..base
        };
    }

    // Yenileme / tutma katsayısı: uzun süre, hedef değişiminde yükü daha iyi korur.
    let retention = match dur.filter(|d| *d > 0.0) {
        Some(d) => clamp(1.0 - (gap / (d * 1.45)), 0.22, 1.0),
        None => 1.0,
    };
    let raw3 = sim.triggers3s * per_hit * retention;
    let raw10 = sim.triggers10s * per_hit * retention;
    let s3 = max_s.map_or(raw3, |m| m.min(raw3));
    let s10 = max_s.map_or(raw10, |m| m.min(raw10));

    let mut avg3 = s3 * 0.5;
    let mut avg10 = s10 * 0.5;
    if let Some(m) = max_s {
        if raw10 > m {
            let t = clamp((m / raw10.max(0.01)) * 10.0, 0.2, 10.0);
            avg10 = (m * 0.5 * t + m * (10.0 - t)) / 10.0;
        }
        if raw3 > m {
            let t = clamp((m / raw3.max(0.01)) * 3.0, 0.2, 3.0);
            avg3 = (m * 0.5 * t + m * (3.0 - t)) / 3.0;
        }
    }

    Stack {
        stacks_gained3s: round2(s3),
        stacks_gained10s: round2(s10),
        avg_active_stacks3s: round2(avg3),
        avg_active_stacks10s: round2(avg10),
        decay_retention: Some(round2(retention)),
        threshold_reached10s: max_s.map_or(s10 >= 1.0, |m| raw10 >= m),
        ..base
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CdEconomy {
    pub cast_rate_gain_pct: f64,
    pub detail: Option<String>,
}

/// Bekleme süresi ve hız ekonomisi (Eşya Hızı ≠ Yetenek Hızı).
pub fn cooldown_economy(
    rec: &Record,
    champ: &'static V5Champion,
    stats: &EffectiveStats,
    sim: &Sim,
    level: f64,
    slot: Option<&str>,
) -> CdEconomy {
    let cur = or(stats.ability_haste, 0.0);
    let old_rate = 1.0 + cur / 100.0;
    let mut gain_pct = 0.0;
    let mut detail = None;

    let refund_flat = rec.q("cooldownRefundFlat");
    let refund_pct = rec.q("refundPercent");
    let item_haste = rec.q("itemHaste");
    let flat_haste = rec.q("flatHaste");
    let spin_haste = rec.over("SpinHaste").unwrap_or(0.0);

    if is_snowball(rec.id) {
        detail = Some("Hız yalnızca Kartopu için geçerli. Hazırsa tek kullanım varsayıldı.".to_string());
    } else if rec.id == 1019 {
        let affected = dash_basics(&summarize_kit(champ));
        gain_pct = round1(100.0 * flat_haste / (100.0 + cur) * affected.len() as f64 / 3.0);
        let slots = affected.iter().map(|a| a.slot.as_str()).collect::<Vec<_>>().join(", ");
        let slots = if slots.is_empty() {
            "uygun temel yetenek yok".to_string()
        } else {
            slots
        };
        detail = Some(format!("Atılma hızı yalnızca hareket yeteneklerine uygulanır ({slots})."));
    } else if refund_flat > 0.0 {
        let min_cdr = or(rec.q("minCdr"), 0.5);
        let eff_avg = min_cdr.max(sim.eff_avg_cd);
        let per_sec = (sim.triggers10s / 10.0) * refund_flat;
        let gain = clamp(per_sec / (eff_avg * 0.45).max(0.8), 0.0, 1.5);
        gain_pct = round1(gain * 100.0);
        detail = Some(format!(
            "On-hit {} sn düz CD iadesi (alt sınır {} sn) -> +%{} döngü hızı",
            num(refund_flat),
            num(min_cdr),
            num(gain_pct)
        ));
    } else if rec.over("FullBoundReset").is_some_and(|v| v != 0.0) {
        let ab = slot.and_then(|s| champ.abilities.get(s));
        let slot_cd = ability_cd_at_level(ab, level, cur);
        let gain = clamp(sim.triggers10s.min(6.0) * (slot_cd / 10.0) * 0.28, 0.15, 1.8);
        gain_pct = round1(gain * 100.0);
        detail = Some(format!(
            "Bağlı yetenek ({}, CD {} sn) tam sıfırlama -> +%{} kullanım",
            slot.unwrap_or("Q"),
            num(round1(slot_cd)),
            num(gain_pct)
        ));
    } else if refund_pct > 0.0 {
        gain_pct = round1(refund_pct * 75.0);
        detail = Some(format!(
            "Bekleme süresinin %{}'u iade -> +%{} rotasyon",
            num(round(refund_pct * 100.0)),
            num(gain_pct)
        ));
    } else if item_haste > 0.0 {
        gain_pct = round1(item_haste / (100.0 + item_haste) * 100.0);
        detail = Some(format!(
            "+{} Eşya Hızı (eşya BS'inde %{} azalma; eklenti statik ICD'sini değiştirmez)",
            num(item_haste),
            num(gain_pct)
        ));
    } else if flat_haste > 0.0 {
        let new_rate = 1.0 + (cur + flat_haste) / 100.0;
        gain_pct = round1(((new_rate / old_rate) - 1.0) * 100.0);
        detail = Some(format!("+{} YH -> +%{} kullanım sıklığı", num(flat_haste), num(gain_pct)));
    } else if spin_haste > 0.0 {
        let new_rate = 1.0 + (cur + spin_haste) / 100.0;
        gain_pct = round1(((new_rate / old_rate) - 1.0) * 100.0);
        detail = Some(format!("Dönüş +{} YH -> +%{} kullanım", num(spin_haste), num(gain_pct)));
    }

    CdEconomy {
        cast_rate_gain_pct: gain_pct,
        detail,
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CritInfo {
    pub expected_dps_gain_pct: f64,
    pub detail: Option<String>,
}

fn crit(gain: f64, detail: String) -> CritInfo {
    CritInfo {
        expected_dps_gain_pct: round1(gain * 100.0),
        detail: Some(detail),
    }
}

/// Kritik vuruş hesabı (IE 2.05 dahil gerçek critDamage).
pub fn crit_contribution(
    rec: &Record,
    champ: &'static V5Champion,
    kit: &Kit,
    stats: &EffectiveStats,
    path: &str,
    slot: Option<&str>,
) -> CritInfo {
    let is_ap = path == "Full AP";
    let is_ad = path == "Full AD";
    let cur = clamp(or(stats.crit_chance, 0.0), 0.0, 1.0);
    let bonus_dmg = (or(stats.crit_damage, 1.75) - 1.0).max(0.45);
    let pct = |v: f64| num(round(v * 100.0));

    if rec.id == 1048 {
        let base = if is_ap {
            0.84
        } else if path == "Full Tank" {
            0.62
        } else {
            0.42
        };
        let share = clamp(
            base + if kit.ap_scalings >= 3 { 0.08 } else { 0.0 } - if kit.on_hit >= 2 && is_ad { 0.18 } else { 0.0 },
            0.22,
            0.96,
        );
        let eff = clamp(
            cur + rec.value("CritChance").unwrap_or(0.25) + rec.value("CritConverRatio").unwrap_or(0.00045) * or(stats.ap, 0.0),
            0.25,
            1.0,
        );
        let spell_bonus = rec.value("CritDamage").unwrap_or(1.45) - 1.0;
        let gain = share * eff * spell_bonus;
        return crit(
            gain,
            format!(
                "Büyü kritik şansı %{} × hasar payı %{} × +%{} = +%{} DPS",
                pct(eff),
                pct(share),
                pct(spell_bonus),
                num(round1(gain * 100.0))
            ),
        );
    }
    if rec.id == 3123 {
        let slot = slot.unwrap_or("R");
        let ab = champ.abilities.get(slot);
        let share = if slot == "R" {
            if ab.is_some_and(|a| a.is_multi_hit || a.is_aoe || a.is_channel) {
                0.34
            } else {
                0.22
            }
        } else if ab.is_some_and(|a| a.is_multi_hit) {
            0.26
        } else {
            0.18
        };
        let bound = rec.over("BoundCritChance").unwrap_or(0.25);
        let eff = clamp(cur + bound, 0.25, 1.0);
        let gain = share * eff * rec.over("BoundCritBonusDmg").unwrap_or(0.45);
        return crit(
            gain,
            format!(
                "Bağlı {slot} kritik +%{} -> +%{} toplam hasar",
                pct(bound),
                num(round1(gain * 100.0))
            ),
        );
    }
    if rec.id == 1118 {
        if !kit.has_heal_or_shield() {
            return CritInfo {
                expected_dps_gain_pct: 0.0,
                detail: Some("Doğal iyileştirme/kalkan yok.".into()),
            };
        }
        let eff = clamp(cur + rec.value("CritChance").unwrap_or(0.25), 0.25, 1.0);
        let heal = rec.value("CritHeal").unwrap_or(0.40);
        let gain = eff * heal;
        return crit(
            gain,
            format!(
                "İyileştirme/kalkan kritik şansı %{} × +%{} = +%{} EHP artışı",
                pct(eff),
                pct(heal),
                num(round1(gain * 100.0))
            ),
        );
    }
    if let Some(chance) = rec.value("CritChance").filter(|c| *c > 0.0) {
        let bonus = clamp(cur + chance, 0.0, 1.0) - cur;
        let gain = bonus * bonus_dmg * if is_ad { 0.85 } else { 0.22 };
        return crit(
            gain,
            format!(
                "+%{} Kritik şansı (kritik çarpanı ×{} -> +%{} DPS)",
                pct(chance),
                num(round2(1.0 + bonus_dmg)),
                num(round1(gain * 100.0))
            ),
        );
    }
    CritInfo {
        expected_dps_gain_pct: 0.0,
        detail: None,
    }
}
