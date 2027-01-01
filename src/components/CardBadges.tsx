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
  cards.length < 2 ? 21 : Math.min(...cards.slice(1).map((c, i) => c.centerX - cards[i].centerX)) * 94;

export const CardBadges: React.FC<CardBadgesProps> = ({ cards, recommendations }) => (
  <div className="relative h-full w-full overflow-hidden">
    {cards.map((card) => {
      const rank = recommendations.findIndex((r) => r.augment.id === card.matchedId);
      const rec = recommendations[rank];
      const best = rec && rec.score>0 && rec.score===recommendations[0]?.score;
      return (
        <div
          key={card.slotIndex}
          style={{ left: `${card.centerX * 100}%`, width: `${badgeWidth(cards)}%` }}
          className="absolute bottom-1 flex -translate-x-1/2 justify-center"
        >
          {rec ? (
            <div
              className={`flex max-w-full items-center rounded-lg border bg-zinc-950/95 ${cards.length === 4 ? "gap-1 px-1 py-1" : "gap-2.5 px-3 py-2"} ${
                best ? "border-amber-400" : "border-zinc-700"
              }`}
            >
              <span className={`shrink-0 rounded border px-2 py-0.5 text-lg font-bold ${GRADE_STYLE[rec.grade]}`}>
                {rec.score}
              </span>
              <div className="min-w-0">
                <div className={`text-[clamp(11px,1vw,14px)] leading-tight font-semibold [overflow-wrap:anywhere] ${best ? "text-amber-200" : "text-zinc-200"}`}>
                  {rec.score>0?"#"+(1+recommendations.filter(r=>r.score>rec.score).length):"—"} · {rec.augment.nameTr}
                </div>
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
