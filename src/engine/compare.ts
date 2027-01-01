import { findItem, type CatalogItem, type StatKey } from "../data/itemCatalog";
import { activePlayer, championOf, listEnemies, playerItems } from "./threats";
import historical from "../data/generated/duel.json";
type Profile={stats:number[][];skills:{slot:string;kind:string;mods:[number,number[]][]}[]};
const profiles=historical as unknown as Record<number,Profile>;
function bases(id:number,level:number){
  const p=profiles[id],n=level-1,g=n*(.7025+.0175*n);
  const stat=(k:number,fallback:number)=>p?p.stats[k][0]+p.stats[k][1]*g:fallback;
  return {hp:stat(0,580+95*n),ad:stat(1,60+3.2*n),armor:stat(2,28+4.2*n),mr:stat(3,30+1.45*n),
    speed:p?p.stats[4][0]:.658,ratio:p?p.stats[5][0]||p.stats[4][0]:.658,growth:p?p.stats[4][1]*g:3.2*n};
}
import type { LiveGameSnapshot } from "../types/game";
import { isFinished } from "./items";

// The generic spell and historical skill samples are separate, never summed.
export function benchmark(s:LiveGameSnapshot,owned:CatalogItem[],candidate?:CatalogItem){
  const remaining=[...owned];
  function consume(id:number){
    const i=remaining.findIndex(x=>x.id===id&&!isFinished(x));
    if(i!==-1)remaining.splice(i,1);
    else findItem(id)?.from.forEach(consume);
  }
  if(candidate){candidate.from.forEach(consume);remaining.push(candidate);}
  const sum=(k:StatKey,items=remaining)=>items.reduce((v,i)=>v+(i.stats[k]??0),0);
  const has=(id:number)=>remaining.some(i=>i.baseId===id);
  const me=activePlayer(s),level=me?.level??1,id=me?championOf(me).id:0;
  const base=bases(id,level);
  const hp=base.hp+sum("hp");
  const ad=base.ad+sum("ad")+(has(2501)?sum("hp")*.025:0);
  const ap=(sum("ap")+(has(4633)?sum("hp")*.02:0))*(has(3089)?1.3:1);
  const speed=Math.min(2.5,base.speed+base.ratio*(base.growth+sum("as"))/100);
  const physical=ad*speed*5*(1+.75*Math.min(1,sum("crit")/100));
  const targets=listEnemies(s);
  const against=targets.map(t=>{
    const gear=playerItems(t);
    const mitigation=(base:number,pct:number,flat:number)=>100/(100+Math.max(0,base*(1-pct/100)-flat));
    const enemy=bases(championOf(t).id,t.level);
    const armor=enemy.armor+sum("armor",gear),mr=enemy.mr+sum("mr",gear);
    const phys=mitigation(armor,sum("armorPen"),sum("lethality")),magic=mitigation(mr,sum("magicPenPct"),sum("magicPen"));
    return {aa:physical*phys,spell:(200+.8*ap)*magic,phys,magic};
  });
  const avg=(k:"aa"|"spell")=>Math.round(against.reduce((n,t)=>n+t[k],0)/Math.max(1,against.length));
  const stats=[1,ap/100,ad/100,(ad-base.ad)/100,sum("hp")/100];
  const skills=(profiles[id]?.skills??[]).flatMap(({slot,kind,mods})=>{
    if(slot==="R"&&level<6)return [];
    const rank=slot==="R"?Number(level>=11)+Number(level>=16):Math.floor((level-1)/4);
    const raw=mods.reduce((n,[k,v])=>n+stats[k]*v[Math.min(rank,v.length-1)],0);
    const mult=kind==="physical"?"phys":kind==="magic"?"magic":null;
    if(mult&&!against.length)return [];
    const value=Math.round(raw*(mult?against.reduce((n,e)=>n+e[mult],0)/against.length:1));
    return [{slot,kind,value}];
  });
  return {skills,aa:avg("aa"),spell:avg("spell"),hp:Math.round(hp),ad:Math.round(ad),ap:Math.round(ap),
    physical:Math.round(hp*(1+(base.armor+sum("armor"))/100)),magic:Math.round(hp*(1+(base.mr+sum("mr"))/100))};
}
