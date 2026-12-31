import { CHAMPIONS } from "../data/championProfiles";
import { CatalogItem, findItem } from "../data/itemCatalog";
import { AugmentCatalogEntry, GameMode, LiveGameSnapshot, LivePlayer } from "../types/game";
import { recommendSituationalItems } from "./items";

/** Simülasyonda verilen bir karar ve o an motorun en iyi seçeneği. */
export interface Decision {
  kind: "augment" | "item";
  name: string;
  score: number;
  bestName: string;
  bestScore: number;
}

/** 16.23-16.24 yamalarındaki gerçek maçların ortalamasından; tek maçta skora göre değişir. */
const START_GOLD = 1400;
export const goldPerSecond = (mode: GameMode) => (mode === "arena" ? 8 : 16);
const SLOTS = 6;

const levelAt = (mode: GameMode, seconds: number) => Math.min(18, 3 + Math.floor(seconds / (mode === "arena" ? 125 : 75)));

const player = (name: string, own: boolean, index: number): LivePlayer => ({
  riotId: own ? "Sen" : `Rakip ${index + 1}`,
  championName: name,
  rawChampionName: "",
  team: own ? "ORDER" : "CHAOS",
  isActivePlayer: own,
  level: levelAt("aram", 0),
  kills: 0,
  deaths: 0,
  assists: 0,
  creepScore: 0,
  items: [],
});

export function startSimulation(mode: GameMode, champion: string, enemies: string[]): LiveGameSnapshot {
  return {
    connected: true,
    gameMode: mode,
    rawGameMode: "",
    gameTime: 0,
    currentGold: START_GOLD,
    activeChampion: champion,
    activeTeam: "ORDER",
    error: null,
    players: [player(champion, true, 0), ...enemies.map((name, i) => player(name, false, i))],
  };
}

export function randomEnemies(own: string, count = 5, random: () => number = Math.random): string[] {
  const pool = CHAMPIONS.map((c) => c.name).filter((n) => n !== own);
  return Array.from({ length: count }, () => pool.splice(Math.floor(random() * pool.length), 1)[0]);
}

const spent = (p: LivePlayer) => p.items.reduce((sum, i) => sum + i.price, 0);
const entry = (item: CatalogItem) => ({ itemId: item.id, displayName: item.nameTr, count: 1, price: item.cost });

/** Zamanı ilerletir; rakipler kendi gelirleriyle motorun onlara önereceği eşyaları alır. */
export function advance(snapshot: LiveGameSnapshot, seconds: number): LiveGameSnapshot {
  const gameTime = snapshot.gameTime + seconds;
  const level = levelAt(snapshot.gameMode, gameTime);
  const next = {
    ...snapshot,
    gameTime,
    currentGold: snapshot.currentGold + seconds * goldPerSecond(snapshot.gameMode),
    players: snapshot.players.map((p) => ({ ...p, level: Math.max(p.level, level) })),
  };
  const players = next.players.map((enemy) => {
    if (enemy.isActivePlayer || enemy.team === snapshot.activeTeam || enemy.items.length >= SLOTS) return enemy;
    const gold = START_GOLD + gameTime * goldPerSecond(snapshot.gameMode) - spent(enemy);
    const view: LiveGameSnapshot = {
      ...next,
      buildStyle: "auto",
      currentGold: gold,
      activeChampion: enemy.championName,
      activeTeam: enemy.team,
      players: next.players.map((p) => ({ ...p, isActivePlayer: p.riotId === enemy.riotId })),
    };
    let left = gold;
    const items = [...enemy.items];
    // Sıradaki eşyaya para yetmiyorsa biriktirir, ucuzuna atlamaz.
    for (const rec of recommendSituationalItems(view, [])) {
      const item = findItem(rec.itemId);
      if (!item || item.cost > left || items.length >= SLOTS) break;
      items.push(entry(item));
      left -= item.cost;
    }
    return { ...enemy, items };
  });
  return { ...next, players };
}

const withOwnItems = (s: LiveGameSnapshot, change: (items: LivePlayer["items"]) => LivePlayer["items"]) => ({
  ...s,
  players: s.players.map((p) => (p.isActivePlayer ? { ...p, items: change(p.items) } : p)),
});

/** Alınamıyorsa nedenini, alınabiliyorsa null döner. */
export function whyNotBuy(snapshot: LiveGameSnapshot, item: CatalogItem): string | null {
  const owned = (snapshot.players.find((p) => p.isActivePlayer)?.items ?? []).flatMap((i) => findItem(i.itemId) ?? []);
  if (owned.length >= SLOTS) return "Envanterin dolu; önce bir eşyayı çıkar.";
  if (owned.some((i) => i.baseId === item.baseId)) return `${item.nameTr} zaten sende.`;
  if (item.kind === "boots" && owned.some((i) => i.kind === "boots")) return "Zaten bir çizmen var.";
  const clash = owned.find((i) => i.kind !== "component" && i.groups.some((g) => item.groups.includes(g)));
  if (clash) return `${clash.nameTr} ile birlikte alınamaz.`;
  if (item.cost > snapshot.currentGold) return `${Math.ceil(item.cost - snapshot.currentGold)} altın eksik; süreyi ilerlet.`;
  return null;
}

export const buyItem = (s: LiveGameSnapshot, item: CatalogItem): LiveGameSnapshot => ({
  ...withOwnItems(s, (items) => [...items, entry(item)]),
  currentGold: s.currentGold - item.cost,
});

/** Denemeyi geri alma: ödenen altın tam döner. */
export function removeItem(s: LiveGameSnapshot, itemId: number): LiveGameSnapshot {
  const held = s.players.find((p) => p.isActivePlayer)?.items.find((i) => i.itemId === itemId);
  if (!held) return s;
  return { ...withOwnItems(s, (items) => items.filter((i) => i !== held)), currentGold: s.currentGold + held.price };
}

/** Aynı kademeden, henüz alınmamış eklentiler. */
export function dealCards(catalog: AugmentCatalogEntry[], picked: number[], random: () => number = Math.random, count = 3): number[] {
  const free = catalog.filter((a) => (a.kind ?? "augment") === "augment" && !picked.includes(a.id));
  const tiers = ["Silver", "Gold", "Prismatic"].filter((t) => free.filter((a) => a.tier === t).length >= count);
  if (tiers.length === 0) return [];
  const tier = tiers[Math.floor(random() * tiers.length)];
  const pool = free.filter((a) => a.tier === tier).map((a) => a.id);
  return Array.from({ length: count }, () => pool.splice(Math.floor(random() * pool.length), 1)[0]);
}
