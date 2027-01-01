import championData from "./generated/champions.json";

export type DamageClass = "AD" | "AP" | "Hybrid" | "Tank";
export type ChampRole =
  | "marksman"
  | "mage"
  | "assassin"
  | "bruiser"
  | "tank"
  | "enchanter"
  | "skirmisher";

export interface ChampionMeta {
  id: number;
  key: string;
  name: string;
  damage: DamageClass;
  /** Rakipken verdiği hasarın türü (tanklar için de gerçek hasar türü). */
  deals: "AD" | "AP" | "Mixed";
  role: ChampRole;
  traits: string[];
  ranged: boolean;
  attackRange?: number;
  usesMana: boolean;
  /** Elle doğrulanmış profil mi, yoksa Riot etiketlerinden çıkarım mı? */
  curated: boolean;
}

const ROLE_CODES: Record<string, ChampRole> = {
  mm: "marksman",
  mg: "mage",
  as: "assassin",
  br: "bruiser",
  tk: "tank",
  en: "enchanter",
  sk: "skirmisher",
};

const TRAIT_CODES: Record<string, string> = {
  b: "burst",
  d: "dash",
  c: "hard_cc",
  h: "healing",
  s: "shielding",
  A: "ally_support",
  H: "hp_stacker",
  k: "crit",
  o: "on_hit",
  a: "attack_speed",
  p: "poke",
  t: "dot",
  T: "anti_tank",
  q: "ability_haste",
  m: "mana_hungry",
  i: "stealth",
  u: "summons",
  S: "spellblade",
  n: "stacking",
};

// anahtar:hasar:rol:özellikler — hasar AD | AP | HY (karma) | TA / TP (tank, fiziksel / büyü hasarı)
const PROFILE_TABLE = `
aatrox:AD:br:hqcHd ahri:AP:mg:bdcqh akali:AP:as:bdi akshan:AD:mm:kodia alistar:TP:tk:chHAd ambessa:AD:br:dqcsh
amumu:TP:tk:cHTtd anivia:AP:mg:cbtm annie:AP:mg:bcsu aphelios:AD:mm:kahc ashe:AD:mm:kapc aurelionsol:AP:mg:tTpnd
aurora:AP:mg:bdcq azir:AP:mg:aoudcs bard:AP:en:chAnp belveth:AD:sk:oadncT blitzcrank:TP:tk:cs brand:AP:mg:tTbqc
braum:TP:tk:csAH briar:AD:br:hacd caitlyn:AD:mm:kpbc camille:AD:sk:dSscTh cassiopeia:AP:mg:tTcqh chogath:TP:tk:HcnTh
corki:AD:mm:Spdb darius:AD:br:htHc diana:AP:as:bdscoa draven:AD:mm:kbhn drmundo:TA:tk:hHT ekko:AP:as:bdchs
elise:AP:as:bcdTh evelynn:AP:as:bicTd ezreal:AD:mm:pSdqo fiddlesticks:AP:mg:chtb fiora:AD:sk:dhTS fizz:AP:as:bdoc
galio:AP:tk:csdH gangplank:AD:sk:kbShq garen:AD:br:Hkbs gnar:AD:br:cTodaH gragas:AP:tk:cbhd graves:AD:mm:kbd
gwen:AP:sk:oaTdhq hecarim:AD:br:hdcSq heimerdinger:AP:mg:upcq hwei:AP:mg:pbtcqs illaoi:AD:br:hHu irelia:AD:sk:oahdcS
ivern:AP:en:sAcu janna:AP:en:sAhc jarvaniv:AD:br:cdsb jax:HY:sk:oadcS jayce:AD:as:pbqd jhin:AD:mm:kbpc
jinx:AD:mm:kapc kaisa:HY:mm:oabdp kalista:AD:mm:oadT karma:AP:en:sApqc karthus:AP:mg:tpqm kassadin:AP:as:bdms
katarina:HY:as:bdoh kayle:HY:mm:oaThA kayn:AD:as:bdqch kennen:AP:mg:bcdo khazix:AD:as:bdi kindred:AD:mm:oadnT
kled:AD:br:dcHT kogmaw:HY:mm:oaTp ksante:TA:tk:cdHsT leblanc:AP:as:bdc leesin:AD:br:dbshc leona:TP:tk:cHd
lillia:AP:br:tTchq lissandra:AP:mg:bcdh locke:AD:as:bd lucian:AD:mm:kdbS lulu:AP:en:sAca lux:AP:mg:bpscA
malphite:TP:tk:csbd malzahar:AP:mg:tcuT maokai:TP:tk:chHTd masteryi:AD:sk:oadh mel:AP:mg:pbcqs milio:AP:en:sAhc
missfortune:AD:mm:kbp monkeyking:AD:br:dcikb mordekaiser:AP:br:sHtTh morgana:AP:en:csthA naafiri:AD:as:bdu nami:AP:en:hAcp
nasus:AD:br:hnSHq nautilus:TP:tk:csHd neeko:AP:mg:bci nidalee:AP:as:pbdhA nilah:AD:sk:kdhac nocturne:AD:as:bdaco
nunu:TP:tk:chHnd olaf:AD:br:haTq orianna:AP:mg:bscqA ornn:TP:tk:cHTds pantheon:AD:as:bcd poppy:TA:tk:cdsT
pyke:AD:as:bdcih qiyana:AD:as:bdci quinn:AD:mm:kbda rakan:AP:en:cdAhs rammus:TP:tk:cH reksai:AD:br:dcbhT
rell:TP:tk:cdsH renata:AP:en:sAcp renekton:AD:br:hcdb rengar:AD:as:bdikhc riven:AD:br:dbcqs rumble:AP:br:tTcs
ryze:AP:mg:mqcsT samira:AD:mm:kdhb sejuani:TP:tk:cdHT senna:AD:mm:khAsnpc seraphine:AP:en:sAhcp sett:AD:br:sHcT
shaco:HY:as:biduc shen:TP:tk:sAcdH shyvana:HY:br:odtTa singed:AP:br:tcHm sion:TA:tk:csHTn sivir:AD:mm:kaqs
skarner:TA:tk:csHT smolder:AD:mm:nktTSd sona:AP:en:hAscp soraka:AP:en:hAcp swain:AP:mg:htHcn sylas:AP:sk:hbdcqs
syndra:AP:mg:bcqn tahmkench:TP:tk:shcHTd taliyah:AP:mg:pbcq talon:AD:as:bdi taric:TP:en:hAscH teemo:AP:mg:otaipu
thresh:TP:tk:csAnd tristana:AD:mm:kadb trundle:AD:br:hTcaS tryndamere:AD:sk:kahd twistedfate:AP:mg:bcoSa twitch:AD:mm:oakiT
udyr:HY:br:hscoTH urgot:AD:br:oTsctd varus:AD:mm:oaTpc vayne:AD:mm:oadTci veigar:AP:mg:bcnq velkoz:AP:mg:pTcbt
vex:AP:mg:bdcs vi:AD:br:csdTb viego:AD:sk:okahdci viktor:AP:mg:bpscq vladimir:AP:mg:hbHqd volibear:HY:br:hscoTaHd
warwick:HY:br:hocaTd xayah:AD:mm:kabc xerath:AP:mg:pbcm xinzhao:AD:br:dhcao yasuo:AD:sk:kadsc yone:AD:sk:kadscT
yorick:AD:br:uhHS yunara:AD:mm:kaod yuumi:AP:en:hAs zaahen:AD:br:hdcqH zac:TP:tk:hcHdT zed:AD:as:bdqu
zeri:AD:mm:kaods ziggs:AP:mg:pbdc zilean:AP:en:cAqp zoe:AP:mg:pbcd zyra:AP:mg:tpcu
`;

function parseDamage(code: string): Pick<ChampionMeta, "damage" | "deals"> {
  if (code === "TA") return { damage: "Tank", deals: "AD" };
  if (code === "TP") return { damage: "Tank", deals: "AP" };
  if (code === "HY") return { damage: "Hybrid", deals: "Mixed" };
  return { damage: code as "AD" | "AP", deals: code as "AD" | "AP" };
}

type RawChampion = (typeof championData.rows)[number];

/** Tabloda olmayan (yeni çıkmış) şampiyon için Riot etiketlerinden temel profil. */
function inferFromRiotTags(raw: RawChampion): Pick<ChampionMeta, "damage" | "deals" | "role" | "traits"> {
  const [primary] = raw.tags;
  const magic = raw.magic > raw.attack;
  const role: ChampRole =
    primary === "Marksman"
      ? "marksman"
      : primary === "Mage"
        ? "mage"
        : primary === "Assassin"
          ? "assassin"
          : primary === "Tank"
            ? "tank"
            : primary === "Support"
              ? "enchanter"
              : "bruiser";
  const deals = role === "mage" || role === "enchanter" || magic ? "AP" : "AD";
  return { damage: role === "tank" ? "Tank" : deals, deals, role, traits: role === "assassin" ? ["burst"] : [] };
}

export function normalizeKey(name: string): string {
  return name
    .replace(/^game_character_displayname_/i, "")
    .toLowerCase()
    .replace(/[^a-z0-9]/g, "");
}

const PROFILES = new Map(
  PROFILE_TABLE.trim()
    .split(/\s+/)
    .map((row) => {
      const [key, damage, role, traits] = row.split(":");
      return [
        key,
        {
          ...parseDamage(damage),
          role: ROLE_CODES[role],
          traits: [...traits].map((code) => TRAIT_CODES[code]),
        },
      ] as const;
    })
);

export const CHAMPIONS: ChampionMeta[] = championData.rows.map((raw) => {
  const profile = PROFILES.get(raw.key);
  return {
    id: raw.id,
    key: raw.key,
    name: raw.name,
    ranged: raw.range >= 300,
    attackRange: raw.range,
    usesMana: raw.usesMana,
    curated: Boolean(profile),
    ...(profile ?? inferFromRiotTags(raw)),
  };
});

const BY_KEY = new Map<string, ChampionMeta>();
for (const champ of CHAMPIONS) {
  BY_KEY.set(champ.key, champ);
  BY_KEY.set(normalizeKey(champ.name), champ);
}

/** Oyun dili Türkçe olabileceği için ham (rawChampionName) ad önce denenir. */
export function lookupChampion(...names: (string | undefined)[]): ChampionMeta {
  for (const name of names) {
    const hit = name && BY_KEY.get(normalizeKey(name));
    if (hit) return hit;
  }
  return {
    id: 0,
    key: "unknown",
    name: names.find(Boolean) || "Bilinmeyen",
    damage: "Hybrid",
    deals: "Mixed",
    role: "skirmisher",
    traits: [],
    ranged: false,
    usesMana: true,
    curated: false,
  };
}
