// Only unambiguous, single-form rows. No character overrides.
const db=require(require('node:path').resolve(process.argv[2] || 'meraki_champions.json'));
const result={};let total=0;
for(const c of Object.values(db)){
 const stats=['health','attackDamage','armor','magicResistance','attackSpeed','attackSpeedRatio'].map(k=>[c.stats[k].flat,c.stats[k].perLevel]);
 const skills=[];
 for(const slot of 'QWER'){
   const spells=c.abilities[slot];if(spells?.length!==1)continue;
   const a=spells[0];
   const rows=a.effects.flatMap(e=>e.leveling||[]);
   for(const [kind,pattern] of Object.entries({magic:/^(?:minimum |total )?magic damage$/i,physical:/^(?:minimum |total )?physical damage$/i,true:/^true damage$/i,heal:/^(minimum )?heal(?:ing)?$/i,shield:/^(?:minimum )?shield(?: strength)?$/i})){
     const r=rows.find(x=>pattern.test(x.attribute));
     if(!r?.modifiers?.length||!r.modifiers.some(m=>m.units[0]===''))continue;
     const mods=r.modifiers.map(m=>{
       const u=m.units[0];
       if(!m.units.every(v=>v===u))return null;
       const k=['','% AP','% AD','% bonus AD'].indexOf(u);
       const index=k>=0?k:/^% of (his|her|their|its) bonus health$/i.test(u)?4:-1;
       return index<0||!m.values.length||!m.values.every(Number.isFinite)?null:[index,m.values];
     });
     if(mods.includes(null))continue;
     skills.push({slot,kind,mods});total++;
   }
 }
 result[c.id]={stats,skills};
}
require('fs').writeFileSync('src/data/generated/duel.json',JSON.stringify(result));
console.log(Object.keys(result).length,total,Object.keys(result).slice(0,4));
