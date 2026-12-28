import React from "react";
import { ChampionMeta } from "../data/championProfiles";
import { styleOptions } from "../engine/buildStyles";
import { BuildStyle } from "../types/game";

interface BuildPickerProps {
  champ: ChampionMeta;
  value: BuildStyle;
  onChange: (style: BuildStyle) => void;
}

export const BuildPicker: React.FC<BuildPickerProps> = ({ champ, value, onChange }) => (
  <div className="mb-3 flex flex-wrap gap-1.5" role="group" aria-label="Build seç">
    {styleOptions(champ).map((o) => (
      <button
        key={o.id}
        type="button"
        aria-pressed={o.id === value}
        onClick={() => onChange(o.id)}
        title={
          o.id === "auto"
            ? "Şampiyonun varsayılanıyla başlar, aldığın eşyalara göre yön değiştirir"
            : o.fits
              ? `${champ.name} için ${o.label} build'i`
              : `${champ.name} kiti bu yöne yatkın değil, yine de seçebilirsin`
        }
        className={`rounded-md border px-2.5 py-1 text-xs font-medium ${
          o.id === value
            ? "border-amber-400 bg-amber-500/20 text-amber-200"
            : o.fits
              ? "border-zinc-700 bg-zinc-800 text-zinc-200 hover:border-amber-400"
              : "border-dashed border-zinc-700 text-zinc-400 hover:text-zinc-200"
        }`}
      >
        {o.label}
      </button>
    ))}
  </div>
);
