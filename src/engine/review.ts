import { findItem } from "../data/itemCatalog";
import { championOf } from "./threats";
import type { LiveGameSnapshot, AugmentCatalogEntry, AugmentRecommendation, ItemRecommendation } from "../types/game";

export type ReviewKind="item"|"augment";
export type Choice={name:string;score:number;reasons:string[];cost?:number};
export function itemChoice(r:ItemRecommendation):Choice {
  return {name:r.nameTr,score:r.score,cost:r.remainingCost,reasons:r.reasons};
}
export function cardChoice(r:AugmentRecommendation):Choice {
  return {name:r.augment.nameTr,score:r.score,reasons:[r.spellWarning,r.versus,...r.reasons].filter((v):v is string=>!!v)};
}
export function matchFrame(s:LiveGameSnapshot,picked:AugmentCatalogEntry[]){
  const players=s.players.map(p=>({
    champion:championOf(p).name,team:p.team,me:p.isActivePlayer,level:p.level,
    kills:p.kills,deaths:p.deaths,assists:p.assists,cs:p.creepScore,
    items:p.items.map(i=>({id:i.itemId,name:findItem(i.itemId)?.nameTr||i.displayName,count:i.count||1,price:i.price}))
  }));
  return {second:Math.floor(s.gameTime),gold:s.currentGold,mode:s.gameMode,players,
    picked:picked.map(a=>({id:a.id,name:a.nameTr}))};
}
type Frame=ReturnType<typeof matchFrame>;
type Change={second:number;team:string;champion:string;event:string;name:string;id:number;quantity:number};
export function inventoryChanges(prev:Frame|undefined,now:Frame){
  const changes:Change[]=[];
  for(const p of now.players){
    const last=prev?.players.find(x=>x.team===p.team&&x.champion===p.champion&&x.me===p.me);
    const before=last?.items??[];
    for(const id of new Set([...before,...p.items].map(i=>i.id))){
      const count=(items:typeof before)=>items.reduce((sum,i)=>sum+(i.id===id?i.count:0),0);
      const delta=count(p.items)-count(before);
      if(delta) changes.push({second:now.second,team:p.team,champion:p.champion,
        event:!last?"ilk görüldü":delta>0?"envantere girdi":"envanterden çıktı",
        name:[...p.items,...before].find(i=>i.id===id)!.name,id,quantity:Math.abs(delta)});
    }
    if(p.me) for(const a of now.picked) if(!prev?.picked.some(b=>a.id===b.id))
      changes.push({second:now.second,team:p.team,champion:p.champion,event:prev?"eklenti seçildi":"ilk görülen eklenti",...a,quantity:1});
  }
  return changes;
}

export class ReviewLog {
  last?:Frame;
  changes:Change[]=[];
  decisions:{second:number;kind:string;data:unknown}[]=[];
  private keys=new Map<string,string>();
  record(second:number,kind:string,key:string,data:unknown){
    if(this.keys.get(kind)===key)return;
    this.keys.set(kind,key);
    this.decisions.push({second,kind,data});
  }
  observe(frame:Frame){
    if(!frame.players.length)return;
    this.changes.push(...inventoryChanges(this.last,frame));
    this.last=frame;
  }
}
