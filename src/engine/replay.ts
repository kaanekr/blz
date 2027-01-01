import type { LiveGameSnapshot,AugmentCatalogEntry,ItemRecommendation,AugmentRecommendation } from "../types/game";
import { GAME_DATA_VERSION } from "../data/itemCatalog";
import { AUGMENT_CATALOG,catalogForMode } from "../data/augmentCatalog";
import type { OpggData } from "../data/opgg";
import { recommendSituationalItems,isFinished } from "./items";
import { analyzeEnemyThreats,activePlayer,championOf,playerItems } from "./threats";
import { recommendLiveV5,type BoundSlots } from "./liveV5";
import { cardChoice,itemChoice } from "./review";

export function freezeDecision(s:LiveGameSnapshot, picked:AugmentCatalogEntry[], offers:number[],slots:BoundSlots,
  focus:string[],items:ItemRecommendation[],cards:AugmentRecommendation[],stats:OpggData|null){
  const snapshot:LiveGameSnapshot={...s,learned:null,error:null,players:s.players.map((p,i)=>({...p,riotId:String(i)}))};
  return {snapshot,picked,offers,slots,focus:s.players.flatMap((p,i)=>focus.includes(p.riotId)?[String(i)]:[]),
    stats:!!stats,version:"6.14.1",patch:GAME_DATA_VERSION,
    items:items.map(itemChoice),cards:cards.map(cardChoice)};
}
export type Tick=ReturnType<typeof freezeDecision>;
export type Session={id:string;champion:string;start:number;stats:OpggData|null;mode:string};

export function replay(t:Tick,stats:OpggData|null){
  const s=t.snapshot, data=t.stats?stats:null;
  const threats=analyzeEnemyThreats(s,t.focus);
  return {
    items:recommendSituationalItems(s,t.picked,threats,data).map(itemChoice),
    cards:recommendLiveV5(t.offers,s,t.picked,catalogForMode(AUGMENT_CATALOG,s.gameMode),threats,data,t.slots).map(cardChoice)
  };
}

// 90 saniyelik iki pencerenin göreli katkı farkı. Nedensellik veya doğrudan hasar ölçümü değildir.
export function shadowSamples(ticks:Tick[]){
  const rows:{key:string;action:string;at:number;delta:number}[]=[];
  function index(t:Tick){
    const s=t.snapshot,me=activePlayer(s)!;
    const value=(p:typeof me)=>p.kills+0.5*p.assists-p.deaths+p.level*0.4+p.creepScore/25+
      playerItems(p).filter(isFinished).length*0.5;
    const mean=(same:boolean)=>{
      const team=s.players.filter(p=>!p.isActivePlayer&&(p.team===me.team)===same);
      return team.reduce((n,p)=>n+value(p),0)/Math.max(1,team.length);
    };
    return value(me)-0.5*(mean(true)+mean(false));
  }
  const window=(at:number)=>{
    for(let i=ticks.length-1;i>=0;i--){
      const second=ticks[i].snapshot.gameTime;
      if(second<=at)return second>=at-12?ticks[i]:undefined;
    }
  };
  const actions=(t:Tick)=>[...playerItems(activePlayer(t.snapshot)).filter(isFinished).map(i=>"Eşya · "+i.nameTr),
    ...t.picked.map(a=>"Kart · "+a.nameTr)];
  for(let i=1;i<ticks.length;i++){
    const t=ticks[i],s=t.snapshot,at=s.gameTime,me=activePlayer(s);
    if(!me||!activePlayer(ticks[i-1].snapshot)||at-ticks[i-1].snapshot.gameTime>15)continue;
    const prev=actions(ticks[i-1]),added=actions(t).filter(x=>!prev.includes(x));
    if(added.length!==1)continue;
    const left=window(at-90),right=window(at+90);
    if(!left||!right||right.snapshot.gameTime<at+78||!activePlayer(left.snapshot)||!activePlayer(right.snapshot))continue;
    if(actions(right).join()!==actions(t).join()||actions(left).join()!==prev.join())continue;
    // Reject interrupted windows, temporary purchases, style changes and sales.
    if(prev.some(x=>!actions(t).includes(x)))continue;
    const span=ticks.slice(ticks.indexOf(left),ticks.indexOf(right)+1);
    const identity=(x:Tick)=>x.snapshot.players.map(p=>[p.team,p.championName,p.isActivePlayer].join("/")).sort().join();
    const roster=identity(t),after=actions(t).slice().sort().join(),before=prev.slice().sort().join();
    if(span.some((u,k)=>{
      const dt=k?u.snapshot.gameTime-span[k-1].snapshot.gameTime:0;
      return dt<0||dt>15||!activePlayer(u.snapshot)||u.patch!==t.patch||u.snapshot.buildStyle!==s.buildStyle||
        identity(u)!==roster||actions(u).sort().join()!==(u.snapshot.gameTime<at?before:after);
    }))continue;
    const threats=analyzeEnemyThreats(s);
    const key=[t.patch,s.gameMode,championOf(me).key,s.buildStyle||"auto",Math.floor(at/300),
      Math.floor(me.level/4),threats.scores.adDamage>=60?"AD":threats.scores.apDamage>=60?"AP":"karma",threats.scores.tankHp>=40?"ön saf":"hafif"].join("/");
    const middle=index(t);
    // Satın alınan eşyanın kendisini performans kazancı sayma.
    const delta=(index(right)-middle)*90/(right.snapshot.gameTime-at)-
      (index(ticks[i-1])-index(left))*90/(ticks[i-1].snapshot.gameTime-left.snapshot.gameTime);
    rows.push({key,action:added[0],at,delta});
  }
  return rows;
}

let opening:Promise<IDBDatabase>|undefined;
function database(){
  return opening??=new Promise<IDBDatabase>((resolve,reject)=>{
    const r=indexedDB.open("blz-replay",1);
    r.onupgradeneeded=()=>{r.result.createObjectStore("matches");r.result.createObjectStore("ticks");};
    r.onsuccess=()=>resolve(r.result);
    r.onerror=()=>reject(r.error);
  });
}
const range=(id:string)=>IDBKeyRange.bound([id,0],[id,Number.MAX_SAFE_INTEGER]);
export async function appendTick(session:Session,t:Tick,serial:number,meta:boolean){
  const db=await database();
  return new Promise<void>((resolve,reject)=>{
    const tx=db.transaction(["matches","ticks"],"readwrite");
    if(meta)tx.objectStore("matches").put(session,session.id);
    tx.objectStore("ticks").put(t,[session.id,serial]);
    tx.oncomplete=()=>resolve();
    tx.onabort=()=>reject(tx.error);
  });
}
function read<T>(req:IDBRequest<T>){
  return new Promise<T>((ok,fail)=>{req.onsuccess=()=>ok(req.result);req.onerror=()=>fail(req.error);});
}
export async function archive(){
  const db=await database();
  return (await read<Session[]>(db.transaction("matches").objectStore("matches").getAll())).sort((a,b)=>b.start-a.start);
}
export async function loadTicks(id:string){
  const db=await database();
  return read<Tick[]>(db.transaction("ticks").objectStore("ticks").getAll(range(id)));
}
export async function forget(id:string){
  const db=await database(),tx=db.transaction(["matches","ticks"],"readwrite");
  tx.objectStore("matches").delete(id);
  await read(tx.objectStore("ticks").delete(range(id)));
}
