/* BLZ ARAM Samata V5 - Carbon Mathematical & Trigger Engine v2 (Unified Single-Source)
 * Tooltip coefficients come from the local catalog. Combat windows and
 * conditional uptime are estimates, not measurements of a live fight.
 */
(function (root) {
  "use strict";

  const COEFFS = root.SamataV5CarbonCoeffs;
  if (!COEFFS || !COEFFS.records) {
    throw new Error("SamataV5Carbon: coeffs-241.js yüklenmemiş.");
  }

  function clamp(v, lo, hi) { return Math.max(lo, Math.min(hi, v)); }
  function round1(v) { return Math.round(v * 10) / 10; }
  function round2(v) { return Math.round(v * 100) / 100; }

  function evalLevelCurve(levels, level) {
    if (!Array.isArray(levels) || !levels.length) return 0;
    const idx = clamp(Math.round(Number(level) || 1) - 1, 0, levels.length - 1);
    return Number(levels[idx] || 0);
  }

  function resolveStatKey(by, stats, level, activeStacks, targetStats) {
    const key = String(by || "").toLowerCase().trim();
    const ap = Number(stats.ap || 0);
    const ad = Number(stats.totalAd || stats.ad || 65);
    const bonusAd = Number(stats.bonusAd || 0);
    const maxHp = Number(stats.maxHp || 1600);
    const bonusHp = Number(stats.bonusHp || 0);
    const armor = Number(stats.armor || 50);
    const baseArmor = 28 + (clamp(level, 1, 18) - 1) * 4.2;
    const bonusArmor = Math.max(0, armor - baseArmor);
    const mr = Number(stats.mr || 40);
    const baseMr = 30 + (clamp(level, 1, 18) - 1) * 1.45;
    const bonusMr = Math.max(0, mr - baseMr);
    const mana = Number(stats.totalMana || stats.itemMana || 0);
    const critChance = clamp(Number(stats.critChance || 0), 0, 1);
    const critDmg = Number(stats.critDamage || 1.75);
    const bonusCritDmg = Math.max(0, critDmg - 1.0);
    const bonusAs = Math.max(0, Number(stats.attackSpeed || 0.7) - 0.65);
    const lethality = Number(stats.lethality || 0);
    const magicPen = Number(stats.magicPenFlat ?? stats.magicPen ?? 0);
    const hsp = Number(stats.healShieldPower || 0);
    const haste = Number(stats.abilityHaste || 0);
    const ms = Number(stats.moveSpeedFlat || 345);
    const tgtMissingHp = Number(targetStats?.missingHp ?? 1000);

    switch (key) {
      case "ap": return ap;
      case "ad": return ad;
      case "bonus ad": return bonusAd;
      case "health": return maxHp;
      case "bonus health": return bonusHp;
      case "bonus armor": return bonusArmor;
      case "bonus magic resist": return bonusMr;
      case "mana": return mana;
      case "crit chance": return critChance * 100;
      case "crit damage": return critDmg;
      case "bonus crit damage": return bonusCritDmg;
      case "bonus attack speed": return bonusAs * 100;
      case "lethality": return lethality;
      case "magic penetration": return magicPen;
      case "heal and shield power": return hsp * 100;
      case "ability haste": return haste;
      case "move speed": return ms;
      case "stacks": return Number(activeStacks || 0);
      case "ad*crit damage": return ad * critDmg;
      case "ap*crit damage": return ap * critDmg;
      case "crit damage*mana": return critDmg * mana;
      case "ad*bonus attack speed": return ad * (1 + bonusAs);
      case "target's missing health": return tgtMissingHp;
      default: return 0;
    }
  }

  // 1) Generic Riot CDragon Formula AST Evaluator
  function evalRiotFormula(formulaNode, stats, level, activeStacks, targetStats) {
    if (!formulaNode || !Array.isArray(formulaNode.parts)) return 0;
    let sum = 0;
    for (const part of formulaNode.parts) {
      if (part.kind === "levels") sum += evalLevelCurve(part.levels, level);
      else if (part.kind === "flat") sum += Number(part.value || 0);
      else if (part.kind === "ratio") sum += Number(part.value || 0) * resolveStatKey(part.by, stats, level, activeStacks, targetStats);
    }
    return Number.isFinite(sum) ? sum : 0;
  }

  // 2) True Equipment Stats Enrichment (Rabadon ×1.30, IE +0.30 Crit Dmg, %Pen, Flat Pen, Item Haste)
  function enrichStatsWithItems(baseStats, itemIds, itemLookupFn, ownedAugIds) {
    const ownedSet = new Set((ownedAugIds || []).map(Number).filter(Number.isFinite));
    let ap = Number(baseStats.ap || 0);
    let critDamage = Number(baseStats.critDamage || 1.75);
    let lethality = Number(baseStats.lethality || 0);
    let armorPenPct = 0;
    let magicPenFlat = Number(baseStats.magicPen || 0);
    let magicPenPct = 0;
    let hasRabadon = false;
    let hasIE = false;
    let itemHaste = 0;

    for (const rawId of itemIds || []) {
      const it = itemLookupFn ? itemLookupFn(rawId) : null;
      if (!it) continue;
      const id = Number(it.id);
      const s = it.stats || {};
      if (id === 3089) hasRabadon = true;
      if (id === 3031) hasIE = true;
      if (s.armorPen) armorPenPct = 1 - (1 - armorPenPct) * (1 - (s.armorPen > 1 ? s.armorPen / 100 : s.armorPen));
      if (s.magicPenPct) magicPenPct = 1 - (1 - magicPenPct) * (1 - (s.magicPenPct > 1 ? s.magicPenPct / 100 : s.magicPenPct));
      if (s.magicPen && s.magicPen > magicPenFlat) magicPenFlat = Number(s.magicPen);
    }

    // Multiplicative #1084 Thread the Needle (+18% Armor Pen & Magic Pen)
    if (ownedSet.has(1084)) {
      armorPenPct = 1 - (1 - armorPenPct) * (1 - 0.18);
      magicPenPct = 1 - (1 - magicPenPct) * (1 - 0.18);
    }
    if (ownedSet.has(1002)) itemHaste += 100; // Apex Inventor
    if (hasIE) critDamage += 0.30;            // Infinity Edge +30% Crit Damage (1.75 -> 2.05)
    if (hasRabadon) ap = ap * 1.30;           // Rabadon's Deathcap +30% Total AP
    if (ownedSet.has(3059)) ap = ap * 1.15;   // No Mana No Problem +15% AP

    return Object.assign({}, baseStats, {
      ap,
      critDamage,
      lethality,
      armorPenPct,
      magicPenFlat,
      magicPenPct,
      itemHaste,
      hasRabadon,
      hasIE
    });
  }

  // 3) Target Mitigation & Penetration Model (NEVER invents items for unknown enemies!)
  function computeTargetMitigation(stats, level, enemies, enemyBuilds) {
    const lvl = clamp(Number(level) || 11, 1, 18);
    const list = Array.isArray(enemies) ? enemies.filter(Boolean) : [];
    const baseArmor = 28 + (lvl - 1) * 4.2;
    const baseMr = 30 + (lvl - 1) * 1.45;
    let avgArmor = baseArmor;
    let avgMr = baseMr;
    let avgMaxHp = 590 + (lvl - 1) * 98;
    let knownBuilds = 0;

    if (list.length > 0) {
      let sumAr = 0, sumMr = 0, sumHp = 0;
      for (let i = 0; i < list.length; i++) {
        const b = Array.isArray(enemyBuilds) ? String(enemyBuilds[i] || "") : "";
        if (b === "Full Tank") {
          sumAr += baseArmor + 95;
          sumMr += baseMr + 65;
          sumHp += avgMaxHp + 1100;
          knownBuilds++;
        } else if (b === "Full AP" || b === "Full AD" || b === "Karma" || b === "Aşırı İyileştirme / Destek") {
          sumAr += baseArmor + 12;
          sumMr += baseMr + 8;
          sumHp += avgMaxHp + 120;
          knownBuilds++;
        } else {
          // Unknown enemy build -> natural base defenses ONLY (never invent tank items!)
          sumAr += baseArmor;
          sumMr += baseMr;
          sumHp += avgMaxHp;
        }
      }
      avgArmor = sumAr / list.length;
      avgMr = sumMr / list.length;
      avgMaxHp = sumHp / list.length;
    }

    // Secondary targets only count for damage independently applied to
    // each nearby enemy. Shared volleys (Blade Waltz) keep one total.
    const melee = list.filter(key => root.SamataV5?.getChampion?.(key)?.isMelee).length;
    const nearby = 1 + Math.max(0, list.length - 1) * (0.08 + 0.22 * melee / Math.max(1, list.length));
    const armorPenPct = clamp(Number(stats.armorPenPct || 0), 0, 0.85);
    const lethality = Math.max(0, Number(stats.lethality || 0));
    const flatArmorPen = lethality * (0.6 + 0.4 * (lvl / 18));
    const effArmor = Math.max(0, avgArmor * (1 - armorPenPct) - flatArmorPen);

    const magicPenPct = clamp(Number(stats.magicPenPct || 0), 0, 0.85);
    const magicPenFlat = Math.max(0, Number(stats.magicPenFlat ?? stats.magicPen ?? 0));
    const effMr = Math.max(0, avgMr * (1 - magicPenPct) - magicPenFlat);

    const physMult = 100 / (100 + effArmor);
    const magicMult = 100 / (100 + effMr);

    return {
      knownBuilds,
      enemyCount: list.length,
      nearby: round2(nearby),
      avgArmor: round1(avgArmor),
      avgMr: round1(avgMr),
      avgMaxHp: Math.round(avgMaxHp),
      effArmor: round1(effArmor),
      effMr: round1(effMr),
      physMult: round2(physMult),
      magicMult: round2(magicMult),
      avgEhp: Math.round(avgMaxHp * ((1 + avgArmor / 100) + (1 + avgMr / 100)) / 2),
      note: knownBuilds > 0
        ? `Rakip savunma (${knownBuilds}/${list.length} bilinen build): ort. ${Math.round(avgArmor)} Zırh (efektif ${Math.round(effArmor)}, ×${round2(physMult)}), ${Math.round(avgMr)} BD (efektif ${Math.round(effMr)}, ×${round2(magicMult)}).`
        : `Rakip savunması bilinmiyor; sv ${lvl} taban direnç (${Math.round(avgArmor)} Zırh / ${Math.round(avgMr)} BD) kullanıldı.`
    };
  }

  // 4) Effective Health (EHP) Defense Model
  function computeEhpModel(stats) {
    const maxHp = Math.max(400, Number(stats.maxHp || 1500));
    const armor = Math.max(0, Number(stats.armor || 50));
    const mr = Math.max(0, Number(stats.mr || 40));
    const physEhp = maxHp * (1 + armor / 100);
    const magicEhp = maxHp * (1 + mr / 100);
    const avgEhp = (physEhp + magicEhp) / 2;
    const resistMult = avgEhp / maxHp;
    const hspMult = 1 + Math.max(0, Number(stats.healShieldPower || 0));

    return {
      maxHp, armor, mr,
      physEhp: round1(physEhp),
      magicEhp: round1(magicEhp),
      avgEhp: round1(avgEhp),
      resistMult: round2(resistMult),
      hspMult: round2(hspMult),
      ehpValueOfHealOrShield: (rawAmount) => rawAmount * resistMult * hspMult,
      ehpGainFromResists: (dArmor, dMr) => ((maxHp * (1 + (armor + dArmor) / 100)) + (maxHp * (1 + (mr + dMr) / 100))) / 2 - avgEhp,
      ehpGainFromHp: (dHp) => dHp * resistMult
    };
  }

  function summarizeKit(champ) {
    const slots = ["P", "Q", "W", "E", "R"].map((k) => champ.abilities?.[k]).filter(Boolean);
    const basic = ["Q", "W", "E"].map((k) => champ.abilities?.[k]).filter(Boolean);
    const ult = champ.abilities?.R || null;
    let multiHitCount = 0, dotCount = 0, aoeCount = 0, projCount = 0;
    let shadowCount = 0, cloneCount = 0, summonCount = 0, recastCount = 0;
    let dashBlinkCount = 0, onHitCount = 0, onAttackCount = 0, empoweredCount = 0;
    let selfHealCount = 0, allyHealCount = 0, minionHeal = false;
    let selfShieldCount = 0, allyShieldCount = 0;
    let hardCcCount = 0, softCcCount = 0;
    let fullResetCount = 0, partialCdrCount = 0;
    let apScalings = 0, adScalings = 0, hpScalings = 0;
    let verifiedSpin = false, wikiSpin = false, disputedSpin = false;

    for (const ab of slots) {
      if ((ab.scalings || []).some((s) => /ap|yetenek/.test(s))) apScalings++;
      if ((ab.scalings || []).some((s) => /ad|saldiri/.test(s))) adScalings++;
      if ((ab.scalings || []).some((s) => /hp|can/.test(s))) hpScalings++;
      if (ab.isMultiHit) multiHitCount++;
      if (ab.isDoT) dotCount++;
      if (ab.isAoE) aoeCount++;
      if (ab.isProjectile) projCount++;
      if (ab.usesShadow) shadowCount++;
      if (ab.usesClone) cloneCount++;
      if (ab.usesSummon) summonCount++;
      if (ab.isRecastOrLoop) recastCount++;
      if (ab.mobilityType === "dash" || ab.mobilityType === "blink") dashBlinkCount++;
      if (ab.appliesOnHit) onHitCount++;
      if (ab.appliesOnAttack) onAttackCount++;
      if (ab.isEmpoweredAttack) empoweredCount++;
      if (ab.healType === "self" || ab.healType === "both") selfHealCount++;
      if (ab.healType === "ally" || ab.healType === "both") allyHealCount++;
      if (ab.healMinion) minionHeal = true;
      if (ab.shieldType === "self" || ab.shieldType === "both") selfShieldCount++;
      if (ab.shieldType === "ally" || ab.shieldType === "both") allyShieldCount++;
      if (ab.ccType === "hard_cc") hardCcCount++;
      else if (ab.ccType === "soft_cc") softCcCount++;
      if (ab.cooldownResetType === "full_reset") fullResetCount++;
      else if (ab.cooldownResetType === "partial_cdr") partialCdrCount++;
      if (ab.spinStatus === "verified_spin") verifiedSpin = true;
      else if (ab.spinStatus === "wiki_candidate_spin") wikiSpin = true;
      else if (ab.spinStatus === "disputed_spin") disputedSpin = true;
    }

    const avgBasicCd = basic.length ? basic.reduce((a, b) => a + Math.max(1, (b.cooldowns?.[0] || 8)), 0) / basic.length : 8;
    const minBasicCd = basic.length ? Math.min(...basic.map((b) => Math.max(0.8, (b.cooldowns?.[0] || 5)))) : 5;
    const ultCd = ult ? Math.max(6, ult.cooldowns?.[0] || 80) : 80;
    return {
      basic, ult, multiHitCount, dotCount, aoeCount, projCount,
      shadowCount, cloneCount, summonCount, recastCount,
      dashBlinkCount, onHitCount, onAttackCount, empoweredCount,
      selfHealCount, allyHealCount, minionHeal, selfShieldCount, allyShieldCount,
      hardCcCount, softCcCount, fullResetCount, partialCdrCount,
      apScalings, adScalings, hpScalings,
      verifiedSpin, wikiSpin, disputedSpin,
      avgBasicCd, minBasicCd, ultCd, isAmmoUlt: Boolean(ult && ult.isAmmoUlt)
    };
  }

  function getAbilityCdAtLevel(ab, level, haste) {
    if (!ab || !Array.isArray(ab.cooldowns) || !ab.cooldowns.length) return 10;
    const frac = clamp((level - 1) / 17, 0, 1);
    const idx = Math.min(ab.cooldowns.length - 1, Math.round(frac * (ab.cooldowns.length - 1)));
    const baseCd = Math.max(0.5, Number(ab.cooldowns[idx] || ab.cooldowns[0] || 8));
    return baseCd / (1 + Math.max(0, Number(haste || 0)) / 100);
  }

  const snowballs = new Set([1329, 1358, 1392, 2080, 2088]);
  // A single opportunity with the active ready, not one cast per hit.
  const actives = new Set([1006, 1187, 1310, 1386, 1401, 3004, 3071, 3079, 2134]);
  const dashBasics = kit => kit.basic.filter(a => ["dash", "blink"].includes(a.mobilityType));

  // 5) 3s & 10s Combat Windows + Strict ICD Gate
  function simulateCombatWindows(rec, champ, kit, stats, level, ownedSet, effectiveSlot) {
    const haste = Number(stats.abilityHaste || 0);
    const effAvgCd = Math.max(0.75, kit.avgBasicCd / (1 + haste / 100));
    const effMinCd = Math.max(0.55, kit.minBasicCd / (1 + haste / 100));
    const effUltCd = Math.max(4.0, kit.ultCd / (1 + haste / 100));

    const as = clamp(Number(stats.attackSpeed || 0.8), 0.5, 2.5);
    const attacks3s = clamp(as * 3 * (kit.empoweredCount > 0 ? 1.14 : 1.0), 1.0, 9.0);
    const attacks10s = clamp(as * 10 * (kit.empoweredCount > 0 ? 1.10 : 1.0), 3.0, 26.0);

    const resetRateBoost = kit.fullResetCount > 0 ? 1.25 : (kit.partialCdrCount > 0 ? 1.12 : 1.0);
    const casts3s = clamp((1.2 + (3 / effMinCd) * 0.45 + (3 / effAvgCd) * 0.65) * resetRateBoost, 1.0, 8.0);
    const casts10s = clamp((2.0 + (10 / effMinCd) * 0.72 + (10 / effAvgCd) * 1.15) * resetRateBoost, 2.0, 22.0);

    const copyMult = Math.min(2.15, (kit.shadowCount > 0 ? 1.60 : 1.0) * (kit.cloneCount > 0 ? 1.38 : 1.0) * (kit.summonCount > 0 ? 1.25 : 1.0));
    const multiHitMult = 1 + Math.min(2.0, kit.multiHitCount * 0.55 + kit.dotCount * 0.35);
    const multiTargetFactor = clamp(1.0 + kit.aoeCount * 0.24 + (kit.projCount >= 2 ? 0.14 : 0), 1.0, 2.25);

    const hasEthereal = ownedSet.has(1029) || rec.id === 1029;
    const fam = rec.triggerFamily;

    let rawEvents3s = 0, rawEvents10s = 0, eventKind = "mixed_hit";
    if (snowballs.has(rec.id) || actives.has(rec.id)) {
      eventKind = snowballs.has(rec.id) ? "snowball" : "active";
      rawEvents3s = rawEvents10s = 1;
    } else if ([1027, 1315].includes(rec.id) || fam === "dash_blink") {
      eventKind = "dash";
      const mobility = dashBasics(kit);
      const uses = seconds => mobility.reduce((sum, a) =>
        sum + 1 + Math.floor((seconds - 0.01) / getAbilityCdAtLevel(a, level, haste + (ownedSet.has(1019) ? 175 : 0))), 0);
      rawEvents3s = uses(3);
      rawEvents10s = uses(10);
    } else if (rec.id === 1079) {
      eventKind = "stacked_attack";
      rawEvents3s = Math.max(0, attacks3s - rec.values.StackCap);
      rawEvents10s = Math.max(0, attacks10s - rec.values.StackCap);
    } else if ([1025, 2032, 2098, 2139, 3150].includes(rec.id)) {
      eventKind = "conditional";
      rawEvents3s = rawEvents10s = 1;
    } else if (rec.id === 1051) {
      eventKind = "fourth_attack";
      rawEvents3s = attacks3s / 4;
      rawEvents10s = attacks10s / 4;
    } else if (fam === "spell_trigger" || fam === "long_range_poke") {
      eventKind = "spell_cast";
      rawEvents3s = casts3s;
      rawEvents10s = casts10s;
    } else if (rec.id === 2005) {
      // Tek bir tamamlanmış stil zincirinin teorik getirisi. Sık isabet
      // otomatik olarak yeni zincir değildir. Erişim canlı bağlamda tartılır.
      eventKind = "style_chain";
      rawEvents3s = 0;
      rawEvents10s = 1;
    } else if (fam === "on_attack_ap") {
      eventKind = "on_attack";
      rawEvents3s = attacks3s * (kit.empoweredCount > 0 ? 1.18 : 1.0);
      rawEvents10s = attacks10s * (kit.empoweredCount > 0 ? 1.15 : 1.0);
    } else if (fam === "on_hit_cd_refund" || fam === "on_hit_or_attack") {
      eventKind = "on_hit";
      rawEvents3s = attacks3s + casts3s * ((hasEthereal ? 1.0 : 0) + (kit.onHitCount > 0 ? 0.4 : 0));
      rawEvents10s = attacks10s + casts10s * ((hasEthereal ? 1.0 : 0) + (kit.onHitCount > 0 ? 0.4 : 0));
    } else if (fam === "heal_event" || fam === "heal_to_damage") {
      eventKind = "heal";
      const src = kit.selfHealCount + kit.allyHealCount * 1.15;
      rawEvents3s = src > 0 ? clamp(0.9 + src * 0.65, 0.5, 4.0) : 0.1;
      rawEvents10s = src > 0 ? clamp(2.0 + src * 1.7 + (kit.minionHeal ? 1.4 : 0), 0.8, 9.0) : 0.25;
    } else if (fam === "shield_event") {
      eventKind = "shield";
      const src = kit.selfShieldCount + kit.allyShieldCount * 1.1;
      rawEvents3s = src > 0 ? clamp(0.8 + src * 0.6, 0.5, 3.0) : 0.05;
      rawEvents10s = src > 0 ? clamp(1.6 + src * 1.3, 0.6, 6.0) : 0.15;
    } else if (fam === "cc_apply") {
      eventKind = "cc";
      rawEvents3s = kit.hardCcCount > 0 ? kit.hardCcCount * 0.8 : kit.softCcCount * 0.45;
      rawEvents10s = kit.hardCcCount > 0 ? kit.hardCcCount * 1.6 : kit.softCcCount * 0.9;
    } else if (fam === "ultimate_cast" || fam === "ultimate_reset_or_haste") {
      eventKind = "ult";
      rawEvents3s = kit.isAmmoUlt ? 1.4 : 1.0;
      rawEvents10s = kit.isAmmoUlt ? 2.0 : clamp(10 / effUltCd, 0.2, 1.5);
    } else if (fam === "bound_slot" || fam === "spell_crit_bound" || fam === "bound_haste_to_dmg_lock") {
      eventKind = "bound_slot";
      const ab = effectiveSlot ? champ.abilities?.[effectiveSlot] : null;
      const cd = getAbilityCdAtLevel(ab, level, haste);
      rawEvents3s = clamp(3 / cd, 0.4, 3.5) * (ab?.isMultiHit ? 1.8 : 1.0);
      rawEvents10s = clamp(10 / cd, 0.8, 10.0) * (ab?.isMultiHit ? 1.8 : 1.0);
    } else if (fam === "hive_stack_on_hit") {
      // #3086 BEES!!! triggers on ability hit (shadow/clone helps reach the proc quickly on reset), gated by 15-10s ICD!
      eventKind = "ability_hit_proc";
      rawEvents3s = casts3s * Math.min(2.2, multiHitMult) * copyMult;
      rawEvents10s = casts10s * Math.min(2.2, multiHitMult) * copyMult;
    } else {
      eventKind = "mixed_hit";
      rawEvents3s = (casts3s * Math.min(2.2, multiHitMult) * copyMult) + attacks3s * 0.5;
      rawEvents10s = (casts10s * Math.min(2.2, multiHitMult) * copyMult) + attacks10s * 0.5;
    }

    const levelIcd = rec.icd?.levelCurveSec ? evalLevelCurve(rec.icd.levelCurveSec, level) : null;
    const globalIcd = levelIcd ?? rec.icd?.globalSec ?? null;
    const perTargetIcd = rec.icd?.perTargetSec ?? null;

    let triggers3s = rawEvents3s;
    let triggers10s = rawEvents10s;
    let icdGated = false;

    if (globalIcd != null && globalIcd > 0) {
      const max3 = 1 + Math.floor(3 / globalIcd);
      const max10 = 1 + Math.floor(10 / globalIcd);
      if (rawEvents3s > max3 || rawEvents10s > max10) icdGated = true;
      triggers3s = Math.min(rawEvents3s, max3);
      triggers10s = Math.min(rawEvents10s, max10);
    } else if (perTargetIcd != null && perTargetIcd > 0) {
      const max3 = multiTargetFactor * (1 + Math.floor(3 / perTargetIcd));
      const max10 = multiTargetFactor * (1 + Math.floor(10 / perTargetIcd));
      if (rawEvents3s > max3 || rawEvents10s > max10) icdGated = true;
      triggers3s = Math.min(rawEvents3s, max3);
      triggers10s = Math.min(rawEvents10s, max10);
    }

    const subTicksPerProc = rec.id === 2005 ? 10 : rec.values?.TotalHits || ((rec.ticksPerSecond && rec.damageDurationSec)
      ? Math.max(1, Math.round(rec.ticksPerSecond * rec.damageDurationSec))
      : 1);

    return {
      eventKind,
      effAvgCd: round1(effAvgCd),
      effMinCd: round1(effMinCd),
      effUltCd: round1(effUltCd),
      multiTargetFactor: round2(multiTargetFactor),
      copyMult: round2(copyMult),
      multiHitMult: round2(multiHitMult),
      rawEvents3s: round2(rawEvents3s),
      rawEvents10s: round2(rawEvents10s),
      triggers3s: round2(triggers3s),
      triggers10s: round2(triggers10s),
      globalIcd: globalIcd != null ? round2(globalIcd) : null,
      perTargetIcd: perTargetIcd != null ? round2(perTargetIcd) : null,
      icdGated,
      subTicksPerProc
    };
  }

  // 6) Duration-Aware Stacking Simulation (Expiration, Refresh, Consume Cycle, Target Switch)
  function simulateStackingVsProc(rec, sim) {
    const st = rec.stacking || { mode: "none" };
    if (st.mode === "none") {
      return {
        active: false, mode: "none", maxStacks: 0, stackDurationSec: null,
        stacksGained3s: 0, stacksGained10s: 0, avgActiveStacks3s: 0, avgActiveStacks10s: 0,
        expiredBetweenHits: false, thresholdReached10s: false, cycleProcs10s: 0
      };
    }

    const perHit = Number(st.stacksPerHit || 1);
    const maxS = st.maxStacks != null ? Number(st.maxStacks) : null;
    const durSec = st.stackDurationSec != null ? Number(st.stackDurationSec) : null;
    const hitRatePerSec = Math.max(0.05, sim.triggers10s / 10);
    const interHitGapSec = 1 / hitRatePerSec;

    // Special instant-burst check (#2083 Tooth Fairy: 2.5s burst, 4s per-target ICD)
    if (st.burstWindowSec != null) {
      const burstHits = Math.min(sim.rawEvents3s, sim.multiTargetFactor * 1.2);
      const procs10s = sim.triggers10s * clamp(burstHits / 3.2, 0.25, 1.0);
      return {
        active: true, mode: "burst_permanent_stack", maxStacks: maxS, stackDurationSec: durSec,
        burstWindowSec: st.burstWindowSec,
        stacksGained3s: round2(Math.min(sim.triggers3s, 1.2)),
        stacksGained10s: round2(procs10s),
        avgActiveStacks3s: round2(Math.min(sim.triggers3s, 1.2) * 0.5),
        avgActiveStacks10s: round2(procs10s * 0.5),
        expiredBetweenHits: false,
        thresholdReached10s: procs10s >= 1,
        cycleProcs10s: round2(procs10s)
      };
    }

    // Consume cycle (every Nth stack triggers & resets to 0)
    if (st.mode === "consume_cycle") {
      const req = maxS || 3;
      const total10 = sim.triggers10s * perHit;
      const cycleProcs = Math.floor(total10 / req);
      const avgAct = (req - 1) / 2;
      return {
        active: true, mode: "consume_cycle", maxStacks: req, stackDurationSec: durSec,
        stacksGained3s: round2(Math.min(req, sim.triggers3s * perHit)),
        stacksGained10s: round2(total10),
        avgActiveStacks3s: round2(Math.min(avgAct, sim.triggers3s * perHit * 0.5)),
        avgActiveStacks10s: round2(avgAct),
        expiredBetweenHits: durSec != null && interHitGapSec > durSec,
        thresholdReached10s: cycleProcs >= 1,
        cycleProcs10s: cycleProcs
      };
    }

    // EXPIRATION check: if interHitGapSec > stackDurationSec, stacks expire before the next hit!
    if (durSec != null && durSec > 0 && interHitGapSec > durSec) {
      const uptime = clamp(durSec / interHitGapSec, 0.05, 1.0);
      const avgAct = round2(perHit * uptime);
      return {
        active: true, mode: st.mode, maxStacks: maxS, stackDurationSec: durSec,
        stacksGained3s: round2(perHit),
        stacksGained10s: round2(perHit),
        avgActiveStacks3s: avgAct,
        avgActiveStacks10s: avgAct,
        expiredBetweenHits: true,
        thresholdReached10s: false,
        cycleProcs10s: 0
      };
    }

    // Refresh / retention factor: longer duration retains stacks far better across target switches!
    const decayRetention = durSec != null && durSec > 0
      ? clamp(1 - (interHitGapSec / (durSec * 1.45)), 0.22, 1.0)
      : 1.0;

    const rawGained3 = sim.triggers3s * perHit * decayRetention;
    const rawGained10 = sim.triggers10s * perHit * decayRetention;
    const s3 = maxS != null ? Math.min(maxS, rawGained3) : rawGained3;
    const s10 = maxS != null ? Math.min(maxS, rawGained10) : rawGained10;

    let avg3 = s3 * 0.5;
    let avg10 = s10 * 0.5;
    if (maxS != null && rawGained10 > maxS) {
      const timeToCap = clamp((maxS / Math.max(0.01, rawGained10)) * 10, 0.2, 10);
      avg10 = (maxS * 0.5 * timeToCap + maxS * (10 - timeToCap)) / 10;
    }
    if (maxS != null && rawGained3 > maxS) {
      const timeToCap3 = clamp((maxS / Math.max(0.01, rawGained3)) * 3, 0.2, 3);
      avg3 = (maxS * 0.5 * timeToCap3 + maxS * (3 - timeToCap3)) / 3;
    }

    return {
      active: true, mode: st.mode, maxStacks: maxS, stackDurationSec: durSec,
      stacksGained3s: round2(s3),
      stacksGained10s: round2(s10),
      avgActiveStacks3s: round2(avg3),
      avgActiveStacks10s: round2(avg10),
      expiredBetweenHits: false,
      decayRetention: round2(decayRetention),
      thresholdReached10s: maxS != null ? rawGained10 >= maxS : s10 >= 1,
      cycleProcs10s: 0
    };
  }

  // 7) Cooldown & Haste Economy (Item Haste ≠ Ability Haste!)
  function computeCooldownEconomy(rec, champ, stats, sim, level, effectiveSlot) {
    const q = rec.quantMechanics || {};
    const ov = rec.officialDescOverrides || {};
    const curHaste = Number(stats.abilityHaste || 0);
    const oldRate = 1 + curHaste / 100;

    let castRateGainPct = 0;
    let detail = null;

    if (snowballs.has(rec.id)) {
      detail = "Hız yalnızca Kartopu için geçerli. Hazırsa tek kullanım varsayıldı.";
    } else if (rec.id === 1019) {
      const affected = dashBasics(summarizeKit(champ));
      castRateGainPct = round1(100 * q.flatHaste / (100 + curHaste) * affected.length / 3);
      detail = `Atılma hızı yalnızca hareket yeteneklerine uygulanır (${affected.map(a => a.slot).join(", ") || "uygun temel yetenek yok"}).`;
    } else if (q.cooldownRefundFlat > 0) {
      const effAvgCd = Math.max(q.minCdr || 0.5, sim.effAvgCd);
      const refundPerSec = (sim.triggers10s / 10) * q.cooldownRefundFlat;
      const gain = clamp(refundPerSec / Math.max(0.8, effAvgCd * 0.45), 0, 1.5);
      castRateGainPct = round1(gain * 100);
      detail = `On-hit ${q.cooldownRefundFlat} sn düz CD iadesi (alt sınır ${q.minCdr || 0.5} sn) -> +%${castRateGainPct} döngü hızı`;
    } else if (ov.FullBoundReset) {
      const ab = effectiveSlot ? champ.abilities?.[effectiveSlot] : null;
      const slotCd = getAbilityCdAtLevel(ab, level, curHaste);
      const gain = clamp(Math.min(sim.triggers10s, 6) * (slotCd / 10) * 0.28, 0.15, 1.8);
      castRateGainPct = round1(gain * 100);
      detail = `Bağlı yetenek (${effectiveSlot || "Q"}, CD ${round1(slotCd)} sn) tam sıfırlama -> +%${castRateGainPct} kullanım`;
    } else if (q.refundPercent > 0) {
      castRateGainPct = round1(q.refundPercent * 75);
      detail = `Bekleme süresinin %${Math.round(q.refundPercent * 100)}'u iade -> +%${castRateGainPct} rotasyon`;
    } else if (q.itemHaste > 0) {
      const itemCdRed = q.itemHaste / (100 + q.itemHaste);
      castRateGainPct = round1(itemCdRed * 100);
      detail = `+${q.itemHaste} Eşya Hızı (eşya BS'inde %${castRateGainPct} azalma; eklenti statik ICD'sini değiştirmez)`;
    } else if (q.flatHaste > 0) {
      const newRate = 1 + (curHaste + q.flatHaste) / 100;
      castRateGainPct = round1(((newRate / oldRate) - 1) * 100);
      detail = `+${q.flatHaste} YH -> +%${castRateGainPct} kullanım sıklığı`;
    } else if (ov.SpinHaste > 0) {
      const newRate = 1 + (curHaste + ov.SpinHaste) / 100;
      castRateGainPct = round1(((newRate / oldRate) - 1) * 100);
      detail = `Dönüş +${ov.SpinHaste} YH -> +%${castRateGainPct} kullanım`;
    }

    return { castRateGainPct, detail };
  }

  // 8) Critical Strike Math (uses REAL stats.critDamage including IE 2.05!)
  function computeCritContribution(rec, champ, kit, stats, pathName, effectiveSlot) {
    const v = rec.values || {};
    const ov = rec.officialDescOverrides || {};
    const isApPath = pathName === "Full AP";
    const isAdPath = pathName === "Full AD";
    const curCrit = clamp(Number(stats.critChance || 0), 0, 1);
    const critBonusDmg = Math.max(0.45, Number(stats.critDamage || 1.75) - 1.0);

    if (rec.id === 1048) {
      const spellShare = clamp((isApPath ? 0.84 : pathName === "Full Tank" ? 0.62 : 0.42) + (kit.apScalings >= 3 ? 0.08 : 0) - (kit.onHitCount >= 2 && isAdPath ? 0.18 : 0), 0.22, 0.96);
      const effCrit = clamp(curCrit + (v.CritChance ?? 0.25) + (v.CritConverRatio ?? 0.00045) * Number(stats.ap || 0), 0.25, 1.0);
      const spellBonus = (v.CritDamage ?? 1.45) - 1.0;
      const gain = spellShare * effCrit * spellBonus;
      return { expectedDpsGainPct: round1(gain * 100), detail: `Büyü kritik şansı %${Math.round(effCrit * 100)} × hasar payı %${Math.round(spellShare * 100)} × +%${Math.round(spellBonus * 100)} = +%${round1(gain * 100)} DPS` };
    }
    if (rec.id === 3123) {
      const slot = effectiveSlot || "R";
      const ab = champ.abilities?.[slot];
      const slotShare = slot === "R" ? (ab?.isMultiHit || ab?.isAoE || ab?.isChannel ? 0.34 : 0.22) : (ab?.isMultiHit ? 0.26 : 0.18);
      const effCrit = clamp(curCrit + (ov.BoundCritChance ?? 0.25), 0.25, 1.0);
      const gain = slotShare * effCrit * (ov.BoundCritBonusDmg ?? 0.45);
      return { expectedDpsGainPct: round1(gain * 100), detail: `Bağlı ${slot} kritik +%${Math.round((ov.BoundCritChance ?? 0.25) * 100)} -> +%${round1(gain * 100)} toplam hasar` };
    }
    if (rec.id === 1118) {
      const hasHS = (kit.selfHealCount + kit.allyHealCount + kit.selfShieldCount + kit.allyShieldCount) > 0;
      if (!hasHS) return { expectedDpsGainPct: 0, detail: "Doğal iyileştirme/kalkan yok." };
      const effCrit = clamp(curCrit + (v.CritChance ?? 0.25), 0.25, 1.0);
      const gain = effCrit * (v.CritHeal ?? 0.40);
      return { expectedDpsGainPct: round1(gain * 100), detail: `İyileştirme/kalkan kritik şansı %${Math.round(effCrit * 100)} × +%${Math.round((v.CritHeal ?? 0.40) * 100)} = +%${round1(gain * 100)} EHP artışı` };
    }
    if (v.CritChance != null && v.CritChance > 0) {
      const bonusCrit = clamp(curCrit + v.CritChance, 0, 1) - curCrit;
      const gain = bonusCrit * critBonusDmg * (isAdPath ? 0.85 : 0.22);
      return { expectedDpsGainPct: round1(gain * 100), detail: `+%${Math.round(v.CritChance * 100)} Kritik şansı (kritik çarpanı ×${round2(1 + critBonusDmg)} -> +%${round1(gain * 100)} DPS)` };
    }
    return { expectedDpsGainPct: 0, detail: null };
  }

  // 9) Unified Carbon Evaluation (replaces old V5 heuristic for computed cards!)
  function evaluateCarbonAugment(aug, champ, stats, level, minutes, pathName, ownedAugIds, effectiveSlot, targetMitigation, evidenceTier) {
    const rec = COEFFS.records[aug.id];
    if (!rec) return null;

    const kit = summarizeKit(champ);
    const ehp = computeEhpModel(stats);
    const ownedSet = new Set((ownedAugIds || []).map(Number).filter(Number.isFinite));
    const timeLeft = clamp((22 - minutes) / 18, 0.08, 1.0);
    const tgt = targetMitigation || computeTargetMitigation(stats, level, [], []);
    const refTargetEhp = Math.max(1200, tgt.avgEhp);

    const sim = simulateCombatWindows(rec, champ, kit, stats, level, ownedSet, effectiveSlot);
    const stack = simulateStackingVsProc(rec, sim);
    const cdEcon = computeCooldownEconomy(rec, champ, stats, sim, level, effectiveSlot);
    const critInfo = computeCritContribution(rec, champ, kit, stats, pathName, effectiveSlot);

    const q = rec.quantMechanics || {};
    const ov = rec.officialDescOverrides || {};
    const isApPath = pathName === "Full AP";
    const isAdPath = pathName === "Full AD";
    const isTankPath = pathName === "Full Tank";
    const isHealPath = pathName === "Aşırı İyileştirme / Destek";

    const lines = [];
    let mechScore = 0;
    let triggerScore = 0;
    let itemScore = 0;
    let futureScore = 0;
    let mathEvaluated = false;

    // Group effects by activation. Cast count, targets and hits per cast
    // are different units. Do not award extra trigger or AP points for
    // damage already summed over the window.
    const scoped = ["active", "snowball"].includes(sim.eventKind) || [1027, 2098].includes(rec.id);
    const formulas = rec.formulas || [];
    if (scoped) {
      const value = f => f ? evalRiotFormula(f, stats, level, 0, tgt) : 0;
      const damage = formulas.filter(f => f.role.startsWith("damage_") && f.role !== "damage_amp");
      let net = 0;
      if (rec.id === 2098) {
        net = rec.values.BaseVitalDamage * tgt.avgMaxHp;
        itemScore = 18 * value(formulas.find(f => f.key === "VitalHeal")) / stats.maxHp;
        lines.push("Bir zayıf nokta isabeti, hedefin azami canının %6'sı gerçek hasar. Ek yükler hariç.");
      } else if (rec.id === 1310) {
        const back = value(formulas.find(f => f.key === "BasicAttackDamage"));
        const ambush = value(formulas.find(f => f.key === "TotalDamage"));
        // First hit from stealth and conditional backstabs are separate.
        const behind = champ.isMelee ? 0.5 : 0.25;
        net = (ambush * (1 + behind * 0.55) + back * behind * stats.attackSpeed * 3) * tgt.physMult;
        lines.push("Görünmezlikten tek açılış. Arkadan vuruşlar ilk 3 sn için tahmini. Ölüm patlaması garanti sayılmaz.");
      } else if (rec.id === 1006) {
        net = value(damage[0]) * sim.subTicksPerProc * tgt.magicMult;
        lines.push(`Tek kullanımda ${sim.subTicksPerProc} vuruş, tüm hedeflere dağılan toplam hasar. İsabet etkileri hariç.`);
      } else if (rec.id === 1027) {
        // The explosion follows a delay. A dash is an opportunity, not a guaranteed hit.
        const hit = kit.hardCcCount > 0 ? 0.65 : 0.45;
        net = value(damage[0]) * sim.triggers10s * hit * tgt.physMult * (1 + 0.5 * ((tgt.nearby || 1) - 1));
        lines.push(`10 sn içinde ${sim.triggers10s} temel atılma fırsatı. Gecikmeli patlama için tahmini isabet %${Math.round(hit * 100)}.`);
      } else if (rec.id === 3071) {
        net = (value(damage[0]) + value(damage[1])) / 2 * tgt.magicMult;
        lines.push("Tek kullanım, asgari ve azami hasarın ortalaması.");
      } else if (rec.id === 3004) {
        net = (value(formulas[0]) + value(formulas[1])) / 2 * tgt.physMult;
        lines.push("Tek roket, orta mesafe tahmini. Eksik can hasarı hariç.");
      } else if (rec.id !== 2134 && damage.length) {
        const f = damage[0];
        net = value(f) * (rec.id === 1358 || f.role === "damage_true" ? 1 : f.role === "damage_physical" ? tgt.physMult : tgt.magicMult);
      }
      if (net > 0 || rec.id === 1027) {
        const fraction = net / tgt.avgMaxHp;
        mechScore = net > 0 ? 6 + 18 * fraction : 0;
        lines.push(`Tahmini toplam ~${Math.round(net)} hasar (hedef canının %${round1(fraction * 100)} kadarı).`);
        mathEvaluated = true;
      }
    }
    for (const f of scoped ? [] : formulas) {
      if (rec.id === 2005 && f.role === "damage_physical") {
        // Normal ve düşük can kritik atışları aynı anda gerçekleşmez.
        // Hedef canı bilinmediği için temel hesapta normal atış kullan.
        if (f.key !== "Calc_Damage_Per_Shot") continue;
        const shot = evalRiotFormula(f, stats, level, 0, tgt) * tgt.physMult;
        const volley = shot * sim.subTicksPerProc;
        // Damage is already mitigated. Do not apply armor twice via EHP.
        const targets = tgt.nearby || 1;
        const speed = evalRiotFormula(formulas.find(g => g.role === "move_speed"), stats, level, 0, tgt);
        mechScore += clamp(6 + volley * targets / tgt.avgMaxHp * 18, 2, 22);
        // Estimate average speed during buildup at half of the six-step chain.
        itemScore += 30 * speed * 3;
        lines.push(`Salvo alanında tahmini ${targets} hedef. Stil yükü başına %${round2(speed * 100)} hareket hızı (ortalama 3 yük varsayımı).`);
        mathEvaluated = true;
        lines.push(`Tek tam salvo · 10 normal isabet × ~${Math.round(shot)} ≈ ${Math.round(volley)} fiziksel hasar. Düşük can kritiği hariç.`);
        continue;
      }
      if (f.role === "unmapped_param" || f.role === "slow" || f.role === "move_speed" || f.role === "size" || f.role === "tenacity" || f.role === "cooldown_sec" || f.role === "repeat_mod" || f.role === "on_hit_effectiveness" || f.role === "gold") {
        continue;
      }
      if (f.role === "damage_magic" || f.role === "damage_physical" || f.role === "damage_true" || f.role === "damage_generic") {
        const rawPerProc = evalRiotFormula(f, stats, level, stack.active ? stack.avgActiveStacks10s : 0, tgt);
        if (rawPerProc <= 0) continue;
        const mitMult = f.role === "damage_true" ? 1.0 : (f.role === "damage_physical" ? tgt.physMult : tgt.magicMult);
        const effPerProc = rawPerProc * mitMult;
        const effDmg3 = effPerProc * sim.triggers3s;
        const effDmg10 = effPerProc * sim.triggers10s;
        const ehpShare10 = clamp(effDmg10 / refTargetEhp, 0, 2.0);
        const typeLabel = f.role === "damage_true" ? "gerçek" : (f.role === "damage_physical" ? "fiziksel" : "büyü");
        mechScore += clamp(6 + ehpShare10 * 18, 2, 22);
        triggerScore += clamp((sim.triggers10s - 1.0) * 1.4, 0, 12);
        itemScore += clamp(((stats.ap + stats.bonusAd) / 60) * 1.6, 0, 12);
        mathEvaluated = true;
        lines.push(
          `[Riot AST] ${f.key} (${typeLabel}): ham ~${Math.round(rawPerProc)} × direnç(${mitMult}) = ~${Math.round(effPerProc)}/tetik` +
          (sim.subTicksPerProc > 1 ? ` (${sim.subTicksPerProc} alt tik toplamı)` : "") +
          ` | 3sn: ~${Math.round(effDmg3)} · 10sn (${sim.triggers10s} tetik): ~${Math.round(effDmg10)} (hedef EHP %${Math.round(ehpShare10 * 100)})`
        );
      } else if (f.role === "max_hp_damage_magic" || f.role === "max_hp_damage_physical" || f.role === "max_hp_damage_true" || f.role === "max_hp_damage") {
        const pct = evalRiotFormula(f, stats, level, stack.active ? stack.avgActiveStacks10s : 0, tgt);
        if (pct > 0 && pct <= 1.0) {
          const rawDmg = tgt.avgMaxHp * pct;
          const mitMult = f.role === "max_hp_damage_true" ? 1.0 : (f.role === "max_hp_damage_physical" ? tgt.physMult : tgt.magicMult);
          const dmg10 = rawDmg * mitMult * sim.triggers10s;
          mechScore += clamp((dmg10 / refTargetEhp) * 20 + 5, 2, 22);
          triggerScore += clamp((sim.triggers10s - 1) * 1.2, 0, 10);
          mathEvaluated = true;
          lines.push(`[Riot AST] ${f.key}: hedef azami canın %${round1(pct * 100)}'i -> 10sn net ~${Math.round(dmg10)} hasar (×${mitMult})`);
        }
      } else if (f.role === "damage_amp") {
        const ampVal = evalRiotFormula(f, stats, level, stack.active ? stack.avgActiveStacks10s : 0, tgt);
        if (ampVal > 0 && ampVal <= 5.0) {
          mechScore += clamp(8 + ampVal * 10, 4, 22);
          mathEvaluated = true;
          lines.push(`[Riot AST] ${f.key}: +%${Math.round(ampVal * 100)} hasar çarpanı`);
        }
      } else if (f.role === "shield" || f.role === "heal" || f.role === "missing_hp_heal") {
        if (rec.id === 2099 && f.key === "Calc_Heal_Max") continue;
        const rawVal = rec.id === 2099 && f.key === "Calc_Heal_Min"
          ? (evalRiotFormula(f, stats, level, 0, tgt) + evalRiotFormula(formulas.find(g => g.key === "Calc_Heal_Max"), stats, level, 0, tgt)) / 2
          : f.role === "missing_hp_heal"
          ? tgt.avgMaxHp * 0.4 * evalRiotFormula(f, stats, level, 0, tgt)
          : evalRiotFormula(f, stats, level, stack.active ? stack.avgActiveStacks10s : 0, tgt);
        if (rawVal >= 1) {
          const ehpVal = ehp.ehpValueOfHealOrShield(rawVal);
          const pctSelf = clamp(ehpVal / ehp.avgEhp, 0, 1.5);
          mechScore += clamp(6 + pctSelf * 18, 3, 22);
          mathEvaluated = true;
          lines.push(`[Riot AST] ${f.key}: ham ~${Math.round(rawVal)} -> EHP ~${Math.round(ehpVal)} (kendi EHP %${Math.round(pctSelf * 100)}, direnç ×${ehp.resistMult})`);
        }
      } else if (f.role === "resist") {
        const val = evalRiotFormula(f, stats, level, stack.active ? stack.avgActiveStacks10s : 0, tgt);
        if (val > 0) {
          const ehpGain = ehp.ehpGainFromResists(val, val);
          mechScore += clamp(5 + (ehpGain / ehp.avgEhp) * 40, 2, 18);
          mathEvaluated = true;
          lines.push(`[Riot AST] ${f.key}: +${round1(val)} Zırh/BD -> +${Math.round(ehpGain)} EHP (+%${round1((ehpGain / ehp.avgEhp) * 100)})`);
        }
      } else if (f.role === "lethality" || f.role === "penetration") {
        const val10 = evalRiotFormula(f, stats, level, stack.active ? stack.avgActiveStacks10s : 0, tgt);
        if (val10 > 0) {
          const useful = (isApPath || isAdPath) ? 1.0 : 0.25;
          futureScore += clamp(val10 * 0.5 * useful * timeLeft, 0, 10);
          mathEvaluated = true;
          lines.push(`[Riot AST] ${f.key}: ~+${round1(val10)} (10sn ort. yük: ${stack.avgActiveStacks10s})`);
        }
      }
    }

    // B) Special verified Riot quantitative mechanics (from values{} / official overrides)
    if (rec.id === 3059) {
      const apFromMana = stats.itemMana / (ov.ManaToAPDenominator || 10);
      const apAmpBonus = (stats.ap + apFromMana) * (ov.APAmp || 0.15);
      itemScore += clamp(apFromMana * 0.14 + apAmpBonus * 0.08, 0, 16);
      mechScore += isApPath ? 8 : -8;
      mathEvaluated = true;
      lines.push(`[Riot] Mana->YG: +${round1(apFromMana)} YG + %${Math.round((ov.APAmp || 0.15) * 100)} YG çarpanı (~+${round1(apAmpBonus)} ek YG)`);
    } else if (rec.id === 3094) {
      const curAp = 30 + stats.bonusHp * 0.04;
      itemScore += clamp(curAp * (isApPath ? 0.12 : 0.06), 0, 14);
      mechScore += clamp(curAp * 0.10, 2, 16);
      mathEvaluated = true;
      lines.push(`[Riot] Zombeyin: 30 + 0,04 × ${Math.round(stats.bonusHp)} ilave can = +${round1(curAp)} YG (kesintisiz)`);
    } else if (q.apAmp && rec.id !== 3059 && rec.id !== 1053 && !(q.adAmp && isAdPath)) {
      const gain = stats.ap * q.apAmp;
      itemScore += clamp(gain * (isApPath ? 0.12 : 0.03), 0, 14);
      mechScore += isApPath ? 7 : -2;
      mathEvaluated = true;
      lines.push(`[Riot] APAmp +%${Math.round(q.apAmp * 100)} -> ~+${round1(gain)} YG`);
    }
    if (q.adAmp && rec.id !== 1053 && (!q.apAmp || isAdPath)) {
      const gain = (q.apAmp ? stats.bonusAd : stats.totalAd) * q.adAmp;
      itemScore += clamp(gain * (isAdPath ? 0.16 : 0.03), 0, 14);
      mechScore += isAdPath ? 7 : -2;
      mathEvaluated = true;
      lines.push(`[Riot] ADAmp +%${Math.round(q.adAmp * 100)} -> ~+${round1(gain)} SG`);
    }
    if (q.healthAmp && rec.id !== 1053) {
      const ehpGain = ehp.ehpGainFromHp(stats.maxHp * q.healthAmp);
      itemScore += clamp((ehpGain / ehp.avgEhp) * 24, 0, 14);
      mechScore += isTankPath ? 10 : 4;
      mathEvaluated = true;
      lines.push(`[Riot] HealthAmp +%${Math.round(q.healthAmp * 100)} -> +${Math.round(ehpGain)} EHP`);
    }
    if (q.damageReduction && rec.id !== 1013) {
      const chance = rec.id === 1080 ? Math.min(rec.values.MaxChance, stats.critChance + rec.values.CritChance) : 1;
      const ehpGainPct = (1 / Math.max(0.25, 1 - chance * q.damageReduction)) - 1;
      mechScore += clamp(ehpGainPct * 28, rec.id === 1080 ? 0 : 4, 18);
      mathEvaluated = true;
      lines.push(`[Riot] Hasar Azaltma %${Math.round(q.damageReduction * 100)} × %${round1(chance * 100)} olasılık → +%${round1(ehpGainPct * 100)} EHP`);
    }
    if (q.percentPen > 0) {
      const use = (isApPath || isAdPath) ? 1.0 : 0.25;
      mechScore += clamp(q.percentPen * 45 * use, 2, 16);
      mathEvaluated = true;
      lines.push(`[Riot] +%${Math.round(q.percentPen * 100)} Zırh Delme / Büyü Nüfuzu`);
    }
    if (q.shredPct > 0 && stack.active) {
      const avgShred = stack.avgActiveStacks10s * q.shredPct * 100;
      mechScore += clamp(avgShred * 0.75, 2, 16);
      mathEvaluated = true;
      lines.push(`[Riot] Erozyon: 10sn ort. ${stack.avgActiveStacks10s} yük -> ~%${round1(avgShred)} zırh/BD eksiltme`);
    }
    if (q.bonusDmgPerMsDiff > 0) {
      const msDiff = Math.max(0, Number(stats.moveSpeedFlat || 345) - 340);
      const pctBonus = msDiff * q.bonusDmgPerMsDiff * 100;
      mechScore += clamp(5 + pctBonus * 0.9, 4, 18);
      mathEvaluated = true;
      lines.push(`[Riot] Hız farkı (~+${Math.round(msDiff)} HH) -> +%${round1(pctBonus)} hasar`);
    }
    if (q.healShieldAmp > 0) {
      const hasHS = (kit.selfHealCount + kit.allyHealCount + kit.selfShieldCount + kit.allyShieldCount) > 0 || isHealPath;
      mechScore += hasHS ? clamp(q.healShieldAmp * 40, 4, 18) : -4;
      mathEvaluated = true;
      lines.push(`[Riot] +%${Math.round(q.healShieldAmp * 100)} İyileştirme ve Kalkan Gücü`);
    }
    if (q.minionDmgInc > 0) {
      const cnt = kit.summonCount + kit.cloneCount;
      mechScore += cnt > 0 ? clamp(12 + cnt * 6, 12, 24) : -14;
      mathEvaluated = true;
      lines.push(`[Riot] Çağrılan birim/klon (%${Math.round(q.minionDmgInc * 100)} artış): ${cnt} kaynak`);
    }
    if (q.stackModifier > 0) {
      mechScore += (champ.stackTypes?.length > 0) ? 18 : -12;
      mathEvaluated = true;
      lines.push(`[Riot] Kalıcı yük çarpanı ×${q.stackModifier}`);
    }
    if (rec.id === 1214 && (kit.verifiedSpin || kit.wikiSpin || evidenceTier === "oyun_ici_dogrulanmis" || evidenceTier === "kaynakla_dogrulanmis")) {
      const isCore = kit.verifiedSpin || evidenceTier === "oyun_ici_dogrulanmis";
      mechScore += isCore ? 16 : 12;
      mathEvaluated = true;
      lines.push(`[Riot] Dön Kazan: dönüş yeteneklerinde +%${Math.round((ov.SpinDamageAmp || 0.3) * 100)} hasar, +${ov.SpinHaste || 30} YH`);
    }
    if (rec.id === 1053) {
      // Alternate forms on respawn. Adaptive power is granted once.
      const adaptive = isAdPath ? stats.totalAd * q.adAmp : stats.ap * q.apAmp;
      const large = clamp(adaptive * (isAdPath ? 0.16 : 0.12), 0, 14) + q.healthAmp * 24 + (isTankPath ? 10 : 4);
      const small = clamp(cdEcon.castRateGainPct * 0.14, 0, 14) + 6;
      mechScore = (large + small) / 2;
      mathEvaluated = true;
      lines.push("Dirilişte iki biçimden biri gelir. Güç ve can ile hız biçimleri eşit olasılıkla değerlendirildi.");
    } else if (rec.id === 3063) {
      const hp = Math.max(0, stats.bonusHp);
      const pen = 10 + 15 * (level - 1) / 17 + hp * 0.05;
      const useful = Math.min(tgt.effArmor, pen);
      const physical = isAdPath ? 1 : isTankPath ? 0.35 : 0.12;
      const gain = physical * useful / (100 + tgt.effArmor - useful);
      const retained = 1 - hp / Math.max(1,stats.maxHp);
      // Approximate relative trade value: damage output × remaining health.
      mechScore = 50 * ((1 + gain) * retained - 1);
      itemScore = triggerScore = 0;
      mathEvaluated = true;
      lines.length = 0;
      lines.push(`−${Math.round(hp)} ilave can · +${round1(pen)} zırh deşme · hedefe etkili ${round1(useful)}`,
        `Tahmini hasar +%${round1(gain*100)} · kalan can %${round1(retained*100)}`);
    } else if (rec.id === 1004) {
      // Estimate the lost share of the rotation before rewarding the amplified basics.
      const ult = kit.ult;
      const profile = root.SamataUltimateProfiles?.[champ.key] || {};
      const flags = profile.flags || {};
      // Compare one ready rotation in pre-mitigation units. Where coefficients
      // are absent, approximate one spell from level and adaptive investment.
      const unit = 60 + 10 * level + Math.max(stats.ap * 0.55, stats.bonusAd * 0.8);
      const power = a => {
        const rows = profile[a.slot];
        if (!rows?.length) return a.damageTypes.length ? unit : 0;
        return rows.reduce((sum, row) => sum + row.reduce((d, [type,values]) => {
          const stage = a.slot === "R" && values.length === 3 ? Number(level >= 11) + Number(level >= 16)
            : Math.round((values.length - 1) * clamp((level - 1) / 17,0,1));
          const scale = {"":100,"% AP":stats.ap,"% AD":stats.totalAd,"% bonus AD":stats.bonusAd}[type];
          return d + values[stage] * scale / 100;
        },0),0) / rows.length;
      };
      const utility = a => unit * (Number(a.ccType === "hard_cc") +
        Number(a.healType !== "none" || a.shieldType !== "none") + Number(a.mobilityType !== "none") / 2);
      const rotation = kit.basic.reduce((sum,a) => sum + Math.max(unit/3,power(a)+utility(a)),0);
      const globalHit = flags.global && ult?.rawRange >= 10000 && ult.damageTypes.length;
      const targets = globalHit ? 1 + 4 * 0.65 : ult?.isAoE ? 1.5 : 1;
      const reasons = [];
      let lost = 0;
      if (ult) {
        lost = Math.max(unit/2, power(ult) + utility(ult)) * targets;
        if (globalHit) reasons.push("harita geneli çoklu hedef");
        if (flags.targeted && ult.damageTypes.length) {
          lost *= 1.2;
          reasons.push("hedef seçilen hasar");
        }
        if (flags.execute) { lost += unit / 2; reasons.push("koşullu infaz"); }
        if (flags.save) { lost += unit; reasons.push("koruma"); }
        if (flags.form) { lost += rotation; reasons.push("ikinci yetenek seti"); }
        if (flags.copy) { lost += rotation * 0.65; reasons.push("rakip ultisini kopyalama"); }
        if (ult.ccType === "hard_cc") reasons.push("kitle kontrolü");
        if (ult.isAmmoUlt) { lost += unit / 2; reasons.push("çoklu yük"); }
        const tied = [1011,1088,1112,1194,1211,1344,1349,1413,3055,3118].filter(id => ownedSet.has(id));
        if (tied.length) {
          const repeat = Number(tied.includes(1088));
          lost += repeat * lost + (tied.length - repeat) * unit;
          reasons.push(`${tied.length} ulti eklentisi devre dışı`);
        }
      }
      const impact = lost / Math.max(1,rotation + lost);
      const basics = kit.basic.filter(a => a.damageTypes?.length || a.healType !== "none" || a.shieldType !== "none");
      const coverage = basics.length / 3;
      const gain = (1 + rec.values.DamageAmp * coverage) * (1 + 0.5 * cdEcon.castRateGainPct / 100);
      const bonus = 40 * (gain - 1);
      const cost = 40 * gain * impact;
      mechScore = bonus - cost;
      mathEvaluated = true;
      lines.push(`${ult?.nameTr || "R"} mühürlenir. Tahmini ulti payı %${Math.round(impact * 100)}. ${basics.length} temel yetenek, +%35 etki ve +70 hız birlikte hesaplandı.`);
      lines.push(`Temel yetenek kazancı +${round1(bonus)} · Ulti kaybı −${round1(cost)} · Net mekanik ${round1(mechScore)}`);
      lines.push(`Hazır komboda tahmin · ${reasons.join(", ") || "yetenek etkisi"} · ${profile.R ? "yerel 25.08 katsayıları" : "yaklaşık yetenek değeri"}`);
    } else if (rec.id === 1019) {
      const moves = dashBasics(kit);
      const extra = moves.reduce((n,a) => {
        const casts = haste => Math.floor(9.99 / getAbilityCdAtLevel(a, level, haste));
        return n + casts(stats.abilityHaste + q.flatHaste) - casts(stats.abilityHaste);
      }, 0);
      mechScore = moves.length ? 24 * extra / (extra + 3) : -14;
      mathEvaluated = true;
      lines.push(cdEcon.detail, `10 sn içinde en fazla ${extra} ek kullanım fırsatı.`);
    } else if (cdEcon.detail) {
      triggerScore += clamp(cdEcon.castRateGainPct * 0.14, 0, 14);
      mathEvaluated = true;
      lines.push(`[Riot] ${cdEcon.detail}`);
    }
    if (critInfo.detail) {
      itemScore += clamp(critInfo.expectedDpsGainPct * 0.25, 0, 14);
      mathEvaluated = true;
      lines.push(`[Riot] ${critInfo.detail}`);
    }

    if (stack.active) {
      lines.push(
        `[Yük≠Tetik] süre=${stack.stackDurationSec ?? "∞"}sn | 3sn ort.=${stack.avgActiveStacks3s} · 10sn ort.=${stack.avgActiveStacks10s}` +
        (stack.maxStacks ? ` / maks ${stack.maxStacks}` : "") +
        (stack.expiredBetweenHits ? " [vuruş arası düştü!]" : "")
      );
    }
    if (sim.icdGated) {
      lines.push(`[ICD Kapısı] Ham olay ${sim.rawEvents10s} -> gerçek 10sn tetik ${sim.triggers10s} (${sim.globalIcd != null ? `global ${sim.globalIcd}sn` : `hedef başı ${sim.perTargetIcd}sn`})`);
    }
    if (tgt) lines.push(tgt.note);

    // Determine honest 5-way catalog class
    let catalogClass = rec.sourceClass;
    if (rec.sourceClass === "gercek_formul" && !mathEvaluated) {
      catalogClass = "mevcut_v5_tarafindan_hesaplanan";
    }

    return {
      id: aug.id,
      replaceCombat: scoped || [1004, 1019, 1053, 1079, 2005, 3063].includes(rec.id),
      catalogClass,
      coeffFound: rec.coeffFound,
      mathEvaluated,
      source: rec.source,
      ehp,
      sim,
      stack,
      cdEcon,
      critInfo,
      targetMitigation: tgt,
      scores: {
        mechScore: round1(rec.id === 1004 ? mechScore : clamp(mechScore, -16, 24)),
        triggerScore: round1(clamp(triggerScore, -4, 16)),
        itemScore: round1(clamp(itemScore, -2, 16)),
        futureScore: round1(clamp(futureScore, 0, 12))
      },
      mathLines: lines
    };
  }

  // 10) SINGLE-SOURCE Replacement Integration (NO double-counting, NO conflicting mathLines!)
  function applyCarbonUnified(v5Result, champ, baseStats, itemIds, itemLookupFn, level, minutes, pathName, ownedAugIds, enemies, enemyBuilds) {
    if (!v5Result || !v5Result.eligible) return v5Result;
    const stats = enrichStatsWithItems(baseStats, itemIds, itemLookupFn, ownedAugIds);
    const tgt = computeTargetMitigation(stats, level, enemies, enemyBuilds);
    const c = evaluateCarbonAugment(v5Result, champ, stats, level, minutes, pathName, ownedAugIds, v5Result.boundSlot, tgt, v5Result.confidence);
    if (!c) return v5Result;

    const comps = Object.assign({}, v5Result.components);
    let scoreReflected = false;
    let finalMathLines = v5Result.mathLines || [];
    let finalTrig = v5Result.triggerProfile;
    let mode = "mevcut_v5_tarafindan_hesaplanan";

    if (c.mathEvaluated && c.catalogClass === "gercek_formul") {
      // REPLACE old V5 heuristic scores (ZERO double-counting!)
      // Keep V5's basePower, buildFit, enemyImpact, gamePhase, completedCombo, statSupport, incompatibilities, evidenceConfidence intact.
      if (c.replaceCombat || c.scores.mechScore !== 0) comps.mechanicFit = c.scores.mechScore;
      if (c.replaceCombat || c.scores.triggerScore !== 0 || c.sim.icdGated || c.sim.eventKind === "style_chain") comps.triggerFreq = c.scores.triggerScore;
      if (c.replaceCombat || c.scores.itemScore !== 0) comps.itemContribution = c.scores.itemScore;
      if (c.scores.futureScore > 0) comps.futurePotential = round1(Math.max(comps.futurePotential, c.scores.futureScore));
      finalMathLines = c.mathLines; // SINGLE consistent set of lines (never concatenated with stale V5 lines!)
      finalTrig = {
        effAvgCd: c.sim.effAvgCd,
        effMinCd: c.sim.effMinCd,
        effUltCd: c.sim.effUltCd,
        perCastTriggers: c.sim.icdGated ? 1 : c.sim.triggers3s,
        comboTriggers: c.sim.triggers3s,
        window3sTriggers: c.sim.triggers3s,
        window10sTriggers: c.sim.triggers10s,
        multiTargetFactor: c.sim.multiTargetFactor,
        copyMult: c.sim.copyMult,
        icdSec: c.sim.globalIcd ?? c.sim.perTargetIcd ?? 0
      };
      scoreReflected = true;
      mode = "gercek_formul";
    } else if (c.catalogClass === "tahmini_hesaplanan") {
      mode = "tahmini_hesaplanan";
    } else if (c.catalogClass === "karar_kurali") {
      mode = "karar_kurali";
    } else if (c.catalogClass === "bilgisi_yetersiz") {
      mode = "bilgisi_yetersiz";
    }

    const rawTotal =
      comps.basePower + comps.mechanicFit + comps.triggerFreq + comps.buildFit +
      comps.itemContribution + comps.enemyImpact + comps.gamePhase + comps.completedCombo +
      comps.futurePotential + comps.statSupport + comps.incompatibilities + comps.evidenceConfidence;

    const newScore = Math.round(clamp(rawTotal, 0, 100));
    const spread = Math.max(0, Math.round((v5Result.scoreRange[1] - v5Result.scoreRange[0]) / 2));
    const grade = newScore >= 88 ? "S+" : newScore >= 78 ? "S" : newScore >= 66 ? "A" : newScore >= 52 ? "B" : newScore >= 38 ? "C" : "D";

    return Object.assign({}, v5Result, {
      score: newScore,
      scoreRange: [Math.round(clamp(newScore - spread, 0, 100)), Math.round(clamp(newScore + spread, 0, 100))],
      grade,
      formulaMode: mode,
      triggerProfile: finalTrig,
      components: comps,
      mathLines: finalMathLines,
      carbon: {
        catalogClass: mode,
        coeffFound: c.coeffFound,
        mathEvaluated: c.mathEvaluated,
        scoreReflected,
        source: c.source,
        sim: c.sim,
        stack: c.stack,
        ehp: c.ehp,
        cdEcon: c.cdEcon,
        critInfo: c.critInfo,
        targetMitigation: tgt
      }
    });
  }

  root.SamataV5Carbon = {
    version: "carbon-2.0.0",
    evalRiotFormula,
    enrichStatsWithItems,
    computeTargetMitigation,
    computeEhpModel,
    simulateCombatWindows,
    simulateStackingVsProc,
    computeCooldownEconomy,
    computeCritContribution,
    evaluateCarbonAugment,
    applyCarbonUnified,
    coeffsMeta: COEFFS.meta,
    getCoeffRecord: (id) => COEFFS.records[Number(id)] || null
  };
})(typeof globalThis !== "undefined" ? globalThis : this);
