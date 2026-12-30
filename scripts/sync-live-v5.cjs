// Import only the local, tested Mayhem engine and its static data.
const fs = require("node:fs");
const path = require("node:path");
const assert = require("node:assert/strict");
const src = path.resolve(__dirname, "../../Test/samata-v5");
const dst = path.resolve(__dirname, "../src/engine/v5");
const read = file => fs.readFileSync(path.join(src, file), "utf8");
require(path.join(src, "data-v5.js"));
const { augments, champions, playstyles } = globalThis.SamataV5Data;
const catalog = require("../src/data/generated/augments.json").rows;
assert.equal(new Set(augments.map(a => a.id)).size, 241);
assert.equal(champions.length, 173);
assert.equal(playstyles.length, 236);
const slots = {};
for (const a of augments) {
  assert(catalog.some(b => b.id === a.id && b.apiName === a.apiName), a.nameTr);
  slots[a.id] = a.fixedSlot || (a.spellBound ? "spell" : null);
}
assert.equal(Object.values(slots).filter(Boolean).length, 36);
const source = read("engine-v5.js");
const lookup = 'const tv3 = typeof trialV3 !== "undefined" ? trialV3 : root.trialV3;';
assert(source.includes(lookup));
fs.mkdirSync(dst, {recursive:true});
fs.writeFileSync(path.join(dst,"slots.json"), JSON.stringify(slots, null, 2)+"\n");
// Keep the large dictionary out of the JS parser. OCR needs names only.
const data = JSON.stringify(globalThis.SamataV5Data);
fs.writeFileSync(path.join(dst,"data.js"), "globalThis.SamataV5Data = JSON.parse(" + JSON.stringify(data) + ");\n");
const dictionary = require(path.join(src,"../samata-v3/yetenek-sozlugu/yetenekler.json"));
const sampiyonlar = dictionary.sampiyonlar.map(({key,name,yetenekler}) => ({
  key,name,yetenekler:yetenekler.filter(y=>["Q","W","E","R"].includes(y.tus)).map(({tus,adTr,adEn})=>({tus,adTr,adEn}))
}));
assert.equal(sampiyonlar.length,173);
fs.writeFileSync(path.join(dst,"../../data/abilityDictionary.json"),JSON.stringify({sampiyonlar}));
fs.writeFileSync(path.join(dst,"engine.js"),'import { findItem as catalogLookup } from "../../data/itemCatalog";\n'+source.replace(lookup, "const tv3 = { findItem: catalogLookup };"));
require(path.join(src,"carbon/coeffs-241.js"));
const records = globalThis.SamataV5CarbonCoeffs.records;
assert(augments.every(a => records[a.id]));
for (const file of ["coeffs-241.js","carbon-math-engine.js","app/engine-v5-carbon.js"]) {
  fs.writeFileSync(path.join(dst,path.basename(file)), read("carbon/"+file));
}
