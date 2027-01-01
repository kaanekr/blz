import React from "react";
import { AlertTriangle, ShieldAlert } from "lucide-react";
import { championOf, observedBuild, playerItems } from "../engine/threats";
import { LivePlayer, ThreatKey, ThreatProfile } from "../types/game";

interface ThreatMeterProps {
  profile: ThreatProfile;
  enemies: LivePlayer[];
  focusIds: string[];
  onToggleFocus: (riotId: string) => void;
  onClearFocus: () => void;
}

const THREAT_BARS: { key: ThreatKey; label: string; color: string }[] = [
  { key: "healing", label: "İyileşme", color: "bg-emerald-500" },
  { key: "tankHp", label: "Tank / Can", color: "bg-amber-500" },
  { key: "shielding", label: "Kalkan", color: "bg-cyan-400" },
  { key: "armorStack", label: "Zırh Yığma", color: "bg-orange-500" },
  { key: "mrStack", label: "Büyü Direnci", color: "bg-violet-500" },
  { key: "burst", label: "Anlık Hasar", color: "bg-rose-500" },
  { key: "hardCc", label: "Kitle Kontrol", color: "bg-sky-500" },
  { key: "adDamage", label: "AD Tehdidi", color: "bg-red-400" },
  { key: "apDamage", label: "AP Tehdidi", color: "bg-indigo-400" },
];

export const ThreatMeter: React.FC<ThreatMeterProps> = ({
  profile,
  enemies,
  focusIds,
  onToggleFocus,
  onClearFocus,
}) => {
  const activeBars = THREAT_BARS.filter((b) => profile.scores[b.key] >= 10).sort(
    (a, b) => profile.scores[b.key] - profile.scores[a.key]
  );

  return (
    <div className="rounded-xl border border-zinc-800 bg-zinc-900/80 p-4">
      <div className="mb-3 flex items-center justify-between">
        <div className="flex items-center gap-2 text-xs font-semibold tracking-wider text-zinc-300 uppercase">
          <ShieldAlert className="h-4 w-4 text-amber-400" />
          <span>Canlı Rakip Tehdit Analizi</span>
        </div>
        <span className="text-xs text-zinc-500">{profile.enemyCount} rakip izleniyor</span>
      </div>

      {enemies.length > 0 && (
        <div className="mb-3 flex flex-wrap items-center gap-1.5">
          <span className="text-[11px] text-zinc-500">
            {focusIds.length > 0 ? "Yalnızca seçilen rakiplere göre:" : "Odaklanmak için rakip seç:"}
          </span>
          {enemies.map((enemy) => {
            const focused = focusIds.includes(enemy.riotId);
            const build = observedBuild(playerItems(enemy));
            return (
              <button
                key={enemy.riotId}
                type="button"
                aria-pressed={focused}
                onClick={() => onToggleFocus(enemy.riotId)}
                className={`rounded-md border px-2 py-0.5 text-xs transition ${
                  focused
                    ? "border-amber-400 bg-amber-500/20 text-amber-200"
                    : "border-zinc-700 bg-zinc-800/60 text-zinc-300 hover:border-zinc-500"
                }`}
              >
                {championOf(enemy).name}
                {build.label && <span className="ml-1 font-semibold" title="Eşyalardan okunan dizilim">· {build.label}</span>}
              </button>
            );
          })}
          {focusIds.length > 0 && (
            <button
              type="button"
              onClick={onClearFocus}
              className="text-[11px] text-zinc-400 underline hover:text-zinc-200"
            >
              Tümü
            </button>
          )}
        </div>
      )}

      {profile.fedThreats.length > 0 && (
        <div className="mb-3 flex flex-wrap gap-1.5">
          {profile.fedThreats.map((fed) => (
            <div
              key={fed.championName}
              className="flex items-center gap-1.5 rounded-md border border-rose-500/30 bg-rose-500/10 px-2 py-1 text-xs text-rose-200"
            >
              <AlertTriangle className="h-3.5 w-3.5 text-rose-400" />
              <span className="font-semibold">{fed.championName}</span>
              <span className="text-rose-300/80">{fed.kda}</span>
              <span className="rounded bg-rose-500/20 px-1 text-[10px] font-medium">
                {fed.damageType}
              </span>
            </div>
          ))}
        </div>
      )}

      {activeBars.length === 0 ? (
        <p className="text-xs text-zinc-500">
          Maç başladığında rakip şampiyonlar ve aldıkları eşyalar otomatik taranır.
        </p>
      ) : (
        <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
          {activeBars.map((bar) => {
            const val = profile.scores[bar.key];
            return (
              <div key={bar.key} className="space-y-1">
                <div className="flex items-center justify-between text-xs">
                  <span className="text-zinc-300">{bar.label}</span>
                  <span className="font-mono text-zinc-400">%{val}</span>
                </div>
                <div className="h-1.5 w-full overflow-hidden rounded-full bg-zinc-800">
                  <div
                    className={`h-full rounded-full transition-all duration-300 ${bar.color}`}
                    style={{ width: `${val}%` }}
                  />
                </div>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
};
