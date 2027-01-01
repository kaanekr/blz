import type { LearnedModel } from "../engine/learning";

export type GameMode = "arena" | "aram_mayhem" | "aram" | "classic" | "unknown";

export interface ChampSelectPlayer {
  cellId: number;
  championId: number;
  team: number;
  isLocal: boolean;
}

export interface ChampSelectState {
  localChampionId: number;
  /** İstemcide şu an seçili iki büyü (D, F). */
  localSpells: [number, number];
  allies: ChampSelectPlayer[];
  enemies: ChampSelectPlayer[];
}

export interface LcuStatus {
  connected: boolean;
  port: number | null;
  summonerName: string | null;
  summonerId: number | null;
  gameflowPhase: string;
  gameMode: GameMode;
  queueId: number | null;
  champSelect: ChampSelectState | null;
  error: string | null;
}

export interface LiveItem {
  itemId: number;
  displayName: string;
  count: number;
  price: number;
}

export interface LivePlayer {
  riotId: string;
  championName: string;
  rawChampionName: string;
  team: string;
  isActivePlayer: boolean;
  level: number;
  kills: number;
  deaths: number;
  assists: number;
  creepScore: number;
  items: LiveItem[];
}

/** Oyuncunun seçtiği build yönü; "auto" eşyalardan okur. */
export type BuildStyle = "auto" | "full_w" | "ad" | "crit" | "on_hit" | "lethality" | "ap" | "bruiser" | "tank" | "support";

export interface LiveGameSnapshot {
  gameWindowOpen?: boolean;
  staleSince?: number;
  plan?: {locked:number[]; rejected:number[]};
  mapId?: number | null;
  /** Oyundan gelmez; oyuncunun seçimi motora anlık görüntüyle taşınır. */
  buildStyle?: BuildStyle;
  /** Maçlardan öğrenilen model; seçim gibi anlık görüntüyle taşınır. */
  learned?: LearnedModel | null;
  connected: boolean;
  gameMode: GameMode;
  rawGameMode: string;
  gameTime: number;
  currentGold: number;
  activeChampion: string;
  activeTeam: string;
  players: LivePlayer[];
  error: string | null;
}

export type CardKind = "augment" | "prismatic_anvil" | "legendary_anvil" | "stat_anvil";

export interface AugmentCatalogEntry {
  id: number;
  apiName: string;
  nameTr: string;
  nameEn: string;
  descTr: string;
  tier: "Silver" | "Gold" | "Prismatic" | string;
  kind?: CardKind;
  iconUrl: string;
  /** Kural çıkarımı İngilizce metin üzerinden yapılır. */
  descEn?: string;
  mode?: "arena" | "aram";
  category?: string[];
  /** Örsten çıkan eşya kartlarında gerçek eşya ID'si. */
  itemId?: number;
  spellBound?: "Q" | "W" | "E" | "R" | "spell";
}

export interface StaticCatalogResponse {
  version: string;
  augments: AugmentCatalogEntry[];
  source: string;
}

/** Konumlar oyun penceresine oranlıdır (0-1). */
export interface OcrCardDetection {
  slotIndex: number;
  rawText: string;
  matchedId: number | null;
  matchedName: string | null;
  confidence: number;
  centerX: number;
  titleY: number;
  bodyText?: string;
  boundSlot?: "Q" | "W" | "E" | "R" | null;
  boundConfidence?: number;
  boundSource?: "ocr" | "manual" | "verified" | "unknown";
}

export interface OcrScanResult {
  ok: boolean;
  manual: boolean;
  captureSource: string;
  width: number;
  height: number;
  latencyMs: number;
  /** Boşsa kart ekranı kapandı ya da elle taramada bulunamadı. */
  cards: OcrCardDetection[];
  /** Kart ekranı kapanırken tıklanmış olan kart. */
  pickedId: number | null;
  error: string | null;
}

export interface RiotApiSettings {
  apiKey: string;
  platform: "TR1" | "EUW1" | "EUN1" | "NA1" | "KR";
}

export interface PlayerScoutReport {
  riotId: string;
  championName: string;
  team: string;
  tier: string;
  rank: string;
  lp: number;
  winrate: number;
  wins: number;
  losses: number;
  recentWins: number;
  recentGames: number;
  avgKda: number;
  tags: string[];
  error: string | null;
}

export interface RiotLobbyScoutResponse {
  ok: boolean;
  players: PlayerScoutReport[];
  error: string | null;
}

export type ThreatKey =
  | "healing"
  | "shielding"
  | "tankHp"
  | "armorStack"
  | "mrStack"
  | "apDamage"
  | "adDamage"
  | "hardCc"
  | "burst"
  | "autoAttack";

export interface FedThreat {
  championName: string;
  kda: string;
  damageType: "AD" | "AP" | "Hybrid" | "Tank";
  dangerScore: number;
}

export interface ThreatProfile {
  scores: Record<ThreatKey, number>;
  /** Her tehdide en çok katkı veren rakiplerin adları. */
  sources: Record<ThreatKey, string[]>;
  /** Can ya da direnç kasmamış, çabuk ölen rakipler. */
  fragile: string[];
  enemyCount: number;
  fedThreats: FedThreat[];
  summaryTags: string[];
}

export type RecommendationPriority =
  | "ZORUNLU KONTRA"
  | "AUGMENT SINERJISI"
  | "CEKIRDEK"
  | "SAVUNMA";

export interface ItemRecommendation {
  itemId: number;
  nameTr: string;
  nameEn: string;
  cost: number;
  /** Eldeki bileşenler düşüldükten sonra ödenecek altın. */
  remainingCost: number;
  score: number;
  priority: RecommendationPriority;
  reasons: string[];
  affordable: boolean;
  tags: string[];
}

export interface AugmentRecommendation {
  evidence?: string;
  augment: AugmentCatalogEntry;
  score: number;
  grade: "S+" | "S" | "A" | "B" | "C" | "D";
  reasons: string[];
  /** Puanı etkileyen rakip nedeni; rakiple özel bir bağı yoksa boştur. */
  versus?: string;
  spellWarning?: string;
  rerollHint?: string;
  resolvedSlot?: { slot: "Q" | "W" | "E" | "R" | null; source: "ocr" | "manual" | "verified" | "unknown"; confidence?: number; abilityNameTr?: string; summary?: string; };
}

export interface LlmSettings {
  enabled: boolean;
  provider: "agy" | "gemini" | "openai" | "ollama";
  apiKey: string;
  model: string;
  baseUrl: string;
}

export interface LlmAdviceResponse {
  usage?: Record<string,number> | null;
  ok: boolean;
  advice: string;
  error: string | null;
}
