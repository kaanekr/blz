import { afterEach, describe, expect, it, vi } from "vitest";
import { AUGMENT_CATALOG, catalogForMode } from "../data/augmentCatalog";
import { CHAMPIONS } from "../data/championProfiles";
import { MOCK_SCENARIOS } from "../data/mockScenarios";
import { recommendAugments } from "./augments";
import { liveV5Paths, recommendLiveV5 } from "./liveV5";
import { styleOptions } from "./buildStyles";
import { buildProfile } from "./buildProfile";
import { analyzeEnemyThreats } from "./threats";
import type { BuildStyle } from "../types/game";

afterEach(() => vi.unstubAllGlobals());
const snapshot = () => ({ ...MOCK_SCENARIOS[0].snapshot, gameMode: "aram_mayhem" as const });
const fallback = (...args: Parameters<typeof recommendAugments>) => recommendAugments(...args).map((r) => ({ ...r,
  reasons: [...r.reasons, "Bu puan yedek öneri motoruyla hesaplandı."] }));

describe("live V5 adapter", () => {
  it("honors every manual selection across champions, including non-default paths", () => {
    const catalog = catalogForMode(AUGMENT_CATALOG, "aram_mayhem");
    const offers = [1007, 2083, 1030];
    for (const champ of CHAMPIONS) {
      const game = snapshot();
      game.activeChampion = champ.name;
      game.gameTime = 0;
      game.currentGold = 0;
      game.players = game.players.map(p => p.isActivePlayer ? { ...p, championName: champ.name,
        rawChampionName: champ.key, level: 3, items: [] } : p);
      const threats = analyzeEnemyThreats(game);
      const selections = styleOptions(champ).filter(o => o.id !== "auto");
      expect(selections).toHaveLength(champ.key==="sett"?9:8);
      const scores = new Map<BuildStyle, number>();
      for (const {id, label} of selections) {
        const state = {...game, buildStyle: id};
        const build = buildProfile(state, [], threats);
        expect(build.direction.startsWith(label), champ.name).toBe(true);
        const ranked = recommendLiveV5(offers, state, [], catalog, threats, null, {}, "Full AP");
        const ad = ranked.find(r => r.augment.id === 1007)!;
        expect(ad.reasons.join(" "), champ.name).toContain("Seçilen dizilim · " + label);
        expect(ad.reasons[0]).toMatch(/^V5 ·/);
        scores.set(id, ad.score);
        if (id === "tank") expect(ad.reasons.join(" ")).toContain("805 can");
      }
      expect(scores.get("lethality"), champ.name).toBe(scores.get("ad"));
    }
  }, 60000);

  it("keeps physical power and rewards matching specialization instead of overriding it", () => {
    const catalog = catalogForMode(AUGMENT_CATALOG, "aram_mayhem");
    const game = snapshot();
    game.activeChampion = "Sylas";
    game.players = game.players.map(p => p.isActivePlayer ? { ...p, championName: "Sylas", rawChampionName: "Sylas",
      items: [{ itemId: 3089, count: 1, price: 0, displayName: "" }] } : p);
    const score = (buildStyle: BuildStyle, id: number) =>
      recommendLiveV5([id], {...game, buildStyle}, [], catalog)[0].score;
    expect(score("ap", 1030)).toBeGreaterThan(score("tank", 1030));
    expect(score("lethality", 2083)).toBeGreaterThan(score("ad", 2083));
    expect(score("crit", 1047)).toBeGreaterThan(score("ad", 1047));
    expect(score("on_hit", 1022)).toBeGreaterThan(score("ad", 1022));
    expect(score("auto", 1030)).toBe(score("ap", 1030));
  });
  it("shows the full local description and asks for missing bindings without guessing", () => {
    const catalog = catalogForMode(AUGMENT_CATALOG, "aram_mayhem");
    const game = snapshot();
    const cards = recommendLiveV5([3059, 1067], game, [], catalog);
    expect(cards.find(r => r.augment.id === 3059)?.augment.descTr).toContain("%15");
    expect(cards.find(r => r.augment.id === 1067)?.reasons[0]).toContain("Q, W, E");
    const [bound] = recommendLiveV5([1067], game, [], catalog, undefined, null, {1067: "Q"});
    expect(bound.augment.descTr).toContain("Q");
    expect(bound.reasons[0]).not.toContain("Q, W, E");
  });
  it("reacts to enemy reach in both engines without a champion score ceiling", () => {
    const catalog = catalogForMode(AUGMENT_CATALOG, "aram_mayhem");
    const ids = [2005, 1048, 1030];
    for (const name of ["Ziggs", "Xerath", "Vel'Koz", "Katarina"]) {
      const game = snapshot();
      game.activeChampion = name;
      game.players = game.players.map(p => p.isActivePlayer ? { ...p, championName: name,
        rawChampionName: name, level: 12, items: [] } : p);
      const me = game.players.find(p => p.isActivePlayer)!;
      const versus = (names: string[]) => ({ ...game, activeTeam: "ORDER", players: [me,
        ...names.map(championName => ({ ...me, team: "CHAOS", championName, rawChampionName: championName, isActivePlayer: false }))] });
      const far = versus(["Lux", "Jinx", "Xerath", "Ashe", "Ziggs"]);
      const near = versus(["Amumu", "Shen", "Malphite", "Zac", "Sejuani"]);
      for (const rank of [recommendLiveV5, recommendAugments]) {
        const live = rank(ids, far, [], catalog);
        const card = live.find(r => r.augment.id === 2005)!;
        const close = rank(ids, near, [], catalog).find(r => r.augment.id === 2005)!;
        if (rank === recommendLiveV5) {
          expect(card.reasons[0]).toMatch(/^V5 ·/);
          expect(card.reasons.join(" ")).toContain("10 normal isabet");
          expect(card.reasons.join(" ")).not.toContain("Calc_Crit_Damage_Per_Shot");
        }
        expect(close.score).toBeGreaterThan(card.score);
        if (name !== "Katarina") expect(live[0].augment.id).not.toBe(2005);
        expect(card.reasons[0]).toContain("S stiline");
        expect(card.reasons.join(" ")).not.toContain("3 tetik");
      }
    }
  });
  it("ranks all four Jhin offers", () => {
    const catalog = catalogForMode(AUGMENT_CATALOG, "aram_mayhem");
    const game = snapshot();
    game.activeChampion = "Jhin";
    game.players = game.players.map(p => p.isActivePlayer ? { ...p, championName: "Jhin", rawChampionName: "Jhin" } : p);
    const ids = catalog.slice(0, 4).map(a => a.id);
    const ranked = recommendLiveV5(ids, game, [], catalog);
    expect(ranked.map(r => r.augment.id).sort()).toEqual([...ids].sort());
    expect(ranked.every(r => r.reasons[0]?.startsWith("V5 ·"))).toBe(true);
  });
  it("resolves all bundled champions and ranks every live card in triples without legacy fallback", () => {
    const catalog = catalogForMode(AUGMENT_CATALOG, "aram_mayhem");
    expect(CHAMPIONS.filter(c => !liveV5Paths(c.name).length).map(c => c.name)).toEqual([]);
    const game = MOCK_SCENARIOS.find(sc => sc.snapshot.gameMode === "aram_mayhem")!.snapshot;
    for (let offset = 0; offset < catalog.length; offset += 3) {
      const ids = Array.from({length: 3}, (_, i) => catalog[(offset + i) % catalog.length].id);
      const ranked = recommendLiveV5(ids, game, [], catalog);
      expect(ranked.some(r => / · (S\+?|A|B|C|D)( · |$)/.test(r.reasons[0]))).toBe(false);
      expect(ranked.map(r => r.augment.id).sort()).toEqual([...ids].sort());
      expect(ranked.every(r => r.reasons[0]?.startsWith("V5 ·") && Number.isFinite(r.score))).toBe(true);
    }
  });
  it("uses the bundled 241-card V5 engine for a real Şamata card", () => {
    const runtime = (globalThis as typeof globalThis & { SamataV5: { getAugment(id: number): { id: number; apiName: string; nameTr: string; nameEn: string } } }).SamataV5;
    const source = runtime.getAugment(3086);
    expect(source).toBeTruthy();
    const card = { ...AUGMENT_CATALOG[0], ...source, mode: "aram" as const, kind: "augment" as const };
    const game = snapshot();
    game.players = game.players.map((p) => p.isActivePlayer ? { ...p, championName: "Zed", rawChampionName: "Zed" } : p);
    game.activeChampion = "Zed";
    expect(liveV5Paths("Zed")).toContain("Full AD");
    const result = recommendLiveV5([3086], game, [], [card]);
    expect(result).toHaveLength(1);
    expect(result[0].reasons[0]).toMatch(/^V5 ·/);
    expect(result[0].score).toBeGreaterThan(0);
  });
  it("passes live items, time, level, owned cards and bindings without inventing enemy builds", () => {
    const card = { ...AUGMENT_CATALOG[0], kind: "augment" as const, mode: "aram" as const };
    const rank = vi.fn((input: Record<string, unknown>) => ({ champ: input.champ,
      results: [{ id: card.id, score: 88, grade: "S", summary: "Canlı bağlam" }] }));
    vi.stubGlobal("SamataV5", { getChampion: (key: string) => ({ key }), getAugment: () => card,
      getChampPlaystyles: () => [{ path: "Full AP", roleType: "Oncelikli" }, { path: "Full Tank" }], rank });
    const game = snapshot();
    game.players = game.players.map((p) => ({ ...p, items: [] }));
    const binding = { [card.id]: "Q" as const };
    const result = recommendLiveV5([card.id], game, [card], [card], undefined, null, binding, "Full Tank");
    expect(result[0].score).toBe(88);
    expect(rank).toHaveBeenCalledWith(expect.objectContaining({ path: "Full Tank", items: [],
      minutes: game.gameTime / 60, level: game.players.find((p) => p.isActivePlayer)!.level,
      ownedAugments: [card.id], boundSlots: binding,
      enemyBuilds: game.players.filter((p) => p.team !== game.activeTeam).map(() => "Bilinmiyor") }));
  });
  it("keeps legacy output when the optional engine is absent", () => {
    vi.stubGlobal("SamataV5", undefined);
    const game = snapshot();
    const ids = AUGMENT_CATALOG.slice(0, 3).map((a) => a.id);
    expect(recommendLiveV5(ids, game, [], AUGMENT_CATALOG)).toEqual(fallback(ids, game, [], AUGMENT_CATALOG));
    expect(liveV5Paths("Jax")).toEqual([]);
  });
  it("never sends other game modes to V5", () => {
    const rank = vi.fn(() => { throw new Error("must not run"); });
    vi.stubGlobal("SamataV5", { rank });
    const game = { ...snapshot(), gameMode: "aram" as const };
    expect(recommendLiveV5([], game, [], AUGMENT_CATALOG)).toEqual(recommendAugments([], game, [], AUGMENT_CATALOG));
    expect(rank).not.toHaveBeenCalled();
  });
  it("does not join colliding IDs with different API identities", () => {
    const rank = vi.fn();
    vi.stubGlobal("SamataV5", { getChampion: (key: string) => ({ key }),
      getAugment: (id: number) => ({ id, apiName: "other_pool_card" }), rank });
    const card = AUGMENT_CATALOG[0];
    const game = snapshot();
    expect(recommendLiveV5([card.id], game, [], [card])).toEqual(fallback([card.id], game, [], [card]));
    expect(rank).not.toHaveBeenCalled();
  });
  it("falls back after an engine failure", () => {
    vi.stubGlobal("SamataV5", { getChampion: () => { throw new Error("broken"); } });
    const game = snapshot();
    const card = AUGMENT_CATALOG[0];
    expect(recommendLiveV5([card.id], game, [], [card])).toEqual(fallback([card.id], game, [], [card]));
  });
});
