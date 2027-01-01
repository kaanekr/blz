const es=require('esbuild'), out={};
new Function('module','require',es.buildSync({stdin:{contents:`export * from './src/data/championProfiles';export * from './src/data/itemCatalog';export * from './src/data/augmentCatalog';export * from './src/engine/liveV5';export * from './src/engine/compare';export * from './src/engine/simulation';export * from './src/engine/items';export * from './src/engine/threats'`,resolveDir:process.cwd()},platform:'node',bundle:true,write:false}).outputFiles[0].text)(out,require);
const {CHAMPIONS:C,findItem:F,shopPool,catalogForMode,AUGMENT_CATALOG,analyzeEnemyThreats,recommendSituationalItems}=out.exports,mode='aram_mayhem',shop=shopPool(mode),deck=catalogForMode(AUGMENT_CATALOG,mode);

const {benchmark,startSimulation,rateItem,recommendLiveV5}=out.exports;
const assert=require('node:assert/strict');
const totals={comparisons:0,skillChampions:0,manaUp:0,manaSame:0,manaDown:0,fourCards:0,mismatchedClasses:0};
const eligible=C.filter(c=>c.ranged&&!globalThis.SamataV5.getChampion(c.key)?.isMelee);
const rows=[];
totals.sealedUltLeaks=0;
totals.comboDisplayed=0;
for(const [i,c] of C.entries()){
 const s=startSimulation(mode,c.name,Array.from({length:5},(_,k)=>C[(i+k+1)%C.length].name));
 s.gameTime=720;s.players.forEach(p=>p.level=12);
 const t=analyzeEnemyThreats(s);
 const card=id=>deck.find(a=>a.id===id);
 const sealed=recommendLiveV5([1088,1349],s,[card(1004)],deck,t);
 assert.equal(sealed.length,2);
 if(sealed.some(a=>a.score>0))totals.sealedUltLeaks++;
 const combo=recommendLiveV5([1030],s,[card(1041)],deck,t);
 if(combo[0].reasons.some(x=>x.toLowerCase().includes("sinerji ·")))totals.comboDisplayed++;
 const offers=deck.filter(a=>a.tier==='Prismatic'&&a.id!==1134).map(a=>a.id);
 const ids=Array.from({length:4},(_,k)=>offers[(i+k*7)%offers.length]);
 const rank=arr=>recommendLiveV5(arr,s,[],deck,t).map(x=>[x.augment.id,x.score]);
 const a=rank(ids);assert.equal(a.length,4);assert.deepEqual(a,rank(ids.slice().reverse()));totals.fourCards++;
 const initial=benchmark(s,[]);
 if(initial.skills.length)totals.skillChampions++;
 for(const item of shop){
   const v=benchmark(s,[],item);
   assert.ok([v.hp,v.ap,v.ad,v.physical,v.magic,v.aa,v.spell,...v.skills.map(x=>x.value)].every(n=>Number.isFinite(n)&&n>=0));
   if(item.stats.hp)assert.ok(v.hp>=initial.hp);
   totals.comparisons++;
 }
 if(c.usesMana&&c.damage==='AP'){
    s.buildStyle='ap';
    const score=p=>rateItem(F(6655),s,p,t,null);
    const x=score([]),y=score([deck.find(a=>a.id===3059)]);
    totals[y>x?'manaUp':y===x?'manaSame':'manaDown']++;
    if(y<x)rows.push([c.key,x,y]);
 }
 if(c.ranged&&!eligible.includes(c))totals.mismatchedClasses++;
}
console.log(totals,rows.slice(0,5));
