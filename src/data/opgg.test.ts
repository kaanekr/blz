import { describe, expect, it } from "vitest";
import { MOCK_SCENARIOS } from "./mockScenarios";
import { AUGMENT_CATALOG } from "./augmentCatalog";
import { opggAugmentEffect, opggChampionName, opggItemEffect, parseOpggStats, parseOpggText } from "./opgg";
import { recommendAugments, recommendSituationalItems } from "../engine/recommender";

const RAW = {
  augments: `class LolListAramAugments: data
class Data: augments
class Augment: id,tier,performance,popular

LolListAramAugments(Data([Augment(1058,3,80,0.2),Augment(1092,5,70,0.01),Augment(1026,4,80,0.1)]))`,
  items: `class LolGetChampionAnalysis: data
class Data: summary,boots,last_items,fourth_items,counters_meta
class Summary: average_stats
class AverageStats: play,win_rate
class CoreItems: ids,play,win,pick_rate
class CountersMeta: message

LolGetChampionAnalysis(Data(Summary(AverageStats(143530,0.49)),CoreItems([3020],30820,15246,0.9),[CoreItems([6653],4451,2235,0.82),CoreItems([2503],45,40,0.63)],[CoreItems([4645],9378,4547,0.23)],CountersMeta("a (b), \\"c\\"")))`,
};

describe("OP.GG verisi", () => {
  const data = parseOpggStats(RAW);

  it("alan sırasını başlıktan okur, küçük örnekleri atar", () => {
    expect(data.augments.get(1058)).toEqual({ tier: 3, performance: 80, popular: 0.2 });
    expect(data.items.get(6653)?.pickRate).toBe(0.82);
    expect(data.items.has(2503)).toBe(false);
    const swapped = parseOpggStats({
      ...RAW,
      augments: "class R: data\nclass Data: augments\nclass Augment: popular,id,performance,tier\n\nR(Data([Augment(0.2,1058,80,3)]))",
    });
    expect(swapped.augments.get(1058)).toEqual(data.augments.get(1058));
  });

  it("bozuk yanıtta hata verir, sonsuz döngüye girmez", () => {
    expect(() => parseOpggText("class A: b\n\nA([1,2")).toThrow();
    expect(() => parseOpggStats({ augments: "", items: "" })).toThrow();
  });

  it("dolu listede olmayanı gözde sayar, tanımadığına ve kısa listeye dokunmaz, zayıfı geri iter", () => {
    const filler = Array.from({ length: 45 }, (_, i) => [90000 + i, { tier: 4, performance: 80, popular: 0.1 }] as const);
    const full = { ...data, augments: new Map([...data.augments, ...filler]) };
    expect(opggAugmentEffect(full, 3086, "Brand").value).toBeGreaterThan(opggAugmentEffect(full, 1058, "Brand").value);
    expect(opggAugmentEffect(full, 777777, "Brand").value).toBe(0);
    expect(opggAugmentEffect(data, 3086, "Brand").value).toBe(0);
    expect(opggAugmentEffect(data, 1092, "Brand").value).toBeLessThan(-3);
    expect(opggAugmentEffect(data, 1058, "Brand").value).toBeGreaterThan(0);
    expect(opggItemEffect(data, 6653, "Brand").value).toBeGreaterThan(opggItemEffect(data, 4645, "Brand").value);
  });

  it("gerekçede kazanma oranı göstermez", () => {
    for (const reason of [opggAugmentEffect(data, 1058, "Brand").reason, opggItemEffect(data, 6653, "Brand").reason]) {
      expect(reason ?? "").not.toMatch(/\d/);
    }
  });

  it("Arena önerilerini değiştirmez, Şamata'da kullanılır", () => {
    const [arena, mayhem] = MOCK_SCENARIOS;
    expect(recommendSituationalItems(arena.snapshot, [], undefined, data)).toEqual(
      recommendSituationalItems(arena.snapshot, [])
    );
    const score = (opgg: typeof data | null) =>
      recommendAugments([1092], mayhem.snapshot, [], AUGMENT_CATALOG, undefined, opgg)[0].score;
    expect(score(data)).toBeLessThan(score(null));
  });

  it("bağlı eşyası bu şampiyonla alınmayan eklentiyi geri iter", () => {
    const { snapshot } = MOCK_SCENARIOS[1];
    const sheen = (built: number[]) =>
      recommendAugments([1996], snapshot, [], AUGMENT_CATALOG, undefined, { augments: new Map(), items: new Map(), built: new Set(built), spells: null })[0];
    const others = [3020, 6653, 4645, 3089];
    expect(sheen(others).score).toBeLessThan(sheen([...others, 3100]).score);
    expect(sheen(others).reasons.join()).toContain("öne çıkan eşyaları arasında yok");
    // Birkaç eşyalık veri kimsenin almadığını göstermez.
    expect(sheen([3020]).reasons.join()).not.toContain("arasında yok");
  });

  it("şampiyon adını OP.GG biçimine çevirir", () => {
    expect(["Dr. Mundo", "Kai'Sa", "Nunu & Willump", "Jarvan IV", "Miss Fortune"].map(opggChampionName)).toEqual([
      "DR_MUNDO", "KAISA", "NUNU_WILLUMP", "JARVAN_IV", "MISS_FORTUNE",
    ]);
  });
});
