import React from "react";
import { findItem } from "../data/itemCatalog";
import type { ItemRecommendation,LiveGameSnapshot } from "../types/game";
import { benchmark } from "../engine/compare";
import type { BuildProfile } from "../engine/buildProfile";
import { conflicts } from "../engine/shopRules";

export type Plan=NonNullable<LiveGameSnapshot["plan"]>;
export type PlanProps={snapshot:LiveGameSnapshot;build:BuildProfile;change:(p:Plan)=>void;options:ItemRecommendation[]};
export function PlanBar({snapshot,change}:PlanProps){
  const p=snapshot.plan;
  const key=JSON.stringify(["blz.favorite",snapshot.gameMode,snapshot.activeChampion,snapshot.buildStyle]);
  const [,refresh]=React.useReducer(n=>n+1,0);
  if(!p||!snapshot.activeChampion)return null;
  const saved=localStorage.getItem(key);
  const favorite=saved?.split(",").map(Number).filter(id=>findItem(id))??[];
  if(!(p.locked.length+p.rejected.length+favorite.length))return null;
  return <div className="my-2 flex flex-wrap gap-2 text-xs text-amber-200">
    {[...p.locked,...p.rejected].map(id=><button key={id} onClick={()=>change({locked:p.locked.filter(x=>x!==id),rejected:p.rejected.filter(x=>x!==id)})}>
      {p.locked.includes(id)?"Kilit":"Reddedildi"} · {findItem(id)?.nameTr} ×</button>)}
    {!!(p.locked.length+p.rejected.length)&&<button onClick={()=>change({locked:[],rejected:[]})}>Sıfırla</button>}
    {!!p.locked.length&&<button onClick={()=>{localStorage.setItem(key,p.locked.join(","));refresh()}}>Kilitleri bu tarz için kaydet</button>}
    {!!favorite.length&&<>
      <button onClick={()=>change({...p,locked:favorite.filter(id=>!p.rejected.includes(id))})}>Tercihimi yükle · {favorite.map(id=>findItem(id)?.nameTr).join(", ")}</button>
      <button onClick={()=>{localStorage.removeItem(key);refresh()}}>Tercihi sil</button>
    </>}
  </div>;
}
export function ItemPlan({snapshot,build,change,options,id}:PlanProps&{id:number}){
  const [open,setOpen]=React.useState(false);
  const [compare,setCompare]=React.useState(0);
  const p=snapshot.plan!;
  const item=findItem(id)!;
  const base=item.baseId;
  const locked=p.locked.includes(base);
  const choices=options.filter(o=>o.itemId!==id);
  const other=choices.find(o=>o.itemId===compare)??choices[0];
  function pin(n:number,replace=false){
    const candidate=findItem(n)!;
    const rest=p.locked.filter(x=>x!==base&&x!==candidate.baseId&&!conflicts(findItem(x)!,candidate)&&!(candidate.kind==="boots"&&findItem(x)?.kind==="boots"));
    change({locked:locked&&!replace?rest:[candidate.baseId,...rest],
      rejected:replace?[...p.rejected,base]:p.rejected});
  }
  return <div className="mt-2 text-xs">
    <div className="flex flex-wrap gap-3 text-teal-300">
      <button onClick={()=>pin(id)}>{locked?"Kilidi kaldır":"Kilitle"}</button>
      <button onClick={()=>change({locked:p.locked.filter(x=>x!==base),rejected:[...p.rejected,base]})}>Bu maç önerme</button>
      {other&&<button onClick={()=>setOpen(!open)}>{open?"Kapat":"Karşılaştır / değiştir"}</button>}
    </div>
    {open&&other&&<div className="mt-2 rounded bg-zinc-900 p-2 text-zinc-300">
      <select aria-label="Alternatif eşya" className="w-full bg-zinc-800 p-1" value={other.itemId} onChange={e=>setCompare(Number(e.target.value))}>
        {choices.map(o=><option key={o.itemId} value={o.itemId}>{o.nameTr} · {o.score} · {o.remainingCost}g</option>)}
      </select>
      {[item,findItem(other.itemId)!].map(c=>{
        const v=benchmark(snapshot,build.owned,c);
        return <p className="mt-2" key={c.id}><b>{c.nameTr}</b> · {v.hp} can · {v.ad} AD · {v.ap} AP<br/>
          5 sn saldırı {v.aa} · Örnek büyü {v.spell}<br/>Etkin can · fiziksel {v.physical} / büyü {v.magic}<br/>
          {v.skills.map(x=>x.slot+" "+({magic:"büyü",physical:"fiziksel",true:"gerçek",heal:"iyileştirme",shield:"kalkan"}[x.kind])+" "+x.value).join(" · ")||"Yetenek katsayısı yok"}</p>;
      })}
      <p className="my-2 text-zinc-400">Tahmin · Meraki 25.08 arşivi, tahmini yetenek seviyesi, rakip ortalaması. Her yetenek ayrı örnektir. Kesintisiz saldırı ve 200 + %80 AP örnek büyü ayrı ölçülür. Tüm pasifleri ve eklentileri kapsamaz.</p>
      <p>{other.reasons.slice(0,2).join(" · ")}</p>
      <button className="mt-2 text-teal-300" onClick={()=>pin(other.itemId,true)}>Bunu kilitle ve eskisini reddet</button>
    </div>}
  </div>;
}
