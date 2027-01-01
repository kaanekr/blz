// Order matters. Use the bundled game data even when the client is offline.
import "./v5/data.js";
import "./v5/engine.js";
import "./v5/coeffs-241.js";
import "./v5/carbon-math-engine.js";
import "./v5/engine-v5-carbon.js";
import { lookupChampion } from "../data/championProfiles";
import { BUILD_STYLES, manualPath } from "./buildStyles";
import { combatContext } from "./combatFit";
import ultimateProfiles from "../data/generated/ultimateProfiles.json";
globalThis.SamataUltimateProfiles = ultimateProfiles;

// The isolated Carbon adapter replaces scores but inherits the older summary.
// Use the final numbers for both the overlay and the detailed panel.
const carbon = globalThis.SamataV5CarbonApp;
const gradeOf = score => score >= 88 ? "S+" : score >= 78 ? "S" : score >= 66 ? "A"
  : score >= 52 ? "B" : score >= 38 ? "C" : "D";

// Alt tür, ortak SG/YG katkısını korur. Birden çok eşleşme üst üste puan getirmez.
function specialty(style, card) {
  if (!card) return false;
  if (card.id === 3063) return style === "lethality";
  const gives = card.givenStats;
  const wants = card.wants;
  switch (style) {
    case "lethality": return gives.includes("lethality") || wants.includes("lethality");
    case "crit": return gives.includes("crit") || wants.includes("crit") || card.triggerFamily === "crit_hit";
    case "bruiser": return wants.includes("hp") || gives.includes("sustain") || gives.includes("armor") || gives.includes("mr");
    default: return false;
  }
}
function describe(out, input) {
  const champion = carbon.getChampion(out.champ);
  const owned = input.ownedAugments ?? input.have ?? [];
  const stats = carbon.computeEffectiveStats(
    out.champ, out.path, out.level, input.items || [], input.bonusStats || {}, owned);
  const evaluate = combatContext({
    ...stats, ap: out.effectiveStats?.ap ?? carbon.carbon.enrichStatsWithItems(stats, input.items || [], carbon.findItem, owned).ap, critChance: stats.critChance * 100,
    champ: lookupChampion(out.champ), abilities: champion?.abilities, attackRange: champion?.range,
    allies: (input.allies || []).map(key=>lookupChampion(key)), sword: globalThis.SamataV5Carbon.getCoeffRecord(1134)?.values,
    enemies: (input.enemies || []).map(key => lookupChampion(key)), enemyBuilds: input.enemyBuilds,
    level: out.level, path: out.path, style: input.buildStyle, owned, items: input.items || [], minutes: out.minutes
  });
  let adjusted = false;
  for (const r of out.results) {
    if (!r.eligible) continue;
    if (r.id === 1134 && champion?.isMelee) {
      r.eligible = false;
      r.score = 0;
      r.scoreRange = [0,0];
      r.grade = "D";
      r.summary = "Yalnız menzilli şampiyonlara sunulur.";
      r.mathLines = [r.summary];
      adjusted = true;
      continue;
    }
    const label = BUILD_STYLES[input.buildStyle]?.label;
    if (label) {
      const extra = specialty(input.buildStyle, carbon.getAugment(r.id)) ? Math.min(4, 100 - r.score) : 0;
      r.mathLines = [`Seçilen dizilim · ${label}${extra ? " · özel uyum +" + extra : ""}`, ...(r.mathLines || [])];
      r.score += extra;
      r.scoreRange = r.scoreRange.map(value => Math.min(100, value + extra));
      adjusted ||= extra > 0;
    }
    const fit = evaluate(r.id, r.score, r.boundSlot);
    if (fit) {
      const change = fit.base - r.score;
      r.theoreticalScore = fit.base;
      r.realization = fit.use;
      r.score = fit.score;
      r.scoreRange = r.scoreRange.map(value => Math.round(Math.min(100, Math.max(0, value + change)) * fit.use));
      r.grade = gradeOf(r.score);
      r.mathLines = [...fit.details, ...(r.mathLines || [])];
      adjusted ||= fit.score !== fit.base || change !== 0;
      if (fit.summary) {
        r.summary = fit.summary;
        continue;
      }
    }
    if (!r.carbon) continue;
    const c = r.components;
    const reasons = [];
    if (r.activeCombos?.length) reasons.push(r.activeCombos[0].label);
    if (r.antiHits?.length) reasons.push("uyumsuz kombinasyon " + r.antiHits[0].label);
    if (r.confidence === "belirsiz" || r.formulaMode === "bilgisi_yetersiz") reasons.push("Etkileşim doğrulanmadı, puan tahmini");
    const effects = [
      ["mekanik uyum", c.mechanicFit], ["tetikleme", c.triggerFreq],
      ["eşyalar", c.itemContribution], ["oynanış", c.buildFit],
      ["rakipler", c.enemyImpact], ["uyumsuzluk", c.incompatibilities],
      ["gelecek potansiyeli", c.futurePotential]
    ].filter(([,v]) => Number.isFinite(v) && Math.abs(v) >= 1)
      .sort((a,b) => Math.abs(b[1])-Math.abs(a[1]));
    for (const [label,value] of effects.slice(0,2))
      reasons.push(label + " " + (value > 0 ? "+" : "") + value);
    r.summary = r.id === 1004 ? r.mathLines.find(line => line.includes("mühürlenir.")) || r.summary
      : [label || out.path, ...reasons].join(" · ");
  }
  if (adjusted) {
    out.results.sort((a, b) => b.score - a.score || a.id - b.id);
    const [best, second] = out.results;
    out.bestId = best.id;
    out.margin = second ? best.score - second.score : 0;
  }
  return out;
}
// Senaryo varsayımları. Gelecek eşyaları satın alınmış saymadan seçilen
// yolun ortalama niteliklerini ekle. Özel eşya pasiflerini uydurma.
const growth = {
  "Full AP": { ap: 82, abilityHaste: 12, bonusHp: 60 },
  "Full AD": { bonusAd: 52, abilityHaste: 8, bonusHp: 40 },
  "Full Tank": { bonusHp: 460, armor: 18, mr: 18, abilityHaste: 10 },
  "Aşırı İyileştirme / Destek": { ap: 40, bonusHp: 90, abilityHaste: 15 },
};

function growthFor(out, style) {
  const base = growth[out.path];
  switch (style) {
    case "lethality": return { ...base, lethality: 15 };
    case "crit": return { ...base, critChance: 0.20, attackSpeed: 0.1, abilityHaste: 2 };
    case "on_hit": return { bonusAd: 32, ap: 24, attackSpeed: 0.25, bonusHp: 40 };
    case "bruiser": return out.path === "Full AP"
      ? { ap: 62, abilityHaste: 14, bonusHp: 260 }
      : { bonusAd: 42, abilityHaste: 14, bonusHp: 260 };
    default: return base;
  }
}

function rankOverTime(rank, input = {}) {
  const manual = manualPath(input.buildStyle, lookupChampion(input.champ));
  if (manual) input = { ...input, path: manual };
  const out = describe(rank(input), input);
  const route = growthFor(out, input.buildStyle);
  if (!route || !out.results.length) return out;
  const held = (input.items || []).map(id => carbon.findItem(id)).filter(Boolean);
  const finished = held.filter(i => i.kind === "legendary" || i.kind === "prismatic" || i.baseId === 3040);
  const components = held.filter(i => i.kind === "component").reduce((v,i) => v + i.cost, 0);
  const capacity = Math.max(0, 5 - finished.length - components / 3000);
  const levelsLeft = Math.max(0, 18 - out.level);
  // Maçın biteceği dakikayı bilmeyiz. Gelişim alanı azaldıkça ve maç
  // uzadıkça tahmine daha az güven, dolu dizilime fazladan eşya ekleme.
  const progress = Math.max(capacity / 5, levelsLeft / 15);
  const remaining = Math.min(20, Math.max(capacity * 4, levelsLeft / 0.8), Math.max(3, 23 - out.minutes));
  const weight = 0.7 * Math.min(1, remaining / 12, Math.sqrt(progress));
  if (!weight) return out;
  const stages = [0.35, 0.8].map(fraction => {
    const elapsed = remaining * fraction;
    const units = Math.min(capacity, Math.max(0, input.gold || 0) / 3000 + elapsed / 4);
    const bonusStats = { ...input.bonusStats };
    for (const [key, amount] of Object.entries(route)) {
      let prior = bonusStats[key] || 0;
      if (key === "attackSpeed" || key === "critChance") {
        if (prior > 1) prior /= 100;
        const total = prior + units * amount;
        bonusStats[key] = key === "critChance" ? Math.min(1, total) : total > 1 ? total * 100 : total;
      } else bonusStats[key] = prior + units * amount;
    }
    const future = { ...input, path: out.path, bonusStats, minutes: out.minutes + elapsed,
      level: Math.min(18, out.level + Math.round(elapsed * 0.8)) };
    const rows = describe(rank(future), future).results;
    return { units, level: future.level, minutes: Math.round(future.minutes), rows: new Map(rows.map(row => [row.id, row])) };
  });
  // Aynı puana ikinci bir gelecek bonusu eklemek yerine zaman dilimlerini ağırlıklandır.
  for (const r of out.results) {
    if (!r.eligible) continue;
    const [mid, late] = stages.map(stage => stage.rows.get(r.id));
    if (!mid?.eligible || !late?.eligible) continue;
    const mix = (a,b,c) => Math.round((1 - weight) * a + weight * (0.55 * b + 0.45 * c));
    r.currentScore = r.score;
    r.score = mix(r.currentScore, mid.score, late.score);
    r.scoreRange = r.scoreRange.map((v,i) => mix(v, mid.scoreRange[i], late.scoreRange[i]));
    r.grade = gradeOf(r.score);
    const names = { ap: "YG", bonusAd: "SG", bonusHp: "can", lethality: "zırh deşme", critChance: "% kritik", attackSpeed: "% saldırı hızı" };
    const keys = [Object.keys(route)[0], {lethality:"lethality", crit:"critChance", on_hit:"attackSpeed", bruiser:"bonusHp"}[input.buildStyle]].filter(Boolean);
    const forecasts = stages.map((s,i) => {
      const gain = keys.map(k => "+" + Math.round(s.units * route[k] * (names[k].startsWith("%") ? 100 : 1)) + " " + names[k]).join(", ");
      return `${s.minutes}. dk, sv. ${s.level} (${gain}) → ${[mid,late][i].score}`;
    });
    r.mathLines.unshift(`Şimdi ${r.currentScore} · ${BUILD_STYLES[input.buildStyle]?.label || out.path} tahmini · ${forecasts.join(" · ")}`,
      `Şimdiki ağırlık %${Math.round(100 * (1 - weight))}, gelecek %${Math.round(100 * weight)} · Son puan ${r.score}`);
  }
  out.results.sort((a,b) => b.score - a.score || a.id - b.id);
  out.bestId = out.results[0].id;
  out.margin = out.results.length > 1 ? out.results[0].score - out.results[1].score : 0;
  return out;
}

globalThis.SamataV5 = {
  ...carbon,
  rank: input => rankOverTime(carbon.rank, input),
  rankAll: input => rankOverTime(carbon.rankAll, input)
};
