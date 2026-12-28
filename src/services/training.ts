import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { LearnedModel, MatchRecord, trainModel } from "../engine/learning";
import { isTauriRuntime } from "./tauriBridge";

export interface TrackedPlayer {
  puuid: string;
  name: string;
}

export interface TrainingData {
  enabled: boolean;
  players: TrackedPlayer[];
  matches: MatchRecord[];
  /** Son başarılı eşitleme (ms). */
  syncedAt: number;
}

const KEYS = { enabled: "blz_train_on", players: "blz_train_players", matches: "blz_train_matches", synced: "blz_train_synced" };
/** Maç başına yaklaşık 1 KB; tarayıcı deposunun sınırının çok altında kalır. */
const MAX_MATCHES = 1500;

function read<T>(key: string, fallback: T): T {
  try {
    return (JSON.parse(localStorage.getItem(key) ?? "null") as T) ?? fallback;
  } catch {
    return fallback;
  }
}

const load = (): TrainingData => ({
  enabled: read(KEYS.enabled, true),
  players: read<TrackedPlayer[]>(KEYS.players, []),
  matches: read<MatchRecord[]>(KEYS.matches, []),
  syncedAt: read(KEYS.synced, 0),
});

const CHANGED = "blz:training";
function write(key: string, value: unknown) {
  localStorage.setItem(key, JSON.stringify(value));
  window.dispatchEvent(new Event(CHANGED));
}

/** Veriyi ve ondan eğitilen modeli verir; başka pencerede değişince de güncellenir. */
export function useTraining(): { data: TrainingData; model: LearnedModel | null } {
  const [data, setData] = useState(load);
  useEffect(() => {
    const refresh = () => setData(load());
    const onStorage = (e: StorageEvent) => {
      if (e.key?.startsWith("blz_train_")) refresh();
    };
    window.addEventListener(CHANGED, refresh);
    window.addEventListener("storage", onStorage);
    return () => {
      window.removeEventListener(CHANGED, refresh);
      window.removeEventListener("storage", onStorage);
    };
  }, []);
  const model = useMemo(
    () => (data.enabled && data.matches.length > 0 ? trainModel(data.matches, new Set(data.players.map((p) => p.puuid))) : null),
    [data]
  );
  return { data, model };
}

export const setTrainingEnabled = (on: boolean) => write(KEYS.enabled, on);

export function addPlayer(player: TrackedPlayer) {
  const players = load().players.filter((p) => p.puuid !== player.puuid);
  write(KEYS.players, [...players, player]);
}

/** Oyuncuyu çıkarır, maçlardaki kimliğini de siler. */
export function removePlayer(puuid: string) {
  const { players, matches } = load();
  write(KEYS.players, players.filter((p) => p.puuid !== puuid));
  write(
    KEYS.matches,
    matches.map((m) => ({ ...m, rows: m.rows.map((r) => (r.by === puuid ? { ...r, by: undefined } : r)) }))
  );
}

/** "Ad#TAG" ya da OP.GG profil adresi (…/summoners/tr/Ad-TAG). */
export function parsePlayerInput(input: string): { gameName: string; tagLine: string } | null {
  const text = input.trim();
  const link = text.match(/\/summoners\/[^/]+\/([^/?#]+)/)?.[1];
  let id = text;
  if (link) {
    try {
      id = decodeURIComponent(link).replace(/\+/g, " ");
    } catch {
      return null;
    }
  }
  const cut = id.lastIndexOf(link ? "-" : "#");
  const gameName = id.slice(0, Math.max(0, cut)).trim();
  const tagLine = id.slice(cut + 1).trim();
  return cut > 0 && gameName && tagLine ? { gameName, tagLine } : null;
}

export const listFriends = () => invoke<TrackedPlayer[]>("list_friends");
export const findPlayer = (gameName: string, tagLine: string) => invoke<TrackedPlayer>("find_player", { gameName, tagLine });

let running = false;

/** Takip edilenlerin yeni maçlarını indirir. İstemci yalnızca son 20 maçı verdiği için birikenler saklanır. */
export async function syncMatches(onProgress: (text: string) => void): Promise<string> {
  if (!isTauriRuntime()) throw new Error("Maç geçmişi yalnızca masaüstü uygulamasında okunur.");
  if (running) return "Eşitleme zaten sürüyor.";
  running = true;
  try {
    const { players } = load();
    if (players.length === 0) throw new Error("Önce en az bir oyuncu ekle.");
    const failed: string[] = [];
    let added = 0;
    for (const [i, player] of players.entries()) {
      onProgress(`${i + 1}/${players.length} oyuncu okunuyor: ${player.name}`);
      try {
        const ids = await invoke<number[]>("list_player_matches", { puuid: player.puuid });
        const known = new Map(load().matches.map((m) => [m.id, m]));
        const fresh = new Map<number, MatchRecord>();
        for (const id of ids) {
          // Oyuncu sonradan eklendiyse eski kayıtta işaretli değildir; maç yeniden okunur.
          if (known.get(id)?.rows.some((r) => r.by === player.puuid)) continue;
          const match = await invoke<MatchRecord | null>("get_match_record", { id, tracked: players.map((p) => p.puuid) });
          if (!match) continue;
          if (!known.has(id)) added++;
          fresh.set(id, match);
        }
        // Eşitleme sürerken çıkarılan oyuncunun kimliği geri yazılmasın.
        const current = load();
        if (fresh.size === 0 || !current.players.some((p) => p.puuid === player.puuid)) continue;
        const merged = [...current.matches.filter((m) => !fresh.has(m.id)), ...fresh.values()];
        write(KEYS.matches, merged.sort((a, b) => b.at - a.at).slice(0, MAX_MATCHES));
      } catch (err) {
        console.warn("[BLZ] geçmiş okunamadı", err);
        failed.push(player.name);
      }
    }
    if (failed.length < players.length) write(KEYS.synced, Date.now());
    const miss = failed.length > 0 ? ` Okunamayan: ${failed.join(", ")}.` : "";
    return `${added} yeni maç eklendi.${miss}`;
  } finally {
    running = false;
  }
}
