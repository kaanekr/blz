import { expect, it } from "vitest";
import "./v5Runtime.js";
import { conditions } from "./combatFit";
import { CHAMPIONS } from "../data/championProfiles";

type Row = { id: number; score: number; currentScore?: number; theoreticalScore: number; realization: number; eligible: boolean; mathLines: string[] };
type CombatRow = Row & {
  components: {triggerFreq: number; mechanicFit: number};
  carbon: {sim: {triggers10s: number; subTicksPerProc: number}; cdEcon: {castRateGainPct: number}};
};
const v5 = (globalThis as typeof globalThis & { SamataV5: {
  augments: { id: number }[];
  rank: (input: object) => {results: CombatRow[]};
  rankAll: (input: object) => { results: Row[]; bestId: number; margin: number };
} }).SamataV5;
const far = ["lux", "jinx", "xerath", "ashe", "ziggs"];
const near = ["amumu", "shen", "malphite", "zac", "sejuani"];
it("balances range loss against enemy contact and ally protection",()=>{
  const sword=(enemies:string[],allies:string[]=[])=>v5.rank({champ:"caitlyn",level:12,minutes:10,offers:[1134],items:[3031],enemies,allies}).results[0];
  expect(sword(near).score).toBeGreaterThan(sword(far).score);
  expect(sword(far,["lulu","milio"]).score).toBeGreaterThan(sword(far).score);
  expect(sword(far).mathLines.join(" ")).toContain("650 → 200");
});
const run = (champ: string, enemies: string[], items: number[] = []) =>
  v5.rankAll({champ, enemies, items, level: 12, minutes: 10});

it("covers each of the 241 live cards exactly once", () => {
  const ids = Object.values(conditions).flat();
  expect(ids).toHaveLength(241);
  expect(new Set(ids).size).toBe(ids.length);
  expect(ids.sort()).toEqual(v5.augments.map(a => a.id).sort());
});

it("distinguishes close contact, distant hits, repeated attacks and unconditional stats", () => {
  const row = (champ: string, enemies: string[], items?: number[]) => {
    const rows = run(champ, enemies, items).results;
    return (id: number) => rows.find(r => r.id === id)!;
  };
  const poke = row("ziggs", far);
  const dive = row("ziggs", near);
  const tank = row("ziggs", near, [3084, 3065, 3075]);
  expect(row("ziggs", far, [4646])(3150).realization).toBeGreaterThan(poke(3150).realization);
  expect(dive(2102).realization).toBeGreaterThan(poke(2102).realization);
  expect(dive(1113).realization).toBeLessThan(poke(1113).realization);
  expect(tank(2005).realization).toBeGreaterThan(dive(2005).realization);
  expect(row("jinx", far)(1051).realization).toBeGreaterThan(poke(1051).realization);
  for (const get of [poke, dive]) expect(get(1097).currentScore).toBe(get(1097).theoreticalScore);
  console.table([poke, dive, tank].map((get,i) => ({
    scenario: ["ranged", "melee", "melee + defensive items"][i],
    base: get(2005).theoreticalScore, inferno: get(2005).score, close: get(2102).score, sniper: get(1113).score
  })));
});

it("projects AP before the first purchase and stops adding stats at full build", () => {
  const inferno = (champ: string, level: number, minutes: number, items: number[], gold = 0) =>
    v5.rankAll({ champ, level, minutes, items, enemies: near, gold }).results.find(r => r.id === 2005)!;
  const early = inferno("sylas", 3, 0, []);
  expect(early.score).toBeGreaterThan(early.currentScore!);
  expect(early.mathLines[0]).toContain("Full AP");
  expect(early.mathLines.join(" ")).toContain("W ile kendini iyileştirme");
  expect(early.score).toBeGreaterThan(inferno("ziggs", 3, 0, []).score);
  expect(inferno("sylas", 3, 0, [], 3000).mathLines[0]).not.toEqual(early.mathLines[0]);
  expect(inferno("jinx", 3, 0, []).mathLines[0]).toContain("Full AD");
  const full = inferno("sylas", 18, 20, [6655,4646,3089,3157,3135,3020], 6000);
  expect(full.currentScore).toBeUndefined();
  expect(full.score).toBe(Math.round(full.theoreticalScore * full.realization));
});

it("uses activation counts and costs instead of multiplying actives by unrelated hits", () => {
  const offers = [1004,1006,1019,1027,1030,1048,1053,1310,1329,2005,3071];
  const evaluate = (items: number[]) => {
    const rows = v5.rank({champ: "sylas", path: "Full AP", level: 3, minutes: 0, items,
      enemies: ["lux","jinx","jax","garen","ornn"], offers}).results;
    return (id: number) => rows.find(r => r.id === id)!;
  };
  const get = evaluate([]);
  const fast = evaluate([3006, 3115, 3085]);
  for (const id of [1006,1310,1329,3071]) {
    expect(get(id).carbon.sim.triggers10s).toBe(1);
    expect(fast(id).carbon.sim.triggers10s).toBe(1);
    expect(get(id).components.triggerFreq).toBe(0);
  }
  expect(get(1006).carbon.sim.subTicksPerProc).toBe(8);
  expect(get(1329).carbon.cdEcon.castRateGainPct).toBe(0);
  expect(get(1027).carbon.sim.triggers10s).toBe(2);
  expect(get(1019).mathLines.join(" ")).toContain("W, E");
  expect(get(1004).mathLines.join(" ")).toContain("Gasp mühürlenir");
  expect(get(1053).mathLines.join(" ")).toContain("iki biçimden biri");
  for (const active of [1006,1310,1329]) {
    expect(get(1030).score).toBeGreaterThan(get(active).score);
    expect(get(1048).score).toBeGreaterThan(get(active).score);
  }
});

it("responds to repeat attacks, equipment, ally cooldowns and AP healing without champion offsets", () => {
  const read = (champ: string, buildStyle: string, items: number[], bonusStats = {}) => {
    const q = {champ,buildStyle,items,bonusStats,level:12,minutes:10,enemies:["lux","jinx","jax","garen","ornn"]};
    const offers = [3016,1081,2010,2004,1030,2005];
    const all = v5.rankAll(q).results;
    const rows = v5.rank({...q,offers}).results;
    for (const r of rows) expect(r.score).toBe(all.find(x => x.id === r.id)?.score);
    return (id:number) => rows.find(x => x.id === id)!;
  };
  const slow = read("kalista","on_hit",[]);
  const fast = read("kalista","on_hit",[],{attackSpeed:0.8});
  for (const id of [3016,1081]) expect(fast(id).currentScore!).toBeGreaterThan(slow(id).currentScore!);
  expect(read("kalista","on_hit",[3153,3124])(2010).score).toBeGreaterThan(slow(2010).score);
  expect(read("thresh","tank",[],{abilityHaste:80})(2004).realization).toBeGreaterThan(read("thresh","tank",[])(2004).realization);
  const mage = read("sylas","ap",[6655,3089]);
  expect(mage(1030).realization).toBeGreaterThan(read("garen","ap",[6655,3089])(1030).realization);
  expect(mage(1030).mathLines.join(" ")).toContain("W ile kendini iyileştirme");
  expect(mage(1030).currentScore!).toBeGreaterThan(read("sylas","ap",[])(1030).currentScore!);
});

it("prices lost ultimate damage, utility and previously selected ultimate effects", () => {
  const read = (champ:string, ownedAugments:number[] = []) => v5.rank({
    champ, ownedAugments, level:12, minutes:10, items:[6655,3089], buildStyle:"ap",
    enemies:far, offers:[1004,1134]
  }).results.find(r=>r.id===1004)!;
  const burst = read("syndra");
  expect(burst.mathLines.join(" ")).toContain("koşullu infaz");
  expect(read("karthus").mathLines.join(" ")).toContain("harita geneli");
  expect(read("nidalee").mathLines.join(" ")).toContain("ikinci yetenek seti");
  expect(read("syndra",[1088]).score).toBeLessThan(burst.score);
  expect(read("karthus",[1088]).score).toBeLessThan(read("karthus").score);
  expect(read("syndra",[1349]).score).toBeLessThan(burst.score);
  expect(read("karthus").score).toBeLessThan(read("ryze").score);
});

it("preserves ranking and valid scores across champion profiles", () => {
  const profiles = CHAMPIONS.map(c => c.key);
  for (const key of profiles) {
    const { results, bestId, margin } = run(key, far);
    expect(results, key).toHaveLength(241);
    expect(bestId, key).toBe(results[0].id);
    expect(margin, key).toBe(results[0].score - results[1].score);
    expect(results.filter((r,i) => r.eligible && !(Number.isInteger(r.score) && r.score >= 0 &&
      r.score <= 100 && (r.currentScore ?? r.score) <= r.theoreticalScore && r.theoreticalScore <= 100 &&
      r.realization >= 0 && r.realization <= 1 && (!i || results[i-1].score >= r.score))).map(r => r.id), key).toEqual([]);
  }
}, 90000);
