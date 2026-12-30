/* BLZ ARAM Samata V5 Carbon - Unified Single-Source Wrapper Engine
 * Lives strictly under Test/samata-v5/carbon/app/.
 * Does NOT modify Test/samata-v5/engine-v5.js.
 */
(function (root) {
  "use strict";

  const baseV5 = root.SamataV5;
  const Carbon = root.SamataV5Carbon;
  if (!baseV5 || !Carbon) {
    throw new Error("SamataV5CarbonApp: SamataV5 veya SamataV5Carbon yüklenmemiş.");
  }

  function rank(input) {
    const out = baseV5.rank(input);
    const champ = baseV5.getChampion(out.champ);
    const baseStats = baseV5.computeEffectiveStats(
      out.champ, out.path, out.level, input.items || [], input.bonusStats || {}, input.ownedAugments || input.have || []
    );
    const enriched = Carbon.enrichStatsWithItems(baseStats, input.items || [], baseV5.findItem, input.ownedAugments || input.have || []);

    const upgraded = out.results.map((r) =>
      Carbon.applyCarbonUnified(
        r, champ, baseStats, input.items || [], baseV5.findItem,
        out.level, out.minutes, out.path, input.ownedAugments || input.have || [],
        input.enemies || [], input.enemyBuilds || []
      )
    );
    upgraded.sort((a, b) => b.score - a.score || a.id - b.id);
    const best = upgraded[0] || null;
    const second = upgraded[1] || null;

    return Object.assign({}, out, {
      version: "5.0.0-carbon-2.0.0",
      effectiveStats: Object.assign({}, out.effectiveStats, {
        ap: Math.round(enriched.ap * 10) / 10,
        critDamage: Math.round(enriched.critDamage * 100),
        armorPenPct: Math.round(enriched.armorPenPct * 100),
        magicPenPct: Math.round(enriched.magicPenPct * 100),
        lethality: Math.round(enriched.lethality)
      }),
      bestId: best ? best.id : null,
      margin: best && second ? best.score - second.score : 0,
      results: upgraded
    });
  }

  function rankAll(input) {
    const out = baseV5.rankAll(input);
    const champ = baseV5.getChampion(out.champ);
    const baseStats = baseV5.computeEffectiveStats(
      out.champ, out.path, out.level, input.items || [], input.bonusStats || {}, input.ownedAugments || input.have || []
    );
    const upgraded = out.results.map((r) =>
      Carbon.applyCarbonUnified(
        r, champ, baseStats, input.items || [], baseV5.findItem,
        out.level, out.minutes, out.path, input.ownedAugments || input.have || [],
        input.enemies || [], input.enemyBuilds || []
      )
    );
    upgraded.sort((a, b) => b.score - a.score || a.id - b.id);
    return Object.assign({}, out, { version: "5.0.0-carbon-2.0.0", results: upgraded });
  }

  root.SamataV5CarbonApp = Object.assign({}, baseV5, {
    version: "5.0.0-carbon-2.0.0",
    rank,
    rankAll,
    rawV5: baseV5,
    carbon: Carbon
  });
})(typeof globalThis !== "undefined" ? globalThis : this);
