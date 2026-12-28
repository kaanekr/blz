import { readFileSync } from "node:fs";
import { expect, it } from "vitest";
import { AUGMENT_CATALOG, augmentProfile, catalogForMode } from "../src/data/augmentCatalog";
import { CHAMPIONS } from "../src/data/championProfiles";
import { parseOpggText } from "../src/data/opgg";
import { recommendAugments } from "../src/engine/recommender";
import { startSimulation } from "../src/engine/simulation";

/**
 * Toplu denetim: motorun "çalıştıramaz" dediği şampiyonlarda eklenti gerçekten geride mi?
 * npm run audit   (OP.GG'den güncel veriyi indirir; her yamadan sonra çalıştır)
 */
const file = "node_modules/.cache/blz-opgg.json";
it.skipIf(import.meta.env.MODE !== "audit")("denetim: motorun elediği eklentiler gerçek veride de kötü olmalı", () => {
  const raw = JSON.parse(readFileSync(file, "utf8")) as Record<string, string>;
  const catalog = catalogForMode(AUGMENT_CATALOG, "aram_mayhem").filter((a) => a.kind === "augment");
  type Row = { id: number; tier: number };
  const tiers = new Map(
    Object.entries(raw).map(([id, text]) => {
      const rows = (parseOpggText(text) as unknown as { data: { augments: Row[] } }).data.augments;
      return [Number(id), new Map(rows.map((r) => [r.id, r.tier]))];
    })
  );
  const listed = new Set([...tiers.values()].flatMap((t) => [...t.keys()]));
  // Listede olmayan = en iyi iki kademe ya da verisiz; hiçbir şampiyonda görünmeyen eklenti denetlenemez.
  const stats = new Map<number, { blocked: number[]; free: number[] }>();
  for (const champ of CHAMPIONS) {
    const mine = tiers.get(champ.id);
    if (!mine || mine.size === 0) continue;
    const snapshot = startSimulation("aram_mayhem", champ.name, ["Zed", "Lux", "Malphite"]);
    for (const r of recommendAugments(catalog.map((a) => a.id), snapshot, [], catalog)) {
      if (!listed.has(r.augment.id)) continue;
      const s = stats.get(r.augment.id) ?? { blocked: [], free: [] };
      (r.reasons.some((x) => x.includes("çalıştıramaz")) ? s.blocked : s.free).push(mine.get(r.augment.id) ?? 0);
      stats.set(r.augment.id, s);
    }
  }
  // 3-4. kademede listelenen kart o şampiyonda oynanıyor demektir; elenmesi kural hatasıdır.
  const suspects = catalog.flatMap((a) => {
    const blocked = stats.get(a.id)?.blocked ?? [];
    const played = blocked.filter((t) => t === 3 || t === 4).length;
    return blocked.length >= 5 && played / blocked.length > 0.2
      ? [`${a.nameEn} (${a.id}): elenen ${blocked.length} şampiyonun ${played} tanesinde oynanıyor, şart: ${augmentProfile(a).needs.join("+")}`]
      : [];
  });
  const total = [...stats.values()].reduce((n, s) => n + s.blocked.length, 0);
  console.log(`# ${stats.size} eklenti, ${tiers.size} şampiyon; ${total} eleme denetlendi, ${suspects.length} şüpheli kural`);
  expect(suspects).toEqual([]);
}, 60_000);
