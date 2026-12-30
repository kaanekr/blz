import React, { useEffect, useRef } from "react";
import { Lock, LockOpen, ScanLine, X } from "lucide-react";
import {
  AugmentCatalogEntry,
  AugmentRecommendation,
  ItemRecommendation,
  LiveGameSnapshot,
  ThreatProfile,
} from "../types/game";
import { fitOverlayHeight, rememberOverlayPosition } from "../services/tauriBridge";
import { GRADE_STYLE } from "./grades";
import { BoundSlotPicker } from "./BoundSlotPicker";
import { AbilitySlot, BoundSlotMap, findBoundEntryForAugment } from "../engine/boundSlotState";

interface OverlayViewProps {
  snapshot: LiveGameSnapshot;
  threats: ThreatProfile;
  items: ItemRecommendation[];
  augments: AugmentRecommendation[];
  direction: string;
  /** Build yönünü sıradakine geçirir. */
  onNextStyle: () => void;
  pickedAugments: AugmentCatalogEntry[];
  onPickAugment: (augment: AugmentCatalogEntry) => void;
  onRemovePicked: (id: number) => void;
  /** Kart ekranı şu an açık mı? Kapandıysa hangisinin alındığı sorulur. */
  cardsOpen: boolean;
  scanError: string | null;
  scanning: boolean;
  onScanNow: () => void;
  locked: boolean;
  onToggleLock: () => void;
  boundSlots?: BoundSlotMap;
  onSelectBoundSlot?: (slotIndex: number, augmentId: number, slot: AbilitySlot | null) => void;
}

const LABEL = "text-[11px] font-semibold text-zinc-400";

export const OverlayView: React.FC<OverlayViewProps> = ({
  snapshot,
  threats,
  items,
  augments,
  direction,
  onNextStyle,
  pickedAugments,
  onPickAugment,
  onRemovePicked,
  cardsOpen,
  scanError,
  scanning,
  onScanNow,
  locked,
  onToggleLock,
  boundSlots,
  onSelectBoundSlot,
}) => {
  const root = useRef<HTMLDivElement>(null);

  // Pencere içeriği kadar yer kaplar; boş saydam alan oyundaki tıklamaları yutmaz.
  useEffect(() => {
    const el = root.current;
    if (!el) return;
    const observer = new ResizeObserver(() => void fitOverlayHeight(el.offsetHeight));
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    let disposed = false;
    let cleanup: (() => void) | undefined;
    void rememberOverlayPosition().then((fn) => {
      if (disposed) fn();
      else cleanup = fn;
    });
    return () => {
      disposed = true;
      cleanup?.();
    };
  }, []);

  return (
    <div
      ref={root}
      className={`overflow-hidden rounded-xl border bg-zinc-950/90 text-zinc-100 ${
        locked ? "border-zinc-800" : "border-amber-500/50"
      }`}
    >
      <div
        data-tauri-drag-region
        className={`flex items-center justify-between gap-2 border-b border-zinc-800 px-3 py-2 ${locked ? "" : "cursor-move"}`}
      >
        <div data-tauri-drag-region className="min-w-0 truncate text-xs">
          <span className="pointer-events-none font-bold text-amber-300">{snapshot.activeChampion || "BLZ"}</span>
          {!snapshot.activeChampion || locked ? (
            <span className="pointer-events-none ml-1.5 text-zinc-400">
              {snapshot.activeChampion ? direction : "Maç bekleniyor"}
            </span>
          ) : (
            <button
              type="button"
              onClick={onNextStyle}
              title="Build yönünü değiştir"
              className="ml-1.5 rounded bg-zinc-800 px-1.5 py-1 text-[11px] text-zinc-200 hover:bg-zinc-700"
            >
              {direction} ▸
            </button>
          )}
        </div>
        {locked ? (
          <span className="flex shrink-0 items-center gap-1 text-[11px] text-zinc-400">
            <Lock className="h-3 w-3" /> F10
          </span>
        ) : (
          <div className="flex shrink-0 items-center gap-1">
            <button
              type="button"
              onClick={onScanNow}
              disabled={scanning}
              title="Kartları şimdi oku (F9)"
              className="flex items-center gap-1 rounded bg-zinc-800 px-1.5 py-1 text-[11px] text-zinc-200 hover:bg-zinc-700 disabled:opacity-50"
            >
              <ScanLine className="h-3 w-3" /> {scanning ? "Okunuyor" : "F9"}
            </button>
            <button
              type="button"
              onClick={onToggleLock}
              title="Kilitle: tıklamalar oyuna geçer. F10 ile geri açılır."
              className="flex items-center gap-1 rounded bg-zinc-800 px-1.5 py-1 text-[11px] text-zinc-200 hover:bg-zinc-700"
            >
              <LockOpen className="h-3 w-3" /> F10
            </button>
          </div>
        )}
      </div>

      <div className="space-y-2.5 px-3 py-2.5">
        {scanError && <p className="text-[11px] leading-snug text-rose-300">{scanError}</p>}

        {augments.length > 0 && (
          <section>
            <div className={LABEL}>{cardsOpen ? "Kartlar" : "Hangisini aldın?"}</div>
            <div className="mt-1 space-y-1">
              {augments.map((rec, i) => {
                const boundEntry = findBoundEntryForAugment(boundSlots, rec.augment.id);
                const physicalSlotIndex = boundEntry?.slotIndex ?? i;
                return (
                <div
                  key={rec.augment.id}
                  role="button"
                  tabIndex={0}
                  data-augment-id={rec.augment.id}
                  data-rank-index={i}
                  data-physical-slot={boundEntry?.slotIndex ?? -1}
                  title="Aldıysan tıkla; sonraki öneriler buna göre değişir"
                  onClick={() => onPickAugment(rec.augment)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" || e.key === " ") {
                      e.preventDefault();
                      onPickAugment(rec.augment);
                    }
                  }}
                  className={`flex w-full cursor-pointer items-start gap-2 rounded-md px-1.5 py-1 text-left hover:bg-zinc-800 ${
                    i === 0 ? "bg-amber-500/10" : ""
                  }`}
                >
                  <span
                    className={`w-7 shrink-0 rounded border text-center text-[11px] leading-5 font-bold ${GRADE_STYLE[rec.grade]}`}
                  >
                    {rec.grade}
                  </span>
                  <span className="min-w-0">
                    <span className={`block truncate text-xs font-semibold ${i === 0 ? "text-amber-200" : "text-zinc-200"}`}>
                      {rec.augment.nameTr}
                    </span>
                    {cardsOpen && (
                      <>
                        <span className="line-clamp-1 text-[11px] leading-snug text-zinc-400">
                          {rec.reasons.find((r) => r !== rec.versus)}
                        </span>
                        {rec.versus && (
                          <span className="line-clamp-2 text-[11px] leading-snug text-rose-200">{rec.versus}</span>
                        )}
                        {rec.augment.spellBound === "spell" && onSelectBoundSlot && !locked && (
                          <span onClick={(e) => e.stopPropagation()} onKeyDown={(e) => e.stopPropagation()}>
                            <BoundSlotPicker
                              augmentId={rec.augment.id}
                              slotIndex={physicalSlotIndex}
                              currentSlot={boundEntry?.slot ?? rec.resolvedSlot?.slot ?? null}
                              source={boundEntry?.source ?? rec.resolvedSlot?.source ?? "unknown"}
                              confidence={boundEntry?.confidence ?? rec.resolvedSlot?.confidence}
                              onSelect={onSelectBoundSlot}
                            />
                          </span>
                        )}
                      </>
                    )}
                  </span>
                </div>
                );
              })}
            </div>
          </section>
        )}

        {items.length > 0 && (
          <section>
            <div className={`flex justify-between ${LABEL}`}>
              <span>Sıradaki eşya</span>
              <span className="font-mono text-amber-300">{Math.round(snapshot.currentGold)} altın</span>
            </div>
            <div className="mt-1 space-y-1.5">
              {items.slice(0, 3).map((item) => (
                <div key={item.itemId}>
                  <div className="flex items-baseline justify-between gap-2 text-xs">
                    <span className="truncate font-semibold">{item.nameTr}</span>
                    <span className={`shrink-0 font-mono text-[11px] ${item.affordable ? "text-emerald-300" : "text-zinc-400"}`}>
                      {item.affordable
                        ? "alınabilir"
                        : `${Math.ceil(item.remainingCost - snapshot.currentGold)} eksik`}
                    </span>
                  </div>
                  <p className="line-clamp-1 text-[11px] text-zinc-400">{item.reasons[0]}</p>
                </div>
              ))}
            </div>
          </section>
        )}

        {threats.summaryTags.length > 0 && (
          <p className="text-[11px] leading-snug text-rose-200">{threats.summaryTags.slice(0, 3).join(" · ")}</p>
        )}

        {pickedAugments.length > 0 && (
          <div className="flex flex-wrap gap-1">
            {pickedAugments.map((a) => (
              <button
                key={a.id}
                type="button"
                title="Yanlışsa tıkla, kaldır"
                onClick={() => onRemovePicked(a.id)}
                className="flex items-center gap-1 rounded bg-zinc-800 px-1.5 py-0.5 text-[11px] text-zinc-300 hover:text-rose-300"
              >
                {a.nameTr}
                {!locked && <X className="h-2.5 w-2.5" />}
              </button>
            ))}
          </div>
        )}
      </div>
    </div>
  );
};
