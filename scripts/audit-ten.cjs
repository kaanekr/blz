require("node:fs").mkdirSync("dist", { recursive: true });
// Fixed random sample for reproducible regression tests.
const assert = require("node:assert/strict");
const {buildSync} = require("esbuild");
const bundle=buildSync({entryPoints:["src/engine/v5Runtime.js"],write:false,bundle:true,platform:"node"});
new Function(bundle.outputFiles[0].text)();
const v=globalThis.SamataV5, mixed=["lux","jinx","jax","garen","ornn"];
let cases=[['rell','tank',3190,3111,3109],['twitch','on_hit',3153,3006,3124],['zaahen','bruiser',3071,3111,6610],['kindred','crit',6672,3006,3031],['ashe','on_hit',3153,3006,3124],['renekton','bruiser',3071,3111,6610],['sivir','crit',3508,3006,3031],['brand','ap',6653,3020,3116],['irelia','bruiser',3153,3111,3071],['leblanc','ap',6655,3020,4646]];
let checked=0;
const report=[];
const esc=s=>String(s).replaceAll("&","&amp;").replaceAll("<","&lt;").replaceAll(">","&gt;");
for(const [i,[champ,buildStyle,...items]] of cases.entries()){
  const tier=i%2?"Prismatic":"Silver";
  const offers=v.augments.filter(a=>a.tier===tier).map(a=>a.id);
  const q={champ,buildStyle,items,level:12,minutes:10,enemies:mixed,offers};
  const rows=v.rank(q).results;
  const all=v.rankAll(q).results.filter(r=>r.tier===tier);
  assert.equal(rows.length,i%2?72:71);
  assert.deepEqual(rows.map(r=>[r.id,r.score]),all.map(r=>[r.id,r.score]));
  for(const [j,r] of rows.entries()){
    assert(Number.isInteger(r.score)&&r.score>=0&&r.score<=(j?rows[j-1].score:100));
    checked++;
  }
  const get=id=>rows.find(r=>r.id===id);
  if(i%2) assert.equal(get(1134).eligible,!v.getChampion(champ).isMelee);
  else {
    const stats=v.computeEffectiveStats(champ,"Full AD",12,items,{},[]);
    const after=v.computeEffectiveStats(champ,"Full AD",12,items,{},[3063]);
    assert.equal(after.bonusHp,0);
    assert(Math.abs(after.lethality-stats.lethality-stats.bonusHp*0.05-10-15*11/17)<0.001);
    assert(get(1080).mathLines.some(s=>s.includes("olasılık")&&s.includes("EHP")));
  }
  console.log(champ,tier,rows[0].nameTr,rows[0].score);
  const title=v.getChampion(champ).name+" · "+(i%2?"Prizmatik":"Gümüş");
  let n=0;
  report.push('<details><summary>'+esc(title)+' — '+esc(rows[0].nameTr)+' · '+rows[0].score+'</summary><p>'+
    items.map(id=>esc(v.findItem(id).nameTr)).join(' · ')+'</p>'+
    [...rows].sort((a,b)=>Number(b.eligible)-Number(a.eligible)).map(r=>
      '<details><summary>'+(r.eligible?++n+'. ':'')+esc(r.nameTr)+' <b>'+(r.eligible?r.score:'Uyumsuz')+
      '</b></summary><p>'+esc([r.descTr,r.summary,...r.mathLines].join('\n'))+'</p></details>').join('')+'</details>');
}
assert.equal(checked,715);
if(process.argv.includes("--report"))require("node:fs").writeFileSync("dist/10-sampiyon-v6.2.html",
  '<!doctype html><html lang="tr"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">'+
  '<title>BLZ · 10 şampiyon</title><style>body{max-width:800px;margin:3em auto;padding:10px;font:16px system-ui;background:#101926;color:white}summary{cursor:pointer;padding:13px;background:#203249;border-radius:8px;margin:5px 0}details details{margin-left:14px}details details summary{background:#162638}b{float:right;color:#65e8cc}p{white-space:pre-line;line-height:1.6;color:#c4d4e5}</style>'+
  '<h1>10 şampiyon · 715 eklenti puanı</h1><p>BLZ 6.2 · 10. dakika · Seviye 12 · Önceden alınmış eklenti yok<br>Rakipler Lux, Jinx, Jax, Garen ve Ornn. Puanlar simülasyon tahminidir.<br>Her şampiyonu ve eklentiyi açarak hesaplamayı inceleyebilirsin.</p>'+report.join('')+'</html>');
