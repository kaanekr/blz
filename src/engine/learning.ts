import { AUGMENT_CATALOG } from "../data/augmentCatalog";
import { CHAMPIONS, ChampionMeta, ChampRole } from "../data/championProfiles";
import { findItem, shopPool } from "../data/itemCatalog";
import { GameMode } from "../types/game";

export interface MatchRow {
  champion: number;
  /** 0 (kayıp / sonuncu) - 1 (galibiyet / birinci). */
  result: number;
  augments: number[];
  items: number[];
  /** Takip edilen oyuncunun kimliği; diğer oyuncular kimliksiz saklanır. */
  by?: string;
}

export interface MatchRecord {
  id: number;
  at: number;
  /** "16.24" */
  patch: string;
  mode: GameMode;
  rows: MatchRow[];
}

interface Tally {
  picks: number;
  result: number;
}
type Table = Map<string, Tally>;

export interface LearnedModel {
  matches: number;
  friendRows: number;
  table: Table;
}

export interface LearnedEffect {
  value: number;
  reason?: string;
}

/** Takip edilen oyuncunun seçimi, aynı maçtaki yabancınınkinden bu kadar ağır sayılır. */
const FRIEND_WEIGHT = 3;
/** Meta değiştikçe eski yamanın sözü azalır; her yama geride kaldıkça ağırlık bununla çarpılır. */
const PATCH_DECAY = 0.6;
/** Bundan eski yamalar hiç sayılmaz. */
const MAX_PATCH_AGE = 4;
const RESULT_PRIOR = 25;
const PICK_LIMIT = 8;
const RESULT_LIMIT = 5;

const CHAMP_BY_ID = new Map(CHAMPIONS.map((c) => [c.id, c]));
const patchNumber = (patch: string) => {
  const [season, minor] = patch.split(".").map(Number);
  // Sezon başına yaklaşık 24 yama; yalnızca yaş farkı için kullanılır.
  return season * 24 + minor;
};
const clamp = (v: number, limit: number) => Math.max(-limit, Math.min(limit, v));

/** Eklentiler kendi kademesindekilerle, eşyalar mağazadaki eşyalarla kıyaslanır. */
const AUGMENT_TIER = new Map(AUGMENT_CATALOG.filter((a) => (a.kind ?? "augment") === "augment").map((a) => [`${a.mode}:${a.id}`, a.tier]));
const TIER_SIZE = new Map<string, number>();
for (const [key, tier] of AUGMENT_TIER) {
  const group = `${key.split(":")[0]}:${tier}`;
  TIER_SIZE.set(group, (TIER_SIZE.get(group) ?? 0) + 1);
}
const augmentGroup = (mode: GameMode, id: number) => {
  const pool = mode === "arena" ? "arena" : "aram";
  const tier = AUGMENT_TIER.get(`${pool}:${id}`);
  return tier ? `${pool}:${tier}` : undefined;
};
const itemCount = (mode: GameMode) => shopPool(mode).filter((i) => i.kind === "legendary").length;

export function trainModel(matches: MatchRecord[], tracked: Set<string>): LearnedModel {
  const table: Table = new Map();
  const add = (key: string, weight: number, result: number) => {
    const t = table.get(key) ?? { picks: 0, result: 0 };
    t.picks += weight;
    t.result += weight * (result - 0.5);
    table.set(key, t);
  };
  const latest = Math.max(0, ...matches.map((m) => patchNumber(m.patch)));
  let friendRows = 0;
  let used = 0;
  for (const match of matches) {
    const age = latest - patchNumber(match.patch);
    if (age > MAX_PATCH_AGE) continue;
    used++;
    for (const row of match.rows) {
      const champ = CHAMP_BY_ID.get(row.champion);
      if (!champ) continue;
      const friend = row.by !== undefined && tracked.has(row.by);
      if (friend) friendRows++;
      const weight = PATCH_DECAY ** age * (friend ? FRIEND_WEIGHT : 1);
      const record = (kind: string, group: string, id: number) => {
        for (const scope of ["all", champ.role]) {
          add(`${kind}|${match.mode}|${scope}|${id}`, weight, row.result);
          add(`${kind}|${match.mode}|${scope}|${group}`, weight, row.result);
        }
      };
      for (const id of new Set(row.augments)) {
        const group = augmentGroup(match.mode, id);
        if (group) record("a", group, id);
      }
      const bases = row.items.flatMap((id) => findItem(id) ?? []).filter((i) => i.kind === "legendary");
      for (const id of new Set(bases.map((i) => i.baseId))) record("i", "shop", id);
    }
  }
  return { matches: used, friendRows, table };
}

const EMPTY: Tally = { picks: 0, result: 0 };

function effect(model: LearnedModel, kind: "a" | "i", mode: GameMode, role: ChampRole, id: number, group: string, size: number): LearnedEffect {
  const at = (scope: string, key: number | string) => model.table.get(`${kind}|${mode}|${scope}|${key}`) ?? EMPTY;
  const all = at("all", id);
  const own = at(role, id);
  const groupAll = at("all", group);
  const groupOwn = at(role, group);
  if (groupAll.picks === 0) return { value: 0 };

  // Ortalama bir seçeneğe göre ne kadar sık alınıyor; az veri 1'e (etkisiz) çekilir.
  const lift = (all.picks + 4) / (groupAll.picks / size + 4);
  const expected = (all.picks / groupAll.picks) * groupOwn.picks;
  const roleLift = (own.picks + 4) / (expected + 4);
  const pick = clamp((Math.log2(lift) + Math.log2(roleLift)) * 3.5, PICK_LIMIT);

  // Aynı kademenin ortalama sonucundan sapma; kazanan taraf kendiliğinden artı almaz.
  const baseline = groupOwn.picks > 0 ? groupOwn.result / groupOwn.picks : 0;
  const outcome = clamp(((own.result - baseline * own.picks) / (own.picks + RESULT_PRIOR)) * 30, RESULT_LIMIT);

  const value = pick + outcome;
  const reason =
    value >= 3 && pick >= outcome
      ? "Takip ettiğin oyuncuların maçlarında bu rolde sık seçiliyor"
      : value >= 3
        ? "Takip ettiğin oyuncuların maçlarında bu rolde iyi iş çıkarmış"
        : value <= -3 && outcome <= pick
          ? "Takip ettiğin oyuncuların maçlarında bu rolde geride kalmış"
          : undefined;
  return { value, reason };
}

/** `champ` seçilen build'in rolünü taşır; öğrenme de o role göre okunur. */
export function learnedAugmentEffect(model: LearnedModel | null | undefined, mode: GameMode, champ: ChampionMeta, id: number): LearnedEffect {
  const group = augmentGroup(mode, id);
  if (!model || !group) return { value: 0 };
  return effect(model, "a", mode, champ.role, id, group, TIER_SIZE.get(group) ?? 1);
}

export function learnedItemEffect(model: LearnedModel | null | undefined, mode: GameMode, champ: ChampionMeta, baseId: number): LearnedEffect {
  if (!model) return { value: 0 };
  return effect(model, "i", mode, champ.role, baseId, "shop", itemCount(mode));
}
