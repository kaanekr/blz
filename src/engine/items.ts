import { augmentProfile } from "../data/augmentCatalog";
import { CatalogItem, STAT_GOLD, StatKey, findItem, shopPool } from "../data/itemCatalog";
import {
  AugmentCatalogEntry,
  GameMode,
  ItemRecommendation,
  LiveGameSnapshot,
  RecommendationPriority,
  ThreatKey,
  ThreatProfile,
} from "../types/game";
import { OpggData, opggItemEffect } from "../data/opgg";
import { learnedItemEffect } from "./learning";
import { BuildProfile, PassiveKey, buildProfile, resolveStats } from "./buildProfile";
import { analyzeEnemyThreats, listEnemies, playerItems } from "./threats";

const INVENTORY_SLOTS = 6;
/** Envanter dolduğunda bile takas için gösterilecek en az öneri. */
const MIN_SUGGESTIONS = 3;
/** Bu iyileşme düzeyinden sonra Ağır Yara en geç üçüncü önerideki yerini alır. */
const MUST_ANTI_HEAL = 55;

export interface ItemContext {
  snapshot: LiveGameSnapshot;
  threats: ThreatProfile;
  build: BuildProfile;
  picked: AugmentCatalogEntry[];
  /** Eldekiler + bu listede daha önce önerilmiş eşyalar. */
  inventory: CatalogItem[];
  /** Müttefiklerden biri zaten Ağır Yara uyguluyor mu? */
  allyAntiHeal: boolean;
  /** Gerçek maç verisi; yalnızca ARAM ve Şamata'da vardır. */
  opgg: OpggData | null;
}

/** OP.GG Arena için veri yayımlamıyor; ARAM verisi oraya taşınmaz. */
export const usesOpgg = (mode: GameMode) => mode === "aram" || mode === "aram_mayhem";

export function createItemContext(
  snapshot: LiveGameSnapshot,
  picked: AugmentCatalogEntry[],
  threats: ThreatProfile = analyzeEnemyThreats(snapshot),
  opgg: OpggData | null = null
): ItemContext {
  const build = buildProfile(snapshot, picked, threats);
  const enemies = new Set(listEnemies(snapshot));
  const allyAntiHeal = snapshot.players.some(
    (p) => !p.isActivePlayer && !enemies.has(p) && playerItems(p).some((i) => i.passives.includes("anti_heal"))
  );
  return { snapshot, threats, build, picked, inventory: build.owned, allyAntiHeal, opgg: usesOpgg(snapshot.gameMode) ? opgg : null };
}

export interface ItemScore {
  score: number;
  counter: number;
  synergy: number;
  defensive: boolean;
  reasons: string[];
}

const STAT_NAMES: Record<StatKey, string> = {
  ad: "saldırı gücü",
  ap: "yetenek gücü",
  as: "saldırı hızı",
  crit: "kritik",
  haste: "yetenek hızı",
  lethality: "zırh deşme",
  armorPen: "zırh delme",
  magicPen: "büyü nüfuzu",
  magicPenPct: "büyü nüfuzu",
  lifesteal: "can çalma",
  omnivamp: "mutlak sömürü",
  healPower: "iyileştirme gücü",
  mr: "büyü direnci",
  armor: "zırh",
  hp: "can",
  mana: "mana",
  ms: "hareket hızı",
  tenacity: "sıvışma",
};

/** Eşyanın niteliklerinin bu build'e uyumu (0-1). Kritik %100'ü aşan kısım boşa sayılır. */
function statFit(item: CatalogItem, ctx: ItemContext) {
  const { weights } = ctx.build;
  const heldCrit = ctx.inventory.reduce((s, i) => s + (i.stats.crit ?? 0), 0);
  let total = 0;
  let useful = 0;
  const held = { armor: 0, mr: 0, hp: 0 };
  for (const i of ctx.inventory) {
    held.armor += i.stats.armor ?? 0;
    held.mr += i.stats.mr ?? 0;
    held.hp += i.stats.hp ?? 0;
  }
  // Aynı savunmayı yığmanın getirisi azalır; karışık hasara karşı eşyalar dengelenir.
  const saturation = (key: StatKey) =>
    key === "armor" ? 1 / (1 + held.armor / 350) : key === "mr" ? 1 / (1 + held.mr / 350) : key === "hp" ? 1 / (1 + held.hp / 6000) : 1;
  const parts: { key: StatKey; value: number }[] = [];
  for (const [key, amount] of resolveStats(item.stats, weights)) {
    const gold = amount * STAT_GOLD[key];
    const usable = key === "crit" ? Math.min(amount, Math.max(0, 100 - heldCrit)) * STAT_GOLD.crit : gold;
    total += gold;
    const value = usable * weights[key] * saturation(key);
    useful += value;
    parts.push({ key, value });
  }
  if (total === 0) return { fit: 0.5, purity: 0.5, top: [] as StatKey[] };
  parts.sort((a, b) => b.value - a.value);
  const purity = useful / total;
  // Destek eşyaları ucuzdur; tam güç eşiği ona göre daha düşük.
  const fullPower = ctx.build.champ.role === "enchanter" ? 2000 : 3000;
  return {
    purity,
    // Yarısı verim (boşa giden nitelik var mı), yarısı toplam güç.
    fit: Math.min(1.1, purity * 0.55 + Math.min(1.1, useful / fullPower) * 0.45),
    top: parts.filter((p) => p.value > 0).slice(0, 2).map((p) => p.key),
  };
}

export const isFinished = (i: CatalogItem) => i.kind === "legendary" || i.kind === "prismatic" || i.baseId === 3040;
const legendaryCount = (ctx: ItemContext) =>
  ctx.inventory.filter(isFinished).length;

function names(threats: ThreatProfile, key: ThreatKey): string {
  const list = threats.sources[key];
  return list.length > 0 ? list.join(", ") : "Rakip takım";
}

/** Eşik altındaki tehdit karşı seçim gerektirmez; üstü 0-1'e ölçeklenir. */
const pressure = (value: number, from: number, to: number) => Math.max(0, Math.min(1, (value - from) / (to - from)));

interface CounterHit {
  value: number;
  reason: string;
  defensive?: boolean;
}

function counterHits(item: CatalogItem, ctx: ItemContext): CounterHit[] {
  const { threats, build, inventory } = ctx;
  const t = threats.scores;
  const s = item.stats;
  const has = (p: string) => item.passives.includes(p);
  const already = (p: string) => inventory.some((i) => i !== item && i.passives.includes(p));
  const hits: CounterHit[] = [];
  const add = (value: number, reason: string, defensive = false) => {
    if (value >= 2) hits.push({ value, reason, defensive });
  };
  const squishy = !["tank", "bruiser"].includes(build.champ.role);
  const physical = build.weights.ad >= build.weights.ap;
  const legendaries = legendaryCount(ctx);
  // Hasarcı ilk eşyada savunmaya dönmez; delme de ancak taban hasar varken değer kazanır.
  const guard = squishy ? [0.35, 0.6, 0.8][legendaries] ?? 0.9 : 1;
  const penTiming = [0.45, 0.8][legendaries] ?? 1;
  const armorHeld = inventory.reduce((sum, i) => sum + (i === item ? 0 : (i.stats.armor ?? 0)), 0);
  const mrHeld = inventory.reduce((sum, i) => sum + (i === item ? 0 : (i.stats.mr ?? 0)), 0);

  if (has("anti_heal") && !already("anti_heal")) {
    const share = ctx.allyAntiHeal ? 0.45 : 1;
    // Çivili Zırh yalnızca sana vuranlara Ağır Yara uygular.
    const reach = s.armor ? 0.7 : 1;
    add(pressure(t.healing, 30, 75) * 28 * share * reach, `Ağır Yara: ${names(threats, "healing")} çok iyileşiyor (%${t.healing})`);
  }
  if (has("anti_shield")) {
    add(pressure(t.shielding, 30, 75) * 26, `Kalkan kırar: ${names(threats, "shielding")} kalkanlarına karşı (%${t.shielding})`);
  }
  if (has("anti_tank")) {
    add(pressure(t.tankHp, 30, 80) * 16, `Can yığanı eritir: ${names(threats, "tankHp")} (%${t.tankHp})`);
  }
  if (s.armorPen || has("armor_shred")) {
    add(pressure(t.armorStack, 15, 60) * 20 * penTiming, `Zırhı deler: ${names(threats, "armorStack")} zırh kasıyor (%${t.armorStack})`);
  }
  if (s.magicPenPct || has("mr_shred")) {
    add(pressure(t.mrStack, 15, 60) * 20 * penTiming, `Büyü direncini deler: ${names(threats, "mrStack")} (%${t.mrStack})`);
  }

  const danger = pressure(t.burst, 35, 80);
  if (has("stasis") || has("anti_burst") || has("lifeline")) {
    // Malmortius yalnızca büyü hasarına karşı kalkan verir.
    const magicOnly = has("lifeline") && Boolean(s.mr);
    const share = magicOnly ? t.apDamage / 100 : 1;
    add(danger * 13 * share * guard, `Anlık hasara karşı hayatta tutar: ${names(threats, "burst")} (%${t.burst})`, true);
  }
  if (has("spell_shield")) {
    add(pressure(t.hardCc, 40, 90) * 11 * guard, `Büyü kalkanı kontrolü keser: ${names(threats, "hardCc")} (%${t.hardCc})`, true);
  }
  if (has("cleanse") || s.tenacity) {
    add(pressure(t.hardCc, 45, 90) * (has("cleanse") ? 14 : 8) * guard, `Kontrol etkilerini kısaltır/siler: ${names(threats, "hardCc")} (%${t.hardCc})`, true);
  }
  if (s.armor && s.armor >= 20) {
    add((pressure(t.adDamage, 45, 85) * 16 * guard) / (1 + armorHeld / 200), `Rakip hasarının %${t.adDamage} kadarı AD: ${names(threats, "adDamage")}`, true);
  }
  if (s.mr && s.mr >= 20) {
    add((pressure(t.apDamage, 45, 85) * 16 * guard) / (1 + mrHeld / 200), `Rakip hasarının %${t.apDamage} kadarı AP: ${names(threats, "apDamage")}`, true);
  }
  if (has("anti_crit") || has("as_slow")) {
    add(pressure(t.autoAttack, 30, 75) * 10, `Düz vuruşçuları zayıflatır: ${names(threats, "autoAttack")}`, true);
  }

  const fed = threats.fedThreats[0];
  if (fed && ((fed.damageType !== "AP" && (s.armor ?? 0) >= 20) || (fed.damageType !== "AD" && (s.mr ?? 0) >= 20))) {
    add(5 * guard, `Öne geçen ${fed.championName} (${fed.kda}) tehdidine karşı koruma`, true);
  }
  // Yanlış delme türü kontra sayılmaz.
  return physical || !s.armorPen ? hits.sort((a, b) => b.value - a.value) : [];
}

function synergy(item: CatalogItem, ctx: ItemContext): { value: number; reasons: string[] } {
  let value = 0;
  const by: string[] = [];
  const parts = resolveStats(item.stats, ctx.build.weights);
  const totalGold = parts.reduce((sum, [key, amount]) => sum + amount * STAT_GOLD[key], 0);
  // Eşyanın kıyısında duran birkaç puanlık nitelik sinerji sayılmaz.
  const useful = (key: StatKey) =>
    ctx.build.weights[key] > 0.3 && (item.stats[key] ?? 0) * STAT_GOLD[key] >= totalGold * 0.2;
  for (const entry of ctx.picked) {
    if (entry.apiName === "NoManaNoProblem" && item.stats.mana && item.stats.ap && ctx.build.weights.ap > ctx.build.weights.ad) {
      const bonusAp = item.stats.mana / 10;
      value += Math.min(10, bonusAp * 0.125);
      by.unshift(item.baseId === 3003 ? `Başmelek +${bonusAp} YG → Seraph +100 YG` : `${entry.nameTr} (+${bonusAp} YG)`);
      continue;
    }
    const profile = augmentProfile(entry);
    if (profile.itemIds.includes(item.baseId)) {
      value += 20;
      by.unshift(entry.nameTr);
      continue;
    }
    const hits = profile.wants.filter((want) =>
      want === "adaptive"
        ? useful("ad") || useful("ap")
        : want === "on_hit" || want === "dot" || want === "stasis" || want === "spellblade"
          ? item.passives.includes(want)
          : useful(want)
    );
    if (hits.length > 0) {
      value += 4 + hits.length * 2;
      by.push(entry.nameTr);
    }
  }
  return {
    value: Math.min(24, value),
    reasons: by.length > 0 ? [`Eklenti sinerjisi: ${[...new Set(by)].slice(0, 2).join(" + ")}`] : [],
  };
}

/** Sıra dışı build'de herkesin aldığı eşya ölçüt değildir. */
const popularity = (item: CatalogItem, ctx: ItemContext) =>
  ctx.build.offMeta ? { value: 0, reason: undefined } : opggItemEffect(ctx.opgg, item.baseId, ctx.build.champ.name);

export function scoreItem(item: CatalogItem, ctx: ItemContext): ItemScore {
  const { build } = ctx;
  const { fit, purity, top } = statFit(item, ctx);
  const hits = counterHits(item, ctx);
  const aug = synergy(item, ctx);
  const reasons: string[] = [];

  let passive = 0;
  for (const key of ["on_hit", "dot", "spellblade", "heal_amp", "ult_haste", "stasis"] as PassiveKey[]) {
    if (item.passives.includes(key)) passive += build.passives[key] * (key === "spellblade" ? 12 : 8);
  }
  if (item.passives.includes("ally") && ![3181, 3430].includes(item.baseId)) passive += build.passives.ally * 14;
  if (item.passives.includes("anti_tank")) passive += 3;
  // Savunma eşyası tek başına hasarcıya kontra kazandırmamalı: uyumsuzsa etki de kısılır.
  const counterRaw = hits.reduce((s, h, i) => s + h.value * (i === 0 ? 1 : 0.65), 0);
  const counter = Math.min(36, counterRaw) * Math.min(1, purity / 0.6);

  const legendaries = legendaryCount(ctx);
  let buildBonus = 0;
  if (build.weights.ap > build.weights.ad && build.weights.ap >= 0.75) {
    buildBonus += apItemFit(item, ctx, reasons);
  }
  if (item.stats.lethality) {
    // Sabit delme, zırh yığan rakibe karşı erir.
    buildBonus -= pressure(ctx.threats.scores.armorStack, 20, 65) * 10;
    if (build.champ.role !== "assassin") buildBonus -= 4;
    else if (ctx.threats.enemyCount > 0 && ctx.threats.scores.armorStack < 30) {
      buildBonus += (item.stats.lethality / 18) * 7;
      reasons.push(`Rakip zırhı düşük (%${ctx.threats.scores.armorStack}): sabit delme tam verimli`);
    }
  }
  const paid = item.cost > 0 ? 1 - remainingCost(item, build.owned) / item.cost : 0;
  if (paid >= 0.12) {
    buildBonus += paid * 16;
    reasons.push(`Bileşenlerinin %${Math.round(paid * 100)} kadarı elinde`);
  }
  if (item.baseId === 3089 && build.totals.ap >= 100) {
    buildBonus += Math.min(9, build.totals.ap / 30);
    reasons.push(`Elindeki ${Math.round(build.totals.ap)} yetenek gücünü %30 büyütür`);
  }
  if (item.baseId === 3031 && build.totals.crit >= 25) {
    buildBonus += Math.min(8, build.totals.crit / 8);
    reasons.push(`Mevcut %${build.totals.crit} kritik şansını güçlendirir`);
  }
  // Yüzde delme ilk eşya olarak zayıf, ilerleyen eşyalarda güçlüdür.
  if (item.stats.armorPen || item.stats.magicPenPct) {
    const earlyMr = item.stats.magicPenPct && ctx.threats.scores.mrStack >= 35;
    if (legendaries >= 2) buildBonus += 4;
    else if (!legendaries && !earlyMr) buildBonus -= 8;
  }
  // Yığılan eşyalar erken alınmalı.
  if (item.baseId === 3003 && build.weights.ap > build.weights.ad && ctx.picked.some(a => a.apiName === "NoManaNoProblem")) {
    // Dönüşümde gelen ilave mana, yük biriktirme süresi nedeniyle indirimli.
    const extraMana = (findItem(3040)?.stats.mana ?? 0) - (item.stats.mana ?? 0);
    buildBonus += Math.max(0, extraMana / 10) * 0.06;
  } else if (item.groups.includes("manaflow") || [3084, 6657].includes(item.baseId)) buildBonus += legendaries === 0 ? 4 : -5;
  if (!build.champ.ranged && [3085, 3094, 2523].includes(item.baseId)) buildBonus -= 30;
  if (build.champ.ranged && (item.groups.includes("hydra") || [3084, 3053].includes(item.baseId))) buildBonus -= 10;

  const counterReasons = hits.slice(0, 2).map((hit) => hit.reason);
  // En ağır basan gerekçe başa gelir; overlay yalnızca ilkini gösterir.
  if (counter > aug.value) {
    reasons.unshift(...counterReasons);
    reasons.push(...aug.reasons);
  } else if (buildBonus > aug.value && reasons.length) {
    reasons.push(...aug.reasons, ...counterReasons);
  } else {
    reasons.unshift(...aug.reasons, ...counterReasons);
  }
  const real = popularity(item, ctx);
  if (real.reason) reasons.push(real.reason);
  const learned = learnedItemEffect(ctx.snapshot.learned, ctx.snapshot.gameMode, build.champ, item.baseId);
  if (learned.reason) reasons.push(learned.reason);
  if (top.length > 0) {
    reasons.push(`${build.direction} build'ine uygun: ${[...new Set(top.map((k) => STAT_NAMES[k]))].join(" + ")}`);
  }

  return {
    score: 8 + fit * 52 + passive + counter + aug.value + buildBonus + real.value + learned.value,
    counter,
    synergy: aug.value,
    defensive: Boolean(hits[0]?.defensive),
    reasons,
  };
}

// Aynı alışveriş sırasındaki önceki öneriler de mana ihtiyacını karşılayabilir.
function apItemFit(item: CatalogItem, ctx: ItemContext, reasons: string[]): number {
  const { champ, passives } = ctx.build;
  const { fragile, enemyCount, scores } = ctx.threats;
  const has = (trait: string) => champ.traits.includes(trait);
  const sustained = has("dot") && (has("anti_tank") || !has("burst"));
  const exposed = fragile.length >= 4 && fragile.length / enemyCount >= 0.8 && scores.mrStack < 25;
  const manaNeeded = champ.usesMana && !ctx.inventory.some(i => isFinished(i) && i.stats.mana);
  switch (item.baseId) {
    case 6653:
      if (sustained) reasons.push(`${champ.name} sürekli hasarla Liandry yanmasını yeniler`);
      return (sustained ? 21 : has("dot") ? 8 : 0) + 10 * pressure(scores.tankHp, 15, 50);
    case 3135:
      if (scores.mrStack >= 25) reasons.push("Yüzde büyü nüfuzu yüksek büyü direncine karşı etkili");
      return 13 * pressure(scores.mrStack, 12, 45) + 5 * pressure(scores.tankHp, 25, 65);
    case 3118:
      if (passives.ult_haste < 1) return -5;
      reasons.push(`${champ.name} için daha sık ulti ve ulti hasarı`);
      return 15;
    case 6655: {
      if (!champ.usesMana || sustained) return -8;
      const need = manaNeeded && (has("mana_hungry") || has("poke"));
      if (need) reasons.push(`${champ.name} için mana ve uzaktan yetenek hasarı`);
      const paired = ctx.inventory.some(i => i.baseId === 4646);
      return (need ? (has("mana_hungry") ? 19 : 13) : 0) + (exposed ? 5 : paired ? -12 : 0);
    }
    case 4646: {
      const paired = ctx.inventory.some(i => i.baseId === 6655);
      if (paired && !exposed) return -14;
      if (!has("burst") && !has("poke")) return 0;
      if (exposed) reasons.push(`${fragile.length} kırılgan rakibe karşı ani hasar`);
      return exposed ? 17 : fragile.length >= 3 ? 6 : 0;
    }
    default:
      return 0;
  }
}

/** Şampiyonun kullanamayacağı nitelik ağırlıklı eşyaları eler (AD suikastçıya Çelikyürek vb.). */
function isUsable(item: CatalogItem, ctx: ItemContext): boolean {
  if (item.groups.includes("manaflow") && ctx.build.owned.some((i) => i.baseId === 3040)) return false;
  if (item.groups.includes("manaflow") && !ctx.build.champ.usesMana) return false;
  if (item.kind === "boots") return true;
  const linked = ctx.picked.some((p) => augmentProfile(p).itemIds.includes(item.baseId));
  return linked || statFit(item, { ...ctx, inventory: [] }).purity >= 0.5;
}

/** Eldeki bileşenlerin değerini düşerek tamamlama maliyetini hesaplar. */
function remainingCost(item: CatalogItem, owned: CatalogItem[]): number {
  const bag = owned.filter((i) => i.kind === "component" || i.kind === "other");
  const pool = new Map<number, CatalogItem[]>();
  for (const i of bag) pool.set(i.id, [...(pool.get(i.id) ?? []), i]);
  const discount = (id: number): number => {
    const held = pool.get(id);
    if (held?.length) return held.pop()!.cost;
    return (findItem(id)?.from ?? []).reduce((s, child) => s + discount(child), 0);
  };
  return Math.max(0, item.cost - item.from.reduce((s, id) => s + discount(id), 0));
}

function priorityOf(result: ItemScore): RecommendationPriority {
  if (result.counter >= 13 && !result.defensive) return "ZORUNLU KONTRA";
  if (result.synergy >= 8 && result.synergy >= result.counter) return "AUGMENT SINERJISI";
  if (result.counter >= 8) return result.defensive ? "SAVUNMA" : "ZORUNLU KONTRA";
  return "CEKIRDEK";
}

export function recommendSituationalItems(
  snapshot: LiveGameSnapshot,
  picked: AugmentCatalogEntry[],
  threats: ThreatProfile = analyzeEnemyThreats(snapshot),
  opgg: OpggData | null = null
): ItemRecommendation[] {
  if (snapshot.players.length === 0) return [];
  const base = createItemContext(snapshot, picked, threats, opgg);
  const ownedBases = new Set(base.build.owned.map((i) => i.baseId));
  const candidates = shopPool(snapshot.gameMode).filter((i) => !ownedBases.has(i.baseId) && isUsable(i, base));

  const path: ItemRecommendation[] = [];
  let inventory = base.build.owned;
  let remaining = candidates;
  // Sırayla seçilir: her öneri bir sonrakini etkiler (ikinci Ağır Yara, ikinci delme, %100 üstü kritik elenir).
  const taken = base.build.owned.filter((i) => isFinished(i) || i.kind === "boots").length;
  const steps = Math.max(MIN_SUGGESTIONS, INVENTORY_SLOTS - taken);
  while (path.length < steps && remaining.length > 0) {
    // Bileşenler (Gözyaşı, Parıltı...) kendi tamamlanmış eşyalarını engellemez.
    const groups = new Set(inventory.filter(isFinished).flatMap((i) => i.groups));
    const hasBoots = inventory.some((i) => i.kind === "boots");
    remaining = remaining.filter(
      (i) => !i.groups.some((g) => groups.has(g)) && !(i.kind === "boots" && hasBoots)
    );
    const needsAntiHeal =
      path.length >= 2 &&
      threats.scores.healing >= MUST_ANTI_HEAL &&
      !base.allyAntiHeal &&
      !inventory.some((i) => i.passives.includes("anti_heal"));
    const antiHeal = needsAntiHeal ? remaining.filter((i) => i.passives.includes("anti_heal")) : [];
    let best: { item: CatalogItem; result: ItemScore } | undefined;
    for (const item of antiHeal.length > 0 ? antiHeal : remaining) {
      const ctx = { ...base, inventory };
      const result = item.kind === "boots" ? scoreBoots(item, ctx) : scoreItem(item, ctx);
      if (!best || result.score > best.result.score) best = { item, result };
    }
    if (!best) break;
    const { item, result } = best;
    const rec = toRecommendation(item, result, snapshot, base.build.owned);
    // Sıra alım sırasıdır; sonraki adım öncekinden yüksek görünmesin.
    path.push({ ...rec, score: Math.min(path.at(-1)?.score ?? 100, rec.score) });
    inventory = [...inventory, item];
    remaining = remaining.filter((i) => i !== item);
  }
  return path;
}

/** Tek bir eşyanın şu anki puanı; simülasyonda elle seçilen eşyayı öneriyle kıyaslamak için. */
export function rateItem(item: CatalogItem, snapshot: LiveGameSnapshot, picked: AugmentCatalogEntry[], threats: ThreatProfile, opgg: OpggData | null): number {
  const ctx = createItemContext(snapshot, picked, threats, opgg);
  const { score } = item.kind === "boots" ? scoreBoots(item, ctx) : scoreItem(item, ctx);
  return Math.max(0, Math.min(100, Math.round(score)));
}

/** Alım sırasına girmeyen en yakın seçenekler; LLM koçu bunların arasından itiraz edebilir. */
export function alternativeItems(
  snapshot: LiveGameSnapshot,
  picked: AugmentCatalogEntry[],
  threats: ThreatProfile,
  path: ItemRecommendation[],
  opgg: OpggData | null = null,
  count = 6
): ItemRecommendation[] {
  if (snapshot.players.length === 0) return [];
  const ctx = createItemContext(snapshot, picked, threats, opgg);
  const taken = new Set([...ctx.build.owned.map((i) => i.baseId), ...path.map((r) => findItem(r.itemId)?.baseId)]);
  const groups = new Set(ctx.inventory.filter(isFinished).flatMap((i) => i.groups));
  return shopPool(snapshot.gameMode)
    .filter(
      (i) => i.kind !== "boots" && !taken.has(i.baseId) && !i.groups.some((g) => groups.has(g)) && isUsable(i, ctx)
    )
    .map((item) => ({ item, result: scoreItem(item, ctx) }))
    .sort((a, b) => b.result.score - a.result.score)
    .slice(0, count)
    .map(({ item, result }) => toRecommendation(item, result, snapshot, ctx.build.owned));
}

function toRecommendation(
  item: CatalogItem,
  result: ItemScore,
  snapshot: LiveGameSnapshot,
  owned: CatalogItem[]
): ItemRecommendation {
  const toPay = remainingCost(item, owned);
  return {
    itemId: item.id,
    nameTr: item.nameTr,
    nameEn: item.nameEn,
    cost: item.cost,
    remainingCost: toPay,
    score: Math.max(0, Math.min(100, Math.round(result.score))),
    priority: priorityOf(result),
    reasons: result.reasons.slice(0, 3),
    affordable: snapshot.currentGold >= toPay,
    tags: item.passives,
  };
}

/** Çizmeler ucuz olduğundan nitelik toplamı yerine doğrudan ihtiyaca göre puanlanır. */
function scoreBoots(item: CatalogItem, ctx: ItemContext): ItemScore {
  const { weights, champ } = ctx.build;
  const t = ctx.threats.scores;
  const frontline = champ.role === "tank" || champ.role === "bruiser" || champ.role === "skirmisher";
  const guard = frontline ? 1 : 0.6;
  const table: Record<number, [number, string]> = {
    3006: [weights.as * 20, "Saldırı hızı build'in için en verimli çizme"],
    3020: [weights.magicPen * 20, "Sabit büyü nüfuzu hasarını doğrudan artırır"],
    3158: [weights.haste * 17, "Yetenek hızı kitine en çok bunu katar"],
    3047: [
      (pressure(t.adDamage, 40, 90) * 14 + pressure(t.autoAttack, 30, 80) * 10) * guard,
      `Düz vuruş ve AD hasarına karşı: ${names(ctx.threats, "autoAttack")}`,
    ],
    3111: [
      (pressure(t.apDamage, 40, 90) * 12 + pressure(t.hardCc, 40, 90) * 12) * guard,
      `AP hasarı ve kontrol zincirine karşı: ${names(ctx.threats, "hardCc")}`,
    ],
    3009: [6, "Hareket hızı"],
    3005: [6, "Hareket hızı"],
    3008: [Math.max(weights.omnivamp, weights.lifesteal) * 12, "Sömürü ile sürdürülebilirlik"],
  };
  const [value, reason] = table[item.baseId] ?? [0, "Hareket hızı"];
  const real = popularity(item, ctx);
  return {
    // İlk büyük eşyadan sonra çizme önceliği artar.
    score: 44 + value + (legendaryCount(ctx) >= 1 ? 6 : 0) + real.value,
    counter: item.baseId === 3047 || item.baseId === 3111 ? value * 0.6 : 0,
    synergy: 0,
    defensive: item.baseId === 3047 || item.baseId === 3111,
    reasons: real.reason ? [reason, real.reason] : [reason],
  };
}
