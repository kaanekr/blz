import seenAugments from "./generated/augment-seen.json";
import { findItem } from "./itemCatalog";

/** Bir şampiyonun OP.GG'deki ARAM eşya ve Şamata eklenti verisi. */
export interface OpggData {
  /** OP.GG yalnızca 3. ve daha düşük kademeleri verir; en iyi iki kademe listede yoktur. */
  augments: Map<number, { tier: number; performance: number; popular: number }>;
  /** Anahtar: taban eşya ID'si. */
  items: Map<number, { pickRate: number; play: number; delta: number }>;
  /** Şampiyonun öne çıkan bütün eşyaları (ilk üçlü dahil); az maçlılar da buradadır. */
  built: Set<number>;
  /** En sık seçilen sihirdar büyüsü çifti. */
  spells: { ids: number[]; pickRate: number; play: number } | null;
}

type Node = string | number | boolean | null | Node[] | { [field: string]: Node };

/**
 * OP.GG yanıtı "class X: a,b" başlıkları ve `X(1,"ad",[...])` ifadesidir.
 * Alan sırası istekten isteğe değiştiği için başlıklardan okunur.
 */
export function parseOpggText(text: string): Node {
  const schemas = new Map<string, string[]>();
  for (const [, name, fields] of text.matchAll(/^class (\w+): (.*)$/gm)) {
    schemas.set(name, fields.split(",").map((f) => f.trim()));
  }
  const source = text.slice(text.search(/^(?!class )\w+\(/m));
  const tokens = source.match(/"(?:[^"\\]|\\.)*"|-?\d+(?:\.\d+)?(?:[eE][-+]?\d+)?|[A-Za-z_]\w*|[()[\],]/g) ?? [];
  let at = 0;
  const list = (close: string): Node[] => {
    const out: Node[] = [];
    while (tokens[at] !== close) {
      if (at >= tokens.length) throw new Error("OP.GG verisi yarım");
      out.push(value());
      if (tokens[at] === ",") at++;
    }
    at++;
    return out;
  };
  const value = (): Node => {
    const token = tokens[at++];
    if (token === undefined) throw new Error("OP.GG verisi yarım");
    if (token === "[") return list("]");
    if (token.startsWith('"')) return JSON.parse(token) as string;
    if (/^-?\d/.test(token)) return Number(token);
    if (tokens[at] === "(") {
      at++;
      const args = list(")");
      const fields = schemas.get(token) ?? [];
      return Object.fromEntries(args.map((arg, i) => [fields[i] ?? `_${i}`, arg]));
    }
    if (token === "true" || token === "True") return true;
    if (token === "false" || token === "False") return false;
    return null;
  };
  return value();
}

const record = (node: Node | undefined) =>
  node && typeof node === "object" && !Array.isArray(node) ? node : ({} as { [field: string]: Node });
const array = (node: Node | undefined) => (Array.isArray(node) ? node : []);
const num = (node: Node | undefined) => (typeof node === "number" && Number.isFinite(node) ? node : 0);

/** Bu kadar maçın altındaki eşya istatistiği yok sayılır. */
const MIN_PLAYS = 300;
/** Kazanma farkını ortalamaya çeken sanal maç sayısı. */
const PRIOR_PLAYS = 1000;

export function parseOpggStats(raw: { augments: string; items: string }): OpggData {
  const augments: OpggData["augments"] = new Map();
  for (const node of array(record(record(parseOpggText(raw.augments)).data).augments)) {
    const { id, tier, performance, popular } = record(node);
    if (num(id) && num(tier)) {
      augments.set(num(id), { tier: num(tier), performance: num(performance), popular: num(popular) });
    }
  }

  const items: OpggData["items"] = new Map();
  const data = record(record(parseOpggText(raw.items)).data);
  const average = num(record(record(data.summary).average_stats).win_rate);
  const rows = [data.boots, ...array(data.fourth_items), ...array(data.fifth_items), ...array(data.last_items)];
  const built = new Set(
    [data.core_items, ...rows].flatMap((row) => array(record(row).ids)).flatMap((id) => findItem(num(id))?.baseId ?? [])
  );
  for (const row of rows.map(record)) {
    const ids = array(row.ids);
    const base = ids.length === 1 ? findItem(num(ids[0]))?.baseId : undefined;
    const play = num(row.play);
    if (!base || play < MIN_PLAYS || average <= 0) continue;
    const known = items.get(base);
    const delta = (num(row.win) + PRIOR_PLAYS * average) / (play + PRIOR_PLAYS) - average;
    // Aynı eşya birkaç sırada görünebilir: en yaygın hali ile maç ağırlıklı fark tutulur.
    items.set(base, {
      pickRate: Math.max(known?.pickRate ?? 0, num(row.pick_rate)),
      play: (known?.play ?? 0) + play,
      delta: known ? (known.delta * known.play + delta * play) / (known.play + play) : delta,
    });
  }
  if (augments.size === 0 && items.size === 0) throw new Error("OP.GG bu şampiyon için veri vermedi");
  const pair = record(data.summoner_spells);
  const ids = array(pair.ids).map(num);
  const spells = ids.length === 2 ? { ids, pickRate: num(pair.pick_rate), play: num(pair.play) } : null;
  return { augments, items, built, spells };
}

/** "Dr. Mundo" -> "DR_MUNDO", "Kai'Sa" -> "KAISA", "Nunu & Willump" -> "NUNU_WILLUMP" */
export const opggChampionName = (name: string) =>
  name.replace(/['’.]/g, "").replace(/[^A-Za-z0-9]+/g, "_").toUpperCase();

const clamp = (v: number, limit: number) => Math.max(-limit, Math.min(limit, v));

export interface OpggEffect {
  value: number;
  reason?: string;
}
const NONE: OpggEffect = { value: 0 };

/** OP.GG'nin en az bir şampiyonda listelediği eklentiler; diğerleri hakkında bir şey bilinmez. */
const SEEN = new Set<number>(seenAugments);
/** Bundan kısa liste, listede olmamayı anlamlandırmaya yetmez. */
const FULL_LIST = 40;

/**
 * "top": OP.GG yalnızca 3-5. kademeleri verir; tanıdığı hâlde listelemediği eklenti ya en iyi iki
 * kademededir ya da o şampiyonda hiç çıkmaz. 59 gerçek maçta bu grup ortalamanın 1,4-2,1 katı,
 * 5. kademe ise 0,04 katı sıklıkta seçilmişti.
 */
export type Standing = "top" | "fine" | "weak" | "unknown";
export function opggStanding(data: OpggData | null | undefined, id: number): Standing {
  if (!data) return "unknown";
  const row = data.augments.get(id);
  if (row) return row.tier >= 5 ? "weak" : "fine";
  return data.augments.size >= FULL_LIST && SEEN.has(id) ? "top" : "unknown";
}

export function opggAugmentEffect(data: OpggData | null | undefined, id: number, champion: string): OpggEffect {
  const standing = opggStanding(data, id);
  if (!data || standing === "unknown") return NONE;
  if (standing === "top") return { value: 6, reason: `OP.GG'ye göre ${champion} ile gözde seçeneklerden` };
  const row = data.augments.get(id)!;
  const rows = [...data.augments.values()];
  const weight = rows.reduce((s, r) => s + r.popular, 0);
  const mean = weight > 0 ? rows.reduce((s, r) => s + r.performance * r.popular, 0) / weight : row.performance;
  const sure = row.popular / (row.popular + 0.04);
  const base = row.tier <= 3 ? 2 : row.tier === 4 ? -2 : -9;
  const value = base + clamp((row.performance - mean) / 10, 1) * 3 * sure;
  return {
    value,
    reason:
      value >= 3
        ? `OP.GG maçlarında ${champion} ile iyi iş çıkarıyor`
        : value <= -5
          ? `OP.GG maçlarında ${champion} ile geride kalıyor`
          : undefined,
  };
}

export function opggItemEffect(data: OpggData | null | undefined, baseId: number, champion: string): OpggEffect {
  const row = data?.items.get(baseId);
  if (!row) return NONE;
  const value = 2 + Math.min(1, row.pickRate / 0.3) * 5 + clamp(row.delta * 150, 4);
  return { value, reason: value >= 4 ? `ARAM'da ${champion} oyuncularının sık seçimi (OP.GG)` : undefined };
}
