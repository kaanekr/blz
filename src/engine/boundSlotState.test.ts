import { describe, expect, it } from "vitest";
import { reconcileBoundSlots, setManualBoundSlot, findBoundEntryForAugment } from "./boundSlotState";
import type { OcrCardDetection } from "../types/game";
const card = (slotIndex: number, matchedId: number, bodyText = "aynı yetenek"): OcrCardDetection => ({ slotIndex, matchedId, bodyText, rawText: "kart", matchedName: "kart", confidence: 1, centerX: 0, titleY: 0 });
describe("bound slot lifecycle", () => {
  it("preserves manual corrections on repeat scans and clears a changed card", () => {
    const first = reconcileBoundSlots({}, [card(0, 11), card(1, 22)]);
    const manual = setManualBoundSlot(first, 0, 11, "E");
    expect(reconcileBoundSlots(manual, [card(0, 11), card(1, 22)])[0].slot).toBe("E");
    expect(reconcileBoundSlots(manual, [card(0, 33), card(1, 22)])[0].slot).toBeNull();
    expect(reconcileBoundSlots(manual, [], { cardsOpen: false })).toEqual({});
  });
  it("keeps physical position independent of recommendation rank", () => {
    const state = setManualBoundSlot({}, 2, 44, "Q");
    expect(findBoundEntryForAugment(state, 44)?.slotIndex).toBe(2);
  });
  it("drops a correction when OCR confidently reports a different ability", () => {
    const first = reconcileBoundSlots({}, [{ ...card(0, 11), boundSlot: "Q", boundConfidence: 0.9 }]);
    const manual = setManualBoundSlot(first, 0, 11, "E");
    expect(reconcileBoundSlots(manual, [{ ...card(0, 11), boundSlot: "W", boundConfidence: 0.9 }])[0].slot).toBe("W");
  });
});
