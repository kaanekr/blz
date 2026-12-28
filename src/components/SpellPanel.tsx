import React, { useEffect, useMemo, useRef, useState } from "react";
import { Check, Wand2 } from "lucide-react";
import { CHAMPIONS } from "../data/championProfiles";
import { OpggData } from "../data/opgg";
import { recommendSpells } from "../engine/spells";
import { fetchOpggData, setSummonerSpells } from "../services/tauriBridge";
import { ChampSelectState, GameMode } from "../types/game";

interface SpellPanelProps {
  /** Şampiyon seçimi açık değilse null. */
  select: ChampSelectState | null;
  mode: GameMode;
}

const AUTO_KEY = "blz_auto_spells";

export const SpellPanel: React.FC<SpellPanelProps> = ({ select, mode }) => {
  const [auto, setAuto] = useState(() => localStorage.getItem(AUTO_KEY) !== "0");
  const [error, setError] = useState("");
  const [opgg, setOpgg] = useState<{ id: number; data: OpggData | null } | null>(null);
  // Şampiyon başına bir kez uygulanır; sonradan elle yapılan seçim ezilmez.
  const appliedFor = useRef(0);

  const champId = select?.localChampionId ?? 0;
  const champ = useMemo(() => CHAMPIONS.find((c) => c.id === champId), [champId]);

  useEffect(() => {
    setError("");
    if (!champ) {
      setOpgg(null);
      // Yedek sıraya bırakılan şampiyon geri alınırsa yeniden uygulansın.
      appliedFor.current = 0;
      return;
    }
    let stale = false;
    const done = (data: OpggData | null) => {
      if (!stale) setOpgg({ id: champ.id, data });
    };
    fetchOpggData(champ.id, champ.name).then(done, () => done(null));
    return () => {
      stale = true;
    };
  }, [champ]);

  const ready = champ && opgg?.id === champ.id;
  const picks = useMemo(() => (champ && ready ? recommendSpells(champ, mode, opgg.data) : null), [champ, ready, mode, opgg]);
  const active = select && picks ? picks.every((p) => select.localSpells.includes(p.id)) : false;

  const apply = async () => {
    if (!picks) return;
    setError("");
    try {
      await setSummonerSpells(picks[0].id, picks[1].id);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  };

  useEffect(() => {
    if (!auto || !picks || appliedFor.current === champId) return;
    appliedFor.current = champId;
    void apply();
  });

  const toggle = () => {
    const next = !auto;
    setAuto(next);
    // Açıldığı anda, o ana kadar elle yapılmış seçim ezilmesin.
    if (next) appliedFor.current = champId;
    try {
      localStorage.setItem(AUTO_KEY, next ? "1" : "0");
    } catch {
      // ignore
    }
  };

  const status = !select
    ? "Şampiyon seçimi açılınca büyülerini burada önerir."
    : !champ
      ? "Şampiyonun belli olunca öneri gelir."
      : !ready
        ? "Hazırlanıyor..."
        : !picks
          ? "Bu modda büyü önerisi yok (yalnızca ARAM ve Şamata)."
          : "";

  return (
    <div className="rounded-xl border border-zinc-800 bg-zinc-900/80 p-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2 text-xs font-semibold text-zinc-200">
          <Wand2 className="h-4 w-4 text-amber-400" />
          <span>Sihirdar büyüleri{champ ? `: ${champ.name}` : ""}</span>
        </div>
        <button
          type="button"
          onClick={toggle}
          title="Açıkken önerilen büyüleri istemcide şampiyon başına bir kez kendisi seçer"
          className={`rounded-lg border px-2.5 py-1.5 text-xs font-medium ${
            auto ? "border-amber-500/50 bg-amber-500/15 text-amber-300" : "border-zinc-700 bg-zinc-800/70 text-zinc-400 hover:text-zinc-200"
          }`}
        >
          Kendisi seçsin: {auto ? "Açık" : "Kapalı"}
        </button>
      </div>

      {status && <p className="mt-2 text-xs text-zinc-400">{status}</p>}

      {picks && (
        <div className="mt-3 flex flex-wrap items-center gap-3">
          <ul className="min-w-0 flex-1 space-y-1">
            {picks.map((p) => (
              <li key={p.id} className="text-xs text-zinc-400">
                <span className="font-semibold text-zinc-100">{p.name}</span>: {p.reason}
              </li>
            ))}
          </ul>
          {active ? (
            <span className="flex items-center gap-1 text-xs font-medium text-emerald-300">
              <Check className="h-3.5 w-3.5" /> İstemcide seçili
            </span>
          ) : (
            <button
              type="button"
              onClick={() => void apply()}
              className="rounded-lg bg-amber-500 px-3 py-1.5 text-xs font-semibold text-zinc-950 hover:bg-amber-400"
            >
              Uygula
            </button>
          )}
        </div>
      )}
      {error && <p className="mt-2 text-xs text-rose-300">{error}</p>}
    </div>
  );
};
