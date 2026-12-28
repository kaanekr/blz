import React, { useEffect, useState } from "react";
import { GraduationCap, RefreshCw, X } from "lucide-react";
import { LearnedModel } from "../engine/learning";
import {
  TrackedPlayer,
  TrainingData,
  addPlayer,
  findPlayer,
  listFriends,
  parsePlayerInput,
  removePlayer,
  setTrainingEnabled,
  syncMatches,
} from "../services/training";

interface TrainingPanelProps {
  data: TrainingData;
  model: LearnedModel | null;
  /** İstemci açık ve maçta değil: arka planda kendiliğinden eşitlenebilir. */
  canAutoSync: boolean;
}

const AUTO_SYNC_MS = 30 * 60_000;
const text = (err: unknown) => (err instanceof Error ? err.message : String(err));

export const TrainingPanel: React.FC<TrainingPanelProps> = ({ data, model, canAutoSync }) => {
  const [input, setInput] = useState("");
  const [friends, setFriends] = useState<TrackedPlayer[] | null>(null);
  const [status, setStatus] = useState("");
  const [busy, setBusy] = useState(false);

  const run = async (job: () => Promise<string>) => {
    setBusy(true);
    try {
      setStatus(await job());
    } catch (err) {
      setStatus(text(err));
    } finally {
      setBusy(false);
    }
  };

  const due = canAutoSync && data.players.length > 0;
  useEffect(() => {
    if (!due) return;
    // Son deneme de sayılır; okunamayan oyuncu yüzünden sürekli yeniden denenmesin.
    let last = data.syncedAt;
    const check = () => {
      if (Date.now() - last < AUTO_SYNC_MS) return;
      last = Date.now();
      void run(() => syncMatches(setStatus));
    };
    check();
    const timer = window.setInterval(check, 60_000);
    return () => window.clearInterval(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [due]);

  const add = () =>
    run(async () => {
      const id = parsePlayerInput(input);
      if (!id) throw new Error("Ad#TAG ya da OP.GG profil adresi yaz.");
      addPlayer(await findPlayer(id.gameName, id.tagLine));
      setInput("");
      return syncMatches(setStatus);
    });

  const tracked = new Set(data.players.map((p) => p.puuid));
  const button = "rounded-lg border border-zinc-700 bg-zinc-800 px-2.5 py-1.5 text-xs text-zinc-200 hover:border-amber-400 disabled:opacity-50";

  return (
    <div className="rounded-xl border border-zinc-800 bg-zinc-900/80 p-4">
      <div className="mb-2 flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2 text-xs font-semibold text-zinc-200">
          <GraduationCap className="h-4 w-4 text-amber-400" />
          <span>Maçlardan öğrenme</span>
        </div>
        <div className="flex gap-2">
          <button type="button" className={button} onClick={() => setTrainingEnabled(!data.enabled)}>
            Puanlara kat: {data.enabled ? "Açık" : "Kapalı"}
          </button>
          <button
            type="button"
            disabled={busy || data.players.length === 0}
            onClick={() => void run(() => syncMatches(setStatus))}
            className="flex items-center gap-1.5 rounded-lg bg-amber-500 px-3 py-1.5 text-xs font-semibold text-zinc-950 hover:bg-amber-400 disabled:opacity-50"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${busy ? "animate-spin" : ""}`} />
            Şimdi eğit
          </button>
        </div>
      </div>

      <p className="text-xs text-zinc-400">
        {data.matches.length > 0
          ? `${data.matches.length} maç birikti${model ? `, ${model.matches} tanesi güncel yamalardan; takip ettiklerinden ${model.friendRows} oyun` : ""}.`
          : "Örnek almak istediğin oyuncuları ekle. Seçimleri ve maç sonuçları eklenti ile eşya puanlarına katılır."}
      </p>

      {data.players.length > 0 && (
        <div className="mt-2 flex flex-wrap gap-1.5">
          {data.players.map((p) => (
            <span key={p.puuid} className="inline-flex items-center gap-1 rounded-md border border-amber-500/30 bg-amber-500/10 px-2 py-0.5 text-xs text-amber-200">
              {p.name}
              <button type="button" title={`${p.name} oyuncusunu çıkar`} onClick={() => removePlayer(p.puuid)} className="hover:text-white">
                <X className="h-3 w-3" />
              </button>
            </span>
          ))}
        </div>
      )}

      <form
        className="mt-3 flex flex-wrap gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          void add();
        }}
      >
        <input
          value={input}
          onChange={(e) => setInput(e.target.value)}
          aria-label="Oyuncu ekle"
          placeholder="Ad#TAG ya da OP.GG adresi"
          className="min-w-0 flex-1 rounded-lg border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 text-xs text-zinc-200 outline-none focus:border-amber-500"
        />
        <button type="submit" disabled={busy || !input.trim()} className={button}>
          Ekle
        </button>
        <button
          type="button"
          disabled={busy}
          className={button}
          onClick={() => (friends ? setFriends(null) : void run(async () => (setFriends(await listFriends()), "")))}
        >
          {friends ? "Listeyi kapat" : "Arkadaşlarımdan seç"}
        </button>
      </form>

      {friends && (
        <div className="mt-2 grid max-h-48 grid-cols-2 gap-1 overflow-y-auto rounded-lg border border-zinc-800 bg-zinc-950 p-2">
          {friends.length === 0 && <span className="text-xs text-zinc-500">Arkadaş listen boş.</span>}
          {friends.map((f) => (
            <label key={f.puuid} className="flex min-w-0 items-center gap-2 text-xs text-zinc-300">
              <input
                type="checkbox"
                checked={tracked.has(f.puuid)}
                onChange={(e) => (e.target.checked ? addPlayer(f) : removePlayer(f.puuid))}
              />
              <span className="truncate">{f.name}</span>
            </label>
          ))}
        </div>
      )}
      {status && <p className="mt-2 text-xs text-zinc-300">{status}</p>}
    </div>
  );
};
