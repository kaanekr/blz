// Data Dragon + CommunityDragon verisinden src/data/generated/*.json üretir.
// Kullanım: npm run data:update   (her LoL yamasından sonra çalıştır)
import { mkdir, writeFile } from "node:fs/promises";

const DD = "https://ddragon.leagueoflegends.com";
const CD = "https://raw.communitydragon.org/latest";
const OUT = new URL("../src/data/generated/", import.meta.url);

async function getJson(url) {
  for (let attempt = 1; ; attempt++) {
    try {
      const res = await fetch(url);
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      return await res.json();
    } catch (err) {
      if (attempt >= 3) throw new Error(`${url}: ${err.message}`);
    }
  }
}

const version = (await getJson(`${DD}/api/versions.json`))[0];
const dd = (lang, file) => getJson(`${DD}/cdn/${version}/data/${lang}/${file}.json`);
const plugin = (lang) =>
  getJson(`${CD}/plugins/rcp-be-lol-game-data/global/${lang}/v1/cherry-augments.json`);
const strings = (lang) => getJson(`${CD}/game/${lang}/data/menu/en_us/lol.stringtable.json`);

const [itemsTr, itemsEn, champs, champsTr, augTr, augEn, arenaTr, arenaEn, strTr, strEn] = await Promise.all([
  dd("tr_TR", "item"),
  dd("en_US", "item"),
  dd("en_US", "champion"),
  dd("tr_TR", "championFull"),
  plugin("tr_tr"),
  plugin("default"),
  getJson(`${CD}/cdragon/arena/tr_tr.json`),
  getJson(`${CD}/cdragon/arena/en_us.json`),
  strings("tr_tr"),
  strings("en_us"),
]);

const stripTags = (s) =>
  s
    .replace(/<br\s*\/?>/gi, " ")
    .replace(/<[^>]+>/g, "")
    .replace(/\s+/g, " ")
    .trim();

// ---------------------------------------------------------------- items
const STAT_LABELS = [
  ["Attack Damage", "ad"],
  ["Ability Power", "ap"],
  ["Attack Speed", "as"],
  ["Critical Strike Chance", "crit"],
  ["Ability Haste", "haste"],
  ["Lethality", "lethality"],
  ["Armor Penetration", "armorPen"],
  ["Magic Penetration", "magicPen"],
  ["Life Steal", "lifesteal"],
  ["Omnivamp", "omnivamp"],
  ["Heal and Shield Power", "healPower"],
  ["Magic Resist", "mr"],
  ["Armor", "armor"],
  ["Health", "hp"],
  ["Mana", "mana"],
  ["Move Speed", "ms"],
  ["Tenacity", "tenacity"],
  ["Adaptive Force", "adaptive"],
];

function parseStats(description) {
  const block = /<stats>([\s\S]*?)<\/stats>/.exec(description)?.[1] ?? "";
  const stats = {};
  for (const line of block.split(/<br\s*\/?>/i)) {
    const m = /^([\d.]+)(%?) (.+)$/.exec(stripTags(line));
    const key = m && STAT_LABELS.find(([label]) => label === m[3])?.[1];
    if (!key) continue;
    stats[key === "magicPen" && m[2] ? "magicPenPct" : key] = Number(m[1]);
  }
  return stats;
}

const baseItemId = (id) => (id >= 100000 ? id % 10000 : id);

const PASSIVE_TAGS = [
  ["anti_heal", /\bWounds\b/],
  ["anti_shield", /Shield Reaver|reduces Shields/i],
  ["on_hit", /On-Hit/i],
  ["dot", /\bburns?\b|per second for|magic damage per second/i],
  ["spell_shield", /Spell Shield/i],
  ["stasis", /\bStasis\b/i],
  ["cleanse", /Removes? all crowd control/i],
  ["lifeline", /Lifeline|Taking (magic )?damage that would reduce your Health/i],
  ["anti_burst", /damage taken is dealt to you over|Upon taking lethal damage/i],
  ["anti_tank", /(max(imum)?|current) Health (magic|physical|bonus)|of enemy's current Health|target's (Current|max(imum)?) Health|bonus damage against champions based on their bonus Health|enemy current Health/i],
  ["armor_shred", /reduces the target's Armor/i],
  ["mr_shred", /reduces? (their|the) Magic Resist|take \d+% more magic damage/i],
  ["anti_crit", /less damage from Critical Strikes/i],
  ["as_slow", /Reduce the Attack Speed of nearby/i],
  ["spellblade", /Spellblade/i],
  ["shield", /\b(grants?|gain)\b[^.]*\bShield\b/i],
  ["heal_amp", /Heals and Shields on you are increased/i],
  ["ally", /\ball(y|ies|ied)\b/i],
  ["ult_haste", /Ultimate Ability Haste/i],
];

const EXCLUSIVE_GROUPS = [
  ["spellblade", /<passive>Spellblade/i],
  ["lifeline", /<passive>Lifeline/i],
  ["manaflow", /<passive>Manaflow/i],
  ["annul", /<passive>Annul/i],
  ["immolate", /<passive>Immolate/i],
  ["hydra", /<passive>Cleave/i],
];

const MODE_BY_MAP = { 11: "classic", 12: "aram", 30: "arena" };
// Görev / çekiliş ödülleri: mağazada doğrudan alınamaz.
const NOT_BUYABLE = new Set([4403]);
const items = [];
for (const [rawId, en] of Object.entries(itemsEn.data)) {
  const id = Number(rawId);
  const prefix = Math.floor(id / 10000);
  // 77xxxx: "klasik" etkinlik eşyaları; normal mağaza havuzunda değiller.
  if (prefix === 77 || (id >= 220000 && id <= 220007)) continue;
  const modes = Object.entries(MODE_BY_MAP)
    .filter(([map]) => en.maps[map])
    .map(([, mode]) => mode);
  const tags = en.tags ?? [];
  if (!modes.length || tags.includes("Trinket") || tags.includes("Consumable")) continue;

  const text = stripTags(en.description);
  const stats = parseStats(en.description);
  // Yun Tal kritik şansını savaşta %25'e biriktirir; açıklamada %0 yazar.
  if (stats.crit === 0) stats.crit = 25;
  const baseId = baseItemId(id);
  // Terminus delmeyi pasifiyle verir; nitelik satırında görünmez.
  if (baseId === 3302) Object.assign(stats, { armorPen: 30, magicPenPct: 30 });
  const passives = PASSIVE_TAGS.filter(([, re]) => re.test(text))
    .map(([tag]) => tag)
    // Büyülü Kılıç eşyaları isabet build'i sayılmaz (Dusk and Dawn hariç).
    .filter((tag) => !(tag === "on_hit" && /Spellblade/i.test(text) && baseId !== 2510))
    // Voltaic gibi tek vuruşluk oranlar tank eritmez.
    .filter((tag) => !(tag === "anti_tank" && stats.lethality));
  const groups = EXCLUSIVE_GROUPS.filter(([, re]) => re.test(en.description)).map(([g]) => g);
  if (stats.armorPen || passives.includes("armor_shred") || baseId === 3302) groups.push("armor_pen");
  if (stats.magicPenPct || [3302, 4010, 8010].includes(baseId)) groups.push("magic_pen");

  const prismatic = prefix === 44;
  const boots = tags.includes("Boots");
  const cost = en.gold.total;
  const buyable = en.gold.purchasable && !NOT_BUYABLE.has(baseId) && cost < 6000 && !en.requiredChampion;
  items.push({
    id,
    baseId,
    nameTr: stripTags(itemsTr.data[rawId]?.name ?? en.name),
    nameEn: stripTags(en.name),
    descTr: stripTags(itemsTr.data[rawId]?.description ?? "").slice(0, 600),
    cost,
    kind: !buyable
      ? "other"
      : boots
        ? cost >= 500 && !(en.from ?? []).some((f) => itemsEn.data[f]?.tags?.includes("Boots") && f !== "1001") && id !== 1001
          ? "boots"
          : "other"
        : prismatic
          ? "prismatic"
          : cost >= 2000 && !en.into?.length
            ? "legendary"
            : "component",
    modes,
    from: (en.from ?? []).map(Number),
    stats,
    passives,
    groups: [...new Set(groups)],
  });
}

// ------------------------------------------------------------ champions
const champions = Object.values(champs.data).map((c) => ({
  id: Number(c.key),
  key: c.id.toLowerCase(),
  name: c.name,
  tags: c.tags,
  attack: c.info.attack,
  magic: c.info.magic,
  range: c.stats.attackrange,
  usesMana: c.partype === "Mana",
}));

// AI koç için yetenek metinleri ve Riot'un "karşısında / birlikte" ipuçları.
const abilities = Object.values(champsTr.data).map((c) => ({
  key: c.id.toLowerCase(),
  spells: [
    `Pasif ${c.passive.name}: ${stripTags(c.passive.description)}`,
    ...c.spells.map((s, i) => `${"QWER"[i]} ${s.name} (${s.cooldownBurn} sn): ${stripTags(s.description)}`),
  ],
  against: c.enemytips.map(stripTags),
  playing: c.allytips.map(stripTags),
}));

// ------------------------------------------------------------- augments
const lowerKeys = (o) => Object.fromEntries(Object.entries(o.entries).map(([k, v]) => [k.toLowerCase(), v]));
const tableTr = lowerKeys(strTr);
const tableEn = lowerKeys(strEn);
const byId = (list) => new Map(list.map((a) => [a.id, a]));
const arenaTrById = byId(arenaTr.augments);
const arenaEnById = byId(arenaEn.augments);
const augTrById = byId(augTr);

function render(raw, table, dataValues = {}, onHit) {
  let text = raw;
  for (let i = 0; i < 3; i++) {
    text = text.replace(/\{\{\s*([^}]+?)\s*\}\}/g, (_, key) =>
      /onhit/i.test(key) ? onHit : (table[key.toLowerCase()] ?? "")
    );
  }
  return stripTags(
    text.replace(/%i:[^%]+%/g, "").replace(/@([^@]+)@/g, (_, expr) => {
      const m = /^(\w+)(?:\*([\d.]+))?$/.exec(expr);
      const value = m && dataValues[m[1]]?.[1];
      if (typeof value !== "number") return "X";
      return String(Math.round(value * Number(m[2] ?? 1) * 100) / 100);
    })
  );
}

function tableText(apiName, table) {
  const full = apiName.toLowerCase();
  const short = full.replace(/^aram_/, "").replace(/_active$/, "");
  for (const name of new Set([full, short])) {
    for (const prefix of ["kiwi_", "kiwi_augment_", "cherry_", "cherry_augment_", "augment_", ""]) {
      for (const suffix of ["_summary", "_description", "_desc", "_tooltip"]) {
        const hit = table[prefix + name + suffix];
        if (hit) return hit;
      }
    }
  }
  return "";
}

const TIERS = { ksilver: "Silver", kgold: "Gold", kprismatic: "Prismatic" };
const augments = [];
for (const a of augEn) {
  const tier = TIERS[a.rarity?.toLowerCase()];
  const nameEn = (a.nameTRA ?? "").trim();
  if (!tier || !nameEn || a.augmentNameId === "NullAugment") continue;
  const arena = arenaEnById.get(a.id);
  const values = arena?.dataValues;
  const rawEn = arena?.desc || tableText(a.augmentNameId, tableEn);
  const rawTr = arenaTrById.get(a.id)?.desc || tableText(a.augmentNameId, tableTr);
  augments.push({
    id: a.id,
    apiName: a.augmentNameId,
    nameTr: (augTrById.get(a.id)?.nameTRA ?? nameEn).trim(),
    nameEn,
    descTr: render(rawTr, tableTr, values, "İsabet Halinde"),
    descEn: render(rawEn, tableEn, values, "On-Hit"),
    tier,
    mode: a.id < 1000 ? "arena" : "aram",
    category: (a.augmentDisplayTags ?? []).map((t) => t.replace(/^k/, "")),
  });
}
// ARAM_ sürümlerinin açıklaması çoğu zaman yalnızca Arena kaydında bulunur.
const described = new Map(augments.filter((a) => a.descEn).map((a) => [a.nameEn.toLowerCase(), a]));
for (const a of augments) {
  const twin = !a.descEn && described.get(a.nameEn.toLowerCase());
  if (twin) Object.assign(a, { descEn: twin.descEn, descTr: twin.descTr });
}

await mkdir(OUT, { recursive: true });
const save = (name, rows) =>
  writeFile(
    new URL(name, OUT),
    `{"version":${JSON.stringify(version)},"rows":[\n${rows.map((r) => JSON.stringify(r)).join(",\n")}\n]}\n`
  );
await save("items.json", items);
await save("champions.json", champions);
await save("augments.json", augments);
await save("abilities.json", abilities);

const count = (kind) => items.filter((i) => i.kind === kind).length;
console.log(`Yama ${version}: ${champions.length} şampiyon, ${items.length} eşya ` +
  `(${count("legendary")} efsanevi, ${count("prismatic")} prizmatik, ${count("boots")} çizme), ${augments.length} eklenti`);
const missing = augments.filter((a) => !a.descEn);
console.log(`Açıklaması bulunamayan eklenti: ${missing.length}`, missing.map((a) => a.apiName).join(", "));
