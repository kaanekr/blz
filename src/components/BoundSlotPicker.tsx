import React from "react";
import { AbilitySlot, BoundSource } from "../engine/boundSlotState";

interface BoundSlotPickerProps {
  augmentId: number;
  slotIndex: number;
  currentSlot: AbilitySlot | null;
  source: BoundSource;
  confidence?: number;
  onSelect: (slotIndex: number, augmentId: number, slot: AbilitySlot | null) => void;
}

const SLOTS: AbilitySlot[] = ["Q", "W", "E", "R"];

/**
 * 32 yeteneğe bağlı eklenti için tek tık manuel Q/W/E/R seçici.
 * OCR otomatik bulsa bile kullanıcı tek tıkla düzeltebilir.
 */
export const BoundSlotPicker: React.FC<BoundSlotPickerProps> = ({
  augmentId,
  slotIndex,
  currentSlot,
  source,
  confidence,
  onSelect,
}) => {
  const confText =
    source === "ocr" && typeof confidence === "number"
      ? `OCR %${Math.round(confidence * 100)}`
      : source === "manual"
        ? "Manuel"
        : source === "verified"
          ? "Doğrulanmış"
          : "Belirsiz";

  return (
    <div className="mt-1 flex items-center gap-1 text-[11px]">
      <span className="text-zinc-400">Bağlı ({confText}):</span>
      {SLOTS.map((slot) => {
        const active = currentSlot === slot;
        return (
          <button
            key={slot}
            type="button"
            data-slot={slot}
            data-active={active ? "true" : "false"}
            onClick={() => onSelect(slotIndex, augmentId, active ? null : slot)}
            className={`rounded px-1.5 py-0.5 font-semibold transition ${
              active
                ? "bg-amber-500 text-zinc-950"
                : "bg-zinc-800 text-zinc-300 hover:bg-zinc-700"
            }`}
          >
            {slot}
          </button>
        );
      })}
    </div>
  );
};
