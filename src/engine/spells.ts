import { ChampRole, ChampionMeta } from "../data/championProfiles";
import { OpggData } from "../data/opgg";
import { GameMode } from "../types/game";

export type SpellId = 1 | 3 | 4 | 6 | 7 | 13 | 14 | 21 | 32;

/** Riot'un Türkçe adları; oyuncuların kullandığı ad farklıysa parantezde. */
export const SPELL_NAMES: Record<SpellId, string> = {
  1: "Arındır",
  3: "Bitkinlik",
  4: "Sıçra (Flash)",
  6: "Hayalet",
  7: "Şifa",
  13: "Berrak Zihin",
  14: "Tutuştur",
  21: "Bariyer",
  32: "Tuttur (Kartopu)",
};

/** Bitkinlik Şamata'da yoktur. Arena'da büyüler sabittir, seçilecek bir şey yoktur. */
const AVAILABLE: Partial<Record<GameMode, SpellId[]>> = {
  aram: [1, 3, 4, 6, 7, 13, 14, 21, 32],
  aram_mayhem: [1, 4, 6, 7, 13, 14, 21, 32],
};

/** Rolün her büyüden ne kadar yararlandığı. Flash herkese ilk seçimdir. */
const ROLE_VALUE: Record<ChampRole, Partial<Record<SpellId, number>>> = {
  tank: { 32: 78, 6: 42, 7: 30, 3: 35, 14: 25, 21: 20, 1: 20 },
  bruiser: { 32: 76, 6: 50, 14: 40, 7: 32, 21: 28, 3: 30, 1: 25 },
  skirmisher: { 32: 68, 6: 55, 14: 42, 7: 38, 21: 36, 3: 32, 1: 30 },
  assassin: { 32: 66, 14: 54, 6: 38, 21: 35, 3: 28, 7: 26, 1: 20 },
  marksman: { 6: 54, 21: 52, 7: 50, 1: 40, 3: 40, 14: 28, 32: 18 },
  mage: { 21: 52, 6: 44, 14: 44, 7: 36, 3: 38, 1: 28, 32: 24 },
  enchanter: { 7: 50, 3: 50, 21: 44, 6: 42, 14: 30, 1: 26, 32: 14 },
};

const WHY: Record<SpellId, string> = {
  1: "kontrolden kurtarır",
  3: "üstüne atlayanın hasarını keser",
  4: "kaçış ve giriş için her şampiyonda ilk seçim",
  6: "uzun süre hız verir, konum almayı ve kovalamayı kolaylaştırır",
  7: "seni ve bir takım arkadaşını iyileştirir",
  13: "mana sorununu çözer; ARAM'da üsse dönemezsin",
  14: "öldürme hasarı ve iyileşme kesme",
  21: "anlık hasarı karşılar",
  32: "yakın dövüşçüye menzilli giriş sağlar",
};

export interface SpellPick {
  id: SpellId;
  name: string;
  reason: string;
}

/** İki büyü önerir; mod büyü seçtirmiyorsa null. */
export function recommendSpells(champ: ChampionMeta, mode: GameMode, opgg: OpggData | null): SpellPick[] | null {
  const available = AVAILABLE[mode];
  if (!available) return null;

  const value = new Map<SpellId, number>(available.map((id) => [id, ROLE_VALUE[champ.role][id] ?? 0]));
  value.set(4, 90);
  const add = (id: SpellId, amount: number) => value.has(id) && value.set(id, value.get(id)! + amount);
  // Menzilli tank/dövüşçü kartopuyla girmeye daha az muhtaçtır; nişancı ve büyücüde zaten düşük.
  if (champ.ranged && (value.get(32) ?? 0) > 40) add(32, -20);
  if (champ.usesMana) {
    const hungry = champ.traits.includes("mana_hungry");
    add(13, (champ.role === "mage" || champ.role === "enchanter" ? 40 : 15) + (hungry ? 12 : 0));
  } else value.set(13, -100);

  // Az maçlı çift kuralları tek başına ezmesin.
  const pair = opgg?.spells;
  const trust = pair ? pair.play / (pair.play + 60) : 0;
  const popular = new Set<number>(pair?.ids ?? []);
  for (const id of available) if (pair && popular.has(id)) add(id, (40 + pair.pickRate * 40) * trust);

  return [...value]
    .sort((a, b) => b[1] - a[1])
    .slice(0, 2)
    .map(([id]) => ({
      id,
      name: SPELL_NAMES[id],
      reason: WHY[id] + (popular.has(id) && id !== 4 ? `; ${champ.name} oyuncularının en sık seçimi (OP.GG)` : ""),
    }));
}
