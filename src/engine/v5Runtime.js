// Order matters. Use the bundled game data even when the client is offline.
import "./v5/data.js";
import "./v5/engine.js";
import "./v5/coeffs-241.js";
import "./v5/carbon-math-engine.js";
import "./v5/engine-v5-carbon.js";

// The isolated Carbon adapter replaces scores but inherits the older summary.
// Use the final numbers for both the overlay and the detailed panel.
const carbon = globalThis.SamataV5CarbonApp;
function describe(out) {
  for (const r of out.results) {
    if (!r.eligible || !r.carbon) continue;
    const c = r.components;
    const reasons = [];
    if (r.activeCombos?.length) reasons.push(r.activeCombos[0].label);
    if (r.antiHits?.length) reasons.push("uyumsuz kombinasyon " + r.antiHits[0].label);
    if (r.confidence === "belirsiz" || r.formulaMode === "bilgisi_yetersiz") reasons.push("etkileşim belirsiz");
    const effects = [
      ["mekanik uyum", c.mechanicFit], ["tetikleme", c.triggerFreq],
      ["eşyalar", c.itemContribution], ["oynanış", c.buildFit],
      ["rakipler", c.enemyImpact], ["uyumsuzluk", c.incompatibilities],
      ["gelecek potansiyeli", c.futurePotential]
    ].filter(([,v]) => Number.isFinite(v) && Math.abs(v) >= 1)
      .sort((a,b) => Math.abs(b[1])-Math.abs(a[1]));
    for (const [label,value] of effects.slice(0,2))
      reasons.push(label + " " + (value > 0 ? "+" : "") + value);
    r.summary = [out.path, r.grade, ...reasons].join(" · ");
  }
  return out;
}
globalThis.SamataV5 = {
  ...carbon,
  rank: input => describe(carbon.rank(input)),
  rankAll: input => describe(carbon.rankAll(input))
};
