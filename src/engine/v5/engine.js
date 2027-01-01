import { findItem as catalogLookup } from "../../data/itemCatalog";
/* BLZ - ARAM Samata V5 | Shared Mechanical Scoring Engine
 * Zero champion+card hardcoded overrides. Every card flows through shared
 * stat, trigger-frequency, scaling, build-pivot, enemy-context, combo,
 * and evidence-uncertainty evaluators.
 */
(function (root) {
  "use strict";

  const DATA = root.SamataV5Data;
  const tv3 = { findItem: catalogLookup };
  if (!DATA) throw new Error("SamataV5: data-v5.js yüklenmemiş (SamataV5Data bulunamadı).");

  const augById = new Map(DATA.augments.map((a) => [a.id, a]));
  const champByKey = new Map(DATA.champions.map((c) => [c.key, c]));
  const playstylesByChamp = new Map();
  for (const ps of DATA.playstyles) {
    if (!playstylesByChamp.has(ps.champKey)) playstylesByChamp.set(ps.champKey, []);
    playstylesByChamp.get(ps.champKey).push(ps);
  }

  // Index combos by each participating card id
  const combosByCard = new Map();
  for (const cb of DATA.combos) {
    for (const id of cb.cards) {
      if (!combosByCard.has(id)) combosByCard.set(id, []);
      combosByCard.get(id).push(cb);
    }
  }
  const antiByCard = new Map();
  for (const ab of DATA.antiSynergies) {
    for (const id of ab.cards) {
      if (!antiByCard.has(id)) antiByCard.set(id, []);
      antiByCard.get(id).push(ab);
    }
  }

  // Item lookup helper via trialV3
  const itemCache = new Map();
  function findItem(itemId) {
    const id = Number(itemId);
    if (!Number.isFinite(id) || id <= 0) return null;
    if (itemCache.has(id)) return itemCache.get(id);
    const it = tv3 && typeof tv3.findItem === "function" ? tv3.findItem(id) : null;
    itemCache.set(id, it || null);
    return it || null;
  }

  function clamp(v, lo, hi) {
    return Math.max(lo, Math.min(hi, v));
  }
  function round1(v) {
    return Math.round(v * 10) / 10;
  }
  function normLevel(level) {
    const n = Number(level);
    return Number.isFinite(n) ? Math.round(clamp(n, 1, 18)) : 10;
  }
  function normMinutes(minutes) {
    const n = Number(minutes);
    return Number.isFinite(n) ? clamp(n, 0, 35) : 10;
  }
  function normPathName(p) {
    const s = String(p || "").trim();
    if (s === "AP" || s === "Full AP") return "Full AP";
    if (s === "AD" || s === "Full AD") return "Full AD";
    if (s === "Tank" || s === "Full Tank") return "Full Tank";
    if (s === "Support" || s === "Aşırı İyileştirme / Destek" || s === "Heal") return "Aşırı İyileştirme / Destek";
    return s;
  }

  function toV4Path(p) {
    if (p === "Full AP") return "AP";
    if (p === "Full AD") return "AD";
    if (p === "Full Tank") return "Tank";
    return "Support";
  }

  function getChampPlaystyles(champKey) {
    return playstylesByChamp.get(champKey) || [];
  }

  function resolvePlaystyle(champKey, requestedPath) {
    const list = getChampPlaystyles(champKey);
    const normReq = normPathName(requestedPath);
    if (normReq) {
      const exact = list.find((p) => p.path === normReq);
      if (exact) return exact;
    }
    const primary = list.find((p) => p.roleType === "Oncelikli") || list[0];
    // A valid explicit route is allowed even without a curated profile.
    // Use neutral estimates rather than another route's combat ratings.
    const explicit = ["Full AP", "Full AD", "Full Tank", "Aşırı İyileştirme / Destek"].includes(normReq);
    if (!explicit && primary) return primary;
    return {
      id: champKey + "__default",
      champKey,
      path: explicit ? normReq : "Full AD",
      roleType: "Oncelikli",
      difficulty: "Orta",
      burst: "Orta",
      dps: "Orta",
      durability: "Düşük",
      scaling: "Orta",
      mechanicsNote: "",
      counterNote: "",
      pivotNote: "",
      archiveGames: 0
    };
  }

  function levelLabelScore(lbl) {
    if (lbl === "Çok Yüksek") return 1.0;
    if (lbl === "Yüksek") return 0.78;
    if (lbl === "Orta") return 0.50;
    if (lbl === "Düşük") return 0.25;
    return 0.5;
  }

  function getAbilityBaseCd(ab, level) {
    if (!ab || !Array.isArray(ab.cooldowns) || !ab.cooldowns.length) return 10;
    const arr = ab.cooldowns;
    if (arr.length === 1) return arr[0];
    const frac = clamp((level - 1) / 17, 0, 1);
    const idx = Math.min(arr.length - 1, Math.round(frac * (arr.length - 1)));
    return arr[idx];
  }

  // 1) Shared Effective Stats Calculator
  function computeEffectiveStats(champ, pathName, level, itemIds, bonusStats, ownedAugIds) {
    const lvl = normLevel(level);
    const isTankBase = (champ.tags || []).includes("Tank") || (champ.tags || []).includes("Fighter");
    const isAdc = (champ.tags || []).includes("Marksman");
    const baseHp = (isTankBase ? 650 : 580) + (lvl - 1) * (isTankBase ? 112 : 95);
    const baseAd = (isAdc ? 60 : 62) + (lvl - 1) * (isAdc ? 3.2 : 3.6);
    const baseArmor = 28 + (lvl - 1) * 4.2;
    const baseMr = 30 + (lvl - 1) * 1.45;
    const baseAs = (isAdc ? 0.658 : 0.644) * (1 + (lvl - 1) * (isAdc ? 0.032 : 0.022));
    const baseMana = champ.usesMana ? 360 + (lvl - 1) * 45 : 0;

    let itemAp = 0, itemAd = 0, itemHp = 0, itemMana = 0, itemArmor = 0, itemMr = 0;
    let itemCrit = 0, itemAsPct = 0, itemHaste = 0, itemLethality = 0, itemMagicPen = 0, itemHealPower = 0;
    let itemCount = 0;
    let investedApGold = 0, investedAdGold = 0, investedTankGold = 0;
    let onHitItemCount = 0;

    const validItems = [];
    for (const rawId of itemIds || []) {
      const it = findItem(rawId);
      if (!it) continue;
      validItems.push(it);
      itemCount++;
      const s = it.stats || {};
      const ap = Number(s.ap || 0);
      const ad = Number(s.ad || 0);
      const hp = Number(s.hp || 0);
      const mana = Number(s.mana || 0);
      const ar = Number(s.armor || 0);
      const mr = Number(s.mr || 0);
      const cr = Number(s.crit || 0);
      const as = Number(s.as || 0);
      const ah = Number(s.ah || s.haste || 0);
      const leth = Number(s.lethality || 0);
      const mpen = Number(s.magicPen || s.mpen || 0);
      const hsp = Number(s.healShieldPower || s.hsp || 0);

      itemAp += ap;
      itemAd += ad;
      itemHp += hp;
      itemMana += mana;
      itemArmor += ar;
      itemMr += mr;
      itemCrit += cr > 1 ? cr / 100 : cr;
      itemAsPct += as > 1 ? as / 100 : as;
      itemHaste += ah;
      itemLethality += leth;
      itemMagicPen += mpen;
      itemHealPower += hsp > 1 ? hsp / 100 : hsp;

      const nameLow = String(it.nameTr || it.name || "").toLowerCase();
      if (/nashor|mahvolmuş|malz|guins|aklıns|kraken|wit's|bork|lich|sheen|üçlü|trinity|buzdoğan/.test(nameLow)) {
        onHitItemCount++;
      }

      if (ap > 0) investedApGold += ap * 20;
      if (ad > 0 || leth > 0 || cr > 0) investedAdGold += ad * 35 + leth * 30 + (cr > 1 ? cr : cr * 100) * 40;
      if ((ar > 0 || mr > 0) || (hp > 0 && ap === 0 && ad === 0)) investedTankGold += hp * 2.6 + ar * 20 + mr * 18;
    }

    const bs = bonusStats && typeof bonusStats === "object" ? bonusStats : {};
    const bAp = Number(bs.ap || 0);
    const bAd = Number(bs.bonusAd || bs.ad || 0);
    const bHp = Number(bs.bonusHp || 0);
    const bArmor = Number(bs.armor || 0);
    const bMr = Number(bs.mr || 0);
    const bHaste = Number(bs.abilityHaste || bs.haste || 0);
    const bCrit = Number(bs.critChance || bs.crit || 0);
    const bAs = Number(bs.attackSpeed || bs.as || 0);
    const bMana = Number(bs.itemMana || bs.mana || 0);

    const ownedSet = new Set((ownedAugIds || []).map(Number).filter(Number.isFinite));

    let ap = itemAp + bAp;
    let bonusAd = itemAd + bAd;
    let bonusHp = itemHp + bHp;
    let armor = baseArmor + itemArmor + bArmor;
    let mr = baseMr + itemMr + bMr;
    let abilityHaste = itemHaste + bHaste;
    let critChance = clamp(itemCrit + (bCrit > 1 ? bCrit / 100 : bCrit), 0, 1);
    let attackSpeed = clamp(baseAs * (1 + itemAsPct + (bAs > 1 ? bAs / 100 : bAs)), 0.5, 2.5);
    let effItemMana = itemMana + bMana;
    let totalMana = baseMana + effItemMana;
    let moveSpeedFlat = 340 + (itemCount > 0 ? 35 : 0);

    // Owned augment stat conversions (real causal chain!)
    const convertedPen = ownedSet.has(3063) ? bonusHp * 0.05 + 10 + 15 * (level - 1) / 17 : 0;
    if (ownedSet.has(3063)) bonusHp = 0;
    if (ownedSet.has(3059) && champ.usesMana && effItemMana > 0) {
      ap += effItemMana * 0.10;
    }
    if (ownedSet.has(3094)) {
      ap += 30 + bonusHp * 0.04;
    }
    if (ownedSet.has(1030)) {
      abilityHaste += ap * 0.30;
    }
    if (ownedSet.has(1098)) {
      moveSpeedFlat += abilityHaste * 0.70;
    }

    // Track investment from owned augments softly
    for (const oid of ownedSet) {
      const oa = augById.get(oid);
      if (!oa) continue;
      if (oa.givenStats.includes("ap") && !oa.givenStats.includes("ad")) investedApGold += 1200;
      if (oa.givenStats.includes("ad") || oa.givenStats.includes("lethality") || oa.givenStats.includes("crit")) investedAdGold += 1200;
      if (oa.givenStats.includes("hp") || oa.givenStats.includes("armor") || oa.givenStats.includes("mr")) investedTankGold += 1000;
    }

    const totalGoldInvested = investedApGold + investedAdGold + investedTankGold;
    const investmentDepth = clamp(totalGoldInvested / 9000, 0, 1);

    // Expected end-game stats along the chosen pure route (used only for futurePotential, not current!)
    const emptySlots = Math.max(0, 6 - itemCount);
    const routeExpectedApGain = pathName === "Full AP" ? emptySlots * 82 : 0;
    const routeExpectedBonusAdGain = pathName === "Full AD" ? emptySlots * 52 : 0;
    const routeExpectedHpGain =
      pathName === "Full Tank" ? emptySlots * 460 :
      pathName === "Full AP" ? emptySlots * 60 :
      pathName === "Aşırı İyileştirme / Destek" ? emptySlots * 90 :
      emptySlots * 40;
    const routeExpectedManaItemGain = (champ.usesMana && pathName === "Full AP") ? Math.min(2, emptySlots) * 450 : 0;

    return {
      level: lvl,
      itemCount,
      emptySlots,
      validItems,
      onHitItemCount,
      ap,
      baseAd,
      bonusAd,
      totalAd: baseAd + bonusAd,
      baseHp,
      bonusHp,
      maxHp: baseHp + bonusHp,
      armor,
      mr,
      critChance,
      critDamage: 1.75,
      attackSpeed,
      abilityHaste,
      lethality: itemLethality + Number(bs.lethality || 0) + convertedPen,
      magicPen: itemMagicPen,
      healShieldPower: itemHealPower,
      itemMana: effItemMana,
      totalMana,
      moveSpeedFlat,
      investedApGold,
      investedAdGold,
      investedTankGold,
      investmentDepth,
      routeExpectedApGain,
      routeExpectedBonusAdGain,
      routeExpectedHpGain,
      routeExpectedManaItemGain
    };
  }

  // 2) Analyze champion kit aggregates once
  function summarizeKit(champ) {
    const slots = ["P", "Q", "W", "E", "R"].map((k) => champ.abilities[k]).filter(Boolean);
    const active = ["Q", "W", "E", "R"].map((k) => champ.abilities[k]).filter(Boolean);
    const basic = ["Q", "W", "E"].map((k) => champ.abilities[k]).filter(Boolean);
    const ult = champ.abilities.R || null;

    let apScalings = 0, adScalings = 0, hpScalings = 0, armorMrScalings = 0;
    let multiHitCount = 0, dotCount = 0, aoeCount = 0, projCount = 0;
    let shadowCount = 0, cloneCount = 0, summonCount = 0, recastCount = 0;
    let dashBlinkCount = 0, onHitCount = 0, onAttackCount = 0, empoweredCount = 0;
    let selfHealCount = 0, allyHealCount = 0, minionHeal = false;
    let selfShieldCount = 0, allyShieldCount = 0;
    let hardCcCount = 0, softCcCount = 0;
    let fullResetCount = 0, partialCdrCount = 0;
    let verifiedSpin = false, wikiSpin = false, disputedSpin = false;

    for (const ab of slots) {
      if (ab.scalings.some((s) => /ap|yetenek/.test(s))) apScalings++;
      if (ab.scalings.some((s) => /ad|saldiri/.test(s))) adScalings++;
      if (ab.scalings.some((s) => /hp|can/.test(s))) hpScalings++;
      if (ab.scalings.some((s) => /armor|mr|zirh|buyu_direnci/.test(s))) armorMrScalings++;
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

    const avgBasicCd = basic.length
      ? basic.reduce((acc, a) => acc + Math.max(1, getAbilityBaseCd(a, 10)), 0) / basic.length
      : 8;
    const minBasicCd = basic.length
      ? Math.min(...basic.map((a) => Math.max(0.8, getAbilityBaseCd(a, 10))))
      : 5;
    const ultCd = ult ? Math.max(6, getAbilityBaseCd(ult, 11)) : 80;
    const isAmmoUlt = Boolean(ult && ult.isAmmoUlt);

    return {
      slots, active, basic, ult,
      apScalings, adScalings, hpScalings, armorMrScalings,
      multiHitCount, dotCount, aoeCount, projCount,
      shadowCount, cloneCount, summonCount, recastCount,
      dashBlinkCount, onHitCount, onAttackCount, empoweredCount,
      selfHealCount, allyHealCount, minionHeal,
      selfShieldCount, allyShieldCount,
      hardCcCount, softCcCount,
      fullResetCount, partialCdrCount,
      verifiedSpin, wikiSpin, disputedSpin,
      avgBasicCd, minBasicCd, ultCd, isAmmoUlt,
      hasSpellCopy: shadowCount > 0 || cloneCount > 0 || summonCount > 0
    };
  }

  // 3) Check Eligibility & Evidence Tier for (champ, aug, boundSlot)
  function resolveEvidenceAndEligibility(champ, aug, boundSlot, kit) {
    const key = `${champ.key}|${aug.id}`;
    const ov = DATA.pairOverrides[key] || null;
    const candSlots = DATA.boundCandidates[key] || null;

    if (ov && ov.eligible === false) {
      return {
        eligible: false,
        evidence: "calismadigi_dogrulanmis",
        reason: ov.reason || "Mekanik olarak uyumsuz.",
        validSlots: []
      };
    }

    if (aug.spellBound) {
      const validSlots = candSlots ? Object.keys(candSlots) : (aug.fixedSlot ? [aug.fixedSlot] : []);
      const chosenSlot = boundSlot && ["Q", "W", "E", "R"].includes(boundSlot)
        ? boundSlot
        : (aug.fixedSlot || validSlots[0] || null);
      if (candSlots && chosenSlot && candSlots[chosenSlot]) {
        return {
          eligible: true,
          evidence: ov?.evidence || candSlots[chosenSlot],
          reason: ov?.reason || `${chosenSlot} yeteneğiyle uyumlu.`,
          validSlots,
          effectiveSlot: chosenSlot
        };
      }
      if (ov && ov.eligible) {
        return {
          eligible: true,
          evidence: ov.evidence,
          reason: ov.reason,
          validSlots: validSlots.length ? validSlots : (chosenSlot ? [chosenSlot] : []),
          effectiveSlot: chosenSlot
        };
      }
      if (validSlots.length === 0) {
        return {
          eligible: true,
          evidence: "belirsiz",
          reason: "Bağlı yetenek uygunluğu sözlükte doğrulanmadı; oyun içi kontrol önerilir.",
          validSlots: ["Q", "W", "E", "R"],
          effectiveSlot: chosenSlot
        };
      }
      return {
        eligible: true,
        evidence: "mekanik_kuvvetle_muhtemel",
        reason: `${chosenSlot || validSlots[0]} yeteneğiyle kullanılabilir.`,
        validSlots,
        effectiveSlot: chosenSlot
      };
    }

    // Specific spin evidence check
    if (aug.id === 1214 && !ov) {
      if (kit.verifiedSpin) return { eligible: true, evidence: "oyun_ici_dogrulanmis", reason: "Doğrulanmış dönüş yeteneği.", validSlots: [] };
      if (kit.wikiSpin) return { eligible: true, evidence: "kaynakla_dogrulanmis", reason: "Wiki Mayhem dönüş adayı.", validSlots: [] };
      if (kit.disputedSpin) return { eligible: true, evidence: "belirsiz", reason: "Dönüş mekaniği tartışmalı.", validSlots: [] };
    }

    if (ov) {
      return {
        eligible: true,
        evidence: ov.evidence,
        reason: ov.reason,
        validSlots: []
      };
    }

    return {
      eligible: true,
      evidence: "mekanik_kuvvetle_muhtemel",
      reason: "Yetenek sözlüğü ve mekanik eşleştirmeden türetildi.",
      validSlots: []
    };
  }

  // 4) Shared Trigger Frequency Calculator
  function estimateTriggerProfile(aug, champ, kit, stats, ownedSet, effectiveSlot) {
    const icd = Number(aug.coeffs?.icdSec ?? 0);
    const hasteMult = 1 + stats.abilityHaste / 100;
    const effAvgCd = Math.max(0.75, kit.avgBasicCd / hasteMult);
    const effMinCd = Math.max(0.55, kit.minBasicCd / hasteMult);
    const effUltCd = Math.max(4.0, kit.ultCd / hasteMult);

    const attacks3s = clamp(stats.attackSpeed * 3 * (kit.empoweredCount > 0 ? 1.15 : 1.0), 1.0, 9.0);
    const attacks10s = clamp(stats.attackSpeed * 10 * (kit.empoweredCount > 0 ? 1.12 : 1.0), 3.0, 26.0);

    // Effective casts in 3s and 10s
    const casts3s = clamp(1.2 + (3 / effMinCd) * 0.45 + (3 / effAvgCd) * 0.65, 1.0, 7.0);
    const casts10s = clamp(2.0 + (10 / effMinCd) * 0.72 + (10 / effAvgCd) * 1.15, 2.0, 20.0);

    const multiHitBonus = 1 + Math.min(2.2, kit.multiHitCount * 0.55 + kit.dotCount * 0.40);
    const shadowMult = kit.shadowCount > 0 ? 1.60 : 1.0;
    const cloneMult = kit.cloneCount > 0 ? 1.38 : 1.0;
    const summonMult = kit.summonCount > 0 ? 1.25 : 1.0;
    const recastMult = kit.recastCount > 0 ? 1.22 : 1.0;
    const copyMult = Math.min(2.1, shadowMult * cloneMult * summonMult);
    const multiTargetFactor = clamp(1.0 + kit.aoeCount * 0.22 + (kit.projCount >= 2 ? 0.14 : 0), 1.0, 2.15);

    const hasEthereal = ownedSet.has(1029) || aug.id === 1029;
    const onHitEventsPerCast = (hasEthereal ? 1.0 : 0.0) + (kit.onHitCount > 0 ? 0.35 : 0.0);

    let perCastTriggers = 1.0;
    let comboTriggers = 3.0;
    let window3s = 2.0;
    let window10s = 5.0;

    switch (aug.triggerFamily) {
      case "hive_stack_on_hit": {
        // Bees (#3086): stacks from attacks AND abilities/multi-hit/shadows/clones
        const rawHits3s = attacks3s * 0.9 + casts3s * Math.min(2.6, multiHitBonus) * copyMult;
        const rawHits10s = attacks10s * 0.85 + casts10s * Math.min(2.6, multiHitBonus) * copyMult;
        perCastTriggers = Math.min(3.0, multiHitBonus * copyMult * 0.8);
        window3s = Math.min(16, rawHits3s);
        window10s = Math.min(42, rawHits10s);
        comboTriggers = Math.min(12, perCastTriggers * 3 + attacks3s * 0.6);
        break;
      }
      case "on_attack_ap": {
        // Marksmage (#1129): ONLY actual attacks/empowered attacks! NOT #1029!
        perCastTriggers = 0; // spell cast itself does not proc on-attack
        const attackWeave3s = attacks3s * (kit.empoweredCount > 0 ? 1.18 : 1.0) * (champ.isMelee && kit.dashBlinkCount > 0 ? 1.08 : 1.0);
        const attackWeave10s = attacks10s * (kit.empoweredCount > 0 ? 1.15 : 1.0);
        window3s = attackWeave3s;
        window10s = attackWeave10s;
        comboTriggers = Math.min(6, attackWeave3s);
        break;
      }
      case "on_hit_cd_refund": {
        // Mystic Punch (#1058): on-hit 1.25s flat CD refund
        const spellOnHits3s = casts3s * onHitEventsPerCast;
        const spellOnHits10s = casts10s * onHitEventsPerCast;
        // ICD only caps Ethereal Weapon ability procs, not real AAs
        window3s = attacks3s * (champ.isMelee ? 0.95 : 1.0) + spellOnHits3s;
        window10s = attacks10s * (champ.isMelee ? 0.92 : 1.0) + spellOnHits10s;
        perCastTriggers = hasEthereal ? 1.0 : (kit.onHitCount > 0 ? 0.6 : 0.0);
        comboTriggers = Math.min(10, window3s);
        break;
      }
      case "ability_applies_on_hit": {
        // Ethereal Weapon (#1029): 1s ICD per target!
        perCastTriggers = 1.0; // ICD prevents simultaneous multi-hit from stacking >1 on same target
        const maxRate = icd > 0 ? 1 / icd : 1.0;
        window3s = Math.min(casts3s * multiTargetFactor, 3 * maxRate * multiTargetFactor);
        window10s = Math.min(casts10s * multiTargetFactor, 10 * maxRate * multiTargetFactor);
        comboTriggers = Math.min(6, 3 * Math.min(1.5, multiTargetFactor));
        break;
      }
      case "spell_crit_all": {
        perCastTriggers = 1.0;
        comboTriggers = Math.min(6, casts3s * copyMult * 0.85);
        window3s = casts3s * copyMult;
        window10s = casts10s * copyMult;
        break;
      }
      case "spell_crit_bound": {
        const slotAb = effectiveSlot ? champ.abilities[effectiveSlot] : null;
        const slotCd = slotAb ? Math.max(0.8, getAbilityBaseCd(slotAb, stats.level) / hasteMult) : 10;
        perCastTriggers = slotAb && slotAb.isMultiHit ? 2.2 : 1.0;
        window3s = clamp(3 / slotCd, 0.4, 3.0) * perCastTriggers;
        window10s = clamp(10 / slotCd, 0.8, 8.0) * perCastTriggers;
        comboTriggers = perCastTriggers;
        break;
      }
      case "ultimate_reset_or_haste":
      case "ultimate_cast": {
        perCastTriggers = 1.0;
        comboTriggers = 1.0;
        window3s = kit.isAmmoUlt ? 1.5 : 1.0;
        window10s = clamp(10 / effUltCd, 0.15, 1.5);
        break;
      }
      case "heal_to_damage":
      case "heal_event": {
        const healSources = kit.selfHealCount + kit.allyHealCount * 1.15;
        perCastTriggers = healSources > 0 ? 1.0 : 0.0;
        window3s = healSources > 0 ? clamp(1.0 + healSources * 0.65, 0.5, 4.0) : 0.15;
        window10s = healSources > 0 ? clamp(2.2 + healSources * 1.7 + (kit.minionHeal ? 1.4 : 0), 1.0, 9.0) : 0.4;
        comboTriggers = window3s;
        break;
      }
      case "shield_event": {
        const shieldSources = kit.selfShieldCount + kit.allyShieldCount * 1.1;
        perCastTriggers = shieldSources > 0 ? 1.0 : 0.0;
        window3s = shieldSources > 0 ? clamp(0.8 + shieldSources * 0.6, 0.5, 3.0) : 0.1;
        window10s = shieldSources > 0 ? clamp(1.8 + shieldSources * 1.2, 0.8, 6.0) : 0.3;
        comboTriggers = window3s;
        break;
      }
      case "dash_blink": {
        perCastTriggers = kit.dashBlinkCount > 0 ? 1.0 : 0.0;
        window3s = kit.dashBlinkCount > 0 ? clamp(kit.dashBlinkCount * 0.9, 0.8, 3.0) : 0.0;
        window10s = kit.dashBlinkCount > 0 ? clamp(kit.dashBlinkCount * 2.1, 1.2, 6.0) : 0.0;
        comboTriggers = window3s;
        break;
      }
      case "cc_apply": {
        perCastTriggers = kit.hardCcCount > 0 ? 1.0 : (kit.softCcCount > 0 ? 0.55 : 0.0);
        window3s = kit.hardCcCount > 0 ? clamp(kit.hardCcCount * 0.8, 0.6, 2.5) : kit.softCcCount * 0.5;
        window10s = kit.hardCcCount > 0 ? clamp(kit.hardCcCount * 1.6, 1.0, 4.5) : kit.softCcCount * 1.1;
        comboTriggers = window3s;
        break;
      }
      case "spin_amplification": {
        perCastTriggers = (kit.verifiedSpin || kit.wikiSpin || kit.disputedSpin) ? 1.0 : 0.0;
        window3s = perCastTriggers > 0 ? 1.2 : 0.0;
        window10s = perCastTriggers > 0 ? clamp(10 / effMinCd * 0.65, 1.5, 5.0) : 0.0;
        comboTriggers = window3s;
        break;
      }
      default: {
        // Generic spell / on-hit / passive trigger
        if (icd >= 0.75) {
          perCastTriggers = 1.0;
          const cap10 = 10 / icd;
          window3s = Math.min(casts3s * (aug.triggerFamily === "spell_trigger" ? recastMult : 1.0), 3 / icd);
          window10s = Math.min(casts10s * (aug.triggerFamily === "spell_trigger" ? recastMult : 1.0), cap10);
        } else if (aug.triggerFamily === "on_hit_or_attack") {
          perCastTriggers = hasEthereal ? 1.0 : 0.0;
          window3s = attacks3s + (hasEthereal ? casts3s * 0.6 : 0);
          window10s = attacks10s + (hasEthereal ? casts10s * 0.6 : 0);
        } else {
          perCastTriggers = 1.0;
          window3s = casts3s * 0.85;
          window10s = casts10s * 0.85;
        }
        comboTriggers = Math.min(8, window3s);
      }
    }

    return {
      effAvgCd: round1(effAvgCd),
      effMinCd: round1(effMinCd),
      effUltCd: round1(effUltCd),
      perCastTriggers: round1(perCastTriggers),
      comboTriggers: round1(comboTriggers),
      window3sTriggers: round1(window3s),
      window10sTriggers: round1(window10s),
      multiTargetFactor: round1(multiTargetFactor),
      copyMult: round1(copyMult),
      icdSec: icd
    };
  }

  // 5) Shared Dynamic Enemy Profile
  function evaluateEnemies(enemies, enemyBuilds, champ, pathName, aug) {
    const list = Array.isArray(enemies) ? enemies.filter(Boolean) : [];
    if (!list.length) {
      return { scoreDelta: 0, tankScore: 0.35, squishyScore: 0.45, burstThreat: 0.45, note: "Rakip girilmedi; dengeli 5v5 varsayıldı." };
    }
    let tankWeight = 0, squishyWeight = 0, burstThreat = 0, observedBuilds = 0;
    for (let i = 0; i < list.length; i++) {
      const ek = typeof list[i] === "string" ? list[i].toLowerCase() : String(list[i]?.key || "").toLowerCase();
      const ec = champByKey.get(ek);
      const rawBuild = Array.isArray(enemyBuilds) ? enemyBuilds[i] : (enemyBuilds && enemyBuilds[ek]) || (typeof list[i] === "object" ? list[i].build : "");
      const normBuild = normPathName(rawBuild);

      if (normBuild === "Full Tank") {
        tankWeight += 1.0;
        burstThreat += 0.25;
        observedBuilds++;
      } else if (normBuild === "Full AP" || normBuild === "Full AD" || normBuild === "Karma") {
        squishyWeight += 1.0;
        burstThreat += 0.85;
        observedBuilds++;
      } else if (normBuild === "Aşırı İyileştirme / Destek") {
        squishyWeight += 0.7;
        burstThreat += 0.25;
        observedBuilds++;
      } else if (ec) {
        // Unknown enemy build: use ARAM Şamata playstyle prior (do NOT assume Malphite/Nunu/Blitzcrank is tank!)
        const eps = getChampPlaystyles(ec.key);
        const hasAp = eps.some((p) => p.path === "Full AP");
        const hasTank = eps.some((p) => p.path === "Full Tank");
        const isTankTag = (ec.tags || []).includes("Tank");
        if (isTankTag && hasAp) {
          // Hybrid-option Şamata champs (Malphite, Blitzcrank, Nunu, Maokai, Cho...)
          tankWeight += 0.48;
          squishyWeight += 0.52;
          burstThreat += 0.60;
        } else if (isTankTag) {
          tankWeight += 0.82;
          squishyWeight += 0.18;
          burstThreat += 0.30;
        } else if ((ec.tags || []).includes("Assassin") || (ec.tags || []).includes("Mage") || (ec.tags || []).includes("Marksman")) {
          squishyWeight += 0.88;
          tankWeight += 0.12;
          burstThreat += (ec.tags || []).includes("Assassin") ? 0.90 : 0.65;
        } else {
          tankWeight += 0.40;
          squishyWeight += 0.60;
          burstThreat += 0.50;
        }
      } else {
        tankWeight += 0.35;
        squishyWeight += 0.65;
        burstThreat += 0.45;
      }
    }
    const n = list.length;
    const tankRatio = tankWeight / n;
    const squishyRatio = squishyWeight / n;
    const burstRatio = burstThreat / n;

    let delta = 0;
    const desc = String(aug.descTr || "").toLowerCase();
    const isDefensiveShield = aug.triggerFamily === "lifeline_shield" || aug.triggerFamily === "shield_event";
    const isAntiTank = !isDefensiveShield && (
      /gerçek hasar|büyü nüfuzu|zırh delme/.test(desc) ||
      /(azami|maks(?:imum)?)\s*can[^.]{0,35}hasar|hasar[^.]{0,35}(azami|maks(?:imum)?)\s*can/.test(desc)
    );
    const isAntiSquishyBurst = aug.triggerFamily === "burst_pen_stack" || aug.givenStats.includes("lethality") || /infaz|patlama/.test(desc);
    const isLifelineOrDefensive = aug.triggerFamily === "lifeline_shield" || aug.givenStats.includes("armor") || aug.givenStats.includes("mr") || aug.givenStats.includes("hp");

    if (isAntiTank) delta += (tankRatio - 0.35) * 14;
    if (isAntiSquishyBurst) delta += (squishyRatio - 0.55) * 12;
    if (isLifelineOrDefensive) {
      const isSquishySelf = pathName !== "Full Tank";
      delta += (burstRatio - 0.45) * (isSquishySelf ? 12 : 6);
    }

    const note = observedBuilds > 0
      ? `Rakip analizi (${observedBuilds} bilinen build): Tank oranı %${Math.round(tankRatio * 100)}, kırılgan %${Math.round(squishyRatio * 100)}, patlama tehdidi %${Math.round(burstRatio * 100)}.`
      : `Rakip buildleri bilinmiyor; Şamata öncelik olasılığı (Tank %${Math.round(tankRatio * 100)}, kırılgan %${Math.round(squishyRatio * 100)}).`;

    return { scoreDelta: clamp(round1(delta), -9, 10), tankRatio, squishyRatio, burstRatio, note };
  }

  // 6) Estimate Innate Permanent HP Gain (smooth, no step cliffs)
  function estimateInnateHpGrowth(champ, timeLeft) {
    if (champ.hasPermHpStack) {
      // Champions with documented permanent HP stacking (Cho'Gath R, Sion W, Swain P, etc.)
      const rAb = champ.abilities.R;
      const wAb = champ.abilities.W;
      const pAb = champ.abilities.P;
      if (rAb && rAb.isPermanentStack) return 38 * timeLeft; // Ultimate execution stacks (e.g. Feast)
      if (wAb && wAb.isPermanentStack) return 28 * timeLeft; // Minion/takedown stacks (e.g. Soul Furnace)
      if (pAb && pAb.isPermanentStack) return 22 * timeLeft; // Passive stacks (e.g. Ravenous Flock)
      return 18 * timeLeft;
    }
    return 0;
  }

  // 7) Main Shared Mechanical Contribution Evaluator (returns numeric components + mathLines)
  function computeMechanicalContribution(aug, champ, kit, stats, trig, pathName, minutes, enemyInfo, effectiveSlot, ownedSet, evidenceTier) {
    const timeLeft = clamp((22 - minutes) / 18, 0.08, 1.0);
    const mathLines = [];
    let mechScore = 0;       // Champion mechanic fit
    let triggerScore = 0;    // Trigger frequency value
    let itemScore = 0;       // Current item synergy
    let phaseScore = 0;      // Game phase timing
    let futureScore = 0;     // Future scaling potential
    let incompatPenalty = 0; // Anti-synergy / mismatch penalty
    let hasMathFormula = aug.formulaMode === "exact" || aug.formulaMode === "estimated";

    const isApPath = pathName === "Full AP";
    const isAdPath = pathName === "Full AD";
    const isTankPath = pathName === "Full Tank";
    const isHealPath = pathName === "Aşırı İyileştirme / Destek";

    // Champion AP utilization ratio (shared, derived from ability scalings + route)
    const apUseRatio = clamp(
      (isApPath ? 0.85 : isHealPath ? 0.65 : isTankPath ? 0.25 : 0.12) +
      Math.min(0.28, kit.apScalings * 0.08),
      0.08, 1.0
    );
    const adUseRatio = clamp(
      (isAdPath ? 0.88 : isTankPath ? 0.20 : 0.10) +
      Math.min(0.25, kit.adScalings * 0.07),
      0.08, 1.0
    );

    // Base rarity budget
    const baseByRarity = aug.tier === "Prismatic" ? 50 : aug.tier === "Gold" ? 44 : 38;
    let basePower = baseByRarity;

    switch (aug.triggerFamily) {
      case "hive_stack_on_hit": {
        // #3086 ARILAR!!! - hive spawns scale with hits, multi-hit, shadow/clone copies, & AP/AD
        const effDamagePerTrig = 26 + stats.level * 3.5 + stats.ap * 0.14 + stats.bonusAd * 0.22;
        const dmg10s = effDamagePerTrig * trig.window10sTriggers;
        const refEhp = 2200 + stats.level * 140;
        const dpsShare = clamp(dmg10s / refEhp, 0, 2.2);
        mechScore = clamp(6 + (kit.shadowCount * 7) + (kit.cloneCount * 5) + (kit.multiHitCount * 4) + (kit.dotCount * 3), 0, 24);
        triggerScore = clamp((trig.window10sTriggers - 6) * 0.85, -4, 22);
        itemScore = clamp((stats.ap * 0.015 + stats.bonusAd * 0.025 + (stats.attackSpeed - 0.85) * 6), -1, 10);
        futureScore = (isApPath || isAdPath) ? 5 * timeLeft : 1.5 * timeLeft;
        hasMathFormula = true;
        mathLines.push(`10 sn kovan/isabet tetiği: ${trig.window10sTriggers} (gölge/klon çarpanı: ×${trig.copyMult})`);
        mathLines.push(`Tahmini 10 sn arı hasarı: ~${Math.round(dmg10s)} (rakip EHP'nin %${Math.round(dpsShare * 100)}'i)`);
        break;
      }

      case "spell_crit_all": {
        // #1048 Mücevherli Eldiven - ALL abilities can crit
        const spellDmgShare = clamp(
          (isApPath ? 0.84 : isTankPath ? 0.62 : isHealPath ? 0.55 : 0.42) +
          (kit.apScalings >= 3 ? 0.08 : 0) -
          (kit.onHitCount >= 2 && isAdPath ? 0.18 : 0),
          0.22, 0.96
        );
        const effSpellCrit = clamp(stats.critChance + 0.25 + 0.045 * (stats.ap / 100), 0.25, 1.0);
        const expectedDmgMult = spellDmgShare * effSpellCrit * 0.45; // +45% base crit bonus damage
        mechScore = clamp(expectedDmgMult * 72, 2, 26);
        triggerScore = clamp((trig.window3sTriggers - 1.5) * 2.4, -2, 12);
        itemScore = clamp((stats.ap * 0.026 + stats.critChance * 18), 0, 16);
        futureScore = isApPath ? 8.5 * timeLeft : isAdPath ? 2.5 * timeLeft : 1.5 * timeLeft;
        hasMathFormula = true;
        mathLines.push(`Yetenek hasar payı: %${Math.round(spellDmgShare * 100)} | Büyü kritik şansı: %${Math.round(effSpellCrit * 100)}`);
        mathLines.push(`Beklenen toplam hasar artışı: +%${round1(expectedDmgMult * 100)} (taban kritik +%45)`);
        if (!isApPath && stats.ap < 60 && stats.critChance < 0.25) {
          incompatPenalty -= 6;
          mathLines.push(`Düşük YG (${Math.round(stats.ap)}) ve düşük kritik (%${Math.round(stats.critChance * 100)}) nedeniyle büyü kritik verimi sınırlı.`);
        }
        break;
      }

      case "spell_crit_bound": {
        // #3123 Mücevherli Bileklik - single bound ability crits
        const slot = effectiveSlot || "R";
        const slotAb = champ.abilities[slot];
        const isHighImpactUlt = slot === "R" && slotAb && (slotAb.isMultiHit || slotAb.isAoE || slotAb.isChannel);
        const slotShare = slot === "R" ? (isHighImpactUlt ? 0.34 : 0.22) : (slotAb?.isMultiHit ? 0.26 : 0.18);
        const effCrit = clamp(stats.critChance + 0.20, 0.20, 1.0);
        const expectedGain = slotShare * effCrit * 0.55;
        mechScore = clamp(expectedGain * 95 + (slot === "R" && isHighImpactUlt ? 7 : 0), 2, 24);
        triggerScore = clamp(trig.window10sTriggers * 2.1, 0, 12);
        itemScore = clamp(stats.critChance * 20 + stats.ap * 0.012 + stats.bonusAd * 0.018, 0, 14);
        futureScore = (isAdPath || isApPath) ? 5.5 * timeLeft : 1.0 * timeLeft;
        hasMathFormula = true;
        mathLines.push(`Bağlı yetenek (${slot}): tahmini hasar payı %${Math.round(slotShare * 100)}, kritik şansı %${Math.round(effCrit * 100)}`);
        mathLines.push(`Beklenen toplam hasar artışı: +%${round1(expectedGain * 100)}`);
        break;
      }

      case "on_attack_ap": {
        // #1129 Efsunlu Saldırılar (Marksmage) - ON-ATTACK 75% AP! NOT triggered by #1029!
        const perAttackDmg = Math.max(0, stats.ap) * 0.75;
        const dmg3s = perAttackDmg * trig.window3sTriggers;
        const dmg10s = perAttackDmg * trig.window10sTriggers;
        const refEhp = 2300 + stats.level * 130;
        const burstRatio = clamp(dmg3s / refEhp, 0, 1.5);
        mechScore = clamp(
          (isApPath ? 7 : -2) +
          (kit.empoweredCount * 5) +
          (kit.onAttackCount * 4) +
          (kit.dashBlinkCount > 0 && champ.isMelee ? 4 : 0) +
          (kit.shadowCount > 0 ? 0 : 0),
          -4, 22
        );
        triggerScore = clamp((trig.window3sTriggers - 2.0) * 2.6 + burstRatio * 10, -3, 18);
        itemScore = clamp(stats.ap * 0.032 + (stats.attackSpeed - 0.8) * 7, -2, 16);
        futureScore = isApPath ? 8.0 * timeLeft : 0;
        if (!isApPath && stats.ap < 50) {
          incompatPenalty -= 16;
          mathLines.push(`UYARI: YG=${Math.round(stats.ap)} çok düşük; %75 YG isabet hasarı neredeyse sıfır.`);
        }
        hasMathFormula = true;
        mathLines.push(`Saldırı başı +%75 YG: +${Math.round(perAttackDmg)} hasar | 3 sn kombo: ~${Math.round(dmg3s)} | 10 sn: ~${Math.round(dmg10s)}`);
        if (ownedSet.has(1029)) {
          mathLines.push(`UYARI: #1029 Olağandışı Silah bu kartı TETİKLEMEZ (on-attack ≠ on-hit).`);
        }
        break;
      }

      case "on_hit_cd_refund": {
        // #1058 Mistik Yumruk - flat 1.25s basic ability CD refund on-hit
        const refundPerSec = (trig.window10sTriggers / 10) * 1.25;
        const effAvgCd = trig.effAvgCd;
        // Rotational cast gain: how much faster basic abilities come back
        const effectiveCycleRatio = clamp(refundPerSec / Math.max(1.2, effAvgCd * 0.45), 0, 1.35);
        const lowCdLoopBonus = kit.recastCount > 0 ? 6 : 0;
        const meleeTempoBonus = (champ.isMelee && effAvgCd <= 6.5) ? 5 : 0;
        mechScore = clamp(effectiveCycleRatio * 13 + lowCdLoopBonus + meleeTempoBonus + (kit.onHitCount * 3), 0, 25);
        triggerScore = clamp((trig.window10sTriggers - 6) * 0.9, -3, 18);
        itemScore = clamp((stats.attackSpeed - 0.8) * 12 + stats.onHitItemCount * 4.5 + (ownedSet.has(1029) ? 9 : 0), -2, 16);
        futureScore = (kit.recastCount > 0 || !isTankPath) ? 5 * timeLeft : 2.5 * timeLeft;
        hasMathFormula = true;
        mathLines.push(`10 sn on-hit: ${trig.window10sTriggers} -> saniyede ~${round1(refundPerSec)} sn düz CD iadesi`);
        mathLines.push(`Ort. temel bekleme (${effAvgCd} sn) için döngü hızlanması: ~+%${Math.round(effectiveCycleRatio * 100)}`);
        break;
      }

      case "ability_applies_on_hit": {
        // #1029 Olağandışı Silah - abilities apply on-hit (1s ICD per target)
        const hasPartner = ownedSet.has(1058) || ownedSet.has(3086) || stats.onHitItemCount > 0;
        mechScore = clamp(8 + (kit.recastCount * 4) + (kit.aoeCount * 2.5) + (kit.shadowCount * 3.5), 2, 22);
        triggerScore = clamp((trig.window10sTriggers - 3.0) * 1.4, -2, 15);
        itemScore = clamp(stats.onHitItemCount * 5.5 + (hasPartner ? 5 : 0), 0, 16);
        futureScore = 5.5 * timeLeft;
        hasMathFormula = true;
        mathLines.push(`Hedef başı 1 sn ICD altında 10 sn tetik: ${trig.window10sTriggers} (çoklu hedef ×${trig.multiTargetFactor})`);
        if (ownedSet.has(1129)) {
          mathLines.push(`ENGEL: #1129 Efsunlu Saldırılar 'on-attack' olduğundan bu karttan faydalanmaz.`);
        }
        break;
      }

      case "heal_to_damage": {
        // #1015 Ölüm Döngüsü - 70% of healing & regen dealt as damage
        const baseHealCast = 90 + stats.level * 12;
        const perCastHeal = (kit.selfHealCount > 0 ? baseHealCast + stats.ap * 0.55 + stats.bonusHp * 0.12 : 0) +
          (kit.minionHeal ? 75 + stats.ap * 0.35 : 0);
        const passiveRegen10s = (champ.abilities.P?.healType !== "none" ? 65 + stats.maxHp * 0.08 : 0) +
          (champ.abilities.R?.healType !== "none" && champ.abilities.R?.isChannel === false && isTankPath ? stats.maxHp * 0.22 : 0);
        const healVol10s = (perCastHeal * Math.min(4.2, trig.window10sTriggers * 0.55) + passiveRegen10s) * (1 + stats.healShieldPower);
        const dmg10s = healVol10s * 0.70;
        const hasAnyHeal = kit.selfHealCount > 0 || kit.allyHealCount > 0;
        if (!hasAnyHeal) {
          mechScore = -10;
          incompatPenalty -= 12;
          mathLines.push(`Doğal iyileştirme yeteneği yok; yalnız eşya/eklenti can çalmasıyla sınırlı.`);
        } else {
          const refEhp = 2300 + stats.level * 130;
          mechScore = clamp((dmg10s / refEhp) * 32 + (kit.minionHeal ? 4.5 : 0) + (isHealPath ? 5 : 0), 4, 26);
          triggerScore = clamp(trig.window10sTriggers * 1.4, 0, 12);
          itemScore = clamp(stats.ap * 0.014 + stats.bonusHp * 0.008 + stats.healShieldPower * 22, 0, 14);
          futureScore = (isApPath && kit.selfHealCount > 0 || isTankPath && kit.selfHealCount >= 2 || isHealPath) ? 6.5 * timeLeft : 2.5 * timeLeft;
          mathLines.push(`Tahmini 10 sn iyileşme hacmi: ~${Math.round(healVol10s)} -> Ölüm Döngüsü hasarı (%70): ~${Math.round(dmg10s)}`);
        }
        hasMathFormula = true;
        break;
      }

      case "hp_to_ap_conversion": {
        // #3094 Zombeyin - 30 + 0.04 * bonusHp AP (PURELY CONTINUOUS — NO 249/250 CLIFF!)
        const currentApGain = 30 + stats.bonusHp * 0.04;
        const innateFutureHp = estimateInnateHpGrowth(champ, timeLeft);
        const futureHpTotal = innateFutureHp + stats.routeExpectedHpGain * (0.45 + 0.55 * timeLeft);
        const futureApGain = futureHpTotal * 0.04;
        const totalExpectedAp = currentApGain + futureApGain;

        const currentVal = currentApGain * apUseRatio;
        const futureVal = futureApGain * apUseRatio;

        // Smooth linear-concave curve (no step thresholds anywhere!)
        mechScore = clamp(currentVal * 0.145, -2, 22);
        itemScore = clamp((stats.bonusHp * 0.04) * apUseRatio * 0.12, 0, 14);
        futureScore = clamp(futureVal * 0.15 + (champ.hasPermHpStack ? 4.5 * apUseRatio * timeLeft : 0), 0, 16);
        phaseScore = (champ.hasPermHpStack && timeLeft > 0.5) ? 3.5 * timeLeft : 0;
        triggerScore = 0;

        if (!isApPath && kit.apScalings <= 1 && !champ.hasPermHpStack) {
          incompatPenalty -= 8;
          mathLines.push(`Düşük YG kullanım oranı (%${Math.round(apUseRatio * 100)}): kazanılan YG verimli tüketilemiyor.`);
        }
        hasMathFormula = true;
        mathLines.push(`Mevcut ilave can: ${Math.round(stats.bonusHp)} -> +${round1(currentApGain)} YG (30 + 0,04 × bonusHP, kesintisiz)`);
        mathLines.push(`Gelecek can potansiyeli: +${Math.round(futureHpTotal)} (doğal istif: +${Math.round(innateFutureHp)}) -> +${round1(futureApGain)} YG`);
        mathLines.push(`Şampiyon YG kullanım katsayısı: %${Math.round(apUseRatio * 100)} (toplam beklenen ~${round1(totalExpectedAp)} YG)`);
        break;
      }

      case "ap_to_haste_conversion": {
        // #1030 Evreka! - 30% of AP -> Ability Haste
        const deltaHaste = Math.max(0, stats.ap) * 0.30;
        const oldRate = 1 + stats.abilityHaste / 100;
        const newRate = 1 + (stats.abilityHaste + deltaHaste) / 100;
        const castRateGain = (newRate / oldRate) - 1;
        const futureHaste = stats.routeExpectedApGain * 0.30 * timeLeft;

        mechScore = clamp(castRateGain * 34 + (isApPath ? 5 : -3), -5, 22);
        itemScore = clamp(deltaHaste * 0.095, 0, 15);
        futureScore = clamp(futureHaste * 0.075, 0, 10);
        if (ownedSet.has(1098)) {
          mathLines.push(`Aktif zincir: kazanılan +${Math.round(deltaHaste)} Yetenek Hızı #1098 Süratle ile Hareket Hızına dönüşür.`);
        }
        if (!isApPath && stats.ap < 60) {
          incompatPenalty -= 12;
          mathLines.push(`Düşük YG (${Math.round(stats.ap)}) -> yalnız +${round1(deltaHaste)} Yetenek Hızı.`);
        }
        hasMathFormula = true;
        mathLines.push(`+%30 YG dönüşümü: +${round1(deltaHaste)} Yetenek Hızı -> gerçek rotasyon artışı +%${round1(castRateGain * 100)}`);
        break;
      }

      case "haste_to_ms_conversion": {
        // #1098 Süratle - 70% of Ability Haste -> Move Speed
        const flatMs = Math.max(0, stats.abilityHaste) * 0.70;
        // Soft MS cap diminishing returns in LoL (>415 => 80%, >490 => 50%)
        const rawTotalMs = stats.moveSpeedFlat + flatMs;
        let effGainMs = flatMs;
        if (rawTotalMs > 490) effGainMs = flatMs * 0.62;
        else if (rawTotalMs > 415) effGainMs = flatMs * 0.80;

        mechScore = clamp(effGainMs * 0.19 + (champ.isMelee ? 3.5 : 1.5), 0, 22);
        itemScore = clamp(stats.abilityHaste * 0.08, 0, 14);
        futureScore = (ownedSet.has(1030) || isApPath) ? 4.5 * timeLeft : 2.0 * timeLeft;
        hasMathFormula = true;
        mathLines.push(`Mevcut Yetenek Hızı: ${Math.round(stats.abilityHaste)} -> +${round1(flatMs)} düz HH (yumuşak tavan sonrası ~+${round1(effGainMs)} efektif HH)`);
        break;
      }

      case "item_mana_to_ap": {
        // #3059 Mana Yoksa Problem Yok - 10 Item Mana -> 1 AP
        if (!champ.usesMana) {
          mechScore = -16;
          itemScore = 0;
          futureScore = 0;
          incompatPenalty -= 24;
          hasMathFormula = true;
          mathLines.push(`UYUMSUZ: ${champ.name} manasız şampiyon; eşya manasından YG dönüşümü = 0.`);
        } else {
          const curAp = stats.itemMana * 0.10;
          const futMana = stats.routeExpectedManaItemGain * (0.4 + 0.6 * timeLeft);
          const futAp = futMana * 0.10;
          if (stats.itemMana <= 0 && !isApPath) {
            mechScore = -10;
            incompatPenalty -= 16;
            mathLines.push(`0 eşya manası ve ${pathName} yolu -> dönüşüm katkısı ~0 YG.`);
          } else {
            mechScore = clamp((curAp * 0.17) + (isApPath ? 3.5 : -2), -4, 22);
            itemScore = clamp(curAp * 0.14, 0, 16);
            futureScore = clamp(futAp * 0.13 * apUseRatio, 0, 11);
            mathLines.push(`Eşya manası: ${Math.round(stats.itemMana)} -> +${round1(curAp)} YG (10:1 dönüşüm)`);
            mathLines.push(`Gelecek beklenen eşya manası: +${Math.round(futMana)} -> +${round1(futAp)} YG`);
          }
          hasMathFormula = true;
        }
        break;
      }

      case "lifeline_shield": {
        // #1333 Kaçış Planı - 65% max HP shield + 150% MS below 35% HP
        const shieldVal = stats.maxHp * 0.65;
        const burstFactor = enemyInfo.burstRatio || 0.45;
        // High raw shield on tanks, high survival leverage on squishy carries vs dive/burst
        const carrySurvivalLeverage = isTankPath ? 0.52 : 1.05;
        mechScore = clamp((shieldVal / 260) * carrySurvivalLeverage + burstFactor * 7.5, 4, 20);
        itemScore = clamp((stats.bonusHp / 350) * 2.4, 0, 9);
        phaseScore = minutes >= 12 ? 3.0 : 1.2;
        hasMathFormula = true;
        mathLines.push(`Can <%35 kalkanı: ~${Math.round(shieldVal)} (%65 maks can) + %150 Hareket Hızı`);
        mathLines.push(`Rakip patlama tehdidi (%${Math.round(burstFactor * 100)}) nedeniyle hayatta kalma çarpanı: ×${round1(carrySurvivalLeverage)}`);
        break;
      }

      case "burst_pen_stack": {
        // #2083 Diş Perisi - burst damage grants permanent lethality & magic pen
        const burstPot = levelLabelScore(resolvePlaystyle(champ.key, pathName).burst);
        const penUse = (isApPath || isAdPath) ? 1.0 : 0.22;
        const timeFactor = clamp((22 - minutes) / 18, 0.12, 1.0);
        mechScore = clamp(burstPot * penUse * 16 - (isTankPath ? 8 : 0), -8, 18);
        phaseScore = clamp((timeFactor - 0.45) * 18, -8, 10);
        futureScore = clamp(burstPot * penUse * timeFactor * 14, 0, 14);
        if (isTankPath) {
          incompatPenalty -= 12;
          mathLines.push(`Full Tank yolunda zırh deşme / büyü nüfuzu istifi düşük değer üretir.`);
        }
        hasMathFormula = true;
        mathLines.push(`Patlama potansiyeli: %${Math.round(burstPot * 100)} | Kalan süre çarpanı: ×${round1(timeFactor)} (dk ${minutes})`);
        break;
      }

      case "spin_amplification": {
        // #1214 Dön Kazan (driven by resolved evidence + kit cooldown cycle, zero champion hardcoding)
        const isCoreVerified = evidenceTier === "oyun_ici_dogrulanmis" || kit.verifiedSpin;
        const isWikiVerified = evidenceTier === "kaynakla_dogrulanmis" || kit.wikiSpin;
        const isDisputed = evidenceTier === "belirsiz" || kit.disputedSpin;
        if (isCoreVerified || isWikiVerified) {
          const effSpin10s = trig.window10sTriggers > 0 ? trig.window10sTriggers : clamp(10 / trig.effMinCd * 0.65, 1.5, 4.5);
          mechScore = isCoreVerified ? 21 : 17;
          triggerScore = clamp(effSpin10s * 2.2, 4, 14);
          futureScore = 4.5 * timeLeft;
          mathLines.push(`Dönüş yeteneği (${isCoreVerified ? "çekirdek doğrulanmış" : "Wiki/AramHex adayı"}) -> 10 sn döngü: ${round1(effSpin10s)}`);
        } else if (isDisputed) {
          mechScore = 9;
          triggerScore = 4;
          mathLines.push(`Tartışmalı dönüş etkileşimi; merkez puan korundu, güven aralığı genişletildi.`);
        } else {
          mechScore = -14;
          incompatPenalty -= 18;
          mathLines.push(`Bu şampiyonda bilinen dönüş yeteneği bulunmuyor.`);
        }
        hasMathFormula = true;
        break;
      }

      case "ultimate_reset_or_haste": {
        // #3055 Nihai Uyanış / #1349 Ulti Devrimi / #1088 Üstün Dâhi
        const rawUltImpact = kit.ult ? clamp(
          (kit.ult.isAoE ? 0.35 : 0.15) +
          (kit.ult.ccType === "hard_cc" ? 0.35 : 0.10) +
          (kit.ult.cooldowns[0] >= 80 ? 0.25 : 0.08),
          0.25, 1.0
        ) : 0.4;
        const ammoDiscount = kit.isAmmoUlt ? 0.58 : 1.0; // Single charge reset << full teamfight ult reset
        const ultValue = rawUltImpact * ammoDiscount;
        mechScore = clamp(ultValue * 24 + (aug.id === 3055 ? kit.basic.length * 1.1 : 0), 3, 24);
        triggerScore = clamp(kit.isAmmoUlt ? 2.5 : (trig.effUltCd / 12), 1, 12);
        itemScore = clamp(stats.abilityHaste * 0.025, 0, 5);
        hasMathFormula = true;
        if (kit.isAmmoUlt) {
          mathLines.push(`Şarj/cephane tabanlı ulti: tek sıfırlama tüm savaş ultisi yerine 1 şarj değeri üretir (×${ammoDiscount}).`);
        } else {
          mathLines.push(`Ulti etki skoru: %${Math.round(rawUltImpact * 100)} | Efektif ulti CD: ${trig.effUltCd} sn`);
        }
        break;
      }

      case "bound_haste_to_dmg_lock": {
        // #3060 Tek Kişilik Dev Kadro: +75% dmg per 100 Ability Haste, disables haste on bound slot
        const slot = effectiveSlot || "Q";
        const slotAb = champ.abilities[slot];
        const baseSlotCd = slotAb ? Math.max(1, getAbilityBaseCd(slotAb, stats.level)) : 8;
        const expectedTotalHaste = stats.abilityHaste + (isApPath ? stats.emptySlots * 14 : isAdPath ? stats.emptySlots * 10 : stats.emptySlots * 12);
        const dmgGainPct = 0.75 * (stats.abilityHaste / 100);
        const futDmgGainPct = 0.75 * (expectedTotalHaste / 100);
        // Spam/utility abilities suffer heavily from losing AH; high-impact long-CD nuke/poke abilities benefit
        const cdLockCost = baseSlotCd <= 4.5 ? 10.5 : (baseSlotCd <= 7 ? 5.5 : 1.5);
        mechScore = clamp(12 + dmgGainPct * 24 - cdLockCost, -8, 26);
        itemScore = clamp(stats.abilityHaste * 0.14, 0, 16);
        futureScore = clamp((futDmgGainPct - dmgGainPct) * 14 * timeLeft, 0, 10);
        hasMathFormula = true;
        mathLines.push(`Bağlı yetenek ${slot} (taban CD ${round1(baseSlotCd)} sn): mevcut ${Math.round(stats.abilityHaste)} YH -> +%${Math.round(dmgGainPct * 100)} hasar (YH kilidi cezası: -${cdLockCost})`);
        break;
      }

      case "slot_haste": {
        // #1103 Q, #1150 W, #1151 E (+100 YH), #1019 Dash (+175 YH), #1068 General (+60 YH)
        const targetSlot = aug.id === 1103 ? "Q" : aug.id === 1150 ? "W" : aug.id === 1151 ? "E" : null;
        const hasteBonus = Number(aug.coeffs?.flatHaste || (aug.id === 1019 ? 175 : aug.id === 1068 ? 60 : 100));
        if (aug.id === 1019) {
          if (kit.dashBlinkCount === 0) {
            mechScore = -14;
            incompatPenalty -= 16;
            mathLines.push(`Doğal atılma/ışınlanma yeteneği yok; 175 YH boşa gider.`);
          } else {
            const oldR = 1 + stats.abilityHaste / 100;
            const newR = 1 + (stats.abilityHaste + hasteBonus) / 100;
            const castGain = (newR / oldR) - 1;
            mechScore = clamp(8 + kit.dashBlinkCount * 7 + castGain * 14, 8, 26);
            triggerScore = clamp(kit.dashBlinkCount * 5.0, 4, 14);
            mathLines.push(`${kit.dashBlinkCount} hareket yeteneği için +${hasteBonus} YH -> +%${Math.round(castGain * 100)} kullanım sıklığı.`);
          }
        } else if (targetSlot) {
          const ab = champ.abilities[targetSlot];
          const cd = ab ? Math.max(1, getAbilityBaseCd(ab, stats.level)) : 8;
          const oldR = 1 + stats.abilityHaste / 100;
          const newR = 1 + (stats.abilityHaste + hasteBonus) / 100;
          const castGain = (newR / oldR) - 1;
          const impact = (ab?.isAoE ? 1.2 : 1.0) * (ab?.ccType === "hard_cc" ? 1.25 : 1.0) * (ab?.isMultiHit ? 1.18 : 1.0);
          mechScore = clamp(6 + castGain * 22 * impact + (cd >= 8 ? 4 : 1), 4, 25);
          triggerScore = clamp(castGain * 16, 2, 12);
          mathLines.push(`${targetSlot} (${ab?.nameTr || targetSlot}, taban CD ${round1(cd)} sn): +${hasteBonus} YH -> +%${Math.round(castGain * 100)} kullanım sıklığı.`);
        } else {
          const oldR = 1 + stats.abilityHaste / 100;
          const newR = 1 + (stats.abilityHaste + hasteBonus) / 100;
          const castGain = (newR / oldR) - 1;
          mechScore = clamp(6 + castGain * 28, 4, 22);
          triggerScore = clamp(castGain * 14, 2, 10);
          mathLines.push(`Genel +${hasteBonus} YH -> tüm yeteneklerde +%${Math.round(castGain * 100)} rotasyon artışı.`);
        }
        hasMathFormula = true;
        break;
      }

      case "seal_ult_buff_basics": {
        // #1004 Temeli Sağlam: seals R, +35% basic ability dmg/heal/shield + 70 AH
        const rImpact = kit.ult ? ((kit.ult.isAoE ? 0.3 : 0.15) + (kit.ult.ccType === "hard_cc" ? 0.35 : 0.05)) : 0.3;
        const basicStrength = clamp(0.45 + kit.aoeCount * 0.12 + kit.selfHealCount * 0.15 + kit.allyHealCount * 0.2 + (kit.recastCount > 0 ? 0.2 : 0), 0.3, 1.2);
        mechScore = clamp((basicStrength * 22) - (rImpact * 18) + 8, -4, 26);
        triggerScore = clamp((70 / (100 + stats.abilityHaste)) * 18, 3, 12);
        mathLines.push(`Ulti mühürleme kaybı: -${Math.round(rImpact * 100)}% | Temel yetenek güçlenme (+%35) + 70 YH değeri.`);
        hasMathFormula = true;
        break;
      }

      case "dot_and_item_crit": {
        // #1092 Zafiyet: items & DoT effects can crit (+25% crit)
        const dotWeight = kit.dotCount * 7.5 + kit.summonCount * 3.5;
        const effCrit = clamp(stats.critChance + 0.25, 0.25, 1.0);
        mechScore = clamp(4 + dotWeight + effCrit * 10, 2, 24);
        itemScore = clamp(stats.critChance * 18 + (stats.onHitItemCount * 3.5), 0, 14);
        futureScore = (kit.dotCount > 0 || isAdPath || isApPath) ? 5 * timeLeft : 1.5 * timeLeft;
        mathLines.push(`DoT yetenek sayısı: ${kit.dotCount} | Efektif kritik şansı: %${Math.round(effCrit * 100)}`);
        hasMathFormula = true;
        break;
      }

      case "resist_shred_stack": {
        // #1028 Erozyon: shreds enemy armor & MR up to 30%
        const shredRate = clamp(trig.window10sTriggers * 0.9, 2, 20);
        mechScore = clamp(6 + shredRate * 0.75 + (kit.multiHitCount * 2.5) + (kit.dotCount * 3.0) + (kit.aoeCount * 1.5), 4, 22);
        triggerScore = clamp((trig.window10sTriggers - 4) * 0.85, 0, 10);
        mathLines.push(`10 sn isabet: ${trig.window10sTriggers} -> tahmini %${Math.round(shredRate * 1.5)} zırh/BD eksiltme (tavan %30).`);
        hasMathFormula = true;
        break;
      }

      case "long_range_poke": {
        // #2103 Keskin Nişancı Tohumu / #1113 Yetenekli Keskin Nişancı (600+ range!)
        const longRangeCount = kit.basic.filter((a) => (a.rawRange || 0) >= 700).length;
        const medRangeCount = kit.basic.filter((a) => (a.rawRange || 0) >= 550 && (a.rawRange || 0) < 700).length;
        if (longRangeCount === 0 && medRangeCount === 0 && champ.isMelee) {
          mechScore = -10;
          incompatPenalty -= 10;
          mathLines.push(`Uzaktan (600+ menzil) temel yetenek yok; tetikleme oranı çok düşük.`);
        } else {
          mechScore = clamp(longRangeCount * 9.5 + medRangeCount * 3.5 + (isApPath ? 5 : 2), 0, 24);
          triggerScore = clamp(longRangeCount * 4.0 + medRangeCount * 1.5, 0, 12);
          mathLines.push(`700+ menzil yetenek: ${longRangeCount}, 550–699 menzil: ${medRangeCount}.`);
        }
        hasMathFormula = true;
        break;
      }

      case "snowball_engage": {
        // #1392 Aziz Kartopu / #2088 Kartopu Savaşı (grants its own engage — NO dash prerequisite!)
        const wantsEngage = champ.isMelee || isTankPath || kit.hardCcCount >= 1;
        mechScore = wantsEngage ? clamp(12 + (champ.isMelee ? 6 : 0) + (kit.hardCcCount * 3), 8, 25) : 3;
        triggerScore = wantsEngage ? 6 : 2;
        mathLines.push(`Kartopu kendi girişini sağlar; yakın dövüş/KK uyumu: ${wantsEngage ? "yüksek" : "sınırlı"}.`);
        hasMathFormula = true;
        break;
      }

      case "ms_diff_damage": {
        // #1026 Gözünü Kırpma: +1% bonus dmg per 10 MS above target (own MS/slows matter, no dash req!)
        const msAdvantage = Math.max(0, stats.moveSpeedFlat - 340);
        const bonusDmgPct = Math.round(msAdvantage / 10) + (kit.softCcCount * 3) + (kit.dashBlinkCount * 2);
        mechScore = clamp(6 + bonusDmgPct * 1.15, 4, 22);
        itemScore = clamp(msAdvantage * 0.09, 0, 10);
        mathLines.push(`Tahmini hareket hızı avantajı (+${Math.round(msAdvantage)} HH) ve yavaşlatmalarla ~+%${bonusDmgPct} ilave hasar.`);
        hasMathFormula = true;
        break;
      }

      case "summon_amp": {
        // #1104 Seçkin Kuvvetler: +40% summon/clone size, HP & damage
        const sumCount = kit.summonCount + kit.cloneCount;
        if (sumCount === 0) {
          mechScore = -16;
          incompatPenalty -= 20;
          mathLines.push(`Bu şampiyonda çağrılan birim veya klon bulunmuyor.`);
        } else {
          mechScore = clamp(14 + sumCount * 7.5, 14, 26);
          futureScore = 5 * timeLeft;
          mathLines.push(`${sumCount} çağrılan birim/klon +%40 can, boyut ve hasar kazanır.`);
        }
        hasMathFormula = true;
        break;
      }

      case "perm_stack_amp": {
        // #1204 Zahmetsiz Yük: +100% permanent ability stacks
        if (!champ.stackTypes || champ.stackTypes.length === 0) {
          mechScore = -14;
          incompatPenalty -= 18;
          mathLines.push(`Bu şampiyonda kalıcı yük biriktiren doğal yetenek tespit edilmedi.`);
        } else {
          mechScore = clamp(16 + champ.stackTypes.length * 4, 16, 25);
          futureScore = clamp(12 * timeLeft, 2, 12);
          mathLines.push(`Kalıcı yük türleri (${champ.stackTypes.join(", ")}) iki kat hızlanır.`);
        }
        hasMathFormula = true;
        break;
      }

      case "attack_range_amp": {
        // #1170 (+75/+50), #1071 (+150/+100), #1115 (+250/+150) Attack Range
        const rawRangeBonus = Number(aug.coeffs?.flatAttackRange || (aug.id === 1115 ? 250 : aug.id === 1071 ? 150 : 75));
        const effBonus = champ.isMelee ? rawRangeBonus : Math.round(rawRangeBonus * 0.65);
        const aaValue = isAdPath ? 1.0 : (kit.onHitCount > 0 || kit.empoweredCount > 0 ? 0.85 : 0.35);
        mechScore = clamp((effBonus / 12) * aaValue + (champ.isMelee && isAdPath ? 4 : 0), 1, 24);
        itemScore = clamp((stats.attackSpeed - 0.7) * 6 * aaValue, 0, 8);
        mathLines.push(`Saldırı menzili +${effBonus} birim (saldırı değeri katsayısı: ×${round1(aaValue)}).`);
        hasMathFormula = true;
        break;
      }

      case "item_haste_or_quest": {
        // #1002 Apex Inventor (+100 Item Haste), #1152 Heartsteel x3, #1156 Wooglet, etc.
        if (aug.id === 1002) {
          const itemCdCount = stats.validItems.length;
          mechScore = clamp(10 + itemCdCount * 3.0 + (isTankPath ? 4 : 1), 6, 24);
          mathLines.push(`100 Eşya Hızı (~%50 eşya BS azalması); aktif/pasif eşya sayısı: ${itemCdCount}.`);
        } else if (aug.id === 1152) {
          mechScore = isTankPath ? 18 : 2;
          futureScore = isTankPath ? 8 * timeLeft : 0;
          mathLines.push(`Çelikyürek yüklerini 3× yapar; Full Tank yolunda yüksek ölçeklenme.`);
        } else if (aug.id === 1156) {
          mechScore = isApPath ? 19 : -4;
          futureScore = isApPath ? 8 * timeLeft : 0;
          mathLines.push(`Wooglet görevi: Rabadon + Zhonya tamamlandığında dev YG sıçraması.`);
        } else {
          mechScore = 8;
          mathLines.push(`Eşya tabanlı geliştirme / görev eklentisi (${aug.nameTr}).`);
        }
        hasMathFormula = true;
        break;
      }

      case "hp_sacrifice_or_tank_bulk": {
        // #1013 Semavi Beden (+1500 HP, -10% dmg), #1041 Izbandut (+35% HP, +15% adaptive), #1020
        if (aug.id === 1013) {
          mechScore = isTankPath ? 21 : (isHealPath ? 10 : -8);
          if (!isTankPath && !isHealPath) incompatPenalty -= 10;
          mathLines.push(`+1500 Can, -%10 hasar: Full Tank için çok güçlü, taşıyıcı yollarda hasar kaybı.`);
        } else if (aug.id === 1041) {
          mechScore = clamp(11 + (isTankPath ? 11 : 4) + (stats.bonusHp * 0.004), 8, 25);
          itemScore = clamp((stats.bonusHp * 0.35) / 140, 0, 12);
          mathLines.push(`+%35 Can (+~${Math.round(stats.maxHp * 0.35)} can) ve +%15 Değişken Kuvvet.`);
        } else {
          mechScore = isTankPath ? 15 : 6;
          mathLines.push(`Can/hayatta kalma eklentisi (${aug.nameTr}).`);
        }
        hasMathFormula = true;
        break;
      }

      case "hp_to_lethality": {
        // #3063 Boğulmuşun Nefesi: 100 bonus HP -> 5 Lethality
        const lethFromHp = stats.bonusHp * 0.05;
        const adLethUse = isAdPath ? 1.0 : (isTankPath ? 0.35 : 0.12);
        mechScore = clamp(6 + lethFromHp * 0.45 * adLethUse + (isAdPath ? 4 : -4), -4, 22);
        itemScore = clamp(lethFromHp * 0.28 * adLethUse, 0, 12);
        mathLines.push(`İlave can ${Math.round(stats.bonusHp)} -> +${round1(lethFromHp)} Zırh Deşme (kullanım oranı: ×${adLethUse}).`);
        hasMathFormula = true;
        break;
      }

      case "summoner_engage": {
        // #3079 Ölüm Dansı: replaces summoner with 5s undying blink + heal on takedown
        const diveFit = (champ.isMelee || kit.dashBlinkCount > 0 || isAdPath || isApPath) ? 1 : 0;
        mechScore = diveFit ? 16 : 6;
        triggerScore = 5;
        mathLines.push(`Kendi ışınlanmasını ve 5 sn ölümsüzlük penceresini verir; skor alma potansiyeliyle ölçeklenir.`);
        hasMathFormula = true;
        break;
      }

      default: {
        // Generic shared mechanical evaluation for all remaining augments
        const wants = aug.wants || [];
        const given = aug.givenStats || [];
        let fit = 0;

        if (given.includes("ap") && isApPath) fit += 6.5;
        if (given.includes("ap") && isAdPath && !given.includes("ad")) fit -= 5.0;
        if ((given.includes("ad") || given.includes("lethality") || given.includes("crit")) && isAdPath) fit += 6.5;
        if ((given.includes("ad") || given.includes("lethality")) && isApPath && !given.includes("ap")) fit -= 4.5;
        if ((given.includes("hp") || given.includes("armor") || given.includes("mr")) && isTankPath) fit += 7.0;
        if (given.includes("heal_power") && (kit.selfHealCount > 0 || kit.allyHealCount > 0 || isHealPath)) fit += 7.0;
        if (given.includes("haste")) fit += clamp(5.0 - trig.effAvgCd * 0.12, 1.5, 5.5);
        if (given.includes("as") && (isAdPath || kit.onHitCount > 0 || kit.empoweredCount > 0)) fit += 4.5;
        if (given.includes("magic_pen") && isApPath) fit += 5.5;
        if (given.includes("lethality") && isAdPath) fit += 5.5;

        // Real multiplicative stat gains parsed from description
        if (aug.coeffs?.pctAdGain) {
          const adGain = stats.totalAd * aug.coeffs.pctAdGain;
          itemScore += clamp(adGain * (isAdPath ? 0.22 : 0.04), 0, 14);
          mathLines.push(`+%${Math.round(aug.coeffs.pctAdGain * 100)} SG -> ~+${Math.round(adGain)} SG.`);
        }
        if (aug.coeffs?.pctApGain) {
          const apGain = Math.max(80, stats.ap) * aug.coeffs.pctApGain;
          itemScore += clamp(apGain * (isApPath ? 0.16 : 0.03), 0, 14);
          mathLines.push(`+%${Math.round(aug.coeffs.pctApGain * 100)} YG -> ~+${Math.round(apGain)} YG.`);
        }
        if (aug.coeffs?.pctAsGain) {
          fit += (isAdPath || kit.onHitCount > 0) ? aug.coeffs.pctAsGain * 14 : aug.coeffs.pctAsGain * 3;
          mathLines.push(`+%${Math.round(aug.coeffs.pctAsGain * 100)} Saldırı Hızı.`);
        }
        if (aug.coeffs?.pctCritGain) {
          fit += isAdPath ? aug.coeffs.pctCritGain * 22 : aug.coeffs.pctCritGain * 5;
          mathLines.push(`+%${Math.round(aug.coeffs.pctCritGain * 100)} Kritik Vuruş İhtimali.`);
        }
        if (aug.coeffs?.pctPenGain) {
          fit += (isApPath || isAdPath) ? aug.coeffs.pctPenGain * 55 : 2;
          mathLines.push(`+%${Math.round(aug.coeffs.pctPenGain * 100)} Zırh Delme / Büyü Nüfuzu.`);
        }
        if (aug.coeffs?.pctHealShieldGain) {
          fit += (isHealPath || kit.selfHealCount + kit.allyHealCount + kit.selfShieldCount + kit.allyShieldCount > 0) ? aug.coeffs.pctHealShieldGain * 35 : -3;
          mathLines.push(`+%${Math.round(aug.coeffs.pctHealShieldGain * 100)} İyileştirme ve Kalkan Gücü.`);
        }

        if (aug.triggerFamily === "heal_event") {
          fit += (kit.selfHealCount + kit.allyHealCount + kit.selfShieldCount + kit.allyShieldCount) > 0 ? 7.5 : -6.5;
        } else if (aug.triggerFamily === "shield_event") {
          fit += (kit.selfShieldCount + kit.allyShieldCount) > 0 ? 7.0 : -6.0;
        } else if (aug.triggerFamily === "dash_blink") {
          fit += kit.dashBlinkCount > 0 ? 7.0 : -5.5;
        } else if (aug.triggerFamily === "cc_apply") {
          fit += kit.hardCcCount > 0 ? 7.0 : (kit.softCcCount > 0 ? 2.5 : -5.5);
        } else if (aug.triggerFamily === "crit_hit") {
          fit += (isAdPath ? 5.5 : 0) + stats.critChance * 10;
        } else if (aug.triggerFamily === "on_hit_or_attack") {
          fit += (kit.onHitCount * 3.5) + (kit.empoweredCount * 3.0) + (isAdPath ? 3.5 : 0);
        } else if (aug.triggerFamily === "bound_slot" && effectiveSlot) {
          const ab = champ.abilities[effectiveSlot];
          if (ab) {
            const cd = getAbilityBaseCd(ab, stats.level);
            fit += clamp(10 - cd * 0.45, 2.0, 9.0) + (ab.isAoE ? 2.5 : 0) + (ab.isMultiHit ? 2.0 : 0);
            mathLines.push(`Bağlı yetenek ${effectiveSlot} (${ab.nameTr}): taban CD ~${round1(cd)} sn.`);
          }
        } else if (aug.triggerFamily === "takedown_reset") {
          const ps = resolvePlaystyle(champ.key, pathName);
          fit += levelLabelScore(ps.burst) * 6.5 + kit.fullResetCount * 3.0;
        }

        if (wants.includes("aoe") && kit.aoeCount >= 2) fit += 2.5;
        if (wants.includes("dot") && kit.dotCount >= 1) fit += 2.5;
        if (wants.includes("projectile") && kit.projCount >= 2) fit += 2.0;
        if (wants.includes("low_cd") && trig.effMinCd <= 4.5) fit += 2.5;

        // Generic numeric scaling contribution when parsed from description
        if (aug.coeffs?.damageApRatio != null) {
          const apDmg = stats.ap * aug.coeffs.damageApRatio;
          itemScore += clamp(apDmg * 0.04, 0, 10);
          mathLines.push(`YG ölçeklemesi (%${Math.round(aug.coeffs.damageApRatio * 100)}): ~+${Math.round(apDmg)} hasar/tetik.`);
        }
        if (aug.coeffs?.damageBonusAdRatio != null) {
          const adDmg = stats.bonusAd * aug.coeffs.damageBonusAdRatio;
          itemScore += clamp(adDmg * 0.05, 0, 10);
          mathLines.push(`İlave SG ölçeklemesi (%${Math.round(aug.coeffs.damageBonusAdRatio * 100)}): ~+${Math.round(adDmg)} hasar/tetik.`);
        }
        if (aug.coeffs?.damageMaxHpPct != null) {
          itemScore += clamp(aug.coeffs.damageMaxHpPct * 120, 0, 8);
          mathLines.push(`Azami can oranı (%${round1(aug.coeffs.damageMaxHpPct * 100)}).`);
        }

        mechScore = clamp(fit, -12, 22);
        triggerScore = clamp((trig.window10sTriggers - 4.0) * 0.75, -3, 10);
        futureScore = clamp(levelLabelScore(resolvePlaystyle(champ.key, pathName).scaling) * 4.5 * timeLeft, 0, 6);
        if (!mathLines.length) {
          mathLines.push(`Ortak mekanik kuralı (${aug.triggerFamily}): 10 sn tahmini tetik ${trig.window10sTriggers}.`);
        }
      }
    }

    return {
      basePower: round1(basePower),
      mechScore: round1(mechScore),
      triggerScore: round1(triggerScore),
      itemScore: round1(itemScore),
      phaseScore: round1(phaseScore),
      futureScore: round1(futureScore),
      incompatPenalty: round1(incompatPenalty),
      hasMathFormula,
      mathLines
    };
  }

  // 8) Pure ARAM Şamata Build Fit & Pivot Cost
  function evaluateBuildFitAndPivot(aug, pathName, stats, minutes) {
    const given = aug.givenStats || [];
    const hasAp = given.includes("ap") || given.includes("magic_pen");
    const hasAd = given.includes("ad") || given.includes("lethality") || given.includes("crit");
    const hasTank = given.includes("hp") || given.includes("armor") || given.includes("mr");
    const hasHeal = given.includes("heal_power") || given.includes("sustain");

    let buildFit = 0;
    let pivotPenalty = 0;

    if (pathName === "Full AP") {
      if (hasAp) buildFit += 6.5;
      else if (hasAd && !hasTank) {
        buildFit -= 5.0;
        pivotPenalty = -stats.investmentDepth * 10.5;
      } else if (hasTank && aug.triggerFamily !== "hp_to_ap_conversion" && aug.triggerFamily !== "lifeline_shield") {
        buildFit -= 1.8;
      }
    } else if (pathName === "Full AD") {
      if (hasAd) buildFit += 6.5;
      else if (hasAp && !hasTank) {
        buildFit -= 5.5;
        pivotPenalty = -stats.investmentDepth * 11.0;
      } else if (hasTank && aug.triggerFamily !== "lifeline_shield") {
        buildFit -= 1.5;
      }
    } else if (pathName === "Full Tank") {
      if (hasTank) buildFit += 7.0;
      else if ((hasAp || hasAd) && aug.triggerFamily !== "heal_to_damage" && aug.triggerFamily !== "hp_to_ap_conversion") {
        buildFit -= 3.2;
        pivotPenalty = -stats.investmentDepth * 7.5;
      }
    } else if (pathName === "Aşırı İyileştirme / Destek") {
      if (hasHeal || aug.triggerFamily === "heal_to_damage" || aug.triggerFamily === "heal_event" || aug.triggerFamily === "shield_event") buildFit += 7.5;
      else if (hasAd && !hasAp) buildFit -= 4.0;
    }

    // Early game allows cheaper pivoting
    const phasePivotScale = minutes <= 5 ? 0.55 : 1.0;
    return {
      buildFit: round1(buildFit),
      pivotPenalty: round1(pivotPenalty * phasePivotScale)
    };
  }

  // 9) Deduplicated Combos & Anti-Synergies
  function evaluateCombosAndBlocks(aug, ownedSet, offeredSet, timeLeft) {
    let completedCombo = 0;
    let potentialCombo = 0;
    let blockPenalty = 0;
    const activeCombos = [];
    const potentialCombos = [];
    const antiHits = [];

    const seenClusters = new Set();
    const bonusFor = (cb) => cb.kind === "build_defining" ? 13 : cb.kind === "stat_chain" ? 10 : cb.kind === "triple_synergy" ? 11 : 7.5;
    // Strongest contribution receives full weight, independently of data row order.
    const list = [...(combosByCard.get(aug.id) || [])].sort((a, b) => bonusFor(b) - bonusFor(a) || String(a.id).localeCompare(String(b.id)));
    const remainingPicks = Math.max(0, 3 - ownedSet.size);
    for (const cb of list) {
      const cluster = [...new Set(cb.cards)].sort((a, b) => a - b).join("|");
      if (seenClusters.has(cluster)) continue;
      seenClusters.add(cluster);
      const others = [...new Set(cb.cards)].filter((id) => id !== aug.id);
      const ownedOthers = others.filter((id) => ownedSet.has(id));
      const missing = others.filter((id) => !ownedSet.has(id));
      if (ownedOthers.length === others.length && others.length > 0) {
        const bonus = round1(Math.min(18 - completedCombo, bonusFor(cb) * (completedCombo > 0 ? 0.45 : 1)));
        completedCombo = round1(completedCombo + bonus);
        activeCombos.push({ id: cb.id, label: cb.label, why: cb.why, evidence: cb.evidence, bonus: round1(bonus) });
      } else if (missing.length > 0 && missing.length <= remainingPicks && missing.every((id) => augById.has(id))) {
        // Each missing draw adds uncertainty; current offer-list size is not evidence of a future draw.
        const pot = (cb.kind === "build_defining" ? 2.4 : 1.5) * timeLeft / missing.length;
        if (potentialCombos.length < 3) {
          const bonus = round1(Math.min(4.5 - potentialCombo, pot * (potentialCombos.length === 0 ? 1 : 0.35)));
          potentialCombo = round1(potentialCombo + bonus);
          potentialCombos.push({ id: cb.id, label: cb.label, why: cb.why, missingCards: missing, bonus });
        }
      }
    }

    for (const ab of antiByCard.get(aug.id) || []) {
      const others = ab.cards.filter((id) => id !== aug.id);
      if (others.some((id) => ownedSet.has(id))) {
        blockPenalty -= 6.0;
        antiHits.push({ label: ab.label, reason: ab.reason });
      }
    }

    return {
      completedCombo: clamp(round1(completedCombo), 0, 18),
      potentialCombo: clamp(round1(potentialCombo), 0, 4.5),
      blockPenalty: round1(blockPenalty),
      activeCombos,
      potentialCombos,
      antiHits
    };
  }

  // 10) Statistical Support (AramHex 64.45M matches, Bayes shrunk, multi-path guarded)
  function evaluateStatSupport(champKey, aug, champPlaystyles) {
    const raw = DATA.statsCompact[`${champKey}|${aug.id}`];
    if (!raw) return { score: 0, deltaPp: null, games: 0, highDeltaPp: null, note: "AramHex verisinde yok." };
    const [shrunkDelta, games, highDelta] = raw;
    // Confounding guard: multi-build champions reduce weight of global champ WR delta
    const multiRouteGuard = champPlaystyles.length >= 2 ? 0.60 : 1.0;
    const sampleTrust = clamp(Math.log10(Math.max(10, games)) / 5.0, 0.15, 1.0);
    const val = clamp((shrunkDelta * 1.15) * sampleTrust * multiRouteGuard, -6.5, 7.5);
    return {
      score: round1(val),
      deltaPp: shrunkDelta,
      games,
      highDeltaPp: highDelta,
      note: `AramHex (${games.toLocaleString("tr-TR")} maç): ${shrunkDelta >= 0 ? "+" : ""}${shrunkDelta} puan` +
        (highDelta != null ? ` (üst küme: ${highDelta >= 0 ? "+" : ""}${highDelta})` : "") +
        (champPlaystyles.length >= 2 ? " [çoklu build koruması ×0,6]" : "")
    };
  }

  function gradeFromScore(score) {
    if (score >= 88) return "S+";
    if (score >= 78) return "S";
    if (score >= 66) return "A";
    if (score >= 52) return "B";
    if (score >= 38) return "C";
    return "D";
  }

  const EVIDENCE_META = {
    oyun_ici_dogrulanmis: { label: "Oyun İçi Doğrulanmış", spread: 2, adj: 1.5 },
    kaynakla_dogrulanmis: { label: "Kaynakla Doğrulanmış", spread: 3.5, adj: 0.8 },
    oyuncu_gozlemi: { label: "Oyuncu Gözlemi", spread: 6, adj: 0.0 },
    mekanik_kuvvetle_muhtemel: { label: "Mekanik Kuvvetle Muhtemel", spread: 5.5, adj: 0.0 },
    belirsiz: { label: "Belirsiz Etkileşim", spread: 13, adj: -2.0 },
    calismadigi_dogrulanmis: { label: "Çalışmadığı Doğrulanmış", spread: 0, adj: 0.0 }
  };

  // Evaluate a single (champ, aug, context)
  function evaluateCard(aug, state, offeredSet, shared) {
    const { champ, kit, ps, pathName, stats, enemyInfo, ownedSet, minutes, timeLeft, champPlaystyles } = shared;
    const rawBound = state.boundSlots && state.boundSlots[aug.id] ? String(state.boundSlots[aug.id]).toUpperCase() : null;
    const elig = resolveEvidenceAndEligibility(champ, aug, rawBound, kit);
    const evMeta = EVIDENCE_META[elig.evidence] || EVIDENCE_META.mekanik_kuvvetle_muhtemel;

    if (!elig.eligible) {
      const components = {
        basePower: 0,
        mechanicFit: -25,
        triggerFreq: 0,
        buildFit: 0,
        itemContribution: 0,
        enemyImpact: 0,
        gamePhase: 0,
        completedCombo: 0,
        futurePotential: 0,
        statSupport: 0,
        incompatibilities: -25,
        evidenceConfidence: 0
      };
      return {
        id: aug.id,
        nameTr: aug.nameTr,
        nameEn: aug.nameEn,
        tier: aug.tier,
        descTr: aug.descTr,
        triggerFamily: aug.triggerFamily,
        formulaMode: aug.formulaMode,
        spellBound: aug.spellBound,
        boundSlot: elig.effectiveSlot || null,
        validSlots: elig.validSlots,
        eligible: false,
        score: 12,
        scoreRange: [12, 12],
        grade: "D",
        confidence: elig.evidence,
        confidenceLabel: evMeta.label,
        components,
        triggerProfile: { effAvgCd: 0, effMinCd: 0, effUltCd: 0, perCastTriggers: 0, comboTriggers: 0, window3sTriggers: 0, window10sTriggers: 0, multiTargetFactor: 1, copyMult: 1, icdSec: 0 },
        workingAbilities: [],
        activeCombos: [],
        potentialCombos: [],
        antiHits: [],
        mathLines: [elig.reason],
        statInfo: evaluateStatSupport(champ.key, aug, champPlaystyles),
        summary: `Çalışmaz / uyumsuz: ${elig.reason}`
      };
    }

    const trig = estimateTriggerProfile(aug, champ, kit, stats, ownedSet, elig.effectiveSlot);
    const mech = computeMechanicalContribution(aug, champ, kit, stats, trig, pathName, minutes, enemyInfo, elig.effectiveSlot, ownedSet, elig.evidence);
    const bf = evaluateBuildFitAndPivot(aug, pathName, stats, minutes);
    const combo = evaluateCombosAndBlocks(aug, ownedSet, offeredSet, timeLeft);
    const statInfo = evaluateStatSupport(champ.key, aug, champPlaystyles);

    const components = {
      basePower: mech.basePower,
      mechanicFit: mech.mechScore,
      triggerFreq: mech.triggerScore,
      buildFit: round1(bf.buildFit),
      itemContribution: mech.itemScore,
      enemyImpact: enemyInfo.scoreDelta,
      gamePhase: mech.phaseScore,
      completedCombo: combo.completedCombo,
      futurePotential: round1(mech.futureScore + combo.potentialCombo),
      statSupport: statInfo.score,
      incompatibilities: round1(mech.incompatPenalty + bf.pivotPenalty + combo.blockPenalty),
      evidenceConfidence: evMeta.adj
    };

    const rawTotal =
      components.basePower +
      components.mechanicFit +
      components.triggerFreq +
      components.buildFit +
      components.itemContribution +
      components.enemyImpact +
      components.gamePhase +
      components.completedCombo +
      components.futurePotential +
      components.statSupport +
      components.incompatibilities +
      components.evidenceConfidence;

    const finalScore = Math.round(clamp(rawTotal, 0, 100));
    const minScore = Math.round(clamp(finalScore - evMeta.spread, 0, 100));
    const maxScore = Math.round(clamp(finalScore + evMeta.spread, 0, 100));
    const grade = gradeFromScore(finalScore);

    // Working abilities badges
    const workingAbilities = [];
    if (aug.spellBound && elig.effectiveSlot && champ.abilities[elig.effectiveSlot]) {
      workingAbilities.push(`${elig.effectiveSlot} (${champ.abilities[elig.effectiveSlot].nameTr})`);
    } else {
      for (const s of ["P", "Q", "W", "E", "R"]) {
        const ab = champ.abilities[s];
        if (!ab) continue;
        if (aug.triggerFamily === "spin_amplification" && ab.spinStatus !== "none") workingAbilities.push(`${s} (Dönüş)`);
        else if ((aug.triggerFamily === "heal_to_damage" || aug.triggerFamily === "heal_event") && ab.healType !== "none") workingAbilities.push(`${s} (İyileştirme)`);
        else if (aug.triggerFamily === "shield_event" && ab.shieldType !== "none") workingAbilities.push(`${s} (Kalkan)`);
        else if (aug.triggerFamily === "dash_blink" && (ab.mobilityType === "dash" || ab.mobilityType === "blink")) workingAbilities.push(`${s} (Hareket)`);
        else if (aug.triggerFamily === "cc_apply" && ab.ccType !== "none") workingAbilities.push(`${s} (KK)`);
        else if ((aug.triggerFamily === "ultimate_reset_or_haste" || aug.triggerFamily === "ultimate_cast") && s === "R") workingAbilities.push(`R (${ab.nameTr})`);
        else if (aug.triggerFamily === "hive_stack_on_hit" && (ab.isMultiHit || ab.usesShadow || ab.usesClone || ab.isDoT)) workingAbilities.push(`${s} (${ab.nameTr})`);
        else if (aug.triggerFamily === "on_attack_ap" && (ab.isEmpoweredAttack || ab.appliesOnAttack)) workingAbilities.push(`${s} (Saldırı)`);
        else if (aug.triggerFamily === "on_hit_cd_refund" && (ab.appliesOnHit || ab.isRecastOrLoop)) workingAbilities.push(`${s} (${ab.nameTr})`);
      }
      if (!workingAbilities.length && ["Q", "W", "E", "R"].some((k) => champ.abilities[k])) {
        workingAbilities.push("Genel Kit / Normal Saldırı");
      }
    }

    const parts = [];
    if (mech.mechScore >= 12) parts.push(`güçlü mekanik uyum (+${mech.mechScore})`);
    else if (mech.mechScore <= -6) parts.push(`zayıf mekanik uyum (${mech.mechScore})`);
    if (combo.activeCombos.length) parts.push(`tamamlanan kombo: ${combo.activeCombos[0].label}`);
    if (mech.itemScore >= 7) parts.push(`mevcut eşyalar destekliyor (+${mech.itemScore})`);
    if (bf.pivotPenalty <= -4) parts.push(`yatırım ters yönde (${bf.pivotPenalty})`);
    if (combo.antiHits.length) parts.push(`anti-sinerji: ${combo.antiHits[0].label}`);
    if (elig.evidence === "belirsiz") parts.push(`belirsiz etkileşim [${minScore}–${maxScore}]`);
    const summary = parts.length
      ? `${champ.name} (${pathName}) için ${parts.join(", ")}.`
      : `${champ.name} (${pathName}) için standart katkı (${grade}).`;

    return {
      id: aug.id,
      nameTr: aug.nameTr,
      nameEn: aug.nameEn,
      tier: aug.tier,
      descTr: aug.descTr,
      triggerFamily: aug.triggerFamily,
      formulaMode: mech.hasMathFormula ? (aug.formulaMode === "exact" ? "exact" : "estimated") : "decision_rule",
      spellBound: aug.spellBound,
      boundSlot: elig.effectiveSlot || null,
      validSlots: elig.validSlots,
      eligible: true,
      score: finalScore,
      scoreRange: [minScore, maxScore],
      grade,
      confidence: elig.evidence,
      confidenceLabel: evMeta.label,
      components,
      triggerProfile: trig,
      workingAbilities: workingAbilities.slice(0, 5),
      activeCombos: combo.activeCombos,
      potentialCombos: combo.potentialCombos,
      antiHits: combo.antiHits,
      mathLines: [...mech.mathLines, enemyInfo.note, statInfo.note].filter(Boolean),
      statInfo,
      summary
    };
  }

  function buildSharedContext(input) {
    const state = input && typeof input === "object" ? input : {};
    const champKey = String(state.champ || "jax").toLowerCase();
    const champ = champByKey.get(champKey) || DATA.champions[0];
    const champPlaystyles = getChampPlaystyles(champ.key);
    const ps = resolvePlaystyle(champ.key, state.path);
    const pathName = ps.path;
    const minutes = normMinutes(state.minutes);
    const level = normLevel(state.level);
    const timeLeft = clamp((22 - minutes) / 18, 0.08, 1.0);
    const ownedSet = new Set((state.ownedAugments || state.have || []).map(Number).filter(Number.isFinite));
    const stats = computeEffectiveStats(champ, pathName, level, state.items || [], state.bonusStats || {}, Array.from(ownedSet));
    const kit = summarizeKit(champ);
    return { state, champ, champPlaystyles, ps, pathName, minutes, level, timeLeft, ownedSet, stats, kit };
  }

  function rank(input) {
    const sharedBase = buildSharedContext(input);
    const offeredIds = [...new Set((sharedBase.state.offers || sharedBase.state.cards || []).map(Number).filter((id) => augById.has(id)))];
    const offeredSet = new Set(offeredIds);

    const results = offeredIds.map((id) => {
      const aug = augById.get(id);
      const enemyInfo = evaluateEnemies(sharedBase.state.enemies, sharedBase.state.enemyBuilds, sharedBase.champ, sharedBase.pathName, aug);
      return evaluateCard(aug, sharedBase.state, offeredSet, { ...sharedBase, enemyInfo });
    });

    results.sort((a, b) => b.score - a.score || a.id - b.id);
    const best = results[0] || null;
    const second = results[1] || null;
    const margin = best && second ? best.score - second.score : 0;

    return {
      champ: sharedBase.champ.key,
      champName: sharedBase.champ.name,
      path: sharedBase.pathName,
      v4Path: toV4Path(sharedBase.pathName),
      minutes: sharedBase.minutes,
      level: sharedBase.level,
      effectiveStats: {
        ap: round1(sharedBase.stats.ap),
        bonusAd: round1(sharedBase.stats.bonusAd),
        totalAd: round1(sharedBase.stats.totalAd),
        bonusHp: round1(sharedBase.stats.bonusHp),
        maxHp: round1(sharedBase.stats.maxHp),
        armor: round1(sharedBase.stats.armor),
        mr: round1(sharedBase.stats.mr),
        itemMana: round1(sharedBase.stats.itemMana),
        critChance: round1(sharedBase.stats.critChance * 100),
        attackSpeed: round1(sharedBase.stats.attackSpeed),
        abilityHaste: round1(sharedBase.stats.abilityHaste),
        investmentDepth: round1(sharedBase.stats.investmentDepth * 100)
      },
      bestId: best ? best.id : null,
      margin,
      results
    };
  }

  function rankAll(input) {
    const sharedBase = buildSharedContext(input);
    const results = DATA.augments.map((aug) => {
      const enemyInfo = evaluateEnemies(sharedBase.state.enemies, sharedBase.state.enemyBuilds, sharedBase.champ, sharedBase.pathName, aug);
      return evaluateCard(aug, sharedBase.state, null, { ...sharedBase, enemyInfo });
    });
    results.sort((a, b) => b.score - a.score || a.id - b.id);
    return {
      champ: sharedBase.champ.key,
      champName: sharedBase.champ.name,
      path: sharedBase.pathName,
      minutes: sharedBase.minutes,
      level: sharedBase.level,
      results
    };
  }

  root.SamataV5 = {
    version: "5.0.0",
    rank,
    rankAll,
    computeEffectiveStats: (champKey, path, level, items, bonusStats, owned) => {
      const c = champByKey.get(String(champKey || "").toLowerCase()) || DATA.champions[0];
      return computeEffectiveStats(c, normPathName(path), level, items, bonusStats, owned);
    },
    getChampPlaystyles,
    resolvePlaystyle,
    findItem,
    getAugment: (id) => augById.get(Number(id)) || null,
    getChampion: (key) => champByKey.get(String(key || "").toLowerCase()) || null,
    toV4Path,
    normPathName,
    champions: DATA.champions,
    augments: DATA.augments
  };
})(typeof globalThis !== "undefined" ? globalThis : this);
