import React, { useMemo, useState } from "react";
import { FlaskConical, X } from "lucide-react";
import { CHAMPIONS } from "../data/championProfiles";
import { CatalogItem, findItem, shopPool } from "../data/itemCatalog";
import { Decision, randomEnemies } from "../engine/simulation";
import { GameMode, LiveGameSnapshot } from "../types/game";

interface SimulationPanelProps {
  snapshot: LiveGameSnapshot;
  decisions: Decision[];
  message: string;
  onStart: (mode: GameMode, champion: string, enemies: string[]) => void;
  onAdvance: (seconds: number) => void;
  onDeal: () => void;
  onBuy: (item: CatalogItem) => void;
  onRemoveItem: (itemId: number) => void;
}

const MODES: [GameMode, string][] = [
  ["aram_mayhem", "ARAM Şamata"],
  ["arena", "Arena"],
  ["aram", "ARAM"],
];
const NAMES = CHAMPIONS.map((c) => c.name).sort((a, b) => a.localeCompare(b, "tr"));
const field = "min-w-0 rounded-md border border-zinc-700 bg-zinc-950 px-2 py-1.5 text-xs text-zinc-200 outline-none focus:border-amber-500";
const button = "rounded-lg border border-zinc-700 bg-zinc-800 px-2.5 py-1.5 text-xs font-medium text-zinc-200 hover:border-amber-400";

export const SimulationPanel: React.FC<SimulationPanelProps> = ({
  snapshot,
  decisions,
  message,
  onStart,
  onAdvance,
  onDeal,
  onBuy,
  onRemoveItem,
}) => {
  const [itemName, setItemName] = useState("");
  const { gameMode, activeChampion, activeTeam } = snapshot;
  const me = snapshot.players.find((p) => p.isActivePlayer);
  const enemies = snapshot.players.filter((p) => p.team !== activeTeam).map((p) => p.championName);
  const shop = useMemo(() => [...shopPool(gameMode)].sort((a, b) => a.nameTr.localeCompare(b.nameTr, "tr")), [gameMode]);

  const buyByName = () => {
    const q = itemName.trim().toLocaleLowerCase("tr");
    const item = shop.find((i) => i.nameTr.toLocaleLowerCase("tr") === q || i.nameEn.toLowerCase() === q);
    if (!item) return;
    onBuy(item);
    setItemName("");
  };
  const same = decisions.filter((d) => d.score >= d.bestScore).length;
  const minutes = `${Math.floor(snapshot.gameTime / 60)}:${String(Math.floor(snapshot.gameTime % 60)).padStart(2, "0")}`;

  return (
    <div className="rounded-xl border border-amber-500/30 bg-zinc-900/80 p-4">
      <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2 text-xs font-semibold text-zinc-200">
          <FlaskConical className="h-4 w-4 text-amber-400" />
          <span>Simülasyon</span>
        </div>
        <span className="font-mono text-xs text-amber-300">
          {minutes} · seviye {me?.level ?? 1} · {Math.round(snapshot.currentGold)} altın
        </span>
      </div>

      <div className="grid grid-cols-2 gap-2">
        <select aria-label="Mod" className={field} value={gameMode} onChange={(e) => onStart(e.target.value as GameMode, activeChampion, enemies)}>
          {MODES.map(([id, label]) => (
            <option key={id} value={id}>
              {label}
            </option>
          ))}
        </select>
        <select aria-label="Şampiyonun" className={field} value={activeChampion} onChange={(e) => onStart(gameMode, e.target.value, enemies)}>
          {NAMES.map((n) => (
            <option key={n}>{n}</option>
          ))}
        </select>
      </div>

      <div className="mt-2 grid grid-cols-3 gap-2">
        {Array.from({ length: 5 }, (_, i) => (
          <select
            key={i}
            aria-label={`Rakip ${i + 1}`}
            className={field}
            value={enemies[i] ?? ""}
            onChange={(e) => {
              const next = [...enemies];
              if (e.target.value) next[i] = e.target.value;
              else next.splice(i, 1);
              onStart(gameMode, activeChampion, next.filter(Boolean));
            }}
          >
            <option value="">Rakip yok</option>
            {NAMES.map((n) => (
              <option key={n}>{n}</option>
            ))}
          </select>
        ))}
        <button type="button" className={button} onClick={() => onStart(gameMode, activeChampion, randomEnemies(activeChampion))}>
          Rastgele rakip
        </button>
      </div>

      <div className="mt-3 flex flex-wrap gap-2">
        <button type="button" className={button} onClick={onDeal}>
          3 kart dağıt
        </button>
        <button type="button" className={button} onClick={() => onAdvance(120)}>
          2 dakika ilerlet
        </button>
        <button type="button" className={button} onClick={() => onStart(gameMode, activeChampion, enemies)}>
          Başa al
        </button>
      </div>

      <form
        className="mt-3 flex gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          buyByName();
        }}
      >
        <input
          list="blz-shop"
          aria-label="Eşya al"
          placeholder="Eşya adı yazıp al (ya da listedeki Al düğmesi)"
          value={itemName}
          onChange={(e) => setItemName(e.target.value)}
          className={`${field} flex-1`}
        />
        <datalist id="blz-shop">
          {shop.map((i) => (
            <option key={i.id} value={i.nameTr}>
              {i.cost} altın
            </option>
          ))}
        </datalist>
        <button type="submit" className={button}>
          Al
        </button>
      </form>

      {me && me.items.length > 0 && (
        <div className="mt-2 flex flex-wrap gap-1.5">
          {me.items.map((i) => (
            <span key={i.itemId} className="inline-flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-800 px-2 py-0.5 text-xs text-zinc-200">
              {findItem(i.itemId)?.nameTr ?? i.displayName}
              <button type="button" title="Çıkar, altını geri al" onClick={() => onRemoveItem(i.itemId)} className="hover:text-white">
                <X className="h-3 w-3" />
              </button>
            </span>
          ))}
        </div>
      )}
      {message && <p className="mt-2 text-xs text-rose-300">{message}</p>}

      {decisions.length > 0 && (
        <div className="mt-3 border-t border-zinc-800 pt-2">
          <p className="text-xs text-zinc-300">
            {decisions.length} kararının {same} tanesinde motorun en iyi seçeneğini aldın.
          </p>
          <ol className="mt-1 max-h-40 space-y-0.5 overflow-y-auto">
            {decisions.map((d, i) => (
              <li key={i} className="text-xs text-zinc-400">
                <span className="text-zinc-200">
                  {d.name} {d.score}
                </span>
                {d.score < d.bestScore ? ` (motor: ${d.bestName} ${d.bestScore})` : " (en iyi seçenek)"}
              </li>
            ))}
          </ol>
        </div>
      )}
    </div>
  );
};
