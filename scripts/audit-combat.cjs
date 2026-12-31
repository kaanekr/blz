// Run from blz with node scripts/audit-combat.cjs. Uses only bundled data.
const {buildSync} = require("esbuild");
const assert = require("node:assert/strict");
const {rows} = require("../src/data/generated/champions.json");
const bundle = buildSync({entryPoints:["src/engine/v5Runtime.js"],bundle:true,
  write:false,platform:"node",format:"cjs"});
new Function(bundle.outputFiles[0].text)();
const engine = globalThis.SamataV5;
const builds = {ad:[3072],crit:[3031,3006],on_hit:[3153,3006,3124],lethality:[3142],
  ap:[6655,3089,3020],bruiser:[3071],tank:[3190,3111,3109],support:[6617]};
const scenarios = [
  [12,10,["lux","jinx","jax","garen","ornn"]],
  [3,0,["lux","jinx","xerath","ashe","ziggs"]],
  [18,20,["amumu","shen","malphite","zac","sejuani"]]
];
for (const [level,minutes,enemies] of scenarios) {
  let count = 0;
  const winners = new Map();
  for (const {key:champ} of rows) for (const [buildStyle,items] of Object.entries(builds)) {
    const q = {champ,buildStyle,level,minutes,enemies,items:minutes ? items : []};
    const {results,bestId} = engine.rankAll(q);
    assert.equal(new Set(results.map(r=>r.id)).size,241);
    assert.equal(results[0].id,bestId);
    const pris = results.filter(r=>r.tier==="Prismatic");
    assert.equal(pris.length,72);
    const winner = pris.find(r=>r.eligible).nameTr;
    winners.set(winner,(winners.get(winner)||0)+1);
    let prior = 100;
    for(const r of results) {
      assert(Number.isInteger(r.score) && r.score>=0 && r.score<=prior, [champ,buildStyle,r.id,r.score].join(" "));
      prior = r.score;
      count++;
    }
  }
  console.log({level,minutes,count,frequent:[...winners].sort((a,b)=>b[1]-a[1]).slice(0,5)});
}
