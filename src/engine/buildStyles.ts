import { ChampRole, ChampionMeta, DamageClass } from "../data/championProfiles";
import { BuildStyle } from "../types/game";
import type { PassiveKey, Weights } from "./buildProfile";

interface StyleRule {
  label: string;
  /** Şampiyon bu yönde hangi rol gibi oynanır; eşya ve eklenti kuralları buna göre çalışır. */
  role: ChampRole;
  damage: (champ: ChampionMeta) => DamageClass;
  weights?: Partial<Weights>;
  passives?: Partial<Record<PassiveKey, number>>;
  /** Kiti bu yöne yatkın mı? Değilse de seçilebilir, yalnızca soluk gösterilir. */
  fits: (champ: ChampionMeta) => boolean;
}

const has = (champ: ChampionMeta, ...traits: string[]) => traits.some((t) => champ.traits.includes(t));
const isAp = (c: ChampionMeta) => c.damage === "AP" || (c.damage === "Tank" && c.deals === "AP");
const usesAd = (c: ChampionMeta) => c.damage === "Hybrid" || !isAp(c);

export const BUILD_STYLES: Record<Exclude<BuildStyle, "auto">, StyleRule> = {
  full_w: {
    label: "Full W · Can + AD",
    role: "bruiser",
    damage: () => "AD",
    weights: { hp: 1.2, ad: 1.2, haste: 0.55, as: 0.1, armor: 0.15, mr: 0.15, armorPen: 0, lethality: 0 },
    fits: c => c.key === "sett",
  },
  ad: {
    label: "AD",
    role: "skirmisher",
    damage: () => "AD",
    weights: { ad: 1, haste: 0.65, as: 0.5 },
    fits: usesAd,
  },
  crit: {
    label: "Kritik",
    role: "marksman",
    damage: () => "AD",
    weights: { crit: 1, as: 0.75, lethality: 0.2 },
    fits: (c) => usesAd(c) && (has(c, "crit") || c.role === "marksman" || c.role === "skirmisher"),
  },
  on_hit: {
    label: "İsabet",
    role: "skirmisher",
    damage: (c) => (isAp(c) || c.damage === "Hybrid" ? "Hybrid" : "AD"),
    weights: { as: 1.1, crit: 0.1, lethality: 0.05 },
    passives: { on_hit: 1.2 },
    fits: (c) => has(c, "on_hit", "attack_speed") || (usesAd(c) && (c.role === "marksman" || c.role === "skirmisher")),
  },
  lethality: {
    label: "Zırh deşme",
    role: "assassin",
    damage: () => "AD",
    weights: { lethality: 1.1, crit: 0.05 },
    fits: (c) => usesAd(c) && c.role !== "tank" && c.role !== "enchanter",
  },
  ap: {
    label: "AP",
    role: "mage",
    damage: () => "AP",
    fits: (c) => isAp(c) || c.damage === "Hybrid" || c.deals !== "AD",
  },
  bruiser: {
    label: "Dövüşçü",
    role: "bruiser",
    damage: (c) => (isAp(c) ? "AP" : "AD"),
    fits: (c) => !c.ranged && c.role !== "enchanter",
  },
  tank: {
    label: "Tank",
    role: "tank",
    damage: () => "Tank",
    fits: (c) => c.role === "tank" || c.role === "bruiser" || has(c, "hp_stacker"),
  },
  support: {
    label: "Destek",
    role: "enchanter",
    damage: () => "AP",
    fits: (c) => c.role === "enchanter" || has(c, "ally_support"),
  },
};

export interface StyleOption {
  id: BuildStyle;
  label: string;
  fits: boolean;
}

/** Yatkınlık sıralamayı belirler, oyuncunun seçimini kısıtlamaz. */
export function styleOptions(champ: ChampionMeta): StyleOption[] {
  const options = Object.entries(BUILD_STYLES)
    .filter(([id, rule]) => id !== "full_w" || rule.fits(champ))
    .map(([id, rule]) => ({ id: id as BuildStyle, label: rule.label, fits: rule.fits(champ) }));
  return [{ id: "auto", label: "Otomatik", fits: true }, ...options.sort((a, b) => Number(b.fits) - Number(a.fits))];
}

/** Eşya profiliyle aynı hasar yönü. Alt tür yalnız ilgili nitelikleri değiştirir. */
export function manualPath(style: BuildStyle | undefined, champ: ChampionMeta) {
  if (!style || style === "auto") return undefined;
  if (style === "support") return "Aşırı İyileştirme / Destek";
  if (style === "tank") return "Full Tank";
  return BUILD_STYLES[style].damage(champ) === "AP" ? "Full AP" : "Full AD";
}

const key = (championId: number) => `blz_build_${championId}`;

/** Seçim şampiyon başına hatırlanır. */
export function loadBuildStyle(championId: number): BuildStyle {
  try {
    const saved = localStorage.getItem(key(championId));
    return saved && saved in BUILD_STYLES ? (saved as BuildStyle) : "auto";
  } catch {
    return "auto";
  }
}

export function saveBuildStyle(championId: number, style: BuildStyle): void {
  try {
    if (style === "auto") localStorage.removeItem(key(championId));
    else localStorage.setItem(key(championId), style);
  } catch {
    // Depo kapalıysa seçim bu maç için geçerli kalır.
  }
}
