import { describe, expect, it } from "vitest";
import { lookupChampion } from "../data/championProfiles";
import { OpggData } from "../data/opgg";
import { recommendSpells } from "./spells";

const data = (ids: number[], pickRate: number, play: number): OpggData => ({
  augments: new Map(),
  items: new Map(),
  built: new Set(),
  spells: { ids, pickRate, play },
});
const ids = (name: string, opgg: OpggData | null = null, mode: "aram" | "aram_mayhem" | "arena" = "aram_mayhem") =>
  recommendSpells(lookupChampion(name), mode, opgg)?.map((s) => s.id);

describe("sihirdar büyüleri", () => {
  it("yakın dövüşçüye kartopu, nişancıya kartopu dışında bir şey verir", () => {
    for (const name of ["Ambessa", "Malphite", "Zed"]) expect(ids(name)).toEqual([4, 32]);
    for (const name of ["Jinx", "Lux", "Soraka"]) expect(ids(name)).not.toContain(32);
  });

  it("OP.GG'nin yaygın çiftini kurallara tercih eder, birkaç maçlık veriye kanmaz", () => {
    expect(ids("Soraka", data([4, 13], 0.42, 113))).toEqual([4, 13]);
    expect(ids("Brand", data([4, 32], 0.49, 317))).toEqual([4, 32]);
    expect(ids("Malphite", data([4, 1], 1, 2))).toEqual([4, 32]);
  });

  it("moda ya da şampiyona uymayan büyüyü önermez", () => {
    expect(ids("Soraka", data([4, 3], 0.9, 900))).not.toContain(3);
    expect(ids("Soraka", data([4, 3], 0.9, 900), "aram")).toContain(3);
    expect(ids("Ambessa")).not.toContain(13);
    expect(recommendSpells(lookupChampion("Ambessa"), "arena", null)).toBeNull();
  });
});
