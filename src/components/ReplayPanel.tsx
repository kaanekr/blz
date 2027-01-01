import React from "react";
import { archive,forget,loadTicks,replay,shadowSamples,type Session,type Tick } from "../engine/replay";
import { matchFrame,inventoryChanges } from "../engine/review";
import { GAME_DATA_VERSION } from "../data/itemCatalog";
const time=(n:number)=>Math.floor(n/60)+":"+String(Math.floor(n%60)).padStart(2,"0");

function Playback({session,ticks}:{session:Session;ticks:Tick[]}){
  const [index,setIndex]=React.useState(0);
  const t=ticks[index]??ticks[0];
  const next=React.useMemo(()=>replay(t,session.stats),[t,session]);
  const frame=matchFrame(t.snapshot,t.picked);
  const events=React.useMemo(()=>ticks.flatMap((r,i)=>inventoryChanges(i?matchFrame(ticks[i-1].snapshot,ticks[i-1].picked):undefined,matchFrame(r.snapshot,r.picked))),[ticks]);
  return <div className="mt-3 space-y-2">
    <b>{time(frame.second)} · {frame.gold} altın · {t.snapshot.buildStyle} · {t.patch}</b>
    <input type="range" aria-label="Maç anı" className="w-full" value={index} min={0} max={ticks.length-1} onChange={e=>setIndex(Number(e.target.value))}/>
    {t.patch!==GAME_DATA_VERSION&&<p className="text-amber-300">Yama değişti. Yeniden hesaplama güncel kataloğu kullanır.</p>}
    <div className="grid grid-cols-2 gap-2">
      {[t,next].map((r,i)=><div key={i} className="rounded bg-zinc-950 p-2">
        <b className="text-teal-300">{i?"Bugünkü hesap":"Kayıt · "+t.version}</b>
        {r.items.map(v=><p key={v.name}>{v.name} · {v.score}</p>)}
        {r.cards.map(v=><p key={v.name} className="text-amber-200">{v.name} · {v.score}</p>)}
      </div>)}
    </div>
    <p>Eklentiler · {frame.picked.map(a=>a.name).join(", ")||"—"}</p>
    {frame.players.map((p,i)=><p key={i}><b className={p.team===t.snapshot.activeTeam?"text-sky-300":"text-red-300"}>{p.champion}</b> sv. {p.level} · {p.kills}/{p.deaths}/{p.assists} · {p.items.map(x=>x.name).join(", ")}</p>)}
    <details><summary>Gözlenen eşya ve kart değişimleri</summary>
      <div className="max-h-52 overflow-auto">{events.filter(e=>e.second<=frame.second).reverse().map((e,i)=><p key={i}>{time(e.second)} · {e.champion} · {e.event} · {e.name} ×{e.quantity}</p>)}</div>
    </details>
  </div>;
}

export function ReplayPanel({error,playing}:{error:string;playing:boolean}){
  const [sessions,setSessions]=React.useState<Session[]>([]);
  const [selected,setSelected]=React.useState<{session:Session;ticks:Tick[]}>();
  const [message,setMessage]=React.useState("");
  const [samples,setSamples]=React.useState<string[]>([]);
  const request=React.useRef(0);
  async function load(id?:string){
    const ticket=++request.current;
    try{
      const list=await archive();
      const session=list.find(s=>s.id===id)??list[0];
      const ticks=session?await loadTicks(session.id):[];
      if(ticket!==request.current)return;
      setSessions(list);setSamples([]);
      setSelected(ticks.length?{session,ticks}:undefined);
      setMessage(ticks.length?"":"Henüz kayıt yok. İlk canlı maçla otomatik başlar.");
    }catch(e){setMessage(String(e));}
  }
  async function shadow(){
    const ticket=++request.current;
    const groups=new Map<string,Map<string,number[]>>();
    try{
      for(const s of sessions){
        if(ticket!==request.current)return;
        const rows=shadowSamples(await loadTicks(s.id));
        const seen=new Set<string>();
        for(const r of rows){
          const id=JSON.stringify([r.key,r.action]);
          if(seen.has(id))continue;
          seen.add(id);
          const group=groups.get(r.key)??new Map<string,number[]>();
          group.set(r.action,[...(group.get(r.action)??[]),r.delta]);
          groups.set(r.key,group);
        }
      }
      const lines=[...groups].flatMap(([key,g])=>[...g].map(([action,values])=>{
        const other=[...g].filter(([a])=>a!==action&&a.split(" · ")[0]===action.split(" · ")[0]).flatMap(([,v])=>v);
        const median=(a:number[])=>{
          const v=[...a].sort((x,y)=>x-y);
          return (v[Math.floor((v.length-1)/2)]+v[Math.floor(v.length/2)])/2;
        };
        return key+" · "+action+" · n="+values.length+" · ortanca değişim "+median(values).toFixed(2)+
          (Math.min(values.length,other.length)<5?" · karşılaştırma yetersiz":" · alternatiflere fark "+(median(values)-median(other)).toFixed(2));
      }));
      if(ticket===request.current)setSamples(lines.length?lines:["Kesintisiz ve karşılaştırılabilir 90 sn penceresi yok."]);
    }catch(e){setMessage(String(e));}
  }
  return <div className="mt-3 text-xs text-zinc-300">
    {error&&<p className="text-red-300">{error}</p>}
    <details className="rounded-xl border border-zinc-800 bg-zinc-900 p-3" onToggle={e=>{if(e.currentTarget.open)void load();}}>
      <summary className="cursor-pointer text-teal-300">Maç kaydı · geçmiş kararlar</summary>
      <p>Yerel kayıt · 10 saniyede bir ve önemli değişikliklerde. İlk görülen eşyanın alış saati bilinmeyebilir.</p>
      {message&&<p>{message}</p>}
      {selected&&<>
        <select aria-label="Kayıtlı maç" className="my-2 w-full bg-zinc-800 p-2" value={selected.session.id} onChange={e=>void load(e.target.value)}>
          {sessions.map(s=><option key={s.id} value={s.id}>{s.champion} · {new Date(s.start).toLocaleString("tr")} · {s.mode}</option>)}
        </select>
        <Playback key={selected.session.id} {...selected}/>
        <div className="mt-3 flex gap-4 text-teal-300">
          <button onClick={()=>void load(selected.session.id)}>Yenile</button>
          <button disabled={playing} onClick={()=>void shadow()}>Gölge analizi{playing?" · maçtan sonra":""}</button>
          {!playing&&<button onClick={()=>{if(window.confirm("Bu maç kaydı silinsin mi?"))void forget(selected.session.id).then(()=>load()).catch(e=>setMessage(String(e)));}}>Kaydı sil</button>}
        </div>
        {samples.length>0&&<div className="mt-2 max-h-52 overflow-auto"><p>İki 90 sn penceresinde takım ve rakibe göre skor, seviye ve minyon katkısı farkı. Nedensellik göstermez, canlı puana katılmaz.</p>{samples.map((s,i)=><p className="mt-2" key={i}>{s}</p>)}</div>}
      </>}
    </details>
  </div>;
}
