import type { AbilitySlotName } from "./abilityBridge";
import type { BoundSlotMap } from "../engine/boundSlotState";
import { invoke } from "@tauri-apps/api/core";
import { OpggData, opggChampionName, parseOpggStats } from "../data/opgg";
import { emit, listen } from "@tauri-apps/api/event";
import { LogicalSize, PhysicalPosition, availableMonitors, getCurrentWindow } from "@tauri-apps/api/window";
import {
  AugmentCatalogEntry,
  BuildStyle,
  LcuStatus,
  LiveGameSnapshot,
  LlmAdviceResponse,
  LlmSettings,
  OcrScanResult,
  RiotApiSettings,
  RiotLobbyScoutResponse,
  StaticCatalogResponse,
} from "../types/game";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function pollLcuStatus(): Promise<LcuStatus> {
  if (!isTauriRuntime()) {
    return {
      connected: false,
      port: null,
      summonerName: null,
      summonerId: null,
      gameflowPhase: "OfflinePreview",
      gameMode: "unknown",
      queueId: null,
      champSelect: null,
      error: "Tarayıcı önizleme modu — canlı LCU için Tauri masaüstü uygulamasını çalıştırın.",
    };
  }
  return invoke<LcuStatus>("get_lcu_status");
}

export async function pollLiveGame(): Promise<LiveGameSnapshot> {
  if (!isTauriRuntime()) {
    return {
      connected: false,
      gameMode: "unknown",
      rawGameMode: "",
      gameTime: 0,
      currentGold: 0,
      activeChampion: "",
      activeTeam: "",
      players: [],
      error: "Tarayıcı önizleme modu — canlı maç verisi için Tauri masaüstü uygulamasını çalıştırın.",
    };
  }
  return invoke<LiveGameSnapshot>("get_live_game");
}

export async function fetchStaticCatalog(): Promise<StaticCatalogResponse> {
  if (!isTauriRuntime()) {
    return { version: "preview", augments: [], source: "fallback" };
  }
  return invoke<StaticCatalogResponse>("get_static_catalog");
}

/** Arka plandaki taramaya aranacak kartları verir; `auto` kapalıysa yalnızca F9 ile okur. */
export async function configureScanner(catalog: AugmentCatalogEntry[], auto: boolean): Promise<void> {
  if (isTauriRuntime()) await invoke<void>("configure_scanner", { catalog, auto });
}

/** Sonuç `listenScan` ile gelir. */
export async function setOverlayAbilities(championKey: string, abilities: AbilitySlotName[]): Promise<void> {
  if (isTauriRuntime()) await invoke<void>("set_overlay_abilities", { championKey, abilities });
}

export async function requestScan(): Promise<void> {
  if (!isTauriRuntime()) throw new Error("Ekran OCR yalnızca masaüstü uygulamasında çalışır.");
  await invoke<void>("scan_now");
}

export async function listenScan(onResult: (result: OcrScanResult) => void): Promise<() => void> {
  if (!isTauriRuntime()) return () => {};
  return listen<OcrScanResult>("blz:scan", (ev) => onResult(ev.payload));
}

export async function scoutLobbyPlayers(
  riotSettings: RiotApiSettings,
  players: { riotId: string; championName: string; team: string }[]
): Promise<RiotLobbyScoutResponse> {
  if (!isTauriRuntime()) {
    return {
      ok: false,
      players: [],
      error: "Riot LoL API taraması Tauri masaüstü uygulamasında çalışır.",
    };
  }
  return invoke<RiotLobbyScoutResponse>("scout_lobby_players", {
    request: {
      apiKey: riotSettings.apiKey,
      platform: riotSettings.platform,
      players,
    },
  });
}

export async function exportItemSet(
  title: string,
  championId: number,
  itemIds: number[]
): Promise<string> {
  if (!isTauriRuntime()) {
    throw new Error("LCU aktarımı sadece masaüstü uygulamasında çalışır.");
  }
  return invoke<string>("export_item_set", {
    payload: { title, championId, itemIds },
  });
}

/** Şampiyon seçiminde iki sihirdar büyüsünü ayarlar; tuş yerleri korunur. */
export async function setSummonerSpells(first: number, second: number): Promise<void> {
  await invoke<void>("set_summoner_spells", { first, second });
}

const OPGG_CACHE_HOURS = 12;

/** Şampiyonun OP.GG verisi; aynı şampiyon için 12 saat yerelde saklanır. */
export async function fetchOpggData(championId: number, championName: string): Promise<OpggData | null> {
  if (!isTauriRuntime()) return null;
  const key = `blz_opgg3_${championId}`;
  try {
    const cached = JSON.parse(localStorage.getItem(key) ?? "null");
    if (cached && Date.now() - cached.at < OPGG_CACHE_HOURS * 3_600_000) return parseOpggStats(cached.raw);
  } catch {
    localStorage.removeItem(key);
  }
  const raw = await invoke<{ augments: string; items: string }>("get_opgg_stats", {
    championId,
    champion: opggChampionName(championName),
  });
  const data = parseOpggStats(raw);
  try {
    localStorage.setItem(key, JSON.stringify({ at: Date.now(), raw }));
  } catch {
    // Depo doluysa önbelleksiz devam et.
  }
  return data;
}

export async function requestLlmAdvice(
  settings: LlmSettings,
  prompt: string
): Promise<LlmAdviceResponse> {
  if (!isTauriRuntime()) {
    return {
      ok: false,
      advice: "",
      error: "LLM isteği Tauri backend üzerinden çalışır.",
    };
  }
  return invoke<LlmAdviceResponse>("request_llm_advice", {
    request: {
      provider: settings.provider,
      apiKey: settings.apiKey,
      model: settings.model,
      baseUrl: settings.baseUrl || null,
      prompt,
    },
  });
}

export async function fetchAgyModels(): Promise<string[]> {
  if (!isTauriRuntime()) {
    return [
      "gemini-4-carbon-low",
      "gemini-4-carbon-medium",
      "gemini-4-neon-low",
      "gemini-4-neon-medium",
      "claude-sonnet-5-5-low",
    ];
  }
  return invoke<string[]>("list_agy_models");
}

export async function toggleOverlayWindow(): Promise<boolean> {
  if (!isTauriRuntime()) return false;
  return invoke<boolean>("toggle_overlay");
}

export async function setOverlayLocked(locked: boolean): Promise<void> {
  if (isTauriRuntime()) await invoke<void>("set_overlay_locked", { locked });
}

const HUD_WIDTH = 330;
const HUD_POSITION_KEY = "blz_hud_position";

export async function fitOverlayHeight(height: number): Promise<void> {
  if (isTauriRuntime()) await getCurrentWindow().setSize(new LogicalSize(HUD_WIDTH, Math.ceil(height)));
}

/** HUD'u son bırakılan yere koyar ve taşındıkça konumu saklar. */
export async function rememberOverlayPosition(): Promise<() => void> {
  if (!isTauriRuntime()) return () => {};
  const win = getCurrentWindow();
  try {
    const saved = JSON.parse(localStorage.getItem(HUD_POSITION_KEY) ?? "null");
    // Monitör çıkarılmış olabilir; ekran dışına düşecek konum kullanılmaz.
    const visible =
      saved &&
      (await availableMonitors()).some(
        ({ position: p, size: s }) =>
          saved.x >= p.x - 50 && saved.x < p.x + s.width - 80 && saved.y >= p.y && saved.y < p.y + s.height - 60
      );
    if (visible) await win.setPosition(new PhysicalPosition(saved.x, saved.y));
  } catch {
    localStorage.removeItem(HUD_POSITION_KEY);
  }
  return win.onMoved(({ payload }) => {
    localStorage.setItem(HUD_POSITION_KEY, JSON.stringify({ x: payload.x, y: payload.y }));
  });
}

/** Ana pencere ile overlay ayrı webview'lardır; seçimler bu olayla eşitlenir. */
export interface SelectionState {
  boundSlots?: BoundSlotMap;
  v5Path?: string;
  offeredIds: number[];
  pickedIds: number[];
  focusIds: string[];
  buildStyle: BuildStyle;
}

export function broadcastSelection(state: SelectionState): void {
  if (isTauriRuntime()) void emit("blz:selection", state).catch(() => {});
}

export async function listenSelection(onChange: (state: SelectionState) => void): Promise<() => void> {
  if (!isTauriRuntime()) return () => {};
  return listen<SelectionState>("blz:selection", (ev) => onChange(ev.payload));
}

/** Yaklaşık 2,5 saniyede bir gelir; pencere simge durumundayken de aksamaz. */
export async function listenTick(onTick: () => void): Promise<() => void> {
  if (!isTauriRuntime()) return () => {};
  return listen("blz:tick", () => onTick());
}

/** HUD'un F8 (göster/gizle) ve F10 (kilit) durumunu izler. */
export async function listenOverlayState(
  onVisible: (visible: boolean) => void,
  onLocked: (locked: boolean) => void
): Promise<() => void> {
  if (!isTauriRuntime()) return () => {};
  const stops = await Promise.all([
    listen<boolean>("blz:overlay-toggled", (ev) => onVisible(ev.payload)),
    listen<boolean>("blz:overlay-locked", (ev) => onLocked(ev.payload)),
  ]);
  return () => stops.forEach((stop) => stop());
}
