import React from "react";
import { cap,capKey,usage } from "../services/coachUsage";
import { Bot } from "lucide-react";
import { CoachAdvice } from "../engine/coach";
import type { Topic, Turn } from "../engine/coachChat";

interface CoachPanelProps {
  provider:string;
  source: string;
  enabled: boolean;
  /** Canlı maç ya da simülasyon verisi var mı? Yoksa modele sorulacak bir şey de yoktur. */
  hasMatch: boolean;
  loading: boolean;
  advice: CoachAdvice | null;
  error: string;
  instant: string;
  topics: Topic[];
  history: Turn[];
  pending: string;
  onAsk: (question?: string) => void;
  onClear: () => void;
  onOpenSettings: () => void;
}

const Verdict: React.FC<{ agrees: boolean }> = ({ agrees }) => (
  <span
    className={`rounded border px-1.5 py-0.5 text-[10px] font-semibold ${
      agrees
        ? "border-zinc-700 bg-zinc-800 text-zinc-400"
        : "border-sky-500/40 bg-sky-500/15 text-sky-300"
    }`}
  >
    {agrees ? "motorla aynı" : "motordan farklı"}
  </span>
);

export const CoachPanel: React.FC<CoachPanelProps> = ({
  provider,
  source,
  enabled,
  hasMatch,
  loading,
  advice,
  error,
  instant,
  topics, history, pending, onClear,
  onAsk,
  onOpenSettings,
}) => {
  const [draft,setDraft]=React.useState("");
  const [,rerender]=React.useReducer(n=>n+1,0);
  React.useEffect(()=>{
    const refresh=()=>rerender();
    window.addEventListener("blz-usage",refresh);
    return ()=>window.removeEventListener("blz-usage",refresh);
  },[]);
  const u=usage(provider);
  const [search,setSearch]=React.useState("");
  const input=React.useRef<HTMLTextAreaElement>(null);
  const log=React.useRef<HTMLDivElement>(null);
  React.useEffect(()=>{
    if(log.current) log.current.scrollTop=log.current.scrollHeight;
  },[history,pending]);
  const query=search.toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g,"").replace(/ı/g,"i").replace(/[^a-z0-9]/g,"");
  const matches=query ? topics.filter(t=>t.terms.some(n=>n.includes(query))).slice(0,8) : [];
  const send=()=>{
    if(!draft.trim()||loading||!enabled||!hasMatch)return;
    onAsk(draft.trim());
    setDraft("");
  };
  return (
  <div className="rounded-xl border border-zinc-800 bg-zinc-900/80 p-4">
    <div className="flex items-center justify-between gap-2">
      <div className="flex items-center gap-2 text-xs font-semibold tracking-wider text-zinc-300">
        <Bot className="h-4 w-4 text-amber-400" />
        <span>AI KOÇ ({source})</span>
      </div>
      <button
        type="button"
        onClick={enabled ? ()=>onAsk() : onOpenSettings}
        disabled={loading || (enabled && !hasMatch)}
        className="rounded-lg border border-zinc-700 bg-zinc-800 px-3 py-1 text-xs font-medium text-zinc-200 hover:border-amber-400 hover:text-amber-300 disabled:opacity-50"
      >
        {loading ? "Düşünüyor..." : enabled ? "Genel öneri" : "LLM Ayarla"}
      </button>
    </div>

    <details className="mt-2 text-xs text-zinc-400">
      <summary className="cursor-pointer">Bugün · {provider} · {u.requests} / {cap(provider)} istek</summary>
      <label>Günlük sınır (0 kapatır) <input type="number" min={0} max={10000} key={provider} defaultValue={cap(provider)}
        className="w-20 rounded bg-zinc-800 p-1" onChange={e=>{if(e.target.value && e.target.validity.valid){localStorage.setItem(capKey(provider),e.target.value);rerender();}}}/></label>
      <p>Sağlayıcının bildirdiği token · {u.total} toplam · {u.input} giriş · {u.output} çıkış · {u.thinking} düşünme</p>
      {!!u.unknown && <p>{u.unknown} istekte kullanım bilinmiyor. Yaklaşık giriş {u.estimatedInput} token (4 karakter/token tahmini).</p>}
      <p>Yerel sayaç başarısız denemeleri de sayar. Hesabın kalan kotasını göstermez.</p>
    </details>
    {(history.length>0 || pending) && <>
      <div ref={log} role="log" aria-label="Koç sohbeti" className="mt-3 max-h-64 space-y-3 overflow-y-auto text-sm leading-relaxed [overflow-wrap:anywhere]">
        {history.map((turn,i)=><div key={i}>
          <p className="ml-6 rounded-lg bg-sky-950/70 px-3 py-2 text-sky-100">{turn.question}</p>
          <p className="mt-1.5 whitespace-pre-line text-zinc-200">{turn.answer}</p>
        </div>)}
        {pending && <p className="ml-6 rounded-lg bg-sky-950/70 px-3 py-2 text-sky-100">{pending}</p>}
      </div>
      <div className="mt-1 flex justify-end gap-3 text-xs text-zinc-400">
        {!loading && pending && <button onClick={()=>{setDraft(pending);input.current?.focus();}}>Soruyu düzenle</button>}
        <button disabled={loading} onClick={onClear}>Sohbeti temizle</button>
      </div>
    </>}
    {enabled && hasMatch && <div className="mt-3 space-y-2">
      <details className="text-xs text-zinc-300">
        <summary className="cursor-pointer text-teal-300">Eşya veya eklenti ekle</summary>
        <input type="search" aria-label="Eşya veya eklenti ara" placeholder="Türkçe veya İngilizce ara" value={search}
          onChange={e=>setSearch(e.target.value)} className="my-2 w-full rounded bg-zinc-950 p-2"/>
        <div className="flex flex-wrap gap-1">
          {matches.map(t=><button key={t.kind+t.id} className="rounded bg-zinc-800 px-2 py-1 hover:bg-zinc-700"
            onClick={()=>{setDraft(d=>(d.trim()+" "+t.name+" ").trimStart().slice(0,500));setSearch("");input.current?.focus();}}>
            {t.kind} · {t.name}</button>)}
          {query&&!matches.length && <span>Bu modda eşleşme yok.</span>}
        </div>
      </details>
      <textarea ref={input} rows={2} maxLength={500} value={draft} aria-label="Koça sor"
        onChange={e=>setDraft(e.target.value)}
        onKeyDown={e=>{if(e.key==="Enter"&&!e.shiftKey&&!e.nativeEvent.isComposing){e.preventDefault();send();}}}
        placeholder="Çelikyürek bu maçta iş yapar mı? Evreka mı, Mücevherli Eldiven mi?"
        className="w-full resize-y rounded-lg border border-zinc-700 bg-zinc-950 p-2 text-sm text-zinc-100 focus:border-teal-400"/>
      <div className="flex items-center justify-between gap-2">
        <span className="text-[11px] text-zinc-400">{loading&&pending?"Koç sorunu değerlendiriyor…":"Enter ile gönder · Shift+Enter ile yeni satır"}</span>
        <button onClick={send} disabled={loading||!draft.trim()} className="shrink-0 rounded-lg bg-teal-300 px-3 py-1.5 text-xs font-semibold text-zinc-950 disabled:opacity-40">Koça sor</button>
      </div>
    </div>}
    {instant && <p className="mt-2 text-xs text-emerald-300">Güncel yerel öneri · {instant}</p>}
    {error && <p className="mt-2 text-xs leading-relaxed text-amber-300">{error}</p>}

    {advice ? (
      <div className="mt-3 space-y-3 text-xs leading-relaxed text-zinc-300">
        {advice.card && (
          <div>
            <div className="flex flex-wrap items-center gap-2">
              <span className="text-zinc-500">Kart:</span>
              <strong className="text-amber-200">{advice.card.rec.augment.nameTr}</strong>
              <Verdict agrees={advice.card.agrees} />
            </div>
            <p className="text-zinc-400">{advice.card.why}</p>
          </div>
        )}
        {advice.buys.length > 0 && (
          <ol className="space-y-1.5">
            {advice.buys.map(({ rec, why, agrees }, i) => (
              <li key={rec.itemId}>
                <div className="flex flex-wrap items-center gap-2">
                  <span className="text-zinc-500">{i + 1}. alım:</span>
                  <strong className="text-zinc-100">{rec.nameTr}</strong>
                  <span className="font-mono text-[11px] text-zinc-500">{rec.remainingCost}g</span>
                  <Verdict agrees={agrees} />
                </div>
                <p className="text-zinc-400">{why}</p>
              </li>
            ))}
          </ol>
        )}
        {advice.play && (
          <p>
            <span className="font-semibold text-emerald-300">Nasıl oyna: </span>
            {advice.play}
          </p>
        )}
        {advice.danger && (
          <p>
            <span className="font-semibold text-red-300">Dikkat: </span>
            {advice.danger}
          </p>
        )}
        {advice.dropped > 0 && (
          <p className="text-[11px] text-zinc-500">
            Maçta olmayan bir eşya ya da şampiyondan söz eden {advice.dropped} cümle çıkarıldı.
          </p>
        )}
      </div>
    ) : (
      !error && !history.length && !pending && (
        <p className="mt-2 text-xs leading-relaxed text-zinc-400">
          {!hasMatch
            ? "Maç başlayınca sorabilirsin."
            : loading
              ? "Eşya ve eklenti etkilerini rakiplerle karşılaştırıyor. AGY ile yarım dakikayı bulabilir."
              : "Sorunla birlikte maç bilgileri seçili modele gider. Takip sorularında son üç konuşma kullanılır."}
        </p>
      )
    )}
  </div>
);
};
