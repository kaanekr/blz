import { afterEach, describe, expect, it, vi } from "vitest";
import { AUGMENT_CATALOG, catalogForMode } from "../data/augmentCatalog";
import { CHAMPIONS } from "../data/championProfiles";
import { MOCK_SCENARIOS } from "../data/mockScenarios";
import { recommendAugments } from "./augments";
import { liveV5Paths, recommendLiveV5 } from "./liveV5";

afterEach(() => vi.unstubAllGlobals());
const snapshot = () => ({ ...MOCK_SCENARIOS[0].snapshot, gameMode: "aram_mayhem" as const });
const fallback = (...args: Parameters<typeof recommendAugments>) => recommendAugments(...args).map((r) => ({ ...r,
  reasons: ["Önceki motor · V5 bu kart veya canlı bağlam için kullanılamadı", ...r.reasons].slice(0, 4) }));

describe("live V5 adapter", () => {
  it("resolves all bundled champions and ranks every live card in triples without legacy fallback", () => {
    const catalog = catalogForMode(AUGMENT_CATALOG, "aram_mayhem");
    expect(CHAMPIONS.filter(c => !liveV5Paths(c.name).length).map(c => c.name)).toEqual([]);
    const game = MOCK_SCENARIOS.find(sc => sc.snapshot.gameMode === "aram_mayhem")!.snapshot;
    for (let offset = 0; offset < catalog.length; offset += 3) {
      const ids = Array.from({length: 3}, (_, i) => catalog[(offset + i) % catalog.length].id);
      const ranked = recommendLiveV5(ids, game, [], catalog);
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
