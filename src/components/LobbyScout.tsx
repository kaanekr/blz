import React, { useState } from "react";
import { Radar, Search, ShieldCheck } from "lucide-react";
import { PlayerScoutReport, RiotApiSettings } from "../types/game";

interface LobbyScoutProps {
  riotSettings: RiotApiSettings;
  reports: PlayerScoutReport[];
  loading: boolean;
  error: string | null;
  onScoutCurrentLobby: () => void;
  onScoutSingleId: (riotId: string) => void;
  onOpenSettings: () => void;
}

export const LobbyScout: React.FC<LobbyScoutProps> = ({
  riotSettings,
  reports,
  loading,
  error,
  onScoutCurrentLobby,
  onScoutSingleId,
  onOpenSettings,
}) => {
  const [manualId, setManualId] = useState("");
  const hasKey = riotSettings.apiKey.trim().length > 0;

  return (
    <div className="rounded-xl border border-zinc-800 bg-zinc-900/80 p-4">
      <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2 text-xs font-semibold tracking-wider text-zinc-200 uppercase">
          <Radar className="h-4 w-4 text-amber-400" />
          <span>Riot LoL API Lobi Analizi ({riotSettings.platform})</span>
        </div>

        <div className="flex items-center gap-2">
          {!hasKey ? (
            <button
              type="button"
              onClick={onOpenSettings}
              className="rounded-lg border border-amber-500/40 bg-amber-500/15 px-3 py-1.5 text-xs font-semibold text-amber-300 hover:bg-amber-500/25"
            >
              Riot API Anahtarı Gir
            </button>
          ) : (
            <button
              type="button"
              onClick={onScoutCurrentLobby}
              disabled={loading}
              className="flex items-center gap-1.5 rounded-lg bg-zinc-100 px-3 py-1.5 text-xs font-semibold text-zinc-950 transition hover:bg-amber-400 disabled:opacity-50"
            >
              <ShieldCheck className="h-3.5 w-3.5" />
              <span>{loading ? "Taranıyor..." : "Lobiyi Tara (Match-V5)"}</span>
            </button>
          )}
        </div>
      </div>

      {/* Quick manual Riot ID lookup */}
      <div className="mb-3 flex items-center gap-2">
        <div className="flex flex-1 items-center gap-2 rounded-lg border border-zinc-800 bg-zinc-950 px-2.5 py-1.5">
          <Search className="h-3.5 w-3.5 text-zinc-500" />
          <input
            type="text"
            value={manualId}
            onChange={(e) => setManualId(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && manualId.includes("#")) {
                onScoutSingleId(manualId);
              }
            }}
            placeholder="Tek oyuncu sorgula (örn: Oyuncu#TR1)"
            className="w-full bg-transparent text-xs text-zinc-100 outline-none placeholder:text-zinc-500"
          />
        </div>
        <button
          type="button"
          disabled={loading || !hasKey || !manualId.includes("#")}
          onClick={() => onScoutSingleId(manualId)}
          className="rounded-lg border border-zinc-700 bg-zinc-800 px-3 py-1.5 text-xs font-medium text-zinc-200 hover:border-amber-400 disabled:opacity-40"
        >
          Sorgula
        </button>
      </div>

      {error && (
        <div className="mb-3 rounded-lg border border-rose-500/30 bg-rose-500/10 px-3 py-2 text-xs text-rose-300">
          {error}
        </div>
      )}

      {reports.length === 0 ? (
        <p className="text-xs text-zinc-500">
          Account-V1, League-V4 ve Match-V5 uçlarıyla lobideki oyuncuların lig, kazanma oranı, son 5
          maç formu ve Porofessor tarzı tehdit etiketlerini çeker.
        </p>
      ) : (
        <div className="space-y-2">
          {reports.map((rep) => (
            <div
              key={`${rep.riotId}-${rep.championName}`}
              className="rounded-lg border border-zinc-800 bg-zinc-950/70 p-2.5 text-xs"
            >
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <span className="font-semibold text-zinc-100">{rep.riotId}</span>
                  {rep.championName && (
                    <span className="ml-2 text-zinc-400">({rep.championName})</span>
                  )}
                </div>
                <div className="flex items-center gap-2 font-mono text-[11px]">
                  <span className="text-amber-300">
                    {rep.tier} {rep.rank} {rep.lp > 0 ? `${rep.lp} LP` : ""}
                  </span>
                  <span className="text-zinc-400">WR %{rep.winrate}</span>
                  <span className="text-zinc-400">KDA {rep.avgKda}</span>
                </div>
              </div>

              {rep.error ? (
                <p className="mt-1 text-[11px] text-rose-400">{rep.error}</p>
              ) : (
                <div className="mt-1.5 flex flex-wrap items-center gap-1.5">
                  <span className="rounded bg-zinc-900 px-1.5 py-0.5 text-[10px] text-zinc-400">
                    Son {rep.recentGames} Maç: {rep.recentWins}G /{" "}
                    {Math.max(0, rep.recentGames - rep.recentWins)}M
                  </span>
                  {rep.tags.map((t) => (
                    <span
                      key={t}
                      className="rounded border border-amber-500/30 bg-amber-500/10 px-1.5 py-0.5 text-[10px] font-medium text-amber-200"
                    >
                      {t}
                    </span>
                  ))}
                </div>
              )}
            </div>
          ))}
        </div>
      )}
    </div>
  );
};
