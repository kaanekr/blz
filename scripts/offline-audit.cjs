require('node:fs').mkdirSync('.blz-audit',{recursive:true});
// Run from blz. No network, model or game client calls.
const fs=require('node:fs'),os=require('node:os'),path=require('node:path'),es=require('esbuild');
os.setPriority(0,os.constants.priority.PRIORITY_BELOW_NORMAL);
const old=process.argv.includes('--old'),size=process.argv.includes('--pilot')?100:17300;
const root=path.resolve(old?'./.blz-audit/baseline612':'.');
const out='./.blz-audit/audit-'+(old?'612':'next')+'-'+size;
function run(size){
 const {CHAMPIONS:C}=require('./src/data/championProfiles');
 const {shopPool,findItem}=require('./src/data/itemCatalog');
 const {analyzeEnemyThreats}=require('./src/engine/threats');
 const {recommendSituationalItems:items}=require('./src/engine/items');
 const {recommendLiveV5:cards}=require('./src/engine/liveV5');
 const {catalogForMode,AUGMENT_CATALOG}=require('./src/data/augmentCatalog');
 const mode='aram_mayhem',catalog=catalogForMode(AUGMENT_CATALOG,mode);
 const shop=new Set(shopPool(mode).map(i=>i.id));
 const sets=['tank','marksman','mage','bruiser','assassin','enchanter'];
 const deck=['Prismatic','Gold','Silver'].map(t=>catalog.filter(a=>a.tier===t));
 const gear=c=>({tank:[3084,3075,3065,3143],mage:[6655,4646,3089,3135],enchanter:[6617,3107,3504,6616],marksman:[3032,3031,3036,3072],assassin:[6698,6676,6694,3814],bruiser:[3071,3053,6333,2501]}[c.role]||[3153,3124,3091,3072]);
 if(C.length!==173||deck.some(d=>d.length<4))throw Error('catalog');
 let results=[],errors=[],timings=[],seed=22091;
 const rand=n=>((seed=Math.imul(1664525,seed)+1013904223>>>0)%n);
 for(let j=0;j<173;j++){
   const champ=C[(j*37)%173];
   for(let k=0;k<20;k++){
     const pool=C.filter(c=>c!==champ),team=[champ];
     for(let i=0;i<9;i++){
       const subset=i<5&&k<12&&i<(k<6?5:3)?pool.filter(c=>c.role===sets[k%6]):[];
       const c=subset.length?subset[rand(subset.length)]:pool[rand(pool.length)];
       pool.splice(pool.indexOf(c),1);team.push(c);
     }
     for(let n=0;n<5;n++){
       const players=team.map((c,i)=>({championName:c.name,rawChampionName:c.key,team:i>0&&i<=5?'CHAOS':'ORDER',isActivePlayer:!i,riotId:String(i),
         kills:i===1?n*3:n,deaths:n,assists:2*n,level:4+n*3,creepScore:n*11,items:gear(c).slice(0,n).map(itemId=>({itemId,count:1}))}));
       const s={gameMode:mode,gameTime:(2+n*4)*60,currentGold:1450+n*300,activeTeam:'ORDER',activeChampion:champ.name,players};
       const d=deck[(j+k+n)%3],offset=rand(d.length);
       const ids=[0,1,2].map(z=>d[(offset+z)%d.length].id);
       if(k===0&&d===deck[0]&&!ids.includes(1134))ids[0]=1134;
       const picked= n>1 ? [d[(offset+4)%d.length]].filter(a=>!ids.includes(a.id)):[];
       const start=performance.now(),t=analyzeEnemyThreats(s),p=items(s,picked,t),a=cards(ids,s,picked,catalog,t);
       timings.push(performance.now()-start);
       const seen=new Set(players[0].items.map(i=>i.itemId)),groups=new Set([...seen].flatMap(id=>findItem(id).groups));
       const fail=why=>errors.push([champ.name,k,n,why]);
       if(!p.length||a.length!==3||a.some(x=>!ids.includes(x.augment.id)||!(x.score>=0&&x.score<=100)))fail('cards/path');
       if(a.some(x=>x.reasons.some(y=>y.includes('yedek öneri'))))fail('fallback');
       for(const r of p){
         const i=findItem(r.itemId);
         if(!shop.has(i.id)||seen.has(i.id)||i.groups.some(g=>groups.has(g))||i.passives.some(g=>['anti_heal','cleanse'].includes(g))||!(r.score>=0&&r.score<=100))fail(i.nameTr);
         seen.add(i.id);i.groups.forEach(g=>groups.add(g));
       }
       results.push([champ.key,k,n,p.map(r=>r.itemId),a.map(x=>[x.augment.id,x.score]),team.slice(1).map(c=>c.id),picked.map(x=>x.id)]);
       if(results.length===size)return {results,errors,timings};
     }
   }
 }
}
const code=es.buildSync({stdin:{contents:'module.exports=('+run+')',resolveDir:root},platform:'node',bundle:true,write:false}).outputFiles[0].text;
const m={};new Function('module','require',code)(m,require);
const start=performance.now(),cpu=process.cpuUsage();
const {results,errors,timings}=m.exports(size);
const ms=performance.now()-start,used=process.cpuUsage(cpu);
timings.sort((a,b)=>a-b);
const summary={size,ms,cpuMs:(used.user+used.system)/1000,p95:timings[Math.floor(size*.95)],max:timings.at(-1),peakMB:process.resourceUsage().maxRSS/1024,errors:errors.length};
if(!old&&fs.existsSync('./.blz-audit/audit-612-'+size+'.json')){
 const before=JSON.parse(fs.readFileSync('./.blz-audit/audit-612-'+size+'.json')).results;
 const count=f=>results.filter((row,i)=>f(row,before[i])).length;
 summary.changedInputs=count((a,b)=>[0,1,2,5,6].some(k=>String(a[k])!==String(b[k]))||String(a[4].map(x=>x[0]).sort())!==String(b[4].map(x=>x[0]).sort()));
 summary.changedFirstItem=count((a,b)=>a[3][0]!==b[3][0]);
 summary.changedTopCard=count((a,b)=>a[4][0][0]!==b[4][0][0]);
}
fs.writeFileSync(out+'.json',JSON.stringify({summary,errors,results}));
console.log(summary,errors.slice(0,4));
