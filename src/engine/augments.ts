import { AugmentProfile, Effect, Need, augmentProfile, cardItem, shardStats } from "../data/augmentCatalog";
import { OpggData, opggAugmentEffect, opggStanding } from "../data/opgg";
import { learnedAugmentEffect } from "./learning";
import { StatKey, findItem } from "../data/itemCatalog";
import { AugmentCatalogEntry, AugmentRecommendation, LiveGameSnapshot, ThreatProfile } from "../types/game";
import { BuildProfile } from "./buildProfile";
import { ItemContext, createItemContext, isFinished, scoreItem } from "./items";
import { activePlayer, analyzeEnemyThreats, championOf, listEnemies } from "./threats";
import { combatContext } from "./combatFit";

const NEED_LABELS: Record<Need, string> = {
  attacks: "düz vuruş",
  abilities: "yetenek kullanımı",
  ultimate: "ulti",
  dash: "atılma",
  immobilize: "sert kontrol",
  ally_heal: "iyileştirme / kalkan",
  self_heal: "iyileşme",
  crit: "kritik şansı",
  mana: "mana",
  dot: "yanma / zamana yayılan hasar",
  ranged: "menzil",
  stealth: "görünmezlik",
  summons: "çağrılan birim",
  stacking: "kalıcı yük biriktirme",
  melee_hp: "yüksek can",
  ap: "yetenek gücü",
  spell_damage: "büyü hasarı",
};

const STAT_LABELS: Partial<Record<StatKey, string>> = {
  ad: "saldırı gücü",
  ap: "yetenek gücü",
  as: "saldırı hızı",
  crit: "kritik",
  haste: "yetenek hızı",
  hp: "can",
  armor: "zırh",
  mr: "büyü direnci",
  lethality: "zırh deşme",
  armorPen: "zırh delme",
  magicPen: "büyü nüfuzu",
  omnivamp: "sömürü",
  healPower: "iyileştirme gücü",
  ms: "hareket hızı",
  tenacity: "sıvışma",
};

/**
 * Kitte yoksa eklenti gerçekten çalışmaz. Gerçek maçlarda bunları karşılamayan şampiyonlarda
 * tek bir seçim bile görülmedi. Diğer ihtiyaçlar eğilimdir: az yarar, yine de alınabilir.
 */
const HARD_NEEDS = new Set<Need>(["dash", "immobilize", "mana", "ally_heal", "self_heal", "summons", "stacking", "stealth"]);

/** Build bu ihtiyacı ne kadar karşılıyor? (0 = hiç, 1 = tamamen) */
function meets(need: Need, build: BuildProfile, picked: AugmentProfile[]): number {
  const has = (t: string) => build.champ.traits.includes(t);
  switch (need) {
    case "attacks":
      return build.attackReliance;
    case "abilities":
      return build.abilityReliance;
    case "ultimate":
      return 0.75;
    case "dash":
      return has("dash") ? 1 : 0.05;
    case "immobilize":
      return has("hard_cc") ? 1 : build.owned.some((i) => i.baseId === 3152) ? 0.2 : 0.05;
    case "ally_heal":
      return has("ally_support") ? 1 : has("healing") || has("shielding") ? 0.3 : 0;
    case "self_heal":
      return has("healing") ? 1 : 0.2;
    case "crit":
      return Math.min(1, Math.max(build.totals.crit / 60, build.weights.crit * 0.85));
    case "mana":
      return build.champ.usesMana ? 0.5 + Math.min(0.5, build.totals.mana / 1200) : 0;
    case "dot":
      return has("dot") || build.owned.some((i) => i.passives.includes("dot")) || picked.some((p) => p.wants.includes("dot"))
        ? 1
        : 0.15;
    case "ranged":
      return build.champ.ranged ? 1 : 0.1;
    case "stealth":
      return has("stealth") ? 1 : 0;
    case "summons":
      return has("summons") ? 1 : 0;
    case "stacking":
      return has("stacking") ? 1 : 0;
    case "ap":
      return Math.min(1, build.weights.ap);
    case "spell_damage":
      return Math.min(1, Math.max(build.weights.ap, has("dot") ? 0.8 : 0.35));
    case "melee_hp":
      return Math.min(1, build.weights.hp);
  }
}

function effectValue(effect: Effect, build: BuildProfile, threats: ThreatProfile): number {
  const damageDealer = Math.max(build.weights.ad, build.weights.ap);
  switch (effect) {
    case "damage":
      return 0.35 + damageDealer * 0.4;
    case "survive":
      return 0.45 + (threats.scores.burst / 100) * 0.35;
    case "sustain":
      return 0.35 + build.weights.omnivamp * 0.4;
    case "mobility":
      return 0.35 + build.weights.ms * 0.3;
    case "control":
      return 0.5;
    case "random":
    case "economy":
      return 0.45;
  }
}

const COUNTER_TEXT: Record<AugmentProfile["counters"][number], string> = {
  healing: "iyileşmesini keser",
  shielding: "kalkanlarını kırar",
  tankHp: "can yığanları eritir",
  resist: "zırh / büyü direncini aşar",
  fragile: "kırılgan hedefte sabit delme tam işler",
  burst: "anlık hasardan korur",
  hardCc: "kontrol zincirine karşı güvence",
  apDamage: "AP hasarını azaltır",
};

function counterScore(profile: AugmentProfile, build: BuildProfile, threats: ThreatProfile) {
  const t = threats.scores;
  const physical = build.weights.ad >= build.weights.ap;
  let value = 0;
  const reasons: string[] = [];
  for (const counter of profile.counters) {
    if (counter === "fragile") {
      const share = threats.fragile.length / Math.max(1, threats.enemyCount);
      const pen = Math.max(...EITHER_OR[1].map((key) => freeStatWeight(key, build)));
      if (share < 0.4 || pen < 0.4) continue;
      value += share * 10;
      reasons.push(`${threats.fragile.slice(0, 2).join(", ")} karşısında: ${COUNTER_TEXT.fragile}`);
      continue;
    }
    const key = counter === "resist" ? (physical ? "armorStack" : "mrStack") : counter;
    const threshold = counter === "resist" ? 20 : counter === "apDamage" ? 55 : 35;
    const strength = Math.max(0, Math.min(1, (t[key] - threshold) / 40));
    if (strength < 0.15) continue;
    value += strength * 12;
    const who = threats.sources[key].slice(0, 2).join(", ") || "Rakip takım";
    reasons.push(`${who} karşısında: ${COUNTER_TEXT[counter]} (%${t[key]})`);
  }
  // Zırhın değeri niteliğin ağırlığında zaten var; burada yalnızca nedeni söylenir.
  if (reasons.length === 0 && profile.stats.includes("armor") && t.adDamage >= 55) {
    reasons.push(`${threats.sources.adDamage.slice(0, 2).join(", ") || "Rakip takım"} karşısında: zırh AD hasarını keser (%${t.adDamage})`);
  }
  return { value: Math.min(16, value), reasons };
}

/** Gerekçeler içinden bir rakibi adıyla anan ilkini bulur. */
function versusReason(reasons: string[], threats: ThreatProfile, self: string): string | undefined {
  const names = [...Object.values(threats.sources).flat(), ...threats.fragile].filter((name) => name !== self);
  return reasons.find((r) => names.some((name) => r.includes(name)));
}

/** Önceden alınmış eklentilerle kombo: biri diğerinin istediği şeyi veriyor mu? */
function comboScore(profile: AugmentProfile, picked: { entry: AugmentCatalogEntry; profile: AugmentProfile }[]) {
  let value = 0;
  const partners: string[] = [];
  const provides = (p: AugmentProfile) => new Set<string>([...p.stats, ...p.wants]);
  for (const other of picked) {
    const theirs = provides(other.profile);
    const mine = provides(profile);
    const shared = [...profile.wants, ...(profile.needs.includes("crit") ? ["crit"] : [])].filter((w) => theirs.has(w));
    const reverse = other.profile.wants.filter((w) => mine.has(w));
    const links = new Set([...shared, ...reverse]).size;
    if (links === 0) continue;
    value += 5 + links * 2;
    partners.push(other.entry.nameTr);
  }
  return { value: Math.min(16, value), partners };
}

function gradeOf(score: number): AugmentRecommendation["grade"] {
  return score >= 85 ? "S+" : score >= 75 ? "S" : score >= 63 ? "A" : score >= 50 ? "B" : "C";
}

/** Build bunlardan yalnızca birini kullanır; eklenti ikisini de veriyorsa diğeri ceza sayılmaz. */
const EITHER_OR: StatKey[][] = [
  ["ad", "ap"],
  ["lethality", "armorPen", "magicPen"],
];

/**
 * Zırh deşmenin ağırlığı eşya seçimi içindir: dövüşçü ona altın harcamaz. Eklentide ise
 * bedava gelir ve zırh delme kadar iş görür.
 */
const freeStatWeight = (key: StatKey, build: BuildProfile): number =>
  key === "lethality" ? Math.max(build.weights.lethality, build.weights.armorPen) : build.weights[key];

/** Tipik maç süresine göre kalan pay (1 = maç yeni başladı). Kesin değil, süre tahminidir. */
const matchLeft = ({ gameMode, gameTime }: LiveGameSnapshot): number =>
  Math.max(0, 1 - gameTime / (gameMode === "arena" ? 1500 : 1200));

const TIER_BONUS: Record<string, number> = { Prismatic: 6, Gold: 3, Silver: 0 };

function scoreAugment(entry: AugmentCatalogEntry, ctx: ItemContext): { score: number; reasons: string[] } {
  const { build, threats } = ctx;
  const profile = augmentProfile(entry);
  if (!profile.known) {
    const real = opggAugmentEffect(ctx.opgg, entry.id, build.champ.name);
    return {
      score: 50 + real.value,
      reasons: [real.reason ?? "Bu eklentinin etkisi oyun verisinde yok; puan tarafsız verildi"],
    };
  }
  const picked = ctx.picked
    .filter((p) => p.id !== entry.id && !p.itemId)
    .map((p) => ({ entry: p, profile: augmentProfile(p) }));
  const pickedProfiles = picked.map((p) => p.profile);
  const reasons: string[] = [];
  let score = 48 + (TIER_BONUS[entry.tier] ?? 0);
  // Çalıştırılamayan eklentinin rakip/eşya katkısı da kâğıt üstünde kalır.
  let usable = 1;

  // 1) Şampiyon ve build bu eklentiyi çalıştırabiliyor mu?
  const standing = opggStanding(ctx.opgg, entry.id);
  let impossible = false;
  if (profile.needs.length > 0) {
    const levels = profile.needs.map((need) => ({ need, level: meets(need, build, pickedProfiles) }));
    levels.sort((a, b) => a.level - b.level);
    // Biri yetiyorsa en iyi karşılanan, hepsi gerekiyorsa en zayıf olan belirler.
    const worst = profile.either ? levels[levels.length - 1] : levels[0];
    const hard = worst.level < 0.35 && HARD_NEEDS.has(worst.need);
    impossible = hard;
    // Eğilim uymasa da oyuncular bu şampiyonla alıyorsa kuralın değil verinin sözü geçer.
    if (!hard) worst.level = Math.max(worst.level, standing === "top" ? 0.55 : standing === "fine" ? 0.45 : 0.2);
    const mean = profile.either ? worst.level : levels.reduce((s, l) => s + l.level, 0) / levels.length;
    score += (worst.level * 0.7 + mean * 0.3 - 0.5) * 34;
    usable = Math.min(1, worst.level / 0.5);
    if (hard) reasons.push(`${build.champ.name} bunu çalıştıramaz: ${NEED_LABELS[worst.need]} gerekiyor`);
    else if (worst.level < 0.35) reasons.push(`${build.champ.name} bundan az yararlanır: ${NEED_LABELS[worst.need]} build'inin önceliği değil`);
    else if (worst.level >= 0.75) {
      reasons.push(`${build.champ.name} kitiyle uyumlu: ${(profile.either ? [worst] : levels).map((l) => NEED_LABELS[l.need]).slice(0, 2).join(" + ")}`);
    } else if (standing !== "top") {
      reasons.push(`${build.champ.name} bundan kısmen yararlanır: ${NEED_LABELS[worst.need]}`);
    }
  }

  // 2) Verdiği nitelikler build yönüne uyuyor mu?
  const statValues = profile.stats.map((key) => {
    const capped = key === "crit" && build.totals.crit >= 100;
    // AD/AP ya da fiziksel/büyü delmesini birlikte veren eklentide işe yarayan taraf sayılır.
    const pair = EITHER_OR.find((keys) => keys.includes(key));
    const value = Math.max(...(pair ? pair.filter((k) => profile.stats.includes(k)) : [key]).map((k) => freeStatWeight(k, build)));
    // Yeteneklere kritik açan eklenti, verdiği kritiği kendisi işe yarar kılar.
    const selfMade = key === "crit" && profile.wants.includes("crit") && profile.needs.includes("abilities");
    return { key, value: capped ? 0 : selfMade ? Math.max(value, 0.75 * Math.max(build.weights.ad, build.weights.ap)) : value };
  });
  if (statValues.length > 0) {
    const mean = statValues.reduce((s, v) => s + v.value, 0) / statValues.length;
    score += (Math.min(1.1, mean) - 0.45) * 26;
    const useful = statValues.filter((v) => v.value >= 0.6).map((v) => STAT_LABELS[v.key] ?? v.key);
    if (useful.length > 0) reasons.push(`${build.direction} build'ine ${useful.slice(0, 2).join(" + ")} katar`);
    else if (mean < 0.25) reasons.push(`Verdiği nitelik ${build.direction} build'inde boşa gider`);
  }
  // Kalıcı biriken nitelik, verdiği nitelik işe yarıyorsa maç boyunca büyür.
  if (/permanent/i.test(entry.descEn ?? "") && statValues.some((v) => v.value >= 0.4)) {
    const left = matchLeft(ctx.snapshot);
    score += (3 + 10 * left) * usable;
    if (usable > 0.6) {
      reasons.push(left >= 0.6 ? "Erken alındı: kalıcı birikmesi için maç uzun" : left >= 0.25 ? "Kalıcı birikir, maç uzadıkça güçlenir" : "Kalıcı birikir ama maçın sonu yakın");
    }
  }
  if (profile.effects.length > 0) {
    const mean = profile.effects.reduce((s, e) => s + effectValue(e, build, threats), 0) / profile.effects.length;
    score += (mean - 0.45) * 18;
  }

  // 3) Eldeki eşyalarla bağ
  if (profile.itemIds.length > 0) {
    const held = build.owned.filter((i) => profile.itemIds.includes(i.baseId));
    if (held.length > 0) {
      score += 16;
      reasons.unshift(`Elindeki ${held.map((i) => i.nameTr).join(" + ")} ile doğrudan çalışır`);
    } else {
      let fit = bestLinkedFit(profile.itemIds, ctx);
      // Eşya kâğıt üstünde uysa da bu şampiyonla kimse almıyorsa eklenti büyük olasılıkla boşta kalır.
      const built = ctx.opgg?.built;
      const unused = !build.offMeta && built !== undefined && built.size >= 4 && !profile.itemIds.some((id) => built.has(id));
      if (unused) fit = Math.min(fit, 0.35);
      score += (fit - 0.55) * 40;
      if (unused) reasons.push(`Gerektirdiği eşya ${build.champ.name} oyuncularının öne çıkan eşyaları arasında yok (OP.GG)`);
      else reasons.push(fit >= 0.6 ? "Gerektirdiği eşya build'ine uyuyor" : "Gerektirdiği eşya build'ine uymuyor");
    }
  }
  if (profile.wants.length > 0) {
    const supporters = build.owned.filter(
      (i) =>
        i.kind !== "component" &&
        profile.wants.some((w) => i.passives.includes(w) || ((i.stats[w as StatKey] ?? 0) > 0 && build.weights[w as StatKey] > 0.4))
    );
    if (supporters.length > 0) {
      score += Math.min(9, supporters.length * 4) * usable;
      reasons.push(`Eşyalarınla güçlenir: ${supporters.slice(0, 2).map((i) => i.nameTr).join(", ")}`);
    }
  }

  // 4) Önceki eklentiler ve 5) rakipler
  const combo = comboScore(profile, picked);
  score += combo.value * usable;
  if (combo.partners.length > 0) reasons.unshift(`${combo.partners.slice(0, 2).join(" + ")} ile kombo`);
  const counter = counterScore(profile, build, threats);
  score += counter.value * usable;
  if (usable > 0.6) reasons.push(...counter.reasons);

  // 6) Gerçek maçlar
  // Çalışması imkânsız eklenti listede yoksa gözde değil, o şampiyonda hiç çıkmıyor demektir.
  const real = impossible && standing === "top" ? { value: 0 } : opggAugmentEffect(ctx.opgg, entry.id, build.champ.name);
  score += real.value;
  if ("reason" in real && real.reason) reasons.splice(Math.min(1, reasons.length), 0, real.reason);

  if (reasons.length === 0) reasons.push("Genel amaçlı; build'ine veya rakibe özel bir katkısı yok");
  return { score, reasons };
}

function bestLinkedFit(ids: number[], ctx: ItemContext): number {
  const scores = ids.map((id) => {
    const item = findItem(id);
    return item ? scoreItem(item, { ...ctx, picked: [] }).score / 75 : 0;
  });
  return Math.min(1, Math.max(0, ...scores));
}

function scoreCard(entry: AugmentCatalogEntry, ctx: ItemContext): { score: number; reasons: string[] } {
  const item = cardItem(entry);
  if (item) {
    const groups = new Set(ctx.inventory.filter((i) => isFinished(i) && i.baseId !== item.baseId).flatMap((i) => i.groups));
    const result = scoreItem(item, ctx);
    const clash = item.groups.some((g) => groups.has(g));
    return {
      score: result.score + (clash ? -25 : 6),
      reasons: clash ? ["Elindeki bir eşyayla aynı benzersiz pasif; etkisi boşa gider", ...result.reasons] : result.reasons,
    };
  }
  const shard = shardStats(entry.id);
  if (shard) {
    const keys = Object.keys(shard) as StatKey[];
    const { weights, totals, direction } = ctx.build;
    const t = ctx.threats.scores;
    const values = keys.map((k) => (k === "crit" && totals.crit >= 100 && !entry.apiName.endsWith("CritDamage") ? 0 : weights[k]));
    const mean = keys.length === 2 ? Math.max(...values) * 0.6 + Math.min(...values) * 0.4 : values[0];
    let score = 34 + mean * 42;
    const reasons = [
      mean >= 0.6
        ? `${direction} build'inin öncelikli niteliği`
        : mean >= 0.3
          ? `${direction} build'ine orta düzeyde katkı`
          : `${direction} build'inde değeri düşük`,
    ];
    const pen = keys.includes("armorPen") ? "armorStack" : keys.includes("magicPen") ? "mrStack" : null;
    if (pen && mean > 0.3 && t[pen] >= 25) {
      score += Math.min(14, (t[pen] - 15) / 3);
      reasons.push(`${ctx.threats.sources[pen].slice(0, 2).join(", ") || "Rakipler"} direnç kasıyor (%${t[pen]})`);
    }
    return { score, reasons };
  }
  const result = scoreAugment(entry, ctx);
  const learned = learnedAugmentEffect(ctx.snapshot.learned, ctx.snapshot.gameMode, ctx.build.champ, entry.id);
  return {
    score: result.score + learned.value,
    reasons: learned.reason ? [...result.reasons.slice(0, 3), learned.reason] : result.reasons,
  };
}

export function recommendAugments(
  offeredIds: number[],
  snapshot: LiveGameSnapshot,
  alreadyPicked: AugmentCatalogEntry[],
  catalog: AugmentCatalogEntry[],
  threats: ThreatProfile = analyzeEnemyThreats(snapshot),
  opgg: OpggData | null = null
): AugmentRecommendation[] {
  if (snapshot.players.length === 0) return [];
  const byId = new Map(catalog.map((a) => [a.id, a]));
  return [...new Set(offeredIds)]
    .flatMap((id) => byId.get(id) ?? [])
    .map((augment) => {
      // Kart zaten alındıysa kendisiyle kombo yapmasın.
      const ctx = createItemContext(snapshot, alreadyPicked.filter((p) => p.id !== augment.id), threats, opgg);
      const { score, reasons } = scoreCard(augment, ctx);
      const final = Math.max(0, Math.min(100, Math.round(score)));
      if (snapshot.gameMode === "aram_mayhem" && augment.mode === "aram") {
        const { native, totals } = ctx.build;
        const level = activePlayer(snapshot)?.level ?? 1;
        const fit = combatContext({
          champ: native, enemies: listEnemies(snapshot).map(p => championOf(p)), level,
          attackSpeed: 0.75 * (1 + totals.as / 100), abilityHaste: totals.haste, bonusHp: totals.hp,
          armor: 35 + level * 4 + totals.armor, mr: 30 + totals.mr, critChance: totals.crit,
          owned: ctx.picked.map(a => a.id), items: ctx.inventory.map(i => i.id), minutes: snapshot.gameTime / 60,
        })(augment.id, final);
        if (fit && fit.score !== final) return {
          augment, score: fit.score, grade: fit.score < 38 ? "D" as const : gradeOf(fit.score),
          reasons: [fit.summary, ...fit.details, ...reasons].filter(Boolean),
        };
      }
      return {
        augment,
        score: final,
        grade: gradeOf(final),
        reasons: reasons.slice(0, 4),
        versus: versusReason(reasons, ctx.threats, ctx.build.champ.name),
      };
    })
    .sort((a, b) => b.score - a.score);
}
