import React from "react";
import { Flag, X } from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import { isTauriRuntime } from "../services/tauriBridge";
import type { Choice,ReviewKind } from "../engine/review";

type Review={kind:ReviewKind; choices:Choice[]; second:number};
export function ReviewButton({kind,capture}:{kind:ReviewKind;capture:()=>Review}){
  const [result,setResult]=React.useState<Review>();
  const [status,setStatus]=React.useState("");
  const [busy,setBusy]=React.useState(false);
  const label=kind==="item"?"Eşya":"Eklenti";
  async function save(){
    setBusy(true);
    setStatus("Kaydediliyor…");
    try{
      const report=capture();
      setResult(report);
      if(isTauriRuntime()){
        const path=await invoke<string>("save_review",{report});
        setStatus("Kaydedildi · "+path);
      } else {
        const key="blz_review_"+Date.now()+"_"+kind;
        localStorage.setItem(key,JSON.stringify(report));
        setStatus("Bu tarayıcıya kaydedildi · "+key);
      }
    } catch(e){setStatus("Kayıt başarısız · "+String(e));}
    finally{setBusy(false);}
  }
  return <div className="mb-2 text-xs">
    <button type="button" disabled={busy} onClick={save} title="Maçın bu anını cihazına kaydet ve seçenekleri karşılaştır"
      className="flex items-center gap-2 rounded-lg border border-amber-700/60 bg-amber-950/30 px-3 py-2 text-amber-200 hover:bg-amber-900/50">
      <Flag size={14}/>{label} önerisini bildir</button>
    {status && <div role="status" className="mt-2 rounded-lg border border-zinc-700 bg-zinc-900 p-3 text-zinc-200">
      <button aria-label="Karşılaştırmayı kapat" disabled={busy} className="float-right" onClick={()=>setStatus("")}><X size={16}/></button>
      {result && <>
        <strong>{Math.floor(result.second/60)}:{String(result.second%60).padStart(2,"0")} · {kind==="item"?"Sıradaki büyük eşya için alternatifler":"Sunulan eklentiler"}</strong>
        {result.choices.length>1 && <p className="mt-2 text-emerald-200">
          {result.choices[0].score===result.choices[1].score ? "İlk iki seçenek eşit puanda." :
            result.choices[0].name+" ikinci seçeneğin "+(result.choices[0].score-result.choices[1].score)+" puan önünde."}
        </p>}
        {result.choices.slice(0,3).map((c,i)=><div key={i} className="mt-2 border-t border-zinc-800 pt-2">
          <span className={i===0?"text-emerald-300":"text-sky-200"}>{i+1}. {c.name} · {c.score} puan {c.cost!==undefined && " · "+c.cost+" altın"}</span>
          <p className="mt-1 leading-relaxed">{c.reasons.slice(0,3).join(" · ")}</p>
        </div>)}
        {result.choices.length<2 && <p>Karşılaştırmak için yeterli seçenek yok.</p>}
      </>}
      <p className="mt-2 break-all text-zinc-400">{status}</p>
    </div>}
  </div>;
}
