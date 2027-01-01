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
import { analyzeEnemyThreats, championOf, listEnemies, playerItems } from "./threats";

const INVENTORY_SLOTS = 6;
/** Envanter dolduğunda bile takas için gösterilecek en az öneri. */
const MIN_SUGGESTIONS = 3;
/** Şamata dışında Ağır Yara için üçüncü alım eşiği. */
const MUST_ANTI_HEAL = 55;
const optionalOnly = (item: CatalogItem, mode: GameMode) =>
  mode === "aram_mayhem" && item.passives.includes("anti_heal");

export interface ItemContext {
  snapshot: LiveGameSnapshot;
  threats: ThreatProfile;
  build: BuildProfile;
  picked: AugmentCatalogEntry[];
  /** Eldekiler + bu listede daha önce önerilmiş eşyalar. */
  inventory: CatalogItem[];
  /** Müttefiklerden biri zaten Ağır Yara uyguluyor mu? */
  allyAntiHeal: boolean;
  frontAllies: number;
  physicalAllies: number;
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
  const allies=snapshot.players.filter(p=>!p.isActivePlayer&&!enemies.has(p)).map(p=>championOf(p));
  const frontAllies=allies.filter(a=>!a.ranged && ["bruiser","tank","skirmisher"].includes(a.role)).length;
  const physicalAllies=allies.filter(a=>a.deals==="AD" || a.role==="marksman").length;
  return { snapshot, threats, build, picked, inventory: build.owned, allyAntiHeal, frontAllies, physicalAllies, opgg: usesOpgg(snapshot.gameMode) ? opgg : null };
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
  // Şamata'da zincirleme kontrol tek kullanımlık savunmanın değerini artırmaz.
  const singleUseCc = ctx.snapshot.gameMode !== "aram_mayhem";
  if (singleUseCc && has("spell_shield")) {
    add(pressure(t.hardCc, 40, 90) * 11 * guard, `Büyü kalkanı kontrolü keser: ${names(threats, "hardCc")} (%${t.hardCc})`, true);
  }
  if ((singleUseCc && has("cleanse")) || s.tenacity) {
    add(pressure(t.hardCc, 45, 90) * (has("cleanse") ? 14 : 8) * guard, `Kontrol etkilerini kısaltır/siler: ${names(threats, "hardCc")} (%${t.hardCc})`, true);
  }
  if (s.armor && s.armor >= 20) {
    add((pressure(t.adDamage, 45, 85) * 16 * guard) / (1 + armorHeld / 200), `AD tehdidi ${t.adDamage}/100 · ${names(threats, "adDamage")}`, true);
  }
  if (s.mr && s.mr >= 20) {
    add((pressure(t.apDamage, 45, 85) * 16 * guard) / (1 + mrHeld / 200), `AP tehdidi ${t.apDamage}/100 · ${names(threats, "apDamage")}`, true);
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

/** ARAM'da birkaç saniye yakın kalıp normal saldırıyla yük alma fırsatı.
 * Göreli ağırlıklar konum ölçümü veya kesin yük sayısı değildir. */
export function heartsteelFit(ctx: ItemContext, statScore: number) {
  const {snapshot,build}=ctx;
  const opponents=listEnemies(snapshot);
  const close: string[]=[];
  let targets=0, hpCounters=0, durable=0, tanks=0;
  for (const player of opponents) {
    const enemy=championOf(player);
    if (!enemy.id) continue;
    const front=enemy.role==="tank" || enemy.role==="bruiser";
    const reach=enemy.attackRange ?? (enemy.ranged ? 550 : 175);
    const gear=playerItems(player).filter(isFinished);
    const tankGear=gear.some(i=> (i.stats.hp??0)>=500 || (i.stats.armor??0)>=40 || (i.stats.mr??0)>=40);
    const glass=gear.length && !tankGear && gear.every(i=>i.stats.ap || i.stats.lethality || i.stats.crit);
    const contact=reach<=250 ? (glass ? 0.35 : front ? 1 : 0.65) :
      reach<=425 && front ? 0.8 : enemy.traits.includes("dash") && enemy.role==="assassin" ? 0.4 : 0.08;
    targets+=contact;
    if (contact>=0.65 && tankGear) durable++;
    if (contact>=0.65 && (tankGear || enemy.role==="tank")) tanks++;
    if (contact>=0.65) close.push(enemy.name);
    if (playerItems(player).some(i=>[3153,6653].includes(i.baseId))) hpCounters++;
  }
  const range=build.native.attackRange ?? (build.native.ranged ? 550 : 175);
  const access=1-Math.min(0.7,Math.max(0,range-375)/350);
  const durability=Math.min(1,build.weights.hp);
  const planned=ctx.inventory.filter(isFinished).length-build.owned.filter(isFinished).length;
  const minutes=snapshot.gameTime/60+planned*4;
  const runway=Math.max(0,Math.min(1,(19-minutes)/13));
  const converted=ctx.picked.some(a=>a.id===3063 && snapshot.gameMode==="aram_mayhem");
  const exposure=Math.min(1,targets/3.5)*access*durability;
  // Harcanan çatışma süresi arttıkça anlık vuruş kalır, kalıcı canın getirisi azalır.
  const opportunity=Math.max(0,100-statScore)*0.85*exposure;
  const hpDamage=build.champ.traits.includes("hp_stacker") && build.champ.traits.includes("shielding") && build.weights.ad>build.weights.ap;
  const isolated=opponents.length>=4 && close.length<2;
  const anchor=isolated && durable && hpDamage;
  const sharedFront=build.champ.role==="bruiser" && !hpDamage && ctx.frontAllies>0 && tanks<2;
  const value=converted ? -24 : opportunity*(0.25+0.75*runway)*(sharedFront ? 0.5 : 1)
    - 6*(1-runway) - 4*hpCounters - 10*Math.max(0,1-targets/2)
    + (isolated ? (anchor ? 14*runway : -14) : 0);
  const reason=converted ? "Boğulmuşun Nefesi ilave canı zırh deşmeye çevirir" :
    (close.length ? `Yakında kalabilecek ${close.length} rakip (${close.join(", ")})` : "Yakın temas fırsatı az") +
    (runway>=0.65 ? " · erken yük biriktirme" : " · yük biriktirme süresi kısalıyor") +
    (anchor ? " · dayanıklı hedef ve canla güçlenen dövüşçü" : isolated ? " · düzenli yük almak zor" : "") +
    (hpCounters ? ` · ${hpCounters} rakipte cana bağlı hasar eşyası` : "");
  return {value,reason,close,runway,exposure,hpCounters};
}

function mayhemFit(item: CatalogItem, ctx: ItemContext, reasons: string[]) {
  const { champ, weights }=ctx.build;
  const has=(t:string)=>champ.traits.includes(t);
  const bonus=(value:number,reason:string)=>{reasons.push(reason);return value;};
  const held=ctx.inventory.filter(isFinished);
  switch(item.baseId) {
    case 2501:
    case 4633: {
      const ad=item.baseId===2501;
      if ((ad ? weights.ad : weights.ap)<0.7 || ctx.picked.some(a=>a.id===3063)) return 0;
      const hp=held.reduce((n,i)=>n+(i.stats.hp??0),0);
      if (hp<700 && !(hp>=350 && has("hp_stacker"))) return 0;
      const gain=(hp+(item.stats.hp??0))*(ad?0.025:0.02);
      const ramp=!ad && has("dot") && !champ.ranged ? 8 : 0;
      return bonus(Math.min(25,gain*STAT_GOLD[ad?"ad":"ap"]/55)+ramp,`Eşyalardan ${Math.round(gain)} ilave ${ad?"AD":"AP"} (can dönüşümü)`);
    }
    case 3124:
      if (has("on_hit") && weights.as>=0.7 && held.some(i=>i.passives.includes("on_hit")))
        return bonus(22,"Tam yükte her üçüncü saldırı eldeki isabet etkilerini tekrarlar");
      break;
    case 3071:
      if (!ctx.build.fullW && weights.ad>=0.7 && champ.role==="bruiser" && ctx.physicalAllies)
        return bonus(Math.min(2,ctx.physicalAllies)*6+(has("dot")||has("on_hit")?8:0),"Zırh azaltma takımın fiziksel hasarını da artırır");
      break;
    case 4011:
      if (!has("on_hit") && !has("attack_speed")) return -14;
      break;
    case 3107:
      if (has("ally_support") && ctx.frontAllies) return bonus(Math.min(3,ctx.frontAllies)*5,"Ön saftaki takım arkadaşlarına alan iyileştirmesi");
      break;
    case 3179:
      if (!has("stealth")) return -9;
      break;
    case 6698:
      if (!champ.ranged && champ.role==="assassin" && has("dash")) return bonus(6,"Yakına girince alan hasarı");
      break;
    case 3031:
      if (has("attack_speed") && !held.length && !ctx.build.totals.crit) return -8;
      break;
    case 3153:
      if (has("attack_speed") && !held.length && weights.ad>=0.7 && ctx.threats.scores.tankHp>10)
        return bonus(9*pressure(ctx.threats.scores.tankHp,10,30),"Ön hatta karşı saldırı hızı ve mevcut cana bağlı vuruş");
      break;
    case 3116:
      if (has("dot") && weights.ap>=0.75 && held.some(i=>i.baseId===6653))
        return bonus(has("hp_stacker")?22:12,"Sürekli yetenek hasarı yavaşlatmayı yeniler");
  }
  return 0;
}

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
  let buildBonus = ctx.snapshot.gameMode==="aram_mayhem" ? mayhemFit(item,ctx,reasons) : 0;
  if (build.fullW && item.stats.hp && item.baseId!==3084) {
    reasons.push("Full W için can ve ilave saldırı gücü");
    // Benzer stat veriminde daha yüksek canı ayırt et.
    buildBonus += (item.stats.hp-400) / 50;
    if (item.baseId===3053) {
      // Katalogda pasif AD sayısal değil. Can Simidi'nin değerini biriken canla ölçekle.
      const hp=ctx.inventory.filter(isFinished).reduce((sum,i)=>sum+(i.stats.hp??0),0);
      buildBonus += 8 + 12*pressure(hp,400,1400);
      reasons.unshift("Pasiften saldırı gücü ve W kullanana kadar koruyabilecek Can Simidi kalkanı");
    }
  }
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
  } else if (item.baseId === 3084 && usesOpgg(ctx.snapshot.gameMode)) {
    const stacking = heartsteelFit(ctx, 8 + fit * 52);
    buildBonus += stacking.value;
    reasons.unshift(stacking.reason);
  } else if (item.groups.includes("manaflow") || [3084, 6657].includes(item.baseId)) buildBonus += legendaries === 0 ? 4 : -5;
  if (!build.champ.ranged && [3085, 3094, 2523].includes(item.baseId)) buildBonus -= 30;
  if (build.champ.ranged && (item.groups.includes("hydra") || item.baseId===3053 ||
      (item.baseId===3084 && !usesOpgg(ctx.snapshot.gameMode)))) buildBonus -= 10;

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
      const need = manaNeeded && (has("mana_hungry") || has("poke") || (ctx.snapshot.gameMode==="aram_mayhem" && has("burst") && champ.ranged));
      if (need) reasons.push(`${champ.name} için mana ve uzaktan yetenek hasarı`);
      const paired = ctx.inventory.some(i => i.baseId === 4646);
      return (need ? (has("mana_hungry") ? 19 : has("burst") && !has("poke") ? 16 : 13) : 0) + (exposed ? 5 : paired ? -12 : 0);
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
  if(ctx.snapshot.plan?.rejected.includes(item.baseId))return false;
  if (ctx.build.fullW && item.kind!=="boots") {
    // W için hem azami can hem ilave AD. Sterak pasiften AD, Çelikyürek yüklerden can sağlar.
    if (item.baseId===3084) {
      const fit=heartsteelFit(ctx, 8 + statFit(item,ctx).fit*52);
      return fit.value>0 && fit.close.length>0;
    }
    if (!item.stats.hp || (!item.stats.ad && item.baseId!==3053)) return false;
  }
  if (ctx.snapshot.gameMode === "aram_mayhem" && item.passives.includes("cleanse")) return false;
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
  const candidates = shopPool(snapshot.gameMode).filter((i) =>
    !optionalOnly(i, snapshot.gameMode) && !ownedBases.has(i.baseId) && isUsable(i, base));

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
      snapshot.gameMode !== "aram_mayhem" &&
      path.length >= 2 &&
      threats.scores.healing >= MUST_ANTI_HEAL &&
      !base.allyAntiHeal &&
      !inventory.some((i) => i.passives.includes("anti_heal"));
    const antiHeal = needsAntiHeal ? remaining.filter((i) => i.passives.includes("anti_heal")) : [];
    let best: { item: CatalogItem; result: ItemScore } | undefined;
    const locked=snapshot.plan?.locked.map(id=>remaining.find(i=>i.baseId===id)).find(i=>i!==undefined);
    for (const item of locked ? [locked] : antiHeal.length > 0 ? antiHeal : remaining) {
      const ctx = { ...base, inventory };
      const result = item.kind === "boots" ? scoreBoots(item, ctx) : scoreItem(item, ctx);
      if (!best || result.score > best.result.score) best = { item, result };
    }
    if (!best) break;
    const { item, result } = best;
    const rec = toRecommendation(item, result, snapshot, base.build.owned);
    // Sıra alım sırasıdır; sonraki adım öncekinden yüksek görünmesin.
    path.push({ ...rec, score: snapshot.plan?.locked.length ? rec.score : Math.min(path.at(-1)?.score ?? 100, rec.score) });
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
      (i) => i.kind !== "boots" && !optionalOnly(i, snapshot.gameMode) && !taken.has(i.baseId) && !i.groups.some((g) => groups.has(g)) && isUsable(i, ctx)
    )
    .map((item) => ({ item, result: scoreItem(item, ctx) }))
    .sort((a, b) => b.result.score - a.result.score)
    .slice(0, count)
    .map(({ item, result }) => toRecommendation(item, result, snapshot, ctx.build.owned));
}

export interface OptionalBuy {
  itemId: number;
  name: string;
  cost: number;
  purpose: string;
  reason: string;
}

/** Alım sırasına, otomatik alıma ve koçun satın alma listesine girmez. */
export function optionalBuys(snapshot: LiveGameSnapshot, picked: AugmentCatalogEntry[],
  threats: ThreatProfile, path: ItemRecommendation[]) {
  const options: OptionalBuy[] = [];
  let note = "";
  if (snapshot.gameMode !== "aram_mayhem" || !path.length) return { options, note };
  const ctx = createItemContext(snapshot, picked, threats);
  const { owned, weights, champ } = ctx.build;
  const add = (item: CatalogItem, purpose: string, reason: string) => {
    options.push({itemId:item.id, name:item.nameTr, cost:remainingCost(item,owned), purpose, reason});
  };
  const t = threats.scores;
  if (t.healing >= 40 || threats.sources.healing.length >= 2) {
    if (owned.some(i => i.passives.includes("anti_heal"))) note = "Ağır Yara sende var.";
    else if (ctx.allyAntiHeal) note = "Takım arkadaşında Ağır Yara var. Önceliği kendi dizilimine verebilirsin.";
    else {
      const id = champ.role === "tank" ? 3076 : weights.ap > weights.ad ? 3916 : 3123;
      const part = findItem(id);
      if (part && !snapshot.plan?.rejected.includes(part.baseId)) add(part, "İyileşmeyi azaltmak için",
        `Takımda Ağır Yara yok. ${names(threats,"healing")} sık iyileşiyor. ` +
        (id === 3076 ? "Sana normal saldırıyla vuranlara uygular." :
         id === 3916 ? "Büyü hasarıyla uygula. Morello’ya tamamlamak şart değil." : "Fiziksel hasarla uygula."));
    }
  }
  const excluded = new Set([...owned.map(i=>i.baseId), ...path.map(r=>findItem(r.itemId)?.baseId)]);
  const groups = new Set(owned.filter(isFinished).flatMap(i=>i.groups));
  const candidates = shopPool(snapshot.gameMode).filter(i => i.kind !== "boots" && !excluded.has(i.baseId)
    && !optionalOnly(i,snapshot.gameMode) && !i.groups.some(g=>groups.has(g)) && isUsable(i,ctx));
  const needs: [number,string,string,(i:CatalogItem)=>boolean][] = [
    [t.shielding, "Kalkanları zayıflatmak için", names(threats,"shielding"), i=>i.passives.includes("anti_shield")],
    [t.burst, "Ani hasardan korunmak için", names(threats,"burst"), i=>i.passives.some(p=>["stasis","lifeline","anti_burst"].includes(p))],
    [t.tankHp, "Can biriktirenlere karşı", names(threats,"tankHp"), i=>i.passives.includes("anti_tank")],
    [t.autoAttack, "Normal saldırıları yavaşlatmak için", names(threats,"autoAttack"), i=>i.passives.includes("as_slow")],
    [t.apDamage, "Büyü hasarına karşı", names(threats,"apDamage"), i=>(i.stats.mr??0)>=25],
    [t.adDamage, "Fiziksel hasara karşı", names(threats,"adDamage"), i=>(i.stats.armor??0)>=25],
  ];
  for (const [pressure,goal,targets,match] of needs.sort((a,b)=>b[0]-a[0])) {
    if (options.length >= 2) break;
    if (pressure < 35) continue;
    const best = candidates.filter(i=>match(i) && !options.some(o=>o.itemId===i.id))
      .map(item=>({item,result:scoreItem(item,ctx)}))
      .sort((a,b)=>b.result.score-a.result.score)[0];
    if (best) add(best.item, goal, `Özellikle ${targets} seni zorluyorsa değerlendirebilirsin.`);
  }
  return { options, note };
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
