import { augmentProfile, cardItem, shardStats } from "../data/augmentCatalog";
import { ChampRole, ChampionMeta, lookupChampion } from "../data/championProfiles";
import { CatalogItem, RawStats, STAT_GOLD, StatKey } from "../data/itemCatalog";
import { AugmentCatalogEntry, LiveGameSnapshot, ThreatProfile } from "../types/game";
import { BUILD_STYLES } from "./buildStyles";
import { activePlayer, championOf, playerItems } from "./threats";

export type PassiveKey = "on_hit" | "dot" | "spellblade" | "heal_amp" | "ally" | "stasis" | "ult_haste";
export type Weights = Record<StatKey, number>;

export interface BuildProfile {
  fullW: boolean;
  /** Rolü ve hasar türü seçilen build'e göredir. */
  champ: ChampionMeta;
  /** Seçimden bağımsız, şampiyonun kendi hali. */
  native: ChampionMeta;
  /** Her niteliğin bu oyuncu için şu anki değeri (0 = işe yaramaz, 1 = birincil). */
  weights: Weights;
  passives: Record<PassiveKey, number>;
  owned: CatalogItem[];
  totals: Weights;
  legendaryCount: number;
  /** Arayüzde gösterilen build yönü, ör. "AP · kritik". */
  direction: string;
  /** Yön eldeki eşyalardan mı okundu, yoksa şampiyon varsayılanı mı? */
  fromItems: boolean;
  /** Oyuncu şampiyonun alışılmış rolünden farklı bir build seçti; genel istatistik ona uymaz. */
  offMeta: boolean;
  attackReliance: number;
  abilityReliance: number;
}

export const STAT_KEYS = Object.keys(STAT_GOLD) as StatKey[];
const zeroes = () => Object.fromEntries(STAT_KEYS.map((k) => [k, 0])) as Weights;
const clamp = (v: number, min: number, max: number) => Math.max(min, Math.min(max, v));

/** "power" = şampiyonun ana hasar niteliği (AD ya da AP), "pen" = ona karşılık gelen delme. */
type RoleRow = Partial<Weights> & { power: number; pen: number };

const ROLE_WEIGHTS: Record<ChampRole, RoleRow> = {
  marksman: { power: 1, pen: 0.7, as: 0.75, crit: 0.45, haste: 0.35, lifesteal: 0.5, omnivamp: 0.4, hp: 0.2, armor: 0.15, mr: 0.2, ms: 0.4, tenacity: 0.2 },
  mage: { power: 1, pen: 0.95, haste: 0.75, mana: 0.5, hp: 0.35, armor: 0.25, mr: 0.25, ms: 0.35, omnivamp: 0.3, tenacity: 0.15 },
  assassin: { power: 1, pen: 1, haste: 0.7, as: 0.15, hp: 0.25, armor: 0.25, mr: 0.25, ms: 0.45, omnivamp: 0.35, lifesteal: 0.3, tenacity: 0.2 },
  bruiser: { power: 0.9, pen: 0.45, as: 0.35, haste: 0.75, hp: 0.8, armor: 0.6, mr: 0.6, lifesteal: 0.55, omnivamp: 0.65, ms: 0.45, tenacity: 0.6 },
  skirmisher: { power: 0.95, pen: 0.55, as: 0.7, crit: 0.2, haste: 0.5, hp: 0.5, armor: 0.4, mr: 0.4, lifesteal: 0.65, omnivamp: 0.55, ms: 0.45, tenacity: 0.5 },
  tank: { power: 0.2, pen: 0.1, haste: 0.7, hp: 1, armor: 0.95, mr: 0.95, ms: 0.5, tenacity: 0.6, mana: 0.3 },
  enchanter: { power: 0.6, pen: 0.2, haste: 0.9, healPower: 1, mana: 0.4, hp: 0.45, armor: 0.35, mr: 0.35, ms: 0.5, tenacity: 0.2 },
};

const ATTACK_RELIANCE: Record<ChampRole, number> = {
  marksman: 1,
  skirmisher: 0.95,
  bruiser: 0.6,
  assassin: 0.4,
  tank: 0.3,
  mage: 0.12,
  enchanter: 0.15,
};
const ABILITY_RELIANCE: Record<ChampRole, number> = {
  mage: 1,
  enchanter: 1,
  assassin: 0.95,
  bruiser: 0.8,
  tank: 0.75,
  skirmisher: 0.6,
  marksman: 0.45,
};

function baseWeights(champ: ChampionMeta): Weights {
  const { power, pen, ...rest } = ROLE_WEIGHTS[champ.role];
  const w = { ...zeroes(), ...rest };
  const has = (t: string) => champ.traits.includes(t);
  const ad = champ.damage === "AD" || champ.damage === "Hybrid" || (champ.damage === "Tank" && champ.deals === "AD");
  const ap = champ.damage === "AP" || champ.damage === "Hybrid" || (champ.damage === "Tank" && champ.deals === "AP");
  const split = champ.damage === "Hybrid" ? 0.8 : 1;
  if (ad) {
    w.ad = power * split;
    w.armorPen = pen * split;
    w.lethality = pen * split * (champ.role === "assassin" ? 1 : champ.role === "marksman" ? 0.55 : 0.35);
  }
  if (ap) {
    w.ap = power * split;
    w.magicPen = pen * split;
    w.magicPenPct = pen * split;
  }
  if (!ad) {
    w.crit = 0;
    w.lifesteal = Math.min(w.lifesteal, 0.15);
  }
  if (has("crit") && ad) w.crit = champ.role === "marksman" || champ.role === "skirmisher" ? 1 : 0.35;
  if (has("on_hit") || has("attack_speed")) w.as = Math.max(w.as, champ.role === "tank" ? 0.3 : 0.85);
  else if (champ.role === "mage" || champ.role === "enchanter") w.as = 0.03;
  if (has("on_hit") && !has("crit")) w.crit = Math.min(w.crit, 0.25);
  if (has("ability_haste")) w.haste += 0.15;
  if (has("hp_stacker")) w.hp += 0.15;
  if (has("healing") && champ.role !== "enchanter") w.omnivamp += 0.1;
  if (has("mana_hungry")) w.mana = 0.8;
  if (!champ.usesMana) w.mana = 0;
  return w;
}

// Hasar veren ultisini sık kullanmaktan özellikle yararlanan AP şampiyonları.
const ULT_CASTERS = new Set(["ahri", "annie", "fiddlesticks", "karthus", "kassadin", "lissandra",
  "malphite", "malzahar", "swain", "teemo", "vex"]);

function basePassives(champ: ChampionMeta): Record<PassiveKey, number> {
  const has = (t: string) => champ.traits.includes(t);
  return {
    on_hit: has("on_hit") ? 1 : has("attack_speed") ? 0.4 : 0.1,
    dot: has("dot") ? 1 : champ.role === "mage" ? 0.6 : champ.role === "tank" ? 0.6 : 0.2,
    spellblade: has("spellblade") ? 1 : champ.role === "bruiser" || champ.role === "skirmisher" ? 0.45 : 0.15,
    heal_amp: has("healing") || has("shielding") ? 0.9 : 0.1,
    ally: champ.role === "enchanter" ? 1 : champ.role === "tank" ? 0.25 : -1,
    stasis: 0.4,
    ult_haste: ULT_CASTERS.has(champ.key) ? 1 : 0.3,
  };
}

/** "adaptive" ve tanımsız nitelikleri çözerek düz nitelik listesi verir. */
export function resolveStats(stats: RawStats, weights: Weights): [StatKey, number][] {
  return (Object.entries(stats) as [StatKey | "adaptive", number][]).map(([key, value]) =>
    // Uyarlanabilir kuvvet AP olarak yazılır; AD karşılığı %60'ıdır.
    key === "adaptive" ? (weights.ap > weights.ad ? ["ap", value] : ["ad", value * 0.6]) : [key, value]
  );
}

const DIRECTION_LABELS: [string, (g: Weights) => number][] = [
  ["kritik", (g) => g.crit],
  ["isabet / saldırı hızı", (g) => g.as],
  ["zırh deşme", (g) => g.lethality],
];

export function buildProfile(
  snapshot: LiveGameSnapshot,
  picked: AugmentCatalogEntry[],
  threats: ThreatProfile
): BuildProfile {
  const me = activePlayer(snapshot);
  const native = me ? championOf(me) : lookupChampion(snapshot.activeChampion);
  const auto = !snapshot.buildStyle || snapshot.buildStyle === "auto";
  const fullW = BUILD_STYLES.full_w.fits(native) &&
    (snapshot.buildStyle === "full_w" || (auto && snapshot.gameMode === "aram_mayhem" && !picked.some(a=>a.id===3063)));
  const style = fullW ? BUILD_STYLES.full_w :
    snapshot.buildStyle && snapshot.buildStyle !== "auto" && snapshot.buildStyle !== "full_w" ? BUILD_STYLES[snapshot.buildStyle] : null;
  const champ = style ? { ...native, role: style.role, damage: style.damage(native) } : native;
  const offMeta = champ.role !== native.role || (champ.damage === "AP") !== (native.damage === "AP");
  const live = playerItems(me);
  const liveBases = new Set(live.map((i) => i.baseId));
  // "Aldım" denilen örs eşyaları canlı veriye düşene kadar envanterde sayılır.
  const owned = [...live, ...picked.flatMap((p) => cardItem(p) ?? []).filter((i) => !liveBases.has(i.baseId))];

  const weights = { ...baseWeights(champ), ...style?.weights };
  const passives = { ...basePassives(champ), ...style?.passives };
  const totals = zeroes();
  const gold = zeroes();
  for (const item of owned) {
    for (const [key, value] of resolveStats(item.stats, weights)) {
      totals[key] += value;
      gold[key] += value * STAT_GOLD[key];
    }
  }

  // --- 1) Eldeki eşyalar build yönünü belirler ---------------------------
  const adGold = gold.ad + gold.lethality + gold.armorPen + gold.crit;
  const apGold = gold.ap + gold.magicPen + gold.magicPenPct;
  const defGold = gold.hp + gold.armor + gold.mr;
  const offense = adGold + apGold;
  const fromItems = offense + defGold >= 1500;

  // Oyuncu yönü kendisi seçtiyse eldeki eşyalar onu değiştirmez.
  if (!style && offense >= 700) {
    const trust = Math.min(0.75, offense / 6000);
    const adShare = adGold / offense;
    const power = Math.max(weights.ad, weights.ap);
    const pen = Math.max(weights.armorPen, weights.magicPen);
    const mix = (base: number, share: number, top: number) => base * (1 - trust) + Math.min(1, share * 1.15) * top * trust;
    const kit = { ad: weights.ad, ap: weights.ap };
    // Kitinin hiç ölçeklenmediği türe tek eşyayla dönülmez; ancak build çoğunlukla oradaysa.
    if (kit.ad > 0 || (adShare > 0.6 && offense > 3000)) {
      weights.ad = mix(kit.ad, adShare, power);
      weights.armorPen = mix(weights.armorPen, adShare, pen);
      weights.lethality *= kit.ad > 0 ? 1 - trust * (1 - adShare) : 1;
    }
    if (kit.ap > 0 || (adShare < 0.4 && offense > 3000)) {
      weights.ap = mix(kit.ap, 1 - adShare, power);
      weights.magicPen = mix(weights.magicPen, 1 - adShare, pen);
      weights.magicPenPct = weights.magicPen;
    }
  }

  if (!style && offense + defGold >= 2500) {
    // Tank yapan dövüşçü ya da hasar yapan tank: ağırlık harcanan altına kayar.
    const defShare = defGold / (offense + defGold);
    const expected = champ.role === "tank" ? 0.9 : champ.role === "bruiser" ? 0.45 : champ.role === "enchanter" ? 0.4 : 0.12;
    const drift = clamp(defShare - expected, -0.5, 0.5);
    if (Math.abs(drift) > 0.15) {
      for (const key of ["hp", "armor", "mr"] as const) weights[key] = clamp(weights[key] + drift * 0.7, 0.05, 1.15);
      for (const key of ["ad", "ap"] as const) if (weights[key] > 0) weights[key] = clamp(weights[key] - drift * 0.6, 0.05, 1.1);
    }
  }

  if (!style && weights.ad > 0.3 && champ.role !== "tank") {
    const total = gold.crit + gold.as + gold.lethality;
    if (total >= 500) {
      const steer = (key: "crit" | "as" | "lethality", strength: number) => {
        weights[key] = clamp(weights[key] + (gold[key] / total - 0.33) * strength, 0.05, 1.1);
      };
      steer("crit", weights.crit >= 0.2 ? 0.6 : 0.2);
      steer("as", 0.35);
      steer("lethality", weights.lethality >= 0.3 ? 0.6 : 0.2);
    }
    if (owned.some((i) => i.passives.includes("on_hit") && !i.groups.includes("spellblade"))) {
      passives.on_hit = Math.min(1.2, passives.on_hit + 0.25);
    }
  }
  if (owned.some((i) => i.passives.includes("dot"))) passives.dot = Math.min(1.2, passives.dot + 0.1);

  // --- 2) Alınmış eklentiler nitelik değerlerini değiştirir ---------------
  for (const entry of picked) {
    const profile = augmentProfile(entry);
    for (const want of profile.wants) {
      if (want === "on_hit" || want === "dot" || want === "stasis" || want === "spellblade") {
        passives[want] = Math.min(1.4, passives[want] + 0.4);
      } else if (want === "adaptive") {
        weights[weights.ap > weights.ad ? "ap" : "ad"] += 0.05;
      } else if (want === "crit") {
        // Mücevherli Eldiven türü eklentiler, normalde kritik kullanmayanlara da kritik açar.
        weights.crit = Math.max(weights.crit + 0.25, 0.75);
      } else if (want === "ap" || want === "ad") {
        weights[want] = weights[want] > 0.3 ? weights[want] + 0.15 : weights[want] + 0.1;
      } else if (want === "mana") {
        // Dönüşümün YG getirisi eşya puanında ayrıca hesaplanır.
        if (champ.usesMana && entry.apiName !== "NoManaNoProblem") weights.mana += 0.5;
      } else {
        weights[want] += 0.25;
      }
    }
    const shard = shardStats(entry.id);
    if (shard?.crit) totals.crit += 10;
  }

  // --- 3) Savunma değeri rakibin hasar türüne göre bölünür ----------------
  if (threats.enemyCount > 0) {
    weights.armor *= 0.5 + threats.scores.adDamage / 100;
    weights.mr *= 0.5 + threats.scores.apDamage / 100;
  }
  for (const key of STAT_KEYS) weights[key] = clamp(weights[key], 0, 1.25);

  const legendaryCount = owned.filter((i) => i.kind === "legendary" || i.kind === "prismatic").length;

  // --- 4) Okunabilir yön etiketi ------------------------------------------
  const hybrid = Math.abs(weights.ad - weights.ap) < 0.2 && weights.ad > 0.3;
  const defensive = Math.max(weights.hp, weights.armor, weights.mr) > Math.max(weights.ad, weights.ap) + 0.15;
  const parts = [
    champ.role === "enchanter" ? "Destek" : defensive ? "Tank" : hybrid ? "Karma" : weights.ap > weights.ad ? "AP" : "AD",
  ];
  const leaning = DIRECTION_LABELS.map(([label, pick]) => ({ label, v: pick(gold) })).sort((a, b) => b.v - a.v)[0];
  if (leaning.v >= 600) parts.push(leaning.label);
  else if (gold.hp + gold.armor + gold.mr >= 1500 && !defensive) parts.push("dayanıklı");

  return {
    fullW,
    champ,
    native,
    weights,
    passives,
    owned,
    totals,
    legendaryCount,
    direction: style ? style.label : parts.join(" · "),
    fromItems,
    offMeta,
    attackReliance: Math.max(
      ATTACK_RELIANCE[champ.role],
      champ.traits.includes("on_hit") || champ.traits.includes("attack_speed") ? 0.8 : 0
    ),
    abilityReliance: ABILITY_RELIANCE[champ.role],
  };
}
