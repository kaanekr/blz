// Bütün şampiyonların OP.GG Şamata eklenti verisini indirir (yaklaşık 40 sn).
// 1) src/data/generated/augment-seen.json: OP.GG'nin tanıdığı eklentiler
// 2) node_modules/.cache/blz-opgg.json: toplu denetimin girdisi
// Kullanım: npm run audit
import { mkdir, readFile, writeFile } from "node:fs/promises";

const { rows } = JSON.parse(await readFile(new URL("../src/data/generated/champions.json", import.meta.url), "utf8"));
const ids = rows.map((r) => (Array.isArray(r) ? r.find((v) => typeof v === "number") : r.id));
const result = {};
const failed = [];

async function load(id) {
  const body = {
    jsonrpc: "2.0",
    id: 1,
    method: "tools/call",
    params: {
      name: "lol_list_aram_augments",
      arguments: { champion_id: id, lang: "en_US", desired_output_fields: ["data.augments[].{id,performance,popular,tier}"] },
    },
  };
  for (let attempt = 1; attempt <= 2; attempt++) {
    try {
      const res = await fetch("https://mcp-api.op.gg/mcp", {
        method: "POST",
        headers: { "Content-Type": "application/json", Accept: "application/json, text/event-stream" },
        body: JSON.stringify(body),
        signal: AbortSignal.timeout(15_000),
      });
      const raw = await res.text();
      const text = JSON.parse(raw.slice(raw.indexOf("{"))).result.content[0].text;
      if (!text.includes("class ")) throw new Error("beklenmeyen yanıt");
      result[id] = text;
      return;
    } catch {
      if (attempt === 2) failed.push(id);
    }
  }
}

const queue = [...ids];
// Sunucuyu yormamak için aynı anda en çok 4 istek.
await Promise.all(Array.from({ length: 4 }, async () => { while (queue.length) await load(queue.shift()); }));
// Yarım veriyle iyi bir listenin üstüne yazılmasın.
if (failed.length > ids.length * 0.1) throw new Error(`${failed.length} şampiyon indirilemedi; dosyalar değiştirilmedi.`);
const cache = new URL("../node_modules/.cache/", import.meta.url);
await mkdir(cache, { recursive: true });
await writeFile(new URL("blz-opgg.json", cache), JSON.stringify(result));
const seen = [...new Set(Object.values(result).flatMap((text) => [...text.matchAll(/Augment\((\d+),/g)].map((m) => Number(m[1]))))];
await writeFile(new URL("../src/data/generated/augment-seen.json", import.meta.url), JSON.stringify(seen.sort((a, b) => a - b)));
console.log(`${Object.keys(result).length} şampiyon indirildi, ${failed.length} başarısız`);
