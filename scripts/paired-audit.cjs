require('node:fs').mkdirSync('.blz-audit',{recursive:true});
const es=require('esbuild'), out={};
new Function('module','require',es.buildSync({stdin:{contents:`export * from './src/data/championProfiles';export * from './src/data/itemCatalog';export * from './src/data/augmentCatalog';export * from './src/engine/liveV5';export * from './src/engine/items';export * from './src/engine/threats'`,resolveDir:process.cwd()},platform:'node',bundle:true,write:false}).outputFiles[0].text)(out,require);
const {CHAMPIONS:C,findItem:F,shopPool,catalogForMode,AUGMENT_CATALOG,analyzeEnemyThreats,recommendSituationalItems}=out.exports,mode='aram_mayhem',shop=shopPool(mode),deck=catalogForMode(AUGMENT_CATALOG,mode);
const gear=c=>({tank:[3084,3075,3065,3143],mage:[6655,4646,3089,3135],enchanter:[6617,3107,3504,6616],marksman:[3032,3031,3036,3072],assassin:[6698,6676,6694,3814],bruiser:[3071,3053,6333,2501]}[c.role]||[3153,3124,3091,3072]);

const {rateItem,recommendLiveV5,alternativeItems}=out.exports;
const fs=require('fs'),os=require('os'),crypto=require('crypto');
os.setPriority(0,os.constants.priority.PRIORITY_BELOW_NORMAL);
const pilot=process.argv.includes('--pilot'), N=pilot?50:50000;
const prefix='./.blz-audit/pairs-'+(2*N)+(process.argv.includes('--final')?'-final':process.argv.includes('--after')?'-after':'')+
 (process.argv.includes('--fresh')?'-'+Date.now():'');
const types=['armor','mr','peel','plan','order'];
const counts={},examples={},teams=new Set(),triples=new Set(),heroes=new Set(),paths=new Set();
const start=performance.now(),cpu=process.cpuUsage(),hash=crypto.createHash('sha256');
const file=process.argv.includes('--drift')?null:fs.openSync(prefix+'.jsonl','wx');
const choices=deck.filter(a=>['Prismatic','Gold','Silver'].includes(a.tier));
const sold=new Set(shop.map(i=>i.id));
const protect=c=>c.traits.includes('ally_support');
const plain=c=>!protect(c)&&!c.traits.includes('hard_cc');
const drift=process.argv.includes('--drift');
const prior={};
if(drift)new Function('module','require',es.buildSync({
 entryPoints:['./.blz-audit/baseline612/src/engine/threats.ts'],platform:'node',bundle:true,write:false
}).outputFiles[0].text)(prior,require);
function pair(i){
 let seed=(i+11)*334214467>>>0;
 const rand=n=>Math.floor(((seed=Math.imul(seed,1664525)+1013904223>>>0)/4294967296)*n);
 const sample=(arr,n)=>{let l=arr.slice();if(n>l.length)throw Error('pool');return Array.from({length:n},()=>l.splice(rand(l.length),1)[0])};
 const type=types[i%5],pool=type==='peel'?C.filter(c=>c.ranged):C;
 const c=pool[(Math.floor(i/5)*37+i%5)%pool.length];
 heroes.add(c.key);
 const available=C.filter(x=>x!==c);
 const replace=type==='peel'?[...sample(available.filter(plain),2),...sample(available.filter(protect),2)]:[];
 const team=[c,...sample(available.filter(x=>!replace.includes(x)),replace.length?7:9),...replace.slice(0,2)];
 const n=rand(5),level=4+3*n+rand(3);
 const players=team.map((x,j)=>({championName:x.name,rawChampionName:x.key,team:j>0&&j<=5?'CHAOS':'ORDER',isActivePlayer:j===0,riotId:String(j),kills:rand(4*n+1),deaths:rand(2*n+1),assists:rand(6*n+1),level,creepScore:rand(25*n+1),items:(type==='peel'&&j>=8?[]:gear(x)).filter(id=>(x.usesMana||!F(id).stats.mana)&&!([3075,3065].includes(id)&&j>0&&j<=5)).slice(0,n).map(itemId=>({itemId,count:1}))}));
 const s={gameMode:mode,gameTime:(2+n*4)*60+rand(120),currentGold:rand(4200),activeTeam:'ORDER',activeChampion:c.name,players};
 const tier=type==='peel'?'Prismatic':['Prismatic','Gold','Silver'][rand(3)];
 const ids=sample(choices.filter(a=>a.tier===tier&&(type!=='peel'||a.id!==1134)),type==='peel'?2:3).map(x=>x.id);
 if(type==='peel')ids.push(1134);
 const picked=sample(choices.filter(x=>!ids.includes(x.id)),n);
 const rec=(x,offers)=>{
   if(drift)return {ad:analyzeEnemyThreats(x).scores.adDamage,old:prior.exports.analyzeEnemyThreats(x).scores.adDamage,items:[]};
   const t=analyzeEnemyThreats(x),p=recommendSituationalItems(x,picked,t),a=recommendLiveV5(offers,x,picked,deck,t);
   const target=type==='armor'?3036:type==='mr'?3135:0;
   const value=target?rateItem(F(target),x,picked,t,null):a.find(r=>r.augment.id===1134)?.score;
   const bag=players[0].items.map(z=>F(z.itemId)),seen=new Set(bag.map(z=>z.baseId)),groups=new Set(bag.flatMap(z=>z.groups));
   let boots=bag.filter(z=>z.kind==='boots').length;
   if(!p.length||a.map(z=>z.augment.id).sort().join()!==offers.slice().sort().join()||a.some((z,k)=>!(z.score>=0&&z.score<=100)||k&&z.score>a[k-1].score))flag('invalid');
   if(a.some(z=>z.reasons.some(y=>y.includes('yedek öneri'))))flag('fallback');
   for(const r of p){
     const it=F(r.itemId);
     if(!sold.has(it.id)||seen.has(it.baseId)||it.groups.some(g=>groups.has(g))||(it.kind==='boots'&&++boots>1)||it.passives.some(g=>['anti_heal','cleanse'].includes(g))||!(r.score>=0&&r.score<=100))flag('shop');
     seen.add(it.baseId);it.groups.forEach(g=>groups.add(g));
   }
   if(x.plan&&(F(p[0].itemId).baseId!==x.plan.locked[0]||[...p,...alternativeItems(x,picked,t,p)].some(z=>x.plan.rejected.includes(F(z.itemId).baseId))))flag('planFailure');
   paths.add(p.map(z=>z.itemId).join());
   return {items:p.map(z=>z.itemId),cards:a.map(z=>[z.augment.id,z.score]),value,ad:t.scores.adDamage};
 };
 function flag(k){counts[k]=(counts[k]||0)+1; if((examples[k]??=[]).length<6)examples[k].push(i)}
 const a=rec(s,ids),b=structuredClone(s);
 if(type==='armor'||type==='mr')for(const p of b.players.slice(1,6))p.items.push({itemId:type==='armor'?1031:1057,count:1});
 if(type==='peel')replace.slice(2).forEach((x,j)=>{Object.assign(b.players[j+8],{championName:x.name,rawChampionName:x.key})});
 if(type==='plan')b.plan={rejected:[F(a.items[0]).baseId],locked:[F(a.items[1]).baseId]};
 const z=rec(b,type==='order'?ids.slice().reverse():ids);
 if((type==='armor'||type==='mr')&&a.ad!==z.ad)flag('offenseDrift');
 if(drift){
   if(a.old!==z.old)flag(type+"OldDrift");
   if(Math.abs(a.old-z.old)>=10)flag("tenPoints");
   if(i===30220)console.log("case",i,a,z,recommendSituationalItems(b,picked,analyzeEnemyThreats(b)).map(v=>v.nameTr));
   return;
 }
 if(type==='order'){
   const sorted=r=>JSON.stringify(r.cards.slice().sort((x,y)=>x[0]-y[0]));
   if(sorted(a)!==sorted(z))flag('orderScore');
   if(a.cards[0][0]!==z.cards[0][0])flag(a.cards[0][1]===a.cards[1][1]?'tieFlip':'orderFlip');
 }
 if(['armor','mr','peel'].includes(type))flag(type+(z.value>a.value?'Up':z.value===a.value?'Same':'Down'));
 const teamIds=team.map(x=>x.id);teams.add(teamIds.join());triples.add(ids.slice().sort().join());
 const line=JSON.stringify([i,type,c.key,teamIds,level,ids,picked.map(x=>x.id),a,z])+'\n';
 hash.update(line);fs.writeSync(file,line);
}
for(let i=0;i<N;i++){
 if(drift&&i%5>1)continue;
 pair(i);if(i%2500===2499)console.log(i+1,Math.round((performance.now()-start)/1000))
}
if(drift){console.log({...counts,offenseDrift:counts.offenseDrift??0});process.exit(0)}
fs.closeSync(file);
const used=process.cpuUsage(cpu);
const summary={scenarios:N*2,heroes:heroes.size,teams:teams.size,triples:triples.size,paths:paths.size,counts,examples,ms:performance.now()-start,cpuMs:(used.user+used.system)/1000,peakMiB:process.resourceUsage().maxRSS/1024,sha256:hash.digest('hex')};
fs.writeFileSync(prefix+'.json',JSON.stringify(summary,null,2));console.log(summary);
