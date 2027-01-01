import { ChampionMeta, lookupChampion } from "../data/championProfiles";
import { CatalogItem, STAT_GOLD, findItem } from "../data/itemCatalog";
import { FedThreat, LiveGameSnapshot, LivePlayer, ThreatKey, ThreatProfile } from "../types/game";

export const THREAT_KEYS: ThreatKey[] = [
  "healing",
  "shielding",
  "tankHp",
  "armorStack",
  "mrStack",
  "apDamage",
  "adDamage",
  "hardCc",
  "burst",
  "autoAttack",
];

const clamp = (v: number, min = 0, max = 100) => Math.max(min, Math.min(max, Math.round(v)));
const clamp01 = (v: number) => Math.max(0, Math.min(1, v));

export function championOf(player: LivePlayer): ChampionMeta {
  return lookupChampion(player.rawChampionName, player.championName);
}

export function activePlayer(snapshot: LiveGameSnapshot): LivePlayer | undefined {
  return snapshot.players.find((p) => p.isActivePlayer);
}

export function playerItems(player: LivePlayer | undefined): CatalogItem[] {
  return (player?.items ?? []).flatMap((i) => findItem(i.itemId) ?? []);
}

export function listEnemies(snapshot: LiveGameSnapshot): LivePlayer[] {
  const others = snapshot.players.filter((p) => !p.isActivePlayer);
  if (!snapshot.activeTeam) return others;
  const enemies = others.filter((p) => p.team !== snapshot.activeTeam);
  // Arena'da istemci herkesi aynı takımda bildirirse analiz boş kalmasın.
  return enemies.length === 0 && snapshot.gameMode === "arena" ? others : enemies;
}

export function fedMultiplier(p: LivePlayer): number {
  const kda = (p.kills + p.assists * 0.5) / Math.max(1, p.deaths);
  if (p.kills >= 6 || (kda >= 3 && p.kills >= 3)) return 1.4;
  if (p.kills >= 4) return 1.15;
  if (p.deaths >= 5 && kda < 0.8) return 0.75;
  return 1;
}

/** Yalnız güncel envanter. Hız, mana ve uyarlanabilir kuvvet iki yönde de kullanılabilir. */
export function observedBuild(items: CatalogItem[]) {
  let ad=0, ap=0, tank=0, support=0, completed=false;
  for (const item of items) {
    if (item.kind==="boots") continue;
    const s=item.stats;
    const a=(s.ad??0)*STAT_GOLD.ad + (s.lethality??0)*STAT_GOLD.lethality +
      (s.armorPen??0)*STAT_GOLD.armorPen + (s.crit??0)*STAT_GOLD.crit;
    const m=(s.ap??0)*STAT_GOLD.ap + (s.magicPen??0)*STAT_GOLD.magicPen + (s.magicPenPct??0)*STAT_GOLD.magicPenPct;
    if ((item.kind==="legendary" || item.kind==="prismatic") && a+m>0) completed=true;
    ad+=a;
    ap+=m;
    tank+=(s.hp??0)*STAT_GOLD.hp+(s.armor??0)*STAT_GOLD.armor+(s.mr??0)*STAT_GOLD.mr;
    support+=(s.healPower??0)*150;
  }
  const total=ad+ap;
  // Bir küçük parça yönü kesinleştirmez. Kayıp Cilt veya Kazma düzeyinde varsayım kalkar.
  const confidence=completed ? 1 : clamp01(total/800);
  const offense=confidence<1 ? undefined : ad>2*ap ? "AD" : ap>2*ad ? "AP" : "Karma";
  const label=support>=800 && support>=Math.max(tank,total) ? "Destek" :
    tank>=800 && tank>total ? "Tank" : offense;
  return {label,offense,confidence,total,adShare:total ? ad/total : 0};
}

function enemyContribution(champ: ChampionMeta, items: CatalogItem[], build: ReturnType<typeof observedBuild>) {
  const has = (t: string) => champ.traits.includes(t);
  const sum = (key: "ad" | "ap" | "hp" | "armor" | "mr" | "crit" | "as" | "lifesteal" | "omnivamp" | "lethality" | "healPower") =>
    items.reduce((acc, i) => acc + (i.stats[key] ?? 0), 0);
  const passives = (...tags: string[]) => items.filter((i) => tags.some((t) => i.passives.includes(t))).length;

  // AD/AP yönü ve ön safta kalabilme ayrı. Yakın dövüşçü hasarla birlikte direnç de alabilir.
  const durableMelee = !champ.ranged && (sum("armor")+sum("mr")>=40 || sum("hp")>=400);
  const frontline = build.label==="Tank" ? 0.5 : durableMelee ? 0.3 : build.label ? 0 :
    champ.role === "tank" ? 0.5 : champ.role === "bruiser" ? 0.3 : 0;
  const attacker = build.offense==="AP" && !has("on_hit") && !has("attack_speed") ? 0.05 :
    champ.role === "marksman" ? 0.8 : has("attack_speed") || has("on_hit") ? 0.65 : champ.role === "bruiser" ? 0.3 : 0.05;

  return {
    healing: clamp01((has("healing") ? 0.65 : 0) + (sum("lifesteal") + sum("omnivamp")) / 40 + sum("healPower") / 50 + passives("heal_amp") * 0.25),
    shielding: clamp01((has("shielding") ? 0.6 : 0) + passives("shield") * 0.25 + sum("healPower") / 50),
    tankHp: clamp01(frontline + (has("hp_stacker") ? 0.15 : 0) + sum("hp") / 2000),
    armorStack: clamp01(frontline * 0.4 + sum("armor") / 130),
    mrStack: clamp01(frontline * 0.4 + sum("mr") / 130),
    hardCc: has("hard_cc") ? (champ.role === "tank" ? 1 : 0.7) : 0,
    burst: clamp01((has("burst") ? 0.6 : 0) + sum("lethality") / 90 + (champ.role === "assassin" ? 0.25 : 0)),
    autoAttack: clamp01(attacker + sum("as") / 300 + sum("crit") / 250),
  };
}

/** Dizilimden türetilen tehdit ağırlığı, ölçülen fiziksel/büyü hasarı değildir. */
function damageSplit(champ: ChampionMeta, build: ReturnType<typeof observedBuild>) {
  const prior = champ.deals === "AD" ? 1 : champ.deals === "AP" ? 0 : 0.5;
  const {confidence,adShare,total}=build;
  const ad = prior*(1-confidence)+adShare*confidence;
  // Defenses affect durability. Buying pure armor/MR must not redistribute
  // offensive power across the enemy team or erase observed offensive items.
  const weight = build.offense ? 1 :
    champ.role === "tank" ? 0.45 : champ.role === "enchanter" ? 0.35 : champ.role === "bruiser" ? 0.85 : 1;
  const itemPower = 1 + Math.min(0.6, total / 10000);
  return { ad: ad * weight * itemPower, ap: (1 - ad) * weight * itemPower };
}

/**
 * @param focusIds Doluysa yalnızca bu rakipler analiz edilir (Arena'da sıradaki rakip takım gibi).
 */
export function analyzeEnemyThreats(snapshot: LiveGameSnapshot, focusIds: string[] = []): ThreatProfile {
  const scores = Object.fromEntries(THREAT_KEYS.map((k) => [k, 0])) as Record<ThreatKey, number>;
  const sources = Object.fromEntries(THREAT_KEYS.map((k) => [k, [] as string[]])) as Record<ThreatKey, string[]>;
  const all = listEnemies(snapshot);
  const focused = all.filter((p) => focusIds.includes(p.riotId));
  const enemies = focused.length > 0 ? focused : all;
  if (enemies.length === 0) return { scores, sources, fragile: [], enemyCount: 0, fedThreats: [], summaryTags: [] };

  const rows = enemies.map((player) => {
    const champ = championOf(player);
    const items = playerItems(player);
    const fed = fedMultiplier(player);
    const build=observedBuild(items);
    return { player, champ, fed, parts: enemyContribution(champ, items,build), split: damageSplit(champ, build) };
  });

  for (const key of THREAT_KEYS) {
    if (key === "adDamage" || key === "apDamage") continue;
    // Dayanıklılık öldürme sayısıyla değil eşyayla artar; fed çarpanı yalnızca etkiye uygulanır.
    const useFed = key !== "tankHp" && key !== "armorStack" && key !== "mrStack" && key !== "hardCc";
    const values = rows.map((r) => ({ name: r.champ.name, v: clamp01(r.parts[key] * (useFed ? r.fed : 1)) }));
    values.sort((a, b) => b.v - a.v);
    const mean = values.reduce((s, x) => s + x.v, 0) / values.length;
    const top = values.slice(0, 2);
    const peak = top.reduce((s, x) => s + x.v, 0) / top.length;
    // Tek bir uç rakip de önemlidir, ama lobi geneli daha ağır basar.
    scores[key] = clamp((mean * 0.6 + peak * 0.4) * 100);
    sources[key] = values.filter((x) => x.v >= 0.4).map((x) => x.name).slice(0, 3);
  }

  const ad = rows.reduce((s, r) => s + r.split.ad * r.fed, 0);
  const ap = rows.reduce((s, r) => s + r.split.ap * r.fed, 0);
  scores.adDamage = clamp((ad / (ad + ap)) * 100);
  scores.apDamage = 100 - scores.adDamage;
  const dealers = (kind: "ad" | "ap") =>
    rows
      .filter((r) => r.split[kind] > 0.3)
      .sort((a, b) => b.split[kind] * b.fed - a.split[kind] * a.fed)
      .map((r) => r.champ.name)
      .slice(0, 3);
  sources.adDamage = dealers("ad");
  sources.apDamage = dealers("ap");

  const fragile = rows
    .filter(({ parts }) => Math.max(parts.tankHp, parts.armorStack, parts.mrStack) < 0.3)
    .map((r) => r.champ.name);

  const fedThreats: FedThreat[] = rows
    .filter((r) => r.fed >= 1.4)
    .map(({ player, champ, split }) => {
      const kda = (player.kills + player.assists * 0.5) / Math.max(1, player.deaths);
      return {
        championName: champ.name,
        kda: `${player.kills}/${player.deaths}/${player.assists}`,
        damageType: (split.ad > split.ap * 2 ? "AD" : split.ap > split.ad * 2 ? "AP" : "Hybrid") as FedThreat["damageType"],
        dangerScore: clamp(45 + player.kills * 4 + (kda - 2) * 5),
      };
    })
    .sort((a, b) => b.dangerScore - a.dangerScore)
    .slice(0, 3);

  const summaryTags: string[] = [];
  const tag = (key: ThreatKey, min: number, label: string) => {
    if (scores[key] >= min) summaryTags.push(`${label} (%${scores[key]})`);
  };
  tag("healing", 45, "Yüksek İyileşme");
  tag("tankHp", 50, "Tank / Can Yığılması");
  tag("shielding", 45, "Yoğun Kalkan");
  tag("armorStack", 40, "Rakip Zırh Kasıyor");
  tag("mrStack", 40, "Rakip Büyü Direnci Kasıyor");
  tag("burst", 55, "Yüksek Anlık Hasar");
  tag("hardCc", 55, "Ağır Kitle Kontrol");
  tag("apDamage", 65, "AP ağırlıklı tehdit");
  tag("adDamage", 65, "AD ağırlıklı tehdit");

  return { scores, sources, fragile, enemyCount: enemies.length, fedThreats, summaryTags };
}
