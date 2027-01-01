import itemData from "./generated/items.json";
import { GameMode } from "../types/game";

export type StatKey =
  | "ad"
  | "ap"
  | "as"
  | "crit"
  | "haste"
  | "lethality"
  | "armorPen"
  | "magicPen"
  | "magicPenPct"
  | "lifesteal"
  | "omnivamp"
  | "healPower"
  | "mr"
  | "armor"
  | "hp"
  | "mana"
  | "ms"
  | "tenacity";

export type RawStats = Partial<Record<StatKey | "adaptive", number>>;

export interface CatalogItem {
  id: number;
  /** Arena (22xxxx) ve Şamata (12xxxx) sürümlerini tek eşyada birleştiren ID. */
  baseId: number;
  nameTr: string;
  nameEn: string;
  descTr: string;
  cost: number;
  kind: "legendary" | "prismatic" | "boots" | "component" | "other";
  modes: string[];
  from: number[];
  stats: RawStats;
  passives: string[];
  /** Aynı gruptan yalnızca bir eşya alınabilir / işe yarar. */
  groups: string[];
}

export const GAME_DATA_VERSION = itemData.version;
// Üretilen verideki harita etiketi mağazadan kaldırılan eşyalarda kalabiliyor.
const ARAM_REMOVED = new Set([6701]); // Fırsat / Opportunity
export const ITEMS = (itemData.rows as unknown as CatalogItem[]).map(item =>
  ARAM_REMOVED.has(item.baseId) ? {...item, modes:item.modes.filter(m=>m!=="aram")} : item);
const BY_ID = new Map(ITEMS.map((i) => [i.id, i]));

export function findItem(id: number): CatalogItem | undefined {
  return BY_ID.get(id) ?? BY_ID.get(id >= 100000 ? id % 10000 : id);
}

/** Bir birim niteliğin yaklaşık altın değeri; farklı nitelikleri kıyaslamak için. */
export const STAT_GOLD: Record<StatKey, number> = {
  ad: 35,
  ap: 20,
  as: 25,
  crit: 40,
  haste: 45,
  lethality: 40,
  armorPen: 45,
  magicPen: 45,
  magicPenPct: 35,
  lifesteal: 50,
  omnivamp: 55,
  healPower: 60,
  mr: 20,
  armor: 20,
  hp: 2.67,
  mana: 1,
  ms: 60,
  tenacity: 25,
};

function poolKey(mode: GameMode): string {
  if (mode === "arena") return "arena";
  if (mode === "aram" || mode === "aram_mayhem") return "aram";
  return "classic";
}

const POOLS = new Map<string, CatalogItem[]>();

export function canRecommendItem(id: number, mode: GameMode): boolean {
  return shopPool(mode).some(item=>item.id===id);
}

/** Verilen modun mağazasında satılan tamamlanmış eşyalar ve çizmeler. */
export function shopPool(mode: GameMode): CatalogItem[] {
  const key = poolKey(mode);
  let pool = POOLS.get(key);
  if (!pool) {
    const byBase = new Map<number, CatalogItem>();
    for (const item of ITEMS) {
      if (!item.modes.includes(key) || (item.kind !== "legendary" && item.kind !== "boots")) continue;
      const known = byBase.get(item.baseId);
      // Aynı eşyanın iki sürümü listelenmişse ARAM/klasikte standart ID kullanılır.
      if (!known || (key !== "arena" && item.id < known.id)) byBase.set(item.baseId, item);
    }
    pool = [...byBase.values()];
    POOLS.set(key, pool);
  }
  return pool;
}
