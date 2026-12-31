import React from "react";
import { Bot } from "lucide-react";
import { CoachAdvice } from "../engine/coach";

interface CoachPanelProps {
  source: string;
  enabled: boolean;
  /** Canlı maç ya da simülasyon verisi var mı? Yoksa modele sorulacak bir şey de yoktur. */
  hasMatch: boolean;
  loading: boolean;
  advice: CoachAdvice | null;
  error: string;
  instant: string;
  onAsk: () => void;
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
  source,
  enabled,
  hasMatch,
  loading,
  advice,
  error,
  instant,
  onAsk,
  onOpenSettings,
}) => (
  <div className="rounded-xl border border-zinc-800 bg-zinc-900/80 p-4">
    <div className="flex items-center justify-between gap-2">
      <div className="flex items-center gap-2 text-xs font-semibold tracking-wider text-zinc-300">
        <Bot className="h-4 w-4 text-amber-400" />
        <span>AI KOÇ ({source})</span>
      </div>
      <button
        type="button"
        onClick={enabled ? onAsk : onOpenSettings}
        disabled={loading || (enabled && !hasMatch)}
        className="rounded-lg border border-zinc-700 bg-zinc-800 px-3 py-1 text-xs font-medium text-zinc-200 hover:border-amber-400 hover:text-amber-300 disabled:opacity-50"
      >
        {loading ? "Düşünüyor..." : enabled ? "Koça Sor" : "LLM Ayarla"}
      </button>
    </div>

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
      !error && (
        <p className="mt-2 text-xs leading-relaxed text-zinc-400">
          {!hasMatch
            ? "Maç başlayınca sorabilirsin."
            : loading
              ? "Eşya ve eklenti etkilerini rakiplerle karşılaştırıyor. AGY ile yarım dakikayı bulabilir."
              : "Kartını, sıradaki alımlarını ve bu rakiplere karşı nasıl oynayacağını söyler; motordan ayrıldığı yeri işaretler."}
        </p>
      )
    )}
  </div>
);
