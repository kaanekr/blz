import React from "react";
import { Coins, Download, Sword } from "lucide-react";
import { BuildProfile } from "../engine/buildProfile";
import { BuildPicker } from "./BuildPicker";
import { BuildStyle, ItemRecommendation, RecommendationPriority } from "../types/game";

interface ItemAdvisorProps {
  items: ItemRecommendation[];
  build: BuildProfile;
  buildStyle: BuildStyle;
  onChangeStyle: (style: BuildStyle) => void;
  hasPlayers: boolean;
  /** Gerçek maç verisinin durumu; Arena'da boştur. */
  dataStatus: string;
  currentGold: number;
  exportMessage: string | null;
  exporting: boolean;
  onExportToLcu: () => void;
  /** Yalnızca simülasyonda verilir. */
  onBuy?: (itemId: number) => void;
}

const PRIORITY_STYLE: Record<RecommendationPriority, string> = {
  "ZORUNLU KONTRA": "border-rose-500/40 bg-rose-500/15 text-rose-300",
  "AUGMENT SINERJISI": "border-fuchsia-500/40 bg-fuchsia-500/15 text-fuchsia-300",
  SAVUNMA: "border-sky-500/40 bg-sky-500/15 text-sky-300",
  CEKIRDEK: "border-zinc-700 bg-zinc-800 text-zinc-300",
};

export const ItemAdvisor: React.FC<ItemAdvisorProps> = ({
  items,
  build,
  buildStyle,
  onChangeStyle,
  hasPlayers,
  dataStatus,
  currentGold,
  exportMessage,
  exporting,
  onExportToLcu,
  onBuy,
}) => {
  return (
    <div className="rounded-xl border border-zinc-800 bg-zinc-900/80 p-4">
      <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2 text-xs font-semibold tracking-wider text-zinc-200 uppercase">
          <Sword className="h-4 w-4 text-amber-400" />
          <span>Alım Sırası</span>
        </div>

        <div className="flex items-center gap-2">
          <span className="inline-flex items-center gap-1 rounded-md border border-zinc-800 bg-zinc-950 px-2 py-1 font-mono text-xs text-amber-300">
            <Coins className="h-3.5 w-3.5" />
            {Math.round(currentGold)}g
          </span>
          <button
            type="button"
            onClick={onExportToLcu}
            disabled={exporting || !hasPlayers || !items.length}
            className="flex items-center gap-1.5 rounded-lg border border-zinc-700 bg-zinc-800 px-2.5 py-1.5 text-xs font-medium text-zinc-200 transition hover:border-amber-400 hover:text-amber-300"
          >
            <Download className="h-3.5 w-3.5" />
            <span>{exporting ? "Doğrulanıyor…" : "Eşyaları aktar"}</span>
          </button>
        </div>
      </div>

      {hasPlayers && <BuildPicker champ={build.native} value={buildStyle} onChange={onChangeStyle} />}

      {hasPlayers && (
        <p className="mb-3 text-xs text-zinc-400">
          Build yönün: <strong className="text-amber-300">{build.direction}</strong>{" "}
          <span className="text-zinc-500">
            {buildStyle !== "auto" ? "(senin seçimin)" : build.fromItems ? "(eşyalarından okundu)" : `(${build.champ.name} varsayılanı)`}
          </span>
          {dataStatus && <span className="block text-zinc-500">{dataStatus}</span>}
          {!build.champ.curated && (
            <span className="block text-zinc-500">
              {build.champ.name} için ayrıntılı profil yok; öneriler genel rol bilgisine dayanıyor.
            </span>
          )}
        </p>
      )}

      {exportMessage && (
        <div className="mb-3 rounded-lg border border-zinc-700 bg-zinc-950 px-3 py-1.5 text-xs text-zinc-300">
          {exportMessage}
        </div>
      )}

      {items.length === 0 ? (
        <p className="text-xs text-zinc-500">
          Maç başladığında build'ine ve rakiplere göre alım sırası burada listelenir.
        </p>
      ) : (
        <div className="space-y-2">
          {items.map((item, idx) => (
            <div
              key={item.itemId}
              className="rounded-xl border border-zinc-800/90 bg-zinc-950/70 p-3 transition hover:border-zinc-700"
            >
              <div className="flex items-center justify-between gap-2">
                <div className="flex flex-wrap items-center gap-2">
                  <span className="font-mono text-xs text-zinc-500">#{idx + 1}</span>
                  <span className="text-sm font-semibold text-zinc-100">{item.nameTr}</span>
                  <span
                    className={`rounded border px-1.5 py-0.5 text-[10px] font-semibold ${
                      PRIORITY_STYLE[item.priority]
                    }`}
                  >
                    {item.priority}
                  </span>
                </div>

                <div className="flex shrink-0 items-center gap-2">
                  <span
                    className={`font-mono text-xs ${
                      item.affordable ? "font-semibold text-emerald-400" : "text-zinc-500"
                    }`}
                  >
                    {item.remainingCost}g {item.affordable ? "(Alınır)" : ""}
                  </span>
                  <span className="rounded-md bg-zinc-800 px-2 py-0.5 font-mono text-xs font-bold text-amber-300">
                    {item.score}
                  </span>
                  {onBuy && (
                    <button
                      type="button"
                      onClick={() => onBuy(item.itemId)}
                      className="rounded-md bg-amber-500 px-2 py-0.5 text-xs font-semibold text-zinc-950 hover:bg-amber-400"
                    >
                      Al
                    </button>
                  )}
                </div>
              </div>

              <div className="mt-1.5 space-y-0.5">
                {item.reasons.map((reason, i) => (
                  <p key={i} className="text-xs text-zinc-400">
                    - {reason}
                  </p>
                ))}
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
};
