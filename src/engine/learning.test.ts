import { describe, expect, it } from "vitest";
import { AUGMENT_CATALOG, catalogForMode } from "../data/augmentCatalog";
import { lookupChampion } from "../data/championProfiles";
import { findItem } from "../data/itemCatalog";
import { parsePlayerInput } from "../services/training";
import { MatchRecord, learnedAugmentEffect, trainModel } from "./learning";
import { recommendAugments } from "./recommender";
import { advance, buyItem, dealCards, goldPerSecond, removeItem, startSimulation, whyNotBuy } from "./simulation";

const catalog = catalogForMode(AUGMENT_CATALOG, "aram_mayhem");
const silver = catalog.filter((a) => a.tier === "Silver" && (a.kind ?? "augment") === "augment");
const [liked, ignored] = silver.map((a) => a.id);
const twitch = lookupChampion("Twitch");
const match = (id: number, augment: number, result: number, by?: string, patch = "16.24"): MatchRecord => ({
  id,
  at: id,
  patch,
  mode: "aram_mayhem",
  rows: [{ champion: twitch.id, result, augments: [augment], items: [], by }],
});
const many = (n: number, make: (i: number) => MatchRecord) => Array.from({ length: n }, (_, i) => make(i));
const value = (matches: MatchRecord[], id: number, tracked = ["dost"]) =>
  learnedAugmentEffect(trainModel(matches, new Set(tracked)), "aram_mayhem", twitch, id).value;

describe("maçlardan öğrenme", () => {
  it("sık seçileni öne alır, arkadaşın seçimini daha ağır sayar", () => {
    const friend = many(6, (i) => match(i, liked, i % 2, "dost"));
    expect(value(friend, liked)).toBeGreaterThan(value(friend, ignored));
    expect(value(friend, liked)).toBeGreaterThan(value(friend, liked, []));
  });

  it("aynı sıklıkta kazandıranı kaybettirene tercih eder", () => {
    const mixed = [...many(15, (i) => match(i, liked, 1)), ...many(15, (i) => match(50 + i, ignored, 0))];
    expect(value(mixed, liked)).toBeGreaterThan(value(mixed, ignored) + 2);
  });

  it("eski yamanın sözü azalır, tek maç puanı devirmez, veri yoksa etkisizdir", () => {
    const now = match(99, ignored, 1);
    const recent = many(6, (i) => match(i, liked, 1));
    const old = many(6, (i) => match(i, liked, 1, undefined, "16.21"));
    expect(value([...old, now], liked)).toBeLessThan(value([...recent, now], liked));
    expect(value([...many(6, (i) => match(i, liked, 1, undefined, "15.20")), now], liked)).toBeLessThanOrEqual(0);
    expect(Math.abs(value([match(1, liked, 1)], liked))).toBeLessThan(3);
    expect(learnedAugmentEffect(null, "aram_mayhem", twitch, liked).value).toBe(0);
    expect(learnedAugmentEffect(trainModel(recent, new Set()), "arena", twitch, liked).value).toBe(0);
  });

  it("öğrenilen değer kart puanına yansır", () => {
    const base = startSimulation("aram_mayhem", "Twitch", ["Zed"]);
    const learned = trainModel(many(20, (i) => match(i, liked, 1, "dost")), new Set(["dost"]));
    const score = (s: typeof base) => recommendAugments([liked], s, [], catalog)[0].score;
    expect(score({ ...base, learned })).toBeGreaterThan(score(base));
  });

  it("Ad#TAG ve OP.GG adresini okur", () => {
    expect(parsePlayerInput("Oyuncu Bir#TR1")).toEqual({ gameName: "Oyuncu Bir", tagLine: "TR1" });
    expect(parsePlayerInput("https://op.gg/lol/summoners/tr/Oyuncu%20Bir-X-TR1?a=1")).toEqual({ gameName: "Oyuncu Bir-X", tagLine: "TR1" });
    for (const bad of ["", "Oyuncu", "#TR1", "https://op.gg/lol/summoners/tr/%E0%A4%A-TR1"]) expect(parsePlayerInput(bad)).toBeNull();
  });
});

describe("simülasyon", () => {
  const start = () => startSimulation("aram_mayhem", "Twitch", ["Zed", "Malphite"]);
  it("satın alır, engelleri söyler, geri alınca altını iade eder", () => {
    const edge = findItem(3031)!;
    expect(whyNotBuy(start(), edge)).toContain("eksik");
    const rich = advance(start(), 600);
    const bought = buyItem(rich, edge);
    expect(bought.currentGold).toBe(rich.currentGold - edge.cost);
    expect(whyNotBuy(bought, edge)).toContain("zaten");
    expect(removeItem(bought, edge.id).currentGold).toBe(rich.currentGold);
  });

  it("süre ilerledikçe rakipler parası kadar eşya alır", () => {
    let s = start();
    for (let i = 0; i < 8; i++) s = advance(s, 120);
    for (const enemy of s.players.filter((p) => !p.isActivePlayer)) {
      expect(enemy.items.length).toBeGreaterThan(1);
      expect(enemy.items.length).toBeLessThanOrEqual(6);
      expect(enemy.items.reduce((sum, i) => sum + i.price, 0)).toBeLessThanOrEqual(1400 + s.gameTime * goldPerSecond("aram_mayhem"));
    }
    expect(s.players[0].items).toEqual([]);
  });

  it("aynı kademeden üç farklı, alınmamış kart dağıtır", () => {
    const cards = dealCards(catalog, [liked]).map((id) => catalog.find((a) => a.id === id)!);
    expect(new Set(cards.map((c) => c.id)).size).toBe(3);
    expect(new Set(cards.map((c) => c.tier)).size).toBe(1);
    expect(cards.map((c) => c.id)).not.toContain(liked);
  });
});
