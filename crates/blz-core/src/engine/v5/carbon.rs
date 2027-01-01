//! Carbon matematik ve tetik motoru. Katsayılar yerel katalogdan gelir; savaş pencereleri ve
//! koşullu çalışma süreleri tahmindir, canlı dövüş ölçümü değildir.
mod coeffs;
mod eval;
mod sim;

use super::engine;
use super::types::*;
use crate::data::items::find_item;
use crate::js::{clamp, desc, round, round1};
use serde_json::json;

const VERSION: &str = "5.0.0-carbon-2.0.0";

/// Eşya niteliklerini işler (Rabadon ×1.30, IE +0.30 kritik çarpanı, %delme, düz delme, Eşya Hızı).
pub fn enrich_stats_with_items(base: &EffectiveStats, items: &[i64], owned: &[i64]) -> EffectiveStats {
    let mut ap = base.ap;
    let mut crit_damage = if base.crit_damage != 0.0 { base.crit_damage } else { 1.75 };
    let mut armor_pen_pct: f64 = 0.0;
    let mut magic_pen_flat = base.magic_pen;
    let mut magic_pen_pct: f64 = 0.0;
    let mut has_rabadon = false;
    let mut has_ie = false;
    let mut item_haste = 0.0;

    let stack_pct = |acc: f64, pct: f64| 1.0 - (1.0 - acc) * (1.0 - if pct > 1.0 { pct / 100.0 } else { pct });
    for &raw_id in items {
        let Some(it) = find_item(raw_id) else { continue };
        let stat = |key: &str| it.stats.0.get(key).copied().filter(|v| *v != 0.0 && !v.is_nan());
        has_rabadon |= it.id == 3089;
        has_ie |= it.id == 3031;
        if let Some(v) = stat("armorPen") {
            armor_pen_pct = stack_pct(armor_pen_pct, v);
        }
        if let Some(v) = stat("magicPenPct") {
            magic_pen_pct = stack_pct(magic_pen_pct, v);
        }
        if let Some(v) = stat("magicPen").filter(|v| *v > magic_pen_flat) {
            magic_pen_flat = v;
        }
    }

    // Çarpımsal: #1084 İğne Deliği (+%18 zırh delme ve büyü nüfuzu)
    if owned.contains(&1084) {
        armor_pen_pct = 1.0 - (1.0 - armor_pen_pct) * (1.0 - 0.18);
        magic_pen_pct = 1.0 - (1.0 - magic_pen_pct) * (1.0 - 0.18);
    }
    if owned.contains(&1002) {
        item_haste += 100.0; // Apex Inventor
    }
    if has_ie {
        crit_damage += 0.30; // Infinity Edge +%30 kritik hasarı (1.75 -> 2.05)
    }
    if has_rabadon {
        ap *= 1.30; // Rabadon +%30 toplam YG
    }
    if owned.contains(&3059) {
        ap *= 1.15; // No Mana No Problem +%15 YG
    }

    EffectiveStats {
        ap,
        crit_damage,
        armor_pen_pct: Some(armor_pen_pct),
        magic_pen_flat: Some(magic_pen_flat),
        magic_pen_pct: Some(magic_pen_pct),
        item_haste: Some(item_haste),
        has_rabadon: Some(has_rabadon),
        has_ie: Some(has_ie),
        ..base.clone()
    }
}

struct Context<'a> {
    champ: &'static V5Champion,
    stats: &'a EffectiveStats,
    level: f64,
    minutes: f64,
    path: &'a str,
    owned: &'a [i64],
    target: eval::TargetMitigation,
}

/// Tek kaynaklı birleştirme: çifte sayım ve çelişen mathLines yoktur.
fn apply_carbon(card: &mut CardResult, ctx: &Context) {
    if !card.eligible {
        return;
    }
    let bound = card.bound_slot.as_deref().filter(|s| !s.is_empty());
    let Some(c) = eval::evaluate(card.id, ctx, bound, &card.confidence) else {
        return;
    };

    let mut comps = card.components.clone();
    let mut score_reflected = false;
    let mut mode = "mevcut_v5_tarafindan_hesaplanan";

    if c.math_evaluated && c.catalog_class == "gercek_formul" {
        // Eski V5 sezgisel puanlarının YERİNE geçer; diğer bileşenler aynen kalır.
        if c.replace_combat || c.mech_score != 0.0 {
            comps.mechanic_fit = c.mech_score;
        }
        if c.replace_combat || c.trigger_score != 0.0 || c.sim.icd_gated || c.sim.event_kind == "style_chain" {
            comps.trigger_freq = c.trigger_score;
        }
        if c.replace_combat || c.item_score != 0.0 {
            comps.item_contribution = c.item_score;
        }
        if c.future_score > 0.0 {
            comps.future_potential = round1(comps.future_potential.max(c.future_score));
        }
        card.math_lines = c.math_lines; // Tek tutarlı satır kümesi
        let sim = &c.sim;
        card.trigger_profile = TriggerProfile {
            eff_avg_cd: sim.eff_avg_cd,
            eff_min_cd: sim.eff_min_cd,
            eff_ult_cd: sim.eff_ult_cd,
            per_cast_triggers: if sim.icd_gated { 1.0 } else { sim.triggers3s },
            combo_triggers: sim.triggers3s,
            window3s_triggers: sim.triggers3s,
            window10s_triggers: sim.triggers10s,
            multi_target_factor: sim.multi_target_factor,
            copy_mult: sim.copy_mult,
            icd_sec: sim.global_icd.or(sim.per_target_icd).unwrap_or(0.0),
        };
        score_reflected = true;
        mode = "gercek_formul";
    } else if let Some(known) = ["tahmini_hesaplanan", "karar_kurali", "bilgisi_yetersiz"]
        .into_iter()
        .find(|k| *k == c.catalog_class)
    {
        mode = known;
    }

    let raw_total = comps.base_power
        + comps.mechanic_fit
        + comps.trigger_freq
        + comps.build_fit
        + comps.item_contribution
        + comps.enemy_impact
        + comps.game_phase
        + comps.completed_combo
        + comps.future_potential
        + comps.stat_support
        + comps.incompatibilities
        + comps.evidence_confidence;

    let score = round(clamp(raw_total, 0.0, 100.0));
    let spread = round((card.score_range[1] - card.score_range[0]) / 2.0).max(0.0);
    let grade = match score {
        s if s >= 88.0 => "S+",
        s if s >= 78.0 => "S",
        s if s >= 66.0 => "A",
        s if s >= 52.0 => "B",
        s if s >= 38.0 => "C",
        _ => "D",
    };

    card.score = score;
    card.score_range = [round(clamp(score - spread, 0.0, 100.0)), round(clamp(score + spread, 0.0, 100.0))];
    card.grade = grade.to_string();
    card.formula_mode = mode.to_string();
    card.components = comps;
    card.carbon = Some(json!({
        "catalogClass": mode,
        "coeffFound": c.coeff_found,
        "mathEvaluated": c.math_evaluated,
        "scoreReflected": score_reflected,
        "source": c.source,
        "sim": c.sim,
        "stack": c.stack,
        "ehp": c.ehp,
        "cdEcon": c.cd_econ,
        "critInfo": c.crit_info,
        "targetMitigation": ctx.target,
    }));
}

/// engine::rank çıktısındaki her kartı Carbon katsayılarıyla yeniden puanlar (engine-v5-carbon.js `rank`).
pub fn upgrade(out: RankOutput, input: &RankInput) -> RankOutput {
    let base = engine::compute_effective_stats(
        &out.champ,
        &out.path,
        out.level,
        &input.items,
        &input.bonus_stats,
        &input.owned_augments,
    );
    upgrade_with(out, input, &base)
}

/// `upgrade`'in taban nitelikleri dışarıdan alan hali.
pub fn upgrade_with(mut out: RankOutput, input: &RankInput, base: &EffectiveStats) -> RankOutput {
    let enriched = enrich_stats_with_items(base, &input.items, &input.owned_augments);

    if let Some(champ) = get_champion(&out.champ) {
        let ctx = Context {
            champ,
            stats: &enriched,
            level: out.level,
            minutes: out.minutes,
            path: &out.path,
            owned: &input.owned_augments,
            target: eval::target_mitigation(&enriched, out.level, &input.enemies, &input.enemy_builds),
        };
        for card in &mut out.results {
            apply_carbon(card, &ctx);
        }
    }
    out.results.sort_by(|a, b| desc(a.score, b.score).then(a.id.cmp(&b.id)));

    for (key, value) in [
        ("ap", round1(enriched.ap)),
        ("critDamage", round(enriched.crit_damage * 100.0)),
        ("armorPenPct", round(enriched.armor_pen_pct.unwrap_or(0.0) * 100.0)),
        ("magicPenPct", round(enriched.magic_pen_pct.unwrap_or(0.0) * 100.0)),
        ("lethality", round(enriched.lethality)),
    ] {
        out.effective_stats.insert(key.to_string(), value);
    }
    out.best_id = out.results.first().map(|c| c.id);
    out.margin = match out.results.as_slice() {
        [best, second, ..] => best.score - second.score,
        _ => 0.0,
    };
    out.version = Some(VERSION.to_string());
    out
}
