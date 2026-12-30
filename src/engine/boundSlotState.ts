import { OcrCardDetection } from "../types/game";

export type AbilitySlot = "Q" | "W" | "E" | "R";
export type BoundSource = "ocr" | "manual" | "verified" | "unknown";

export interface BoundSlotEntry {
  slotIndex: number;
  augmentId: number;
  slot: AbilitySlot | null;
  source: BoundSource;
  confidence?: number;
  /** OCR'ın bu kartta ilk/son okuduğu bağlı tuş (gerçek yetenek değişimini ayırt etmek için). */
  ocrBoundSlot?: AbilitySlot | null;
  /** Aynı teklif grubunu ayırt etmek için: farklı üçlüde aynı kart gelirse eski manuel seçim sıfırlanır. */
  offerSignature?: string;
  /** Gövde metni değişirse (farklı yeteneğe bağlanmışsa) eski manuel seçim sıfırlanır. */
  bodySignature?: string;
}

export type BoundSlotMap = Record<number, BoundSlotEntry>;

const normalizeSig = (s?: string) =>
  String(s || "")
    .replace(/[İIıÍíÌìÎîÏï]/g, "i")
    .replace(/[Şş]/g, "s")
    .replace(/[Ğğ]/g, "g")
    .replace(/[ÜüÚúÙùÛû]/g, "u")
    .replace(/[ÖöÓóÒòÔô]/g, "o")
    .replace(/[Çç]/g, "c")
    .replace(/[1|]/g, "i")
    .replace(/0/g, "o")
    .toLowerCase()
    .replace(/[^a-z0-9]/g, " ")
    .replace(/\s+/g, " ")
    .trim();

function levenshtein(a: string, b: string): number {
  const m = a.length;
  const n = b.length;
  if (m === 0) return n;
  if (n === 0) return m;
  let prev = Array.from({ length: n + 1 }, (_, i) => i);
  let curr = new Array<number>(n + 1);
  for (let i = 1; i <= m; i++) {
    curr[0] = i;
    const ca = a.charCodeAt(i - 1);
    for (let j = 1; j <= n; j++) {
      const cost = ca === b.charCodeAt(j - 1) ? 0 : 1;
      curr[j] = Math.min(prev[j] + 1, curr[j - 1] + 1, prev[j - 1] + cost);
    }
    const tmp = prev;
    prev = curr;
    curr = tmp;
  }
  return prev[n];
}

function isSameBodyText(prevSig: string | undefined, nextSig: string): boolean {
  if (!prevSig || !nextSig) return true;
  if (prevSig === nextSig) return true;
  const maxLen = Math.max(prevSig.length, nextSig.length);
  const tolerance = Math.max(2, Math.floor(maxLen * 0.08));
  return levenshtein(prevSig, nextSig) <= tolerance;
}

export function buildOfferSignature(detections: OcrCardDetection[]): string {
  return detections
    .slice()
    .sort((a, b) => a.slotIndex - b.slotIndex)
    .map((d) => `${d.slotIndex}:${d.matchedId ?? 0}`)
    .join("|");
}

/**
 * OCR tarama sonuçlarıyla eldeki bağlı tuş durumunu uzlaştırır:
 * - Kart ekranı kapandıysa (`cardsOpen === false` veya boş tarama) tüm seçimleri temizler.
 * - Kart yenilendiğinde, teklif grubu değiştiğinde veya kartın gövde metni değiştiğinde eski manuel tuşu temizler.
 * - Aynı teklif ve aynı gövdede aynı kart duruyorsa kullanıcının manuel seçimini korur.
 */
export function reconcileBoundSlots(
  prev: BoundSlotMap,
  detections: OcrCardDetection[],
  opts?: { cardsOpen?: boolean }
): BoundSlotMap {
  if (opts?.cardsOpen === false || detections.length === 0) {
    return {};
  }
  const offerSignature = buildOfferSignature(detections);
  const changedSlots = detections.filter(
    (d) => d.matchedId != null && prev[d.slotIndex] && prev[d.slotIndex].augmentId !== d.matchedId
  ).length;
  const isNewOfferScreen = changedSlots >= 2;

  const next: BoundSlotMap = {};
  for (const det of detections) {
    if (det.matchedId == null) continue;
    const bodySignature = normalizeSig(det.bodyText);
    const existing = prev[det.slotIndex];
    const sameBody = isSameBodyText(existing?.bodySignature, bodySignature);
    const ocrSlotChanged = Boolean(
      existing?.ocrBoundSlot &&
        det.boundSlot &&
        det.boundSlot !== existing.ocrBoundSlot &&
        (det.boundConfidence ?? 0) >= 0.78
    );

    if (!isNewOfferScreen && existing && existing.augmentId === det.matchedId && existing.source === "manual" && sameBody && !ocrSlotChanged) {
      next[det.slotIndex] = {
        ...existing,
        slotIndex: det.slotIndex,
        ocrBoundSlot: existing.ocrBoundSlot ?? det.boundSlot ?? null,
        offerSignature,
      };
      continue;
    }
    next[det.slotIndex] = {
      slotIndex: det.slotIndex,
      augmentId: det.matchedId,
      slot: det.boundSlot ?? null,
      source: det.boundSource ?? (det.boundSlot ? "ocr" : "unknown"),
      confidence: det.boundConfidence,
      ocrBoundSlot: det.boundSlot ?? null,
      offerSignature,
      bodySignature,
    };
  }
  return next;
}

/**
 * Otomatik algılanan veya boş kalan tuşu kullanıcının manuel seçimiyle günceller.
 */
export function setManualBoundSlot(
  state: BoundSlotMap,
  slotIndex: number,
  augmentId: number,
  slot: AbilitySlot | null
): BoundSlotMap {
  const prev = state[slotIndex];
  return {
    ...state,
    [slotIndex]: {
      slotIndex,
      augmentId,
      slot,
      source: slot ? "manual" : "unknown",
      confidence: slot ? 1 : 0,
      ocrBoundSlot: prev?.ocrBoundSlot ?? (prev?.source === "ocr" ? prev.slot : null),
      offerSignature: prev?.offerSignature,
      bodySignature: prev?.bodySignature,
    },
  };
}

/** Puan sırasından bağımsız olarak belirli bir eklentinin fiziksel OCR kaydını bulur. */
export function findBoundEntryForAugment(
  boundSlots: BoundSlotMap | undefined,
  augmentId: number
): BoundSlotEntry | undefined {
  if (!boundSlots) return undefined;
  return Object.values(boundSlots).find((entry) => entry.augmentId === augmentId);
}

/** Kartların augmentId -> BoundSlotEntry eşlemesini üretir (V3 motoruna aktarım için). */
export function toAugmentBoundMap(state: BoundSlotMap): Record<number, BoundSlotEntry> {
  const byAug: Record<number, BoundSlotEntry> = {};
  for (const entry of Object.values(state)) {
    byAug[entry.augmentId] = entry;
  }
  return byAug;
}
