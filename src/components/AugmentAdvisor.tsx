import React, { useMemo, useState } from "react";
import { Check, Plus, ScanLine, Search, Sparkles, X } from "lucide-react";
import {
  AugmentCatalogEntry,
  AugmentRecommendation,
  OcrScanResult,
} from "../types/game";
import { BoundSlotPicker } from "./BoundSlotPicker";
import { AbilitySlot, BoundSlotMap, findBoundEntryForAugment } from "../engine/boundSlotState";
import { GRADE_STYLE } from "./grades";

interface AugmentAdvisorProps {
  cardCount: number;
  boundSlots?: BoundSlotMap;
  onSelectBoundSlot?: (slotIndex: number, augmentId: number, slot: AbilitySlot | null) => void;
  catalog: AugmentCatalogEntry[];
  offeredIds: number[];
  pickedAugments: AugmentCatalogEntry[];
  recommendations: AugmentRecommendation[];
  scanning: boolean;
  autoScan: boolean;
  lastScan: OcrScanResult | null;
  scanError: string | null;
  onScanNow: () => void;
  onToggleAutoScan: () => void;
  onSetOfferedSlot: (slotIndex: number, augmentId: number | null) => void;
  onPickAugment: (augment: AugmentCatalogEntry) => void;
  onRemovePicked: (augmentId: number) => void;
}

const TIER_BADGE: Record<string, string> = {
  Prismatic: "text-fuchsia-300 bg-fuchsia-500/15 border-fuchsia-500/30",
  Gold: "text-amber-300 bg-amber-500/15 border-amber-500/30",
  Silver: "text-zinc-300 bg-zinc-700/40 border-zinc-600",
};

const KIND_LABEL: Record<string, { text: string; cls: string }> = {
  augment: { text: "EKLENTI", cls: "border-sky-500/30 bg-sky-500/10 text-sky-300" },
  prismatic_anvil: {
    text: "PRIZMATIK ORS",
    cls: "border-fuchsia-500/40 bg-fuchsia-500/15 text-fuchsia-300",
  },
  legendary_anvil: {
    text: "EFSANEVI ORS",
    cls: "border-amber-500/40 bg-amber-500/15 text-amber-300",
  },
  stat_anvil: {
    text: "NITELIK ORSU",
    cls: "border-emerald-500/40 bg-emerald-500/15 text-emerald-300",
  },
};

export const AugmentAdvisor: React.FC<AugmentAdvisorProps> = ({
  cardCount,
  boundSlots,
  onSelectBoundSlot,
  catalog,
  offeredIds,
  pickedAugments,
  recommendations,
  scanning,
  autoScan,
  lastScan,
  scanError,
  onScanNow,
  onToggleAutoScan,
  onSetOfferedSlot,
  onPickAugment,
  onRemovePicked,
}) => {
  const [activeSlot, setActiveSlot] = useState<number | null>(null);
  const [query, setQuery] = useState("");

  const filteredCatalog = useMemo(() => {
    const q = query.trim().toLocaleLowerCase("tr");
    if (!q) return catalog.slice(0, 12);
    return catalog
      .filter(
        (a) =>
          a.nameTr.toLocaleLowerCase("tr").includes(q) ||
          a.nameEn.toLowerCase().includes(query.trim().toLowerCase())
      )
      .slice(0, 12);
  }, [catalog, query]);

  return (
    <div className="rounded-xl border border-zinc-800 bg-zinc-900/80 p-4">
      <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2 text-xs font-semibold tracking-wider text-zinc-200 uppercase">
          <Sparkles className="h-4 w-4 text-amber-400" />
          <span>Eklenti & Örs (Augment / Anvil) Motoru</span>
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={onToggleAutoScan}
            className={`rounded-lg border px-2.5 py-1.5 text-xs font-medium transition ${
              autoScan
                ? "border-amber-500/50 bg-amber-500/15 text-amber-300"
                : "border-zinc-700 bg-zinc-800/70 text-zinc-400 hover:text-zinc-200"
            }`}
          >
            Otomatik okuma: {autoScan ? "Açık" : "Kapalı"}
          </button>
          <button
            type="button"
            onClick={onScanNow}
            disabled={scanning}
            className="flex items-center gap-1.5 rounded-lg bg-amber-500 px-3 py-1.5 text-xs font-semibold text-zinc-950 transition hover:bg-amber-400 disabled:opacity-50"
          >
            <ScanLine className="h-3.5 w-3.5" />
            <span>{scanning ? "Taranıyor..." : "Kartları Oku (F9)"}</span>
          </button>
        </div>
      </div>

      {/* Active picked augments */}
      <div className="mb-3 flex flex-wrap items-center gap-1.5">
        <span className="text-[11px] font-medium text-zinc-500">Seçili Eklentilerin:</span>
        {pickedAugments.length === 0 ? (
          <span className="text-[11px] text-zinc-600">Henüz seçilmedi</span>
        ) : (
          pickedAugments.map((aug) => (
            <span
              key={aug.id}
              className="inline-flex items-center gap-1 rounded-md border border-amber-500/30 bg-amber-500/10 px-2 py-0.5 text-xs text-amber-200"
            >
              <span>{aug.nameTr}</span>
              <button
                type="button"
                onClick={() => onRemovePicked(aug.id)}
                className="text-amber-400/70 hover:text-amber-200"
                title="Kaldır"
              >
                <X className="h-3 w-3" />
              </button>
            </span>
          ))
        )}
      </div>

      {scanError ? (
        <p className="mb-3 text-xs text-rose-300">{scanError}</p>
      ) : (
        lastScan &&
        lastScan.cards.length > 0 && (
          <p className="mb-3 text-[11px] text-zinc-400">
            {lastScan.captureSource} {lastScan.width}x{lastScan.height}, {lastScan.latencyMs} ms
          </p>
        )
      )}

      <div className={`mb-4 grid gap-2 ${cardCount === 4 ? "grid-cols-2" : "grid-cols-3"}`}>
        {Array.from({ length: cardCount }, (_, slot) => {
          const aug = catalog.find((a) => a.id === offeredIds[slot]);
          const scanCard = lastScan?.cards.find((c) => c.slotIndex === slot);
          return (
            <button
              key={slot}
              type="button"
              onClick={() => {
                setActiveSlot(activeSlot === slot ? null : slot);
                setQuery("");
              }}
              className={`flex flex-col items-start rounded-lg border p-2.5 text-left transition ${
                activeSlot === slot
                  ? "border-amber-400 bg-amber-500/10"
                  : "border-zinc-800 bg-zinc-950/60 hover:border-zinc-700"
              }`}
            >
              <div className="flex w-full items-center justify-between">
                <span className="text-[10px] font-medium text-zinc-500 uppercase">
                  Kart {slot + 1}
                </span>
                {scanCard && (
                  <span
                    className={`font-mono text-[10px] ${
                      scanCard.matchedId ? "text-emerald-400" : "text-rose-400"
                    }`}
                  >
                    %{Math.round(scanCard.confidence * 100)}
                  </span>
                )}
              </div>
              <span className="mt-0.5 text-xs font-semibold text-zinc-100 [overflow-wrap:anywhere]">
                {aug ? aug.nameTr : "Eşleşmedi / Manuel Seç"}
              </span>
              {scanCard ? (
                <span className="mt-1 text-[10px] text-zinc-500 [overflow-wrap:anywhere]">
                  OCR: {scanCard.rawText.replace(/\s+/g, " ") || "(boş)"}
                </span>
              ) : (
                aug && <span className="mt-1 text-[10px] text-zinc-500">{aug.tier}</span>
              )}
            </button>
          );
        })}
      </div>

      {/* Inline manual search picker */}
      {activeSlot !== null && (
        <div className="mb-4 rounded-lg border border-zinc-700 bg-zinc-950 p-3">
          <div className="mb-2 flex items-center gap-2 rounded-md border border-zinc-800 bg-zinc-900 px-2.5 py-1.5">
            <Search className="h-3.5 w-3.5 text-zinc-500" />
            <input
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={`Kart ${activeSlot + 1} için Türkçe veya İngilizce eklenti ara...`}
              className="w-full bg-transparent text-xs text-zinc-100 outline-none placeholder:text-zinc-500"
              autoFocus
            />
            <button
              type="button"
              onClick={() => setActiveSlot(null)}
              className="text-zinc-500 hover:text-zinc-300"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
          <div className="grid max-h-40 grid-cols-2 gap-1.5 overflow-y-auto">
            {filteredCatalog.map((entry) => (
              <button
                key={entry.id}
                type="button"
                onClick={() => {
                  onSetOfferedSlot(activeSlot, entry.id);
                  setActiveSlot(null);
                }}
                className="flex items-center justify-between rounded-md border border-zinc-800/80 bg-zinc-900/70 px-2.5 py-1.5 text-left text-xs hover:border-amber-500/40 hover:bg-zinc-800"
              >
                <span className="truncate font-medium text-zinc-200">{entry.nameTr}</span>
                <span className="ml-2 shrink-0 text-[10px] text-zinc-500">{entry.tier}</span>
              </button>
            ))}
          </div>
        </div>
      )}

      {/* Ranked Augment Output */}
      {recommendations.length === 0 ? (
        <p className="text-xs text-zinc-500">
          Ekrandaki 3 eklentiyi tarat veya yukarıdaki slotlardan seç; motor şampiyon + mevcut eklenti
          + lobi tehditlerine göre en iyi seçimi sıralasın.
        </p>
      ) : (
        <div className="space-y-2.5">
          {recommendations.map((rec) => {
            const boundEntry = findBoundEntryForAugment(boundSlots, rec.augment.id);
            const physicalSlot = boundEntry?.slotIndex ?? offeredIds.indexOf(rec.augment.id);
            const isTop = rec.score>0 && rec.score===recommendations[0]?.score;
            const alreadyPicked = pickedAugments.some((p) => p.id === rec.augment.id);
            return (
              <div
                key={rec.augment.id}
                className={`rounded-xl border p-3 transition ${
                  isTop
                    ? "border-amber-500/50 bg-amber-500/10"
                    : "border-zinc-800 bg-zinc-950/60"
                }`}
              >
                <div className="flex flex-wrap items-start justify-between gap-2">
                  <div className="min-w-0 flex-[1_1_210px] [overflow-wrap:anywhere]">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="font-mono text-xs font-bold text-zinc-400">{rec.score>0?"#"+(1+recommendations.filter(r=>r.score>rec.score).length):"—"}</span>
                      <span className="text-sm font-semibold text-zinc-100">
                        {rec.augment.nameTr}
                      </span>
                      <span
                        className={`rounded border px-1.5 py-0.5 text-[10px] font-semibold ${
                          (KIND_LABEL[rec.augment.kind ?? "augment"] ?? KIND_LABEL.augment).cls
                        }`}
                      >
                        {(KIND_LABEL[rec.augment.kind ?? "augment"] ?? KIND_LABEL.augment).text}
                      </span>
                      <span
                        className={`rounded border px-1.5 py-0.5 text-[10px] font-medium ${
                          TIER_BADGE[rec.augment.tier] ?? TIER_BADGE.Silver
                        }`}
                      >
                        {rec.augment.tier}
                      </span>
                      {isTop && (
                        <span className="rounded bg-amber-500 px-1.5 py-0.5 text-[10px] font-bold text-zinc-950">
                          {rec.score===recommendations[1]?.score?"EŞİT PUAN":"EN YÜKSEK PUAN"}
                        </span>
                      )}
                    </div>
                    <p className="mt-1 text-xs text-zinc-400">{rec.augment.descTr}</p>
                    {rec.spellWarning && <p className="mt-1 text-xs text-amber-300">{rec.spellWarning}</p>}
                    {rec.augment.spellBound === "spell" && physicalSlot >= 0 && onSelectBoundSlot && (
                      <BoundSlotPicker augmentId={rec.augment.id} slotIndex={physicalSlot} currentSlot={boundEntry?.slot ?? null} source={boundEntry?.source ?? "unknown"} confidence={boundEntry?.confidence} onSelect={onSelectBoundSlot} />
                    )}
                  </div>

                  <div className="flex shrink-0 items-center gap-2">
                    <div
                      className={`rounded-lg border px-2 py-1 text-center ${GRADE_STYLE[rec.grade]}`}
                    >
                      <div className="text-lg leading-tight font-bold tabular-nums">{rec.score}</div>
                    </div>
                    <button
                      type="button"
                      onClick={() => onPickAugment(rec.augment)}
                      disabled={alreadyPicked}
                      className="flex items-center gap-1 rounded-lg border border-zinc-700 bg-zinc-800 px-2.5 py-1.5 text-xs font-medium text-zinc-200 hover:border-amber-400 hover:text-amber-300 disabled:opacity-40"
                    >
                      {alreadyPicked ? <Check className="h-3.5 w-3.5" /> : <Plus className="h-3.5 w-3.5" />}
                      <span>{alreadyPicked ? "Seçili" : "Aldım"}</span>
                    </button>
                  </div>
                </div>

                <p className="mt-2 text-xs leading-relaxed text-zinc-200 [overflow-wrap:anywhere]">{rec.evidence&&<span className="text-amber-200">{rec.evidence} · </span>}{rec.reasons[0]}</p>
                {rec.reasons.length > 1 && (
                  <details className="mt-2 text-xs">
                    <summary className="cursor-pointer text-amber-200">Puan ayrıntıları</summary>
                    <div className="mt-2 max-h-64 space-y-2 overflow-y-auto rounded bg-zinc-950/70 p-2 leading-relaxed text-zinc-300 [overflow-wrap:anywhere]">
                      {rec.reasons.slice(1).map((r, i) => <p key={i}>{r}</p>)}
                    </div>
                  </details>
                )}
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
};
