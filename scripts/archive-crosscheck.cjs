require('node:fs').mkdirSync('.blz-audit',{recursive:true});
const es=require('esbuild'), out={};
new Function('module','require',es.buildSync({stdin:{contents:`export * from './src/data/championProfiles';export * from './src/data/itemCatalog';export * from './src/data/augmentCatalog';export * from './src/engine/liveV5';export * from './src/engine/items';export * from './src/engine/threats'`,resolveDir:process.cwd()},platform:'node',bundle:true,write:false}).outputFiles[0].text)(out,require);
const {CHAMPIONS:C,findItem:F,shopPool,catalogForMode,AUGMENT_CATALOG,analyzeEnemyThreats,recommendSituationalItems}=out.exports,mode='aram_mayhem',shop=shopPool(mode),deck=catalogForMode(AUGMENT_CATALOG,mode);

const games=JSON.parse(require('node:fs').readFileSync(process.argv[2], 'utf8')).games;
const byId=new Map(C.map(c=>[c.id,c.key])),tiers=new Map(deck.map(x=>[x.id,x.tier]));
const counts={games:games.length,players:0,unknown:0,known:0,blocked:0,topQuarter:0,bottomQuarter:0};
const missing={},flags=[],model=globalThis.SamataV5;
for(const g of games){
 if(g.mode!==mode)throw Error('mode');
 for(const row of g.rows){
   counts.players++;
   const champ=byId.get(row.champion),enemies=row.enemies.map(id=>byId.get(id));
   if(!champ||enemies.includes(undefined))throw Error('profile');
   // Fixed, synthetic early context. Only identities are inputs. Do not leak final purchases or outcomes.
   const results=model.rank({champ,enemies,level:3,minutes:0,items:[],ownedAugments:[],offers:[...tiers.keys()]}).results;
   for(const id of row.augments){
      const r=results.find(z=>z.id===id);
      if(!r||!tiers.has(id)){counts.unknown++;missing[id]=(missing[id]||0)+1;continue}
      counts.known++;
      const peers=results.filter(z=>z.eligible!==false&&tiers.get(z.id)===tiers.get(id));
      const pct=peers.reduce((s,z)=>s+(r.score>z.score?1:r.score===z.score?.5:0),0)/peers.length;
      if(r.eligible===false)counts.blocked++;
      else if(pct>=.75)counts.topQuarter++;
      else if(pct<.25)counts.bottomQuarter++;
      if(r.eligible===false||pct<.25)flags.push({champ,id,eligible:r.eligible,score:r.score,tier:tiers.get(id)});
   }
 }
}
console.log(counts,missing,flags.filter(x=>x.eligible===false).slice(0,3));
require('fs').writeFileSync('./.blz-audit/archive-check.json',JSON.stringify({counts,missing,flags},null,2));
