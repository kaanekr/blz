import "./v5Runtime.js";
import { recommendAugments } from "./augments";
import { activePlayer, championOf, listEnemies, observedBuild, playerItems } from "./threats";
import { lookupChampion } from "../data/championProfiles";
import { findItem } from "../data/itemCatalog";
import { manualPath } from "./buildStyles";
import type { AugmentCatalogEntry, AugmentRecommendation, LiveGameSnapshot } from "../types/game";

export type BoundSlots = Record<number, "Q" | "W" | "E" | "R">;
interface V5Card { id: number; apiName?: string; nameTr: string; nameEn: string }
interface V5Result {
  confidence?:string;formulaMode?:string;scoreRange?:number[];
  activeCombos?:{label:string;evidence?:string}[];antiHits?:{label:string}[];
  id: number; score: number; grade: string; summary?: string; mathLines?: string[]; eligible?: boolean;
  descTr?: string; workingAbilities?: string[];
}
interface V5Engine {
  getChampion(key: string): { key: string } | null;
  getChampPlaystyles(key: string): { path: string; roleType?: string }[];
  getAugment(id: number): V5Card | null;
  rank(input: Record<string, unknown>): { champ: string; results: V5Result[] };
}
const engine = () => (globalThis as typeof globalThis & { SamataV5?: V5Engine }).SamataV5;
const normalize = (s: string) => s.normalize("NFKD").replace(/[\u0300-\u036f]/g, "").toLowerCase().replace(/[^a-z0-9]/g, "");
function championKey(champ: string, v5: V5Engine): string | undefined {
  const key = lookupChampion(champ).key.toLowerCase();
  return v5.getChampion(key)?.key ?? v5.getChampion(normalize(champ.replace(/^game_character_displayname_/i, "")))?.key;
}
export function liveV5Paths(champ: string): string[] {
  try {
    const v5 = engine();
    const key = v5 && championKey(champ, v5);
    return key && v5 ? [...new Set(v5.getChampPlaystyles(key).map((p) => p.path))] : [];
  } catch { return []; }
}
function matches(card: AugmentCatalogEntry, v5: V5Engine): boolean {
  if (card.kind && card.kind !== "augment") return false;
  const target = v5.getAugment(card.id);
  if (!target) return false;
  // IDs from Arena and Şamata can collide. Never join these pools by ID alone.
  if (card.mode === "arena") return false;
  if (card.apiName && target.apiName) return normalize(card.apiName) === normalize(target.apiName);
  return !!(card.nameEn && normalize(card.nameEn) === normalize(target.nameEn)) ||
    !!(card.nameTr && normalize(card.nameTr) === normalize(target.nameTr));
}
function observedPath(snapshot: LiveGameSnapshot, player: LiveGameSnapshot["players"][number]): string | undefined {
  const stats = player.items.flatMap((i) => findItem(i.itemId) ?? []).reduce((s, i) => ({
    ap: s.ap + (i.stats.ap ?? 0) * 21.75,
    ad: s.ad + (i.stats.ad ?? 0) * 35 + (i.stats.as ?? 0) * 25 + (i.stats.crit ?? 0) * 40,
    tank: s.tank + (i.stats.hp ?? 0) * 2.67 + ((i.stats.armor ?? 0) + (i.stats.mr ?? 0)) * 20,
    support: s.support + (i.stats.healPower ?? 0) * 150,
  }), { ap: 0, ad: 0, tank: 0, support: 0 });
  const best = Object.entries(stats).sort((a, b) => b[1] - a[1])[0];
  if (!best || best[1] < 600) return undefined;
  void snapshot;
  return ({ ap: "Full AP", ad: "Full AD", tank: "Full Tank", support: "Aşırı İyileştirme / Destek" } as Record<string, string>)[best[0]];
}

/** V5 is optional: every unsupported card and every engine failure retains the existing recommender. */
export function recommendLiveV5(
  ...args: [...Parameters<typeof recommendAugments>, boundSlots?: BoundSlots, pathOverride?: string]
): AugmentRecommendation[] {
  const [offered, snapshot, picked, catalog, threats, opgg, boundSlots = {}, pathOverride] = args;
  const original = () => recommendAugments(offered, snapshot, picked, catalog, threats, opgg);
  const markFallback = (r: AugmentRecommendation): AugmentRecommendation => ({ ...r,
    reasons: [...r.reasons, "Bu puan yedek öneri motoruyla hesaplandı."] });
  const legacy = () => original().map(markFallback);
  if (snapshot.gameMode !== "aram_mayhem") return original();
  if (!snapshot.players.length) return legacy();
  try {
    const v5 = engine();
    const player = activePlayer(snapshot);
    const champ = v5 && championKey(player ? championOf(player).key : snapshot.activeChampion, v5);
    if (!v5 || !player || !champ) return legacy();
    const eligible = catalog.filter((card) => matches(card, v5));
    const ids = new Set(eligible.map((card) => card.id));
    const offers = [...new Set(offered)].filter((id) => ids.has(id));
    if (!offers.length) return legacy();
    const paths = v5.getChampPlaystyles(champ);
    const path = manualPath(snapshot.buildStyle, championOf(player)) ?? (pathOverride || observedPath(snapshot, player))
      ?? paths.find((p) => p.roleType === "Oncelikli")?.path ?? paths[0]?.path;
    if (!path) return legacy();
    const enemies = listEnemies(snapshot);
    const ranked = v5.rank({ champ, path, buildStyle: snapshot.buildStyle, level: player.level, minutes: snapshot.gameTime / 60, gold: snapshot.currentGold,
      items: player.items.map((i) => i.itemId), ownedAugments: picked.filter((p) => matches(p, v5)).map((p) => p.id),
      boundSlots, offers, allies:snapshot.players.filter(p=>!p.isActivePlayer&&!enemies.includes(p)).map(p=>championOf(p).key),
      enemies: enemies.map((p) => championKey(championOf(p).key, v5) ?? ""),
      enemyBuilds: enemies.map((p) => {
        const label=observedBuild(playerItems(p)).label;
        if (!label) return "Bilinmiyor";
        if (label==="Destek") return "Aşırı İyileştirme / Destek";
        return label==="Karma" ? label : "Full "+label;
      }) });
    if (ranked.champ !== champ || offers.some((id) => !ranked.results.some((r) => r.id === id && Number.isFinite(r.score)))) return legacy();
    const byId = new Map(ranked.results.map((r) => [r.id, r]));
    return original().map((old): AugmentRecommendation => {
      const r = ids.has(old.augment.id) ? byId.get(old.augment.id) : undefined;
      if (!r) return markFallback(old);
      const slot = boundSlots[r.id];
      const descTr = (r.descTr || old.augment.descTr).replaceAll("[Bağlı Yetenek]", slot || "Bağlı yetenek");
      const augment = { ...old.augment, descTr };
      if (r.eligible === false) return { augment, score: 0, grade: "D", reasons: [`V5 · ${r.summary || "Bu şampiyon veya yetenek yuvasıyla çalışmaz"}`] };
      const score = Math.max(0, Math.min(100, r.score));
      const grade = (["S+", "S", "A", "B", "C", "D"].includes(r.grade) ? r.grade : "C") as AugmentRecommendation["grade"];
      const unbound = augment.spellBound === "spell" && !slot;
      const abilities = r.workingAbilities?.filter(a => a !== "Genel Kit / Normal Saldırı");
      const summary = r.summary || "Canlı maç değerlendirmesi";
      const reasons = [`V5 · ${unbound ? "Puan tahmini. Karttaki Q, W, E veya R'yi seç." : summary}`];
      const evidence=unbound?"Yuva eksik":r.formulaMode==="bilgisi_yetersiz"||r.confidence==="belirsiz"?"Veri sınırlı":
        r.confidence==="kaynakla_dogrulanmis"&&r.formulaMode==="gercek_formul"?"Kaynaklı formül":"Tahmini";
      if(!unbound&&r.scoreRange?.length===2&&r.scoreRange[0]<=score&&score<=r.scoreRange[1]){
        reasons.push("Model aralığı "+r.scoreRange.join("–")+" · kazanma olasılığı değildir.");
      }
      for(const pair of r.activeCombos??[])reasons.push((pair.evidence==="kaynakla_dogrulanmis"?"Sinerji":"Olası sinerji")+" · "+pair.label);
      for(const pair of r.antiHits??[])reasons.push("Çakışma · "+pair.label);
      if (unbound) reasons.push(summary);
      else if (abilities?.length) reasons.push(`İlgili yetenekler · ${abilities.join(", ")}`);
      for (const line of r.mathLines ?? []) {
        if (!line || line === "AramHex verisinde yok.") continue;
        reasons.push(line.replace("Rakip savunması bilinmiyor; sv ", "Direnç tahmini, seviye "));
      }
      return { augment, score, grade, evidence, reasons: [...new Set(reasons)] };
    }).sort((a, b) => b.score - a.score || a.augment.id-b.augment.id);
  } catch { return legacy(); }
}
