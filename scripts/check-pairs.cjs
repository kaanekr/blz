// Independent reader. No recommender imports or live client needed.
const fs=require("node:fs"),crypto=require("node:crypto"),assert=require("node:assert/strict");
const pilot=process.argv.includes("--pilot");
const path="./.blz-audit/pairs-"+(pilot?100:100000);
function read(suffix){
 const file=path+suffix,raw=fs.readFileSync(file+".jsonl","utf8");
 const summary=JSON.parse(fs.readFileSync(file+".json","utf8"));
 assert.equal(crypto.createHash("sha256").update(raw).digest("hex"),summary.sha256);
 const rows=raw.trim().split("\n").map(x=>JSON.parse(x));
 assert.equal(rows.length,pilot?50:50000);
 return rows;
}
const first=read(""),last=process.argv.includes("--final")?read("-final"):first;
const items=new Map(require('../src/data/generated/items.json').rows.map(x=>[x.id,x]));
const stats={},examples={};
function flag(k,i){stats[k]=(stats[k]||0)+1; if((examples[k]??=[]).length<5)examples[k].push(i)}
function verify(ids,r){
 assert.equal(new Set(ids).size,3);
 assert.deepEqual(r.cards.map(a=>a[0]).sort(),ids.slice().sort());
 assert.equal(new Set(r.items).size,r.items.length);
 assert.ok(r.items.length);
 for(const [k,[,score]] of r.cards.entries())assert.ok(Number.isFinite(score)&&score>=0&&score<=100&&(!k||score<=r.cards[k-1][1]));
}
// Fault injection ensures checks do not simply accept all outputs.
for(const mutate of [
 r=>r.cards.reverse().forEach((v,i)=>v[1]=i),r=>r.cards.pop(),r=>r.items.push(r.items[0]),r=>r.cards[0][1]=101,r=>r.cards[0][0]=0
]){
 const bad=structuredClone(last[0][7]);mutate(bad);assert.throws(()=>verify(last[0][5],bad));
}
for(let i=0;i<last.length;i++){
 const row=last[i],old=first[i];
 const [id,type,champ,team,level,ids,picked,a,b]=row;
 assert.equal(id,i);assert.deepEqual(row.slice(0,7),old.slice(0,7));
 assert.equal(new Set(team).size,10);
 assert.ok(!picked.some(x=>ids.includes(x)));
 for(const j of [7,8]){
   const v=row[j],w=old[j];verify(ids,v);
   if(String(v.items)!==String(w.items))flag("itemPathChanged",i);
   if(String(v.cards)!==String(w.cards))flag("cardChange",i);
   if(v.cards[0][0]!==w.cards[0][0])flag("winnerChange",i);
   if(v.cards[0][1]===v.cards[1][1])flag("tie",i);
   if(v.cards[0][1]===0)flag("allZero",i);
 }
 if(type==="order"){
   assert.deepEqual(a,b);
   if(old[7].cards[0][0]!==old[8].cards[0][0])flag("fixedFlip",i);
 }else if(type==="plan"){
   assert.equal(b.items[0],a.items[1]);assert.ok(!b.items.includes(a.items[0]));
 }else{
   assert.ok(Number.isFinite(a.value)&&Number.isFinite(b.value));
   if(a.value>b.value)flag(type+"Regression",i);
   if(a.value===b.value)flag(type+"Flat",i);
   if(a.value===0&&b.value===0)flag(type+"Zero",i);
   if(type!=="peel"){
     assert.equal(a.ad,b.ad);
     const rank=r=>{
       const index=r.items.findIndex(id=>{
         const it=items.get(id);
         return type==="armor"?it.stats.armorPen||it.passives.includes("armor_shred"):
           it.stats.magicPenPct||it.passives.includes("mr_shred");
       });
       return index<0?Infinity:index;
     };
     if(rank(a)>rank(b))flag(type+"FamilyEarlier",i);
     if(rank(a)<rank(b))flag(type+"FamilyLater",i);
     if(rank(a)<Infinity&&rank(b)===Infinity)flag(type+"FamilyLost",i);
     const item=type==="armor"?3036:3135;
     if(a.items.includes(item)&&!b.items.includes(item))flag(type+"Dropped",i);
     if(!a.items.includes(item)&&b.items.includes(item))flag(type+"Added",i);
   }
 }
}
console.log(stats);
fs.writeFileSync("./.blz-audit/independent-review.json",JSON.stringify({stats,examples},null,2));
