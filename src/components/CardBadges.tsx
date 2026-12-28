import React from "react";
import { AugmentRecommendation, OcrCardDetection } from "../types/game";
import { GRADE_STYLE } from "./grades";

interface CardBadgesProps {
  cards: OcrCardDetection[];
  recommendations: AugmentRecommendation[];
}

/** Oyundaki kartların hemen üstüne oturan şerit; tıklamalar oyuna geçer. */
/** Komşu kart mesafesi; rozetler birbirinin üstüne taşmasın. */
const badgeWidth = (cards: OcrCardDetection[]) =>
  cards.length === 3 ? ((cards[2].centerX - cards[0].centerX) / 2) * 94 : 21;

export const CardBadges: React.FC<CardBadgesProps> = ({ cards, recommendations }) => (
  <div className="relative h-full w-full overflow-hidden">
    {cards.map((card) => {
      const rank = recommendations.findIndex((r) => r.augment.id === card.matchedId);
      const rec = recommendations[rank];
      const best = rank === 0;
      const fit = rec?.reasons.find((r) => r !== rec.versus);
      return (
        <div
          key={card.slotIndex}
          style={{ left: `${card.centerX * 100}%`, width: `${badgeWidth(cards)}%` }}
          className="absolute bottom-1 flex -translate-x-1/2 justify-center"
        >
          {rec ? (
            <div
              className={`flex max-w-full items-center gap-2.5 rounded-lg border bg-zinc-950/95 px-3 py-2 ${
                best ? "border-amber-400" : "border-zinc-700"
              }`}
            >
              <span className={`shrink-0 rounded border px-2 py-0.5 text-lg font-bold ${GRADE_STYLE[rec.grade]}`}>
                {rec.grade}
              </span>
              <div className="min-w-0">
                <div className={`truncate text-sm font-semibold ${best ? "text-amber-200" : "text-zinc-200"}`}>
                  {rank + 1}. sıra: {rec.augment.nameTr}
                </div>
                {fit && <div className="truncate text-xs leading-snug text-zinc-300">{fit}</div>}
                {rec.versus && <div className="line-clamp-2 text-xs leading-snug text-rose-200">{rec.versus}</div>}
              </div>
            </div>
          ) : (
            <div className="rounded-lg border border-zinc-700 bg-zinc-950/95 px-3 py-1.5 text-xs text-zinc-300">
              Kart okunamadı
            </div>
          )}
        </div>
      );
    })}
  </div>
);
