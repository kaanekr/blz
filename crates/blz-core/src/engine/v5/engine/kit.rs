//! 2-4) Yetenek seti özeti, uygunluk/kanıt düzeyi ve tetik sıklığı.
use crate::engine::v5::types::*;
use crate::js::{clamp, round, round1};
use serde_json::Value;

const SLOTS: [&str; 5] = ["P", "Q", "W", "E", "R"];
const ACTIVE: [&str; 4] = ["Q", "W", "E", "R"];

pub(super) fn ability(champ: &'static V5Champion, slot: &str) -> Option<&'static V5Ability> {
    champ.abilities.get(slot)
}

pub(super) fn base_cd(ab: Option<&V5Ability>, level: f64) -> f64 {
    let Some(arr) = ab.map(|a| &a.cooldowns).filter(|a| !a.is_empty()) else {
        return 10.0;
    };
    if arr.len() == 1 {
        return arr[0];
    }
    let frac = clamp((level - 1.0) / 17.0, 0.0, 1.0);
    let idx = (arr.len() - 1).min(round(frac * (arr.len() - 1) as f64) as usize);
    arr[idx]
}

#[derive(Default)]
pub(super) struct Kit {
    pub basic: Vec<&'static V5Ability>,
    pub ult: Option<&'static V5Ability>,
    pub ap_scalings: f64,
    pub ad_scalings: f64,
    pub multi_hit: f64,
    pub dot: f64,
    pub aoe: f64,
    pub proj: f64,
    pub shadow: f64,
    pub clone: f64,
    pub summon: f64,
    pub recast: f64,
    pub dash_blink: f64,
    pub on_hit: f64,
    pub on_attack: f64,
    pub empowered: f64,
    pub self_heal: f64,
    pub ally_heal: f64,
    pub minion_heal: bool,
    pub self_shield: f64,
    pub ally_shield: f64,
    pub hard_cc: f64,
    pub soft_cc: f64,
    pub full_reset: f64,
    pub verified_spin: bool,
    pub wiki_spin: bool,
    pub disputed_spin: bool,
    pub avg_basic_cd: f64,
    pub min_basic_cd: f64,
    pub ult_cd: f64,
    pub is_ammo_ult: bool,
}

fn add(counter: &mut f64, hit: bool) {
    if hit {
        *counter += 1.0;
    }
}

pub(super) fn summarize(champ: &'static V5Champion) -> Kit {
    let mut k = Kit {
        basic: ["Q", "W", "E"].iter().filter_map(|s| ability(champ, s)).collect(),
        ult: ability(champ, "R"),
        ..Default::default()
    };
    for ab in SLOTS.iter().filter_map(|s| ability(champ, s)) {
        let scales = |keys: &[&str]| ab.scalings.iter().any(|s| keys.iter().any(|k| s.contains(k)));
        add(&mut k.ap_scalings, scales(&["ap", "yetenek"]));
        add(&mut k.ad_scalings, scales(&["ad", "saldiri"]));
        add(&mut k.multi_hit, ab.is_multi_hit);
        add(&mut k.dot, ab.is_dot);
        add(&mut k.aoe, ab.is_aoe);
        add(&mut k.proj, ab.is_projectile);
        add(&mut k.shadow, ab.uses_shadow);
        add(&mut k.clone, ab.uses_clone);
        add(&mut k.summon, ab.uses_summon);
        add(&mut k.recast, ab.is_recast_or_loop);
        add(&mut k.dash_blink, ab.mobility_type == "dash" || ab.mobility_type == "blink");
        add(&mut k.on_hit, ab.applies_on_hit);
        add(&mut k.on_attack, ab.applies_on_attack);
        add(&mut k.empowered, ab.is_empowered_attack);
        add(&mut k.self_heal, ab.heal_type == "self" || ab.heal_type == "both");
        add(&mut k.ally_heal, ab.heal_type == "ally" || ab.heal_type == "both");
        k.minion_heal |= ab.heal_minion;
        add(&mut k.self_shield, ab.shield_type == "self" || ab.shield_type == "both");
        add(&mut k.ally_shield, ab.shield_type == "ally" || ab.shield_type == "both");
        add(&mut k.hard_cc, ab.cc_type == "hard_cc");
        add(&mut k.soft_cc, ab.cc_type == "soft_cc");
        add(&mut k.full_reset, ab.cooldown_reset_type == "full_reset");
        match ab.spin_status.as_str() {
            "verified_spin" => k.verified_spin = true,
            "wiki_candidate_spin" => k.wiki_spin = true,
            "disputed_spin" => k.disputed_spin = true,
            _ => {}
        }
    }

    k.avg_basic_cd = if k.basic.is_empty() {
        8.0
    } else {
        k.basic.iter().fold(0.0, |acc, a| acc + base_cd(Some(a), 10.0).max(1.0)) / k.basic.len() as f64
    };
    k.min_basic_cd = if k.basic.is_empty() {
        5.0
    } else {
        k.basic
            .iter()
            .map(|a| base_cd(Some(a), 10.0).max(0.8))
            .fold(f64::INFINITY, f64::min)
    };
    k.ult_cd = k.ult.map_or(80.0, |u| base_cd(Some(u), 11.0).max(6.0));
    k.is_ammo_ult = k.ult.is_some_and(|u| u.is_ammo_ult);
    k
}

pub(super) struct Eligibility {
    pub eligible: bool,
    pub evidence: String,
    pub reason: String,
    pub valid_slots: Vec<String>,
    pub effective_slot: Option<String>,
}

fn eligible(evidence: &str, reason: &str, valid_slots: Vec<String>, effective_slot: Option<String>) -> Eligibility {
    Eligibility {
        eligible: true,
        evidence: evidence.to_string(),
        reason: reason.to_string(),
        valid_slots,
        effective_slot,
    }
}

fn text<'a>(v: Option<&'a Value>, key: &str) -> Option<&'a str> {
    v.and_then(|v| v.get(key)).and_then(Value::as_str).filter(|s| !s.is_empty())
}

pub(super) fn resolve_eligibility(champ: &V5Champion, aug: &V5Augment, bound: Option<&str>, kit: &Kit) -> Eligibility {
    let key = format!("{}|{}", champ.key, aug.id);
    let ov = DATA.pair_overrides.get(&key).filter(|v| !v.is_null());
    let cand = DATA.bound_candidates.get(&key).and_then(Value::as_object);
    let ov_flag = ov.and_then(|v| v.get("eligible")).and_then(Value::as_bool);

    if ov_flag == Some(false) {
        return Eligibility {
            eligible: false,
            evidence: "calismadigi_dogrulanmis".into(),
            reason: text(ov, "reason").unwrap_or("Mekanik olarak uyumsuz.").into(),
            valid_slots: Vec::new(),
            effective_slot: None,
        };
    }

    if aug.spell_bound {
        let fixed = aug.fixed_slot.as_deref().filter(|s| !s.is_empty());
        let valid: Vec<String> = match cand {
            Some(c) => c.keys().cloned().collect(),
            None => fixed.into_iter().map(String::from).collect(),
        };
        let chosen: Option<String> = bound
            .filter(|s| ACTIVE.contains(s))
            .or(fixed)
            .or_else(|| valid.first().map(String::as_str))
            .map(String::from);
        if let (Some(c), Some(slot)) = (cand, &chosen) {
            if let Some(found) = c.get(slot).and_then(Value::as_str).filter(|s| !s.is_empty()) {
                let evidence = text(ov, "evidence").unwrap_or(found);
                let reason = text(ov, "reason").map_or_else(|| format!("{slot} yeteneğiyle uyumlu."), String::from);
                return eligible(evidence, &reason, valid, chosen.clone());
            }
        }
        if ov_flag == Some(true) {
            let slots = if valid.is_empty() {
                chosen.iter().cloned().collect()
            } else {
                valid
            };
            return eligible(text(ov, "evidence").unwrap_or(""), text(ov, "reason").unwrap_or(""), slots, chosen);
        }
        if valid.is_empty() {
            return eligible(
                "belirsiz",
                "Bağlı yetenek uygunluğu sözlükte doğrulanmadı; oyun içi kontrol önerilir.",
                ACTIVE.map(String::from).to_vec(),
                chosen,
            );
        }
        let reason = format!("{} yeteneğiyle kullanılabilir.", chosen.as_deref().unwrap_or(&valid[0]));
        return eligible("mekanik_kuvvetle_muhtemel", &reason, valid, chosen);
    }

    // Dönüş kartı için özel kanıt kontrolü
    if aug.id == 1214 && ov.is_none() {
        if kit.verified_spin {
            return eligible("oyun_ici_dogrulanmis", "Doğrulanmış dönüş yeteneği.", Vec::new(), None);
        }
        if kit.wiki_spin {
            return eligible("kaynakla_dogrulanmis", "Wiki Mayhem dönüş adayı.", Vec::new(), None);
        }
        if kit.disputed_spin {
            return eligible("belirsiz", "Dönüş mekaniği tartışmalı.", Vec::new(), None);
        }
    }

    if ov.is_some() {
        return eligible(
            text(ov, "evidence").unwrap_or(""),
            text(ov, "reason").unwrap_or(""),
            Vec::new(),
            None,
        );
    }

    eligible(
        "mekanik_kuvvetle_muhtemel",
        "Yetenek sözlüğü ve mekanik eşleştirmeden türetildi.",
        Vec::new(),
        None,
    )
}

/// Ortak tetik sıklığı hesabı. Dönen profil, kaynaktaki gibi bir ondalığa yuvarlanmıştır.
pub(super) fn trigger_profile(
    aug: &V5Augment,
    champ: &'static V5Champion,
    kit: &Kit,
    stats: &EffectiveStats,
    owned: &[i64],
    effective_slot: Option<&str>,
) -> TriggerProfile {
    let icd = aug.coeff("icdSec").unwrap_or(0.0);
    let haste_mult = 1.0 + stats.ability_haste / 100.0;
    let eff_avg_cd = (kit.avg_basic_cd / haste_mult).max(0.75);
    let eff_min_cd = (kit.min_basic_cd / haste_mult).max(0.55);
    let eff_ult_cd = (kit.ult_cd / haste_mult).max(4.0);

    let empowered = kit.empowered > 0.0;
    let attacks3s = clamp(stats.attack_speed * 3.0 * (if empowered { 1.15 } else { 1.0 }), 1.0, 9.0);
    let attacks10s = clamp(stats.attack_speed * 10.0 * (if empowered { 1.12 } else { 1.0 }), 3.0, 26.0);

    // 3 ve 10 saniyedeki efektif yetenek kullanımı
    let casts3s = clamp(1.2 + (3.0 / eff_min_cd) * 0.45 + (3.0 / eff_avg_cd) * 0.65, 1.0, 7.0);
    let casts10s = clamp(2.0 + (10.0 / eff_min_cd) * 0.72 + (10.0 / eff_avg_cd) * 1.15, 2.0, 20.0);

    let multi_hit_bonus = 1.0 + (kit.multi_hit * 0.55 + kit.dot * 0.40).min(2.2);
    let shadow_mult = if kit.shadow > 0.0 { 1.60 } else { 1.0 };
    let clone_mult = if kit.clone > 0.0 { 1.38 } else { 1.0 };
    let summon_mult = if kit.summon > 0.0 { 1.25 } else { 1.0 };
    let recast_mult = if kit.recast > 0.0 { 1.22 } else { 1.0 };
    let copy_mult = f64::min(2.1, shadow_mult * clone_mult * summon_mult);
    let multi_target = clamp(1.0 + kit.aoe * 0.22 + (if kit.proj >= 2.0 { 0.14 } else { 0.0 }), 1.0, 2.15);

    let has_ethereal = owned.contains(&1029) || aug.id == 1029;
    let on_hit_per_cast = (if has_ethereal { 1.0 } else { 0.0 }) + (if kit.on_hit > 0.0 { 0.35 } else { 0.0 });

    let per_cast;
    let combo;
    let window3s;
    let window10s;

    match aug.trigger_family.as_str() {
        "hive_stack_on_hit" => {
            // Arılar (#3086): saldırı VE yetenek/çoklu isabet/gölge/klon ile yük biriktirir
            let raw3 = attacks3s * 0.9 + casts3s * multi_hit_bonus.min(2.6) * copy_mult;
            let raw10 = attacks10s * 0.85 + casts10s * multi_hit_bonus.min(2.6) * copy_mult;
            per_cast = f64::min(3.0, multi_hit_bonus * copy_mult * 0.8);
            window3s = raw3.min(16.0);
            window10s = raw10.min(42.0);
            combo = f64::min(12.0, per_cast * 3.0 + attacks3s * 0.6);
        }
        "on_attack_ap" => {
            // Marksmage (#1129): YALNIZ gerçek/güçlendirilmiş saldırılar! #1029 DEĞİL!
            per_cast = 0.0; // yetenek kullanımı tek başına on-attack tetiklemez
            let weave3 =
                attacks3s * (if empowered { 1.18 } else { 1.0 }) * (if champ.is_melee && kit.dash_blink > 0.0 { 1.08 } else { 1.0 });
            let weave10 = attacks10s * (if empowered { 1.15 } else { 1.0 });
            window3s = weave3;
            window10s = weave10;
            combo = weave3.min(6.0);
        }
        "on_hit_cd_refund" => {
            // Mistik Yumruk (#1058): on-hit başına 1.25 sn düz CD iadesi
            let spell3 = casts3s * on_hit_per_cast;
            let spell10 = casts10s * on_hit_per_cast;
            // ICD yalnız Olağandışı Silah yetenek tetiklerini sınırlar, gerçek düz vuruşları değil
            window3s = attacks3s * (if champ.is_melee { 0.95 } else { 1.0 }) + spell3;
            window10s = attacks10s * (if champ.is_melee { 0.92 } else { 1.0 }) + spell10;
            per_cast = if has_ethereal {
                1.0
            } else if kit.on_hit > 0.0 {
                0.6
            } else {
                0.0
            };
            combo = window3s.min(10.0);
        }
        "ability_applies_on_hit" => {
            // Olağandışı Silah (#1029): hedef başı 1 sn ICD!
            per_cast = 1.0; // ICD aynı hedefte eşzamanlı çoklu isabetin 1'den fazla sayılmasını önler
            let max_rate = if icd > 0.0 { 1.0 / icd } else { 1.0 };
            window3s = f64::min(casts3s * multi_target, 3.0 * max_rate * multi_target);
            window10s = f64::min(casts10s * multi_target, 10.0 * max_rate * multi_target);
            combo = f64::min(6.0, 3.0 * multi_target.min(1.5));
        }
        "spell_crit_all" => {
            per_cast = 1.0;
            combo = f64::min(6.0, casts3s * copy_mult * 0.85);
            window3s = casts3s * copy_mult;
            window10s = casts10s * copy_mult;
        }
        "spell_crit_bound" => {
            let slot_ab = effective_slot.and_then(|s| ability(champ, s));
            let slot_cd = slot_ab.map_or(10.0, |a| f64::max(0.8, base_cd(Some(a), stats.level) / haste_mult));
            per_cast = if slot_ab.is_some_and(|a| a.is_multi_hit) { 2.2 } else { 1.0 };
            window3s = clamp(3.0 / slot_cd, 0.4, 3.0) * per_cast;
            window10s = clamp(10.0 / slot_cd, 0.8, 8.0) * per_cast;
            combo = per_cast;
        }
        "ultimate_reset_or_haste" | "ultimate_cast" => {
            per_cast = 1.0;
            combo = 1.0;
            window3s = if kit.is_ammo_ult { 1.5 } else { 1.0 };
            window10s = clamp(10.0 / eff_ult_cd, 0.15, 1.5);
        }
        "heal_to_damage" | "heal_event" => {
            let sources = kit.self_heal + kit.ally_heal * 1.15;
            let any = sources > 0.0;
            per_cast = if any { 1.0 } else { 0.0 };
            window3s = if any { clamp(1.0 + sources * 0.65, 0.5, 4.0) } else { 0.15 };
            window10s = if any {
                clamp(2.2 + sources * 1.7 + (if kit.minion_heal { 1.4 } else { 0.0 }), 1.0, 9.0)
            } else {
                0.4
            };
            combo = window3s;
        }
        "shield_event" => {
            let sources = kit.self_shield + kit.ally_shield * 1.1;
            let any = sources > 0.0;
            per_cast = if any { 1.0 } else { 0.0 };
            window3s = if any { clamp(0.8 + sources * 0.6, 0.5, 3.0) } else { 0.1 };
            window10s = if any { clamp(1.8 + sources * 1.2, 0.8, 6.0) } else { 0.3 };
            combo = window3s;
        }
        "dash_blink" => {
            let any = kit.dash_blink > 0.0;
            per_cast = if any { 1.0 } else { 0.0 };
            window3s = if any { clamp(kit.dash_blink * 0.9, 0.8, 3.0) } else { 0.0 };
            window10s = if any { clamp(kit.dash_blink * 2.1, 1.2, 6.0) } else { 0.0 };
            combo = window3s;
        }
        "cc_apply" => {
            let hard = kit.hard_cc > 0.0;
            per_cast = if hard {
                1.0
            } else if kit.soft_cc > 0.0 {
                0.55
            } else {
                0.0
            };
            window3s = if hard {
                clamp(kit.hard_cc * 0.8, 0.6, 2.5)
            } else {
                kit.soft_cc * 0.5
            };
            window10s = if hard {
                clamp(kit.hard_cc * 1.6, 1.0, 4.5)
            } else {
                kit.soft_cc * 1.1
            };
            combo = window3s;
        }
        "spin_amplification" => {
            let spins = kit.verified_spin || kit.wiki_spin || kit.disputed_spin;
            per_cast = if spins { 1.0 } else { 0.0 };
            window3s = if spins { 1.2 } else { 0.0 };
            window10s = if spins { clamp(10.0 / eff_min_cd * 0.65, 1.5, 5.0) } else { 0.0 };
            combo = window3s;
        }
        family => {
            // Genel yetenek / on-hit / pasif tetik
            if icd >= 0.75 {
                per_cast = 1.0;
                let cap10 = 10.0 / icd;
                let mult = if family == "spell_trigger" { recast_mult } else { 1.0 };
                window3s = f64::min(casts3s * mult, 3.0 / icd);
                window10s = f64::min(casts10s * mult, cap10);
            } else if family == "on_hit_or_attack" {
                per_cast = if has_ethereal { 1.0 } else { 0.0 };
                window3s = attacks3s + (if has_ethereal { casts3s * 0.6 } else { 0.0 });
                window10s = attacks10s + (if has_ethereal { casts10s * 0.6 } else { 0.0 });
            } else {
                per_cast = 1.0;
                window3s = casts3s * 0.85;
                window10s = casts10s * 0.85;
            }
            combo = window3s.min(8.0);
        }
    }

    TriggerProfile {
        eff_avg_cd: round1(eff_avg_cd),
        eff_min_cd: round1(eff_min_cd),
        eff_ult_cd: round1(eff_ult_cd),
        per_cast_triggers: round1(per_cast),
        combo_triggers: round1(combo),
        window3s_triggers: round1(window3s),
        window10s_triggers: round1(window10s),
        multi_target_factor: round1(multi_target),
        copy_mult: round1(copy_mult),
        icd_sec: icd,
    }
}
