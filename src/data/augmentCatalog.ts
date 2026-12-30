import augmentData from "./generated/augments.json";
import mayhemSlots from "../engine/v5/slots.json";
import { AugmentCatalogEntry, GameMode } from "../types/game";
import { CatalogItem, ITEMS, RawStats, StatKey, findItem } from "./itemCatalog";

/** Eklentinin işe yaraması için şampiyonda / build'de bulunması gereken şey. */
export type Need =
  | "attacks"
  | "abilities"
  | "ultimate"
  | "dash"
  | "immobilize"
  | "ally_heal"
  | "self_heal"
  | "crit"
  | "mana"
  | "dot"
  | "ranged"
  | "stealth"
  | "summons"
  | "stacking"
  | "melee_hp"
  | "ap"
  | "spell_damage";

/** Nitelik olmayan etkiler. */
export type Effect = "damage" | "survive" | "sustain" | "mobility" | "control" | "random" | "economy";

export interface AugmentProfile {
  known: boolean;
  needs: Need[];
  /** true: ihtiyaçlardan biri yeter ("saldırıların ve yeteneklerin…", "atılma ya da görünmezlik"). */
  either: boolean;
  stats: StatKey[];
  effects: Effect[];
  /** Alındıktan sonra değeri artan eşya nitelikleri / pasifleri. */
  wants: (StatKey | "on_hit" | "dot" | "stasis" | "spellblade" | "adaptive")[];
  counters: ("healing" | "shielding" | "tankHp" | "resist" | "fragile" | "burst" | "hardCc" | "apDamage")[];
  /** Doğrudan bağlı olduğu eşyalar (baseId). */
  itemIds: number[];
}

type Rule<T> = [T, RegExp];

const NEED_RULES: Rule<Need>[] = [
  ["attacks", /your (basic )?attacks?\b|when you attack|on-hit|every \w+ (consecutive )?attack|attacks? (against|deal|fire)|attacking enemy|\d attacks,/i],
  ["abilities", /your (non-ultimate |basic )?abilit|(using|casting|cast) an ability|with an? (non-ultimate )?ability|(damaging|hitting enemies with|enemies with) abilit|ability hit|spell cast|attacks? (and|or) abilit/i],
  ["ultimate", /your ultimate/i],
  ["dash", /(your|using a|after using a|after a) (dash|blink|leap)|dashing (or|with)|a dash, blink|\bdash or blink/i],
  ["immobilize", /immobiliz\w+/i],
  ["ally_heal", /heal(ing|s)? (and|or) shield(ing|s)? (an? all|all|applies|increases|your)|(your|when) heals and shields|shielding an ally|on an ally|healing or shielding(?! yourself)|heal or prevent \d+ damage to allies/i],
  ["self_heal", /healing and health regen|healing or shielding yourself/i],
  ["crit", /critical strike chance is capped|when you critically strike|your critical strikes|by critical strikes|on critical strikes|% of your critical strike chance|of your crit chance|critically defend/i],
  ["mana", /your (max )?mana\b|mana costs|mana from your items|mana you spend/i],
  ["dot", /burn effects|damage over time effects|damage-over-time/i],
  ["ranged", /far range|far away|close to your max attack range|you are now melee|more damage with distance/i],
  ["stealth", /exit(ing)? stealth/i],
  ["summons", /your summons|your clones and traps/i],
  ["stacking", /permanent stacks/i],
];

/**
 * Metnin yalnızca eklentinin kendi yaptığını anlatan parçaları şart değildir:
 * "Arılar isabet etkilerini uygular" düz vuruş, "sert kontrolü engeller" sert kontrol istemez.
 */
const OWN_EFFECTS = /\b(and )?(also )?(apply|applies|applying) (your )?on-hit( effects)?|\bblocks [^.]*/gi;

/** Birlikte geçtiklerinde genelde "ya da" anlamına gelen ihtiyaçlar. */
const ALTERNATIVES: Need[][] = [
  ["attacks", "abilities"],
  ["dash", "stealth"],
  ["stealth", "summons"],
];
/** Sırayla ikisini de isteyen metin: "yetenek kullandıktan sonra bir sonraki saldırın". */
const IN_SEQUENCE = /after (casting|using) an ability, your next (basic )?attack|when you deal damage with an attack, your next ability/i;

const STAT_RULES: Rule<StatKey>[] = [
  ["haste", /gain[^.]*ability haste|ability haste (equal|based|per)|cooldown reduction|item haste|reduces? (its|the|your)[^.]*cooldowns?/i],
  ["as", /(gain|and|grants?)[^.]*attack speed/i],
  ["ad", /(gain|grants?|and)[^.]*(?<!attack )attack damage/i],
  ["ap", /(gain|grants?|into|increase)[^.]*ability power/i],
  ["crit", /gain[^.]*crit(ical)?( strike)? chance/i],
  ["lethality", /lethality/i],
  ["armorPen", /armor penetration/i],
  ["magicPen", /magic penetration/i],
  ["hp", /(gain|grants?|increase)[^.]*(bonus|max|percent bonus|x|\d%?)? health\b(?! regen)/i],
  ["armor", /(gain|grants?)[^.]*\barmor\b(?! penetration)/i],
  ["mr", /(gain|grants?)[^.]*magic resist/i],
  ["omnivamp", /omnivamp|lifesteal|life steal/i],
  ["healPower", /heal and shield power/i],
  ["ms", /(gain|grants?)[^.]*move(ment)? speed/i],
  ["tenacity", /tenacity/i],
];

const EFFECT_RULES: Rule<Effect>[] = [
  ["damage", /(magic|physical|true|additional|bonus|extra|massive|adaptive) damage|damage over time|more damage|execute|keystone runes|\bburn\b/i],
  ["survive", /invulnerable|untargetable|stasis|\bshield\b|damage reduction|less damage|revive|can't die|no unit can die|unkillable/i],
  ["sustain", /(heal|heals|healing) (you|for|based)|restores? (x|\d+)? ?health|constantly heal|health regen/i],
  ["mobility", /move(ment)? speed|teleport|flash/i],
  ["control", /\b(slow(s|ing)?|root|stun|knock|polymorph|taunts?)\b/i],
  ["random", /random/i],
  ["economy", /\bgold\b|anvils?\b/i],
];

const COUNTER_RULES: Rule<AugmentProfile["counters"][number]>[] = [
  ["healing", /grievous|grevious|wounds/i],
  ["shielding", /reduces (any|their) shields/i],
  ["tankHp", /(percent |% )?(of )?(their |target )?(max|current) health[^.]*(damage)|larger they are than you|infinitely stacking burn/i],
  ["resist", /penetration|shred/i],
  ["fragile", /(gain|grants?)[^.]*(?<!based on )lethality/i],
  ["burst", /invulnerable|untargetable|stasis|damage reduction|\bshield (after|for|at|upon)|gain a (massive|max)[^.]*shield/i],
  ["hardCc", /immune to crowd control|spell shield|black shield|blocks the next|tenacity/i],
  ["apDamage", /blocks magic damage|magic resist/i],
];

/** Metinden çıkarılamayan ya da özel ele alınması gereken eklentiler (İngilizce ada göre). */
const OVERRIDES: Record<string, Partial<AugmentProfile>> = {
  jeweledgauntlet: { needs: ["abilities"], stats: ["crit"], effects: ["damage"], wants: ["crit"] },
  jeweledbracelet: { needs: ["abilities"], stats: ["crit"], effects: ["damage"], wants: ["crit"] },
  vulnerability: { needs: ["dot"], wants: ["crit", "dot"] },
  eureka: { needs: ["abilities", "ap"], stats: ["haste"], wants: ["ap"] },
  marksmage: { needs: ["attacks", "ap"], stats: ["ap"], effects: ["damage"], wants: ["ap", "as"] },
  masterofduality: { needs: ["attacks", "abilities"], either: true, stats: ["ap", "ad"], wants: ["as", "haste", "on_hit"] },
  mysticpunch: { needs: ["attacks"], stats: ["haste"], wants: ["as", "on_hit"] },
  tapdancer: { needs: ["attacks"], stats: ["as"], wants: ["on_hit", "as", "ms"] },
  dualwield: { needs: ["attacks"], wants: ["on_hit", "as"] },
  doubletap: { needs: ["attacks", "crit"], wants: ["on_hit", "crit"] },
  fanthehammer: { needs: ["attacks", "ranged"], effects: ["damage"], wants: ["on_hit"] },
  typhoon: { wants: ["on_hit", "as"] },
  twicethrice: { wants: ["on_hit", "as"] },
  firebrand: { wants: ["as", "on_hit", "dot"] },
  lightningstrikes: { wants: ["as", "on_hit"] },
  etherealweapon: { needs: ["abilities"], effects: ["damage"], wants: ["on_hit"] },
  infernalconduit: { needs: ["abilities", "spell_damage"], stats: ["haste"], effects: ["damage"], wants: ["dot", "haste"] },
  slowcooker: { needs: ["melee_hp"], effects: ["damage"], stats: [], wants: ["hp", "dot"] },
  heavyhitter: { needs: ["attacks", "melee_hp"], effects: ["damage"], stats: [], wants: ["hp", "as"] },
  mindtomatter: { needs: ["mana"], stats: ["hp"], wants: ["mana"] },
  overflow: { needs: ["mana"], effects: ["damage"], stats: [], wants: ["mana"] },
  apexinventor: { needs: [], stats: ["haste"], wants: ["stasis"] },
  spellwake: { needs: ["abilities"], effects: ["damage"], wants: ["haste"] },
  magicmissile: { needs: ["abilities"], effects: ["damage"], wants: ["haste"], counters: ["tankHp"] },
  phenomenalevil: { needs: ["abilities"], stats: ["ap"], wants: ["haste"] },
  adapt: { needs: [], stats: ["ap"], effects: [], wants: ["ap"] },
  escapade: { needs: [], stats: ["ad"], effects: [], wants: ["ad"] },
  bluntforce: { needs: [], stats: ["ad"], effects: [], wants: ["ad"] },
  witchfulthinking: { needs: [], stats: ["ap"], effects: [], wants: ["ap"] },
  deft: { needs: ["attacks"], stats: ["as"], wants: ["on_hit"] },
  withhaste: { needs: [], stats: ["ms"], wants: ["haste"] },
  tankitorleaveit: { needs: [], stats: ["crit"], effects: ["survive"], wants: ["crit"] },
  slowandsteady: { needs: ["attacks"], stats: ["ad"], effects: [], wants: ["ad", "crit"] },
  symphonyofwar: { needs: ["attacks"], stats: ["as"], effects: ["damage", "sustain"], wants: ["as", "on_hit"] },
  cerberus: { needs: ["attacks"], stats: ["as"], effects: ["damage"], wants: ["as", "on_hit"] },
  goliath: { needs: ["melee_hp"], stats: ["hp", "ad", "ap"], effects: [], wants: ["hp"], counters: [] },
  celestialbody: { needs: ["melee_hp"], stats: ["hp"], effects: ["survive"], wants: ["armor", "mr"], counters: ["burst"] },
  tankengine: { needs: ["melee_hp"], stats: ["hp"], effects: ["survive"], wants: ["armor", "mr"], counters: [] },
  giantslayer: { needs: [], stats: ["ms"], effects: ["damage"], wants: [], counters: ["tankHp"] },
  drawyoursword: { needs: ["ranged", "attacks"], stats: ["ad", "as", "hp", "omnivamp"], effects: [], wants: ["ad", "as"] },
  courageofthecolossus: { needs: ["immobilize"], stats: [], effects: ["survive"], wants: ["hp"], counters: ["burst"] },
  soulsiphon: { needs: ["crit"], stats: ["crit"], effects: ["sustain"], wants: ["crit"] },
  scopedweapons: { needs: ["attacks", "ranged"], stats: [], effects: ["damage"], counters: ["hardCc"] },
  scopierweapons: { needs: ["attacks", "ranged"], stats: [], effects: ["damage"], counters: ["hardCc"] },
  scopiestweapons: { needs: ["attacks", "ranged"], stats: [], effects: ["damage"], counters: ["hardCc"] },
  holyfire: { needs: ["ally_heal"], effects: ["damage"], stats: [], wants: ["healPower", "dot"], counters: ["tankHp"] },
  critncast: { needs: ["crit", "abilities"], stats: ["haste"], wants: ["crit"] },
  bigshot: { needs: ["crit", "attacks"], stats: ["ad", "crit"], wants: ["crit", "as"] },
  nomananoproblem: { needs: ["mana", "abilities"], stats: ["ap"], wants: ["mana", "ap"] },
  giftofthedrowned: { needs: [], stats: ["lethality"], wants: ["hp"], effects: [] },
  gash: { needs: ["attacks"], stats: ["as"], effects: ["damage"], wants: ["armor", "as"] },
  puristcaster: { needs: ["abilities"], stats: ["haste"], effects: [], wants: [] },
  bloodrazor: { effects: ["damage"], counters: ["tankHp"] },
  numbtopain: { needs: [], stats: [], effects: ["survive"], counters: ["burst"] },
  upgradesheen: { wants: ["spellblade"], effects: ["damage", "sustain"], stats: [], needs: [] },
  grievousvenom: { needs: [], stats: [], effects: [], counters: ["healing", "shielding"] },
  toothfairy: { needs: [], stats: ["lethality", "magicPen"], effects: ["damage"], counters: ["fragile"] },
  erosion: { needs: [], stats: [], effects: ["damage"], counters: ["resist"] },
  threadtheneedle: { needs: [], stats: ["armorPen", "magicPen"], effects: [], wants: [], counters: ["resist"] },
};

const ITEM_LINKS: Record<string, number[]> = {
  collector: [6676],
  cutlass: [4004],
  hubris: [6697],
  infinityedge: [3031],
  immolate: [6664, 3068],
  zhonyas: [3157],
  deathsdance: [6333],
  mikaelsblessing: [3222],
  ravenoushydra: [3074],
  stormsurge: [4646],
  sunderedsky: [6610],
  swordofblossomingdawn: [4011],
  thornmail: [3075],
  sheen: [3078, 3100, 6662, 2510, 3508],
};

const normalize = (s: string) => s.toLowerCase().replace(/[^a-z0-9]/g, "");

function linkedItems(name: string, text: string): number[] {
  const upgrade = /^upgrade(.+)$/.exec(name)?.[1];
  if (upgrade) return ITEM_LINKS[upgrade] ?? [];
  if (/heartsteel/i.test(text) || name.includes("heartsteel")) return [3084];
  if (name.includes("woogletswitchcap")) return [3089, 3157];
  if (name.includes("threesacredtreasures")) return [3031, 4015, 3146];
  if (name === "ultrahydra") return [3074, 6698, 3748];
  if (name === "dontstopcleavin") return [3071];
  if (name === "trueeternity") return [6657];
  return [];
}

const profileCache = new WeakMap<AugmentCatalogEntry, AugmentProfile>();

export function augmentProfile(entry: AugmentCatalogEntry): AugmentProfile {
  const cached = profileCache.get(entry);
  if (cached) return cached;

  const text = entry.descEn ?? "";
  const name = normalize(entry.nameEn);
  const override = OVERRIDES[name];
  const match = <T>(rules: Rule<T>[]) => rules.filter(([, re]) => re.test(text)).map(([key]) => key);
  const itemIds = linkedItems(name, text);
  const demands = text.replace(OWN_EFFECTS, " ");
  const needs = NEED_RULES.filter(([, re]) => re.test(demands)).map(([need]) => need);
  const profile: AugmentProfile = {
    known: Boolean(text || override || itemIds.length),
    needs,
    either: !IN_SEQUENCE.test(text) && ALTERNATIVES.some((pair) => needs.length === 2 && pair.every((n) => needs.includes(n))),
    stats: match(STAT_RULES),
    effects: match(EFFECT_RULES),
    wants: [],
    counters: match(COUNTER_RULES),
    itemIds,
    ...(override?.needs ? { either: false } : {}),
    ...override,
  };
  if (/adaptive force/i.test(text)) {
    profile.wants = [...profile.wants, "adaptive"];
    profile.stats = [...new Set<StatKey>([...profile.stats, "ad", "ap"])];
  }
  if (!override?.wants) {
    if (/on-hit/i.test(text)) profile.wants.push("on_hit", "as");
    if (profile.needs.includes("crit")) profile.wants.push("crit");
    if (profile.needs.includes("dot")) profile.wants.push("dot");
    if (profile.needs.includes("ally_heal")) profile.wants.push("healPower");
    if (/your max health|based on your (max|bonus) health/i.test(text)) profile.wants.push("hp");
  }
  profileCache.set(entry, profile);
  return profile;
}

// ------------------------------------------------- Arena nitelik kristalleri
const SHARDS: [key: string, nameTr: string, nameEn: string, stats: RawStats][] = [
  ["AttackDamage", "Saldırı Gücü Kristali", "Attack Damage Shard", { ad: 1 }],
  ["AbilityPower", "Yetenek Gücü Kristali", "Ability Power Shard", { ap: 1 }],
  ["AttackSpeed", "Saldırı Hızı Kristali", "Attack Speed Shard", { as: 1 }],
  ["AbilityHaste", "Yetenek Hızı Kristali", "Ability Haste Shard", { haste: 1 }],
  ["Crit", "Kritik Vuruş Kristali", "Critical Strike Shard", { crit: 1 }],
  ["CritDamage", "Kritik Vuruş Hasarı Kristali", "Critical Damage Shard", { crit: 1 }],
  ["ArmorPen", "Zırh Delme Kristali", "Armor Penetration Shard", { armorPen: 1 }],
  ["Lethality", "Zırh Deşme Kristali", "Lethality Shard", { lethality: 1 }],
  ["MagicPen", "Büyü Nüfuzu Kristali", "Magic Penetration Shard", { magicPen: 1 }],
  ["Health", "Can Kristali", "Health Shard", { hp: 1 }],
  ["Armor", "Zırh Kristali", "Armor Shard", { armor: 1 }],
  ["MagicResist", "Büyü Direnci Kristali", "Magic Resist Shard", { mr: 1 }],
  ["Resists", "Kırılmaz Kristal", "Unbreakable Shard", { armor: 1, mr: 1 }],
  ["HasteSpeed", "Atiklik Kristali", "Swiftness Shard", { as: 1, haste: 1 }],
  ["Power", "Kudret Kristali", "Power Shard", { ad: 1, ap: 1 }],
  ["Omnivamp", "Mutlak Sömürü Kristali", "Omnivamp Shard", { omnivamp: 1 }],
  ["HealShield", "İyileştirme ve Kalkan Gücü Kristali", "Heal and Shield Power Shard", { healPower: 1 }],
  ["Tenacity", "Sıvışma Kristali", "Tenacity Shard", { tenacity: 1 }],
  ["MoveSpeed", "Hareket Hızı Kristali", "Move Speed Shard", { ms: 1 }],
];

const SHARD_ENTRIES: AugmentCatalogEntry[] = SHARDS.map(([key, nameTr, nameEn], i) => ({
  id: 900001 + i,
  apiName: `StatShard_${key}`,
  nameTr,
  nameEn,
  descTr: "Arena nitelik örsü seçeneği.",
  tier: "Silver",
  kind: "stat_anvil",
  iconUrl: "",
  mode: "arena",
}));

const SHARD_STATS = new Map(SHARD_ENTRIES.map((e, i) => [e.id, SHARDS[i][3]]));
export const shardStats = (id: number): RawStats | undefined => SHARD_STATS.get(id);

// ------------------------------------------- Arena örslerinden çıkan eşyalar
const itemCard = (item: CatalogItem): AugmentCatalogEntry => ({
  id: item.id,
  apiName: `Item_${item.id}`,
  nameTr: item.nameTr,
  nameEn: item.nameEn,
  descTr: item.descTr,
  tier: item.kind === "prismatic" ? "Prismatic" : "Gold",
  kind: item.kind === "prismatic" ? "prismatic_anvil" : "legendary_anvil",
  iconUrl: "",
  mode: "arena",
  itemId: item.id,
});

export const AUGMENT_CATALOG: AugmentCatalogEntry[] = [
  ...(augmentData.rows as Omit<AugmentCatalogEntry, "iconUrl">[]).map((a) => ({
    ...a,
    kind: "augment" as const,
    iconUrl: "",
  })),
  ...ITEMS.filter(
    (i) => i.modes.includes("arena") && (i.kind === "prismatic" || i.kind === "legendary")
  ).map(itemCard),
  ...SHARD_ENTRIES,
];

export const cardItem = (entry: AugmentCatalogEntry): CatalogItem | undefined =>
  entry.itemId ? findItem(entry.itemId) : undefined;

/** Uygulama açılışında çekilen güncel listeden, pakette olmayan yeni eklentileri ekler. */
export function mergeRemoteCatalog(remote: AugmentCatalogEntry[]): AugmentCatalogEntry[] {
  const known = new Set(AUGMENT_CATALOG.map((a) => a.id));
  const fresh = remote
    .filter((r) => !known.has(r.id) && r.nameTr)
    .map((r) => ({ ...r, kind: "augment" as const, mode: r.id < 1000 ? ("arena" as const) : ("aram" as const) }));
  return [...AUGMENT_CATALOG, ...fresh];
}

/** Aynı ada sahip Arena/Şamata kayıtları karışmasın diye katalog moda göre süzülür. */
export function catalogForMode(catalog: AugmentCatalogEntry[], mode: GameMode): AugmentCatalogEntry[] {
  if (mode === "arena") return catalog.filter((a) => a.mode !== "aram");
  if (mode === "aram_mayhem") {
    const slots: Record<string, string | null> = mayhemSlots;
    return catalog.filter(a => a.mode !== "arena" && Object.hasOwn(slots, a.id))
      .map(a => ({ ...a, spellBound: (slots[a.id] ?? undefined) as AugmentCatalogEntry["spellBound"] }));
  }
  if (mode === "aram") return catalog.filter((a) => a.mode !== "arena");
  return catalog;
}
