import { describe, expect, it } from "vitest";
import { AUGMENT_CATALOG, catalogForMode } from "../data/augmentCatalog";
import { findItem } from "../data/itemCatalog";
import { CHAMPIONS } from "../data/championProfiles";
import { observedBuild, playerItems } from "./threats";
import { alternativeItems, createItemContext, optionalBuys, scoreItem } from "./items";
import { MOCK_SCENARIOS } from "../data/mockScenarios";
import { AugmentCatalogEntry, BuildStyle, GameMode, LiveGameSnapshot, LivePlayer } from "../types/game";
import {
  analyzeEnemyThreats,
  buildCoachRequest,
  buildProfile,
  parseCoachReply,
  recommendAugments,
  recommendSituationalItems,
} from "./recommender";

type Enemy = [champion: string, ...items: number[]];

const TANKS: Enemy[] = [["Dr. Mundo", 3084, 3065], ["Ornn", 3075, 3068], ["Soraka", 6617], ["Malphite", 3143]];
const AP_BURST: Enemy[] = [["Lux", 6655], ["Syndra", 6655, 3089], ["LeBlanc", 4645]];
const AD_BURST: Enemy[] = [["Zed", 6698], ["Jinx", 3031, 3085], ["Kha'Zix", 6697]];

describe("Şamata AP eşya sırası", () => {
  const fragile: Enemy[] = [["Ashe"], ["Jinx"], ["Lux"], ["Syndra"], ["Ezreal"]];
  const mixed: Enemy[] = [["Ashe"], ["Jinx"], ["Lux"], ["Ornn"], ["Shen"]];
  const ids = (owned: number[], mana = false, enemies = fragile, champ = "Lux") =>
    recommendSituationalItems(game(champ, owned, enemies), mana ? [augment("No Mana, No Problem")] : []).map(i => i.itemId);
  it("beş kırılgana karşı Yıldırım ve Luden'i öne alır", () => {
    expect(ids([]).slice(0, 3)).toEqual(expect.arrayContaining([4646, 6655]));
    expect(ids([6655])[0]).toBe(4646);
    expect(ids([], false, TANKS).slice(0, 2)).not.toContain(4646);
  });
  it("mana ihtiyacına göre seçim yapar, karma rakibe ikiliyi dayatmaz", () => {
    expect(ids([], false, mixed, "Xerath")[0]).toBe(6655);
    expect(ids([6655], false, mixed).slice(0, 3)).not.toContain(4646);
    expect(ids([], false, fragile, "Akali")[0]).toBe(4646);
  });
  it("mana dönüşümü çekirdek eşyayı ve ulti ihtiyacını geçmez", () => {
    expect(ids([], true, fragile, "Brand")[0]).toBe(6653);
    expect(ids([], true, mixed, "Ahri")[0]).toBe(3118);
    expect(ids([], true, mixed, "Karthus").slice(0, 2)).toContain(3118);
    expect(ids([], true, mixed, "Xerath")[0]).toBe(6655);
    expect(ids([3040], true)).not.toContain(3003);
  });
  it("can ve büyü direncine karşı mana eşyalarını geri plana alır", () => {
    const tanks: Enemy[] = [["Ornn", 3065, 3084], ["Shen", 3065], ["Sion", 3065, 3084], ["Lux"], ["Jinx"]];
    expect(ids([6655], true, tanks).slice(0, 2)).toEqual(expect.arrayContaining([6653, 3135]));
  });
});

function player(champion: string, items: number[], active: boolean): LivePlayer {
  return {
    riotId: `${champion}#TR1`,
    championName: champion,
    rawChampionName: "",
    team: active ? "ORDER" : "CHAOS",
    isActivePlayer: active,
    level: 12,
    kills: 4,
    deaths: 4,
    assists: 4,
    creepScore: 0,
    items: items.map((itemId) => ({ itemId, displayName: "", count: 1, price: 0 })),
  };
}

function game(champion: string, items: number[], enemies: Enemy[], mode: GameMode = "aram_mayhem"): LiveGameSnapshot {
  return {
    connected: true,
    gameMode: mode,
    rawGameMode: "",
    gameTime: 600,
    currentGold: 3000,
    activeChampion: champion,
    activeTeam: "ORDER",
    error: null,
    players: [player(champion, items, true), ...enemies.map(([name, ...owned]) => player(name, owned, false))],
  };
}

function augment(nameEn: string, mode: "arena" | "aram" = "aram"): AugmentCatalogEntry {
  const found = AUGMENT_CATALOG.find((a) => a.nameEn === nameEn && a.mode === mode);
  if (!found) throw new Error(`Katalogda yok: ${nameEn}`);
  return found;
}

const itemNames = (snap: LiveGameSnapshot, picked: AugmentCatalogEntry[] = []) =>
  recommendSituationalItems(snap, picked).map((i) => i.nameEn);

it("Şamata'da yoğun kontrol arındırma eşyalarını önerilere taşımaz",()=>{
  for (const champ of ["Sett","Jinx","Soraka"]) {
    const s=game(champ,[],[["Leona"],["Morgana"],["Lux"],["Nautilus"],["Ashe"]]);
    const t=analyzeEnemyThreats(s);
    const path=recommendSituationalItems(s,[],t);
    const alternatives=alternativeItems(s,[],t,path,null,200);
    const {options}=optionalBuys(s,[],t,path);
    expect(t.scores.hardCc).toBeGreaterThan(45);
    expect(path.length).toBe(6);
    for (const item of [...path,...alternatives,...options])
      expect(findItem(item.itemId)!.passives).not.toContain("cleanse");
    expect(options.some(o=>o.purpose==="Kontrole karşı")).toBe(false);
  }
});

describe("Şamata Çelikyürek", () => {
  const front: Enemy[] = [["Ornn"], ["Shen"], ["Garen"], ["Lux"], ["Jinx"]];
  const far: Enemy[] = [["Lux"], ["Jinx"], ["Xerath"], ["Caitlyn"], ["Ziggs"]];
  const scenario = (champion: string, enemies = front, owned: number[] = [], minutes = 6) =>
    ({...game(champion, owned, enemies), gameTime: minutes * 60});
  const score = (snap: LiveGameSnapshot) => scoreItem(findItem(3084)!, createItemContext(snap,[])).score;
  it("Sett Full W için can vermeyen AD eşyalarını tüm önerilerden çıkarır",()=>{
    for (const buildStyle of ["auto","full_w"] as const) {
      for (const owned of [[],[3084],[3084,2501]]) {
        const s={...scenario("Sett",front,owned),buildStyle};
        const t=analyzeEnemyThreats(s);
        const path=recommendSituationalItems(s,[],t);
        expect(buildProfile(s,[],t).fullW).toBe(true);
        expect(path.map(i=>i.itemId)).toContain(3748);
        const all=[...path,...alternativeItems(s,[],t,path,null,200),...optionalBuys(s,[],t,path).options];
        expect(all.map(i=>i.itemId)).not.toContain(6333);
      }
    }
    const s={...scenario("Sett"),buildStyle:"bruiser" as const};
    expect(buildProfile(s,[],analyzeEnemyThreats(s)).fullW).toBe(false);
  });
  it("aynı rakibin tank ve AP dizilimlerini ayırır",()=>{
    const lobby=(gear:number)=>scenario("Sett",[["Bard"],["Quinn"],["Brand"],["Malphite",gear],["Jhin"]],[],5);
    expect(itemNames(lobby(3075))[0]).toBe("Heartsteel");
    expect(itemNames(lobby(6655))).not.toContain("Heartsteel");
    expect(itemNames(lobby(3075)).slice(0,3)).toContain("Overlord's Bloodmail");
  });
  it("biriken canı uygun hasar türüne dönüştürür",()=>{
    for (const [champ,id] of [["Sett",2501],["Mordekaiser",4633]] as const) {
      const evaluate=(owned:number[])=>scoreItem(findItem(id)!,createItemContext(scenario(champ,front,owned),[]));
      expect(evaluate([3084]).score).toBeGreaterThan(evaluate([]).score);
      expect(evaluate([3084]).reasons.join()).toContain("can dönüşümü");
      expect(evaluate([]).reasons.join()).not.toContain("can dönüşümü");
    }
  });
  it("rewards repeated contact on short-range fighters and tanks", () => {
    for (const champion of ["Urgot","Sett","Ornn","Dr. Mundo"]) {
      const early = scenario(champion);
      expect(itemNames(early).slice(0,2)).toContain("Heartsteel");
      expect(score(early)).toBeGreaterThan(score(scenario(champion,far)));
      expect(score(early)).toBeGreaterThan(score(scenario(champion,front,[],18)));
    }
    expect(itemNames(scenario("Urgot",front,[3071],8)).slice(0,2)).toContain("Heartsteel");
    expect(itemNames(scenario("Urgot",far))).not.toContain("Heartsteel");
    expect(itemNames(scenario("Jinx"))).not.toContain("Heartsteel");
    expect(itemNames(scenario("Urgot",front,[3084]))).not.toContain("Heartsteel");
    expect(score(scenario("Urgot",[["Ornn"],["Shen"],["Garen"],["Lux",6653],["Jinx",3153]])))
      .toBeLessThan(score(scenario("Urgot")));
  });
});

const totalStat = (snap: LiveGameSnapshot, stat: "armor" | "mr" | "ap" | "ad") =>
  recommendSituationalItems(snap, []).reduce((sum, r) => sum + (findItem(r.itemId)?.stats[stat] ?? 0), 0);

const augmentScore = (name: string, snap: LiveGameSnapshot, picked: AugmentCatalogEntry[] = []) =>
  recommendAugments([augment(name).id], snap, picked, AUGMENT_CATALOG)[0].score;

describe("Rakibin mevcut envanteri",()=>{
  it("tüm şampiyonlarda belirgin yönü eşyalardan okur",()=>{
    for(const c of CHAMPIONS){
      for(const [id,kind] of [[3802,"AP"],[3118,"AP"],[1037,"AD"],[3031,"AD"],[3124,"Karma"]] as const){
        const s=game("Caitlyn",[],[[c.name,id]]);
        const enemy=s.players[1];
        enemy.kills=8;
        expect(observedBuild(playerItems(enemy)).label,c.name).toBe(kind);
        const t=analyzeEnemyThreats(s);
        expect(t.fedThreats[0].damageType,c.name).toBe(kind==="Karma"?"Hybrid":kind);
        if(kind!=="Karma") expect(t.scores[kind==="AP"?"apDamage":"adDamage"]).toBe(100);
      }
    }
  });
  it("alışveriş, odak değişimi ve koç aynı yönü izler",()=>{
    const s=game("Caitlyn",[],[["Ezreal",3118,1052,1001,2022],["Lux",3031]]);
    const p=s.players[1];
    const focused=()=>analyzeEnemyThreats(s,[p.riotId]);
    const t=focused();
    expect(t.sources.adDamage).toEqual([]);
    expect(t.sources.apDamage).toEqual(["Ezreal"]);
    expect(analyzeEnemyThreats(s,[s.players[2].riotId]).scores.adDamage).toBe(100);
    const request=buildCoachRequest(s,[],[],[],t,buildProfile(s,[],t));
    expect(request.prompt).toContain("Ezreal | eşya dizilimi AP");
    p.items=player("Ezreal",[3031],false).items;
    expect(focused().scores.adDamage).toBe(100);
    p.items=player("Ezreal",[1001,1042,1027],false).items;
    expect(observedBuild(playerItems(p)).label).toBeUndefined();
    expect(focused().scores.adDamage).toBe(100);
    expect(observedBuild([findItem(3075)!]).label).toBe("Tank");
  });
});

describe("rakibe göre öneri", () => {
  it("iyileşme ve can yığan lobiyi okur, Arena eşya ID'lerini tanır", () => {
    const { snapshot } = MOCK_SCENARIOS[0];
    const threats = analyzeEnemyThreats(snapshot);
    expect(threats.scores.healing).toBeGreaterThanOrEqual(50);
    expect(threats.scores.tankHp).toBeGreaterThanOrEqual(50);
    const recs = recommendSituationalItems(snapshot, []);
    expect(recs.some((r) => r.priority === "ZORUNLU KONTRA")).toBe(true);
    expect(recs.every((r) => r.itemId >= 220000)).toBe(true);
  });

  it("Şamata dışında yoğun iyileşmeye karşı tek bir Ağır Yara eşyası koyar", () => {
    const snaps = [
      MOCK_SCENARIOS[0].snapshot,
      ...["Jinx", "Brand", "Darius", "Zed", "Ornn", "Ezreal", "Gwen"].map((c) => game(c, [], TANKS,"aram")),
    ];
    for (const snap of snaps) {
      const recs = recommendSituationalItems(snap, []);
      expect(recs.filter((r) => r.tags.includes("anti_heal")), snap.activeChampion).toHaveLength(1);
    }
  });

  it("Şamata'da Ağır Yara ana alışa veya koçun yedeklerine karışmaz", () => {
    for (const [champ,part] of [["Brand",3916],["Jinx",3123],["Ornn",3076],["Urgot",3123]] as const) {
      const s = game(champ,[],TANKS);
      const t = analyzeEnemyThreats(s);
      const main = recommendSituationalItems(s,[],t);
      expect([...main,...alternativeItems(s,[],t,main)].some(i=>i.tags.includes("anti_heal"))).toBe(false);
      const {options} = optionalBuys(s,[],t,main);
      expect(options[0]).toMatchObject({itemId:part,cost:800});
      expect(options.length).toBeLessThanOrEqual(2);
      expect(options.some(o=>main.some(i=>i.itemId===o.itemId))).toBe(false);
    }
  });

  it("takımda bileşen varsa ya da iyileşme azsa Ağır Yara tekrarlanmaz", () => {
    const choices = (s:LiveGameSnapshot) => optionalBuys(s,[],analyzeEnemyThreats(s),recommendSituationalItems(s,[]));
    const s = game("Brand",[],TANKS);
    s.players.push({...player("Ashe",[3123],false),team:"ORDER"});
    expect(choices(s).note).toContain("Takım arkadaşında");
    for (const snap of [s,game("Brand",[3916],TANKS),game("Brand",[],AP_BURST)]) {
      expect(choices(snap).options.some(o=>findItem(o.itemId)?.passives.includes("anti_heal"))).toBe(false);
    }
    expect(choices(game("Brand",[],TANKS,"arena")).options).toHaveLength(0);
  });

  it("kalkan ağırlıklı rakibe karşı Zed'e Yılan Dişi önerir", () => {
    expect(itemNames(MOCK_SCENARIOS[2].snapshot)).toContain("Serpent's Fang");
  });

  it("tanka AP rakibe karşı büyü direnci, AD rakibe karşı zırh verir", () => {
    const vsAp = game("Ornn", [3084], AP_BURST);
    const vsAd = game("Ornn", [3084], AD_BURST);
    expect(totalStat(vsAp, "mr")).toBeGreaterThan(totalStat(vsAp, "armor"));
    expect(totalStat(vsAd, "armor")).toBeGreaterThan(totalStat(vsAd, "mr"));
  });

  it("odak seçilince yalnızca o rakibi hesaba katar", () => {
    const snap = game("Jinx", [], [["Soraka"], ["Zed"]]);
    const zedOnly = analyzeEnemyThreats(snap, ["Zed#TR1"]);
    expect(zedOnly.enemyCount).toBe(1);
    expect(zedOnly.scores.healing).toBeLessThan(analyzeEnemyThreats(snap, ["Soraka#TR1"]).scores.healing);
  });
});

describe("build'e göre öneri", () => {
  it("aynı Kai'Sa'yı AP ve AD eşyaya göre ayrı yönlendirir", () => {
    const ap = game("Kai'Sa", [3115, 4645], TANKS);
    const ad = game("Kai'Sa", [3124, 6672], TANKS);
    expect(totalStat(ap, "ap")).toBeGreaterThan(totalStat(ad, "ap"));
    expect(totalStat(ad, "ad")).toBeGreaterThan(totalStat(ap, "ad"));
    expect(augmentScore("Eureka", ap)).toBeGreaterThan(augmentScore("Eureka", ad));
  });

  it("AD suikastçıya tank ya da AP eşyası vermez", () => {
    for (const enemies of [TANKS, AP_BURST, AD_BURST]) {
      const snap = game("Kha'Zix", [], enemies);
      expect(totalStat(snap, "ap")).toBe(0);
      const names = itemNames(snap);
      for (const banned of ["Heartsteel", "Kaenic Rookern", "Cryptbloom"]) expect(names).not.toContain(banned);
    }
  });

  it("şampiyonun kullanamadığı eklentiyi geriye atar", () => {
    const brand = game("Brand", [6653], TANKS);
    const jinx = game("Jinx", [], TANKS);
    expect(augmentScore("Infernal Conduit", brand)).toBeGreaterThan(augmentScore("Dual Wield", brand));
    expect(augmentScore("Dual Wield", jinx)).toBeGreaterThan(augmentScore("Infernal Conduit", jinx));
  });

  it("seçilen build eşyaları değiştirir, eldeki eşya seçimi ezmez", () => {
    const build = (buildStyle: BuildStyle, champion = "Twitch", items: number[] = []) =>
      recommendSituationalItems({ ...game(champion, items, AD_BURST), buildStyle }, [])
        .map((r) => findItem(r.itemId)!)
        .filter((i) => i.kind !== "boots")
        .slice(0, 3);
    const every = (list: ReturnType<typeof build>, test: (s: Record<string, number | undefined>) => boolean) =>
      list.filter((i) => test(i.stats)).length;
    expect(every(build("ap"), (s) => Boolean(s.ap))).toBe(3);
    expect(every(build("ap", "Twitch", [3031, 3085]), (s) => Boolean(s.ap))).toBe(3);
    expect(every(build("crit"), (s) => Boolean(s.crit))).toBeGreaterThanOrEqual(2);
    expect(every(build("lethality"), (s) => Boolean(s.lethality))).toBeGreaterThanOrEqual(2);
    expect(every(build("tank", "Ambessa"), (s) => Boolean(s.hp || s.armor || s.mr))).toBe(3);
    expect(build("auto")).toEqual(build(undefined as unknown as BuildStyle));
  });

  it("Şamata yalnızca V5'in 241 kartını ve doğru tuş türlerini kullanır", () => {
    const cards = catalogForMode(AUGMENT_CATALOG, "aram_mayhem");
    expect(new Set(cards.map(c => c.id)).size).toBe(241);
    expect(cards.filter(c => c.spellBound === "spell")).toHaveLength(32);
    expect(cards.filter(c => c.spellBound && c.spellBound !== "spell")).toHaveLength(4);
    expect(cards.find(c => c.id === 2006)).toBeUndefined();
  });

  it("eklentinin kendi etkisini şart sanmaz, gerçek şartı aramayı sürdürür", () => {
    const why = (id: number, champion: string) =>
      // Exercise the legacy rules including historical cards outside the V5 pool.
      recommendAugments([id], game(champion, [], AD_BURST, "aram_mayhem"), [], catalogForMode(AUGMENT_CATALOG, "aram"))[0];
    expect(why(3086, "Fiddlesticks").reasons.join()).not.toMatch(/çalıştıramaz|az yararlanır/); // ARILAR: yetenek yeter
    expect(why(2006, "Lux").reasons.join()).not.toMatch(/çalıştıramaz|az yararlanır/); // saldırı ve yetenekler
    expect(why(1022, "Lux").reasons.join()).toContain("az yararlanır"); // saldırı hızı: eğilim
    expect(why(1027, "Annie").reasons.join()).toContain("çalıştıramaz"); // atılma: gerçek şart
  });

  it("Diş Perisi'ni erken ve kırılgan rakibe karşı öne alır", () => {
    const mode = catalogForMode(AUGMENT_CATALOG, "aram_mayhem");
    const tooth = (enemies: Enemy[], gameTime: number, champion = "Ambessa") =>
      recommendAugments([2083], { ...game(champion, [], enemies), gameTime }, [], mode)[0];
    const early = tooth([["Twitch"]], 100);
    expect(["S", "S+"]).toContain(early.grade);
    expect(early.versus).toContain("Twitch");
    expect(early.score).toBeGreaterThan(tooth([["Twitch"]], 1000).score);
    expect(early.score).toBeGreaterThan(tooth(TANKS.filter(([name]) => name !== "Soraka"), 100).score);
    expect(tooth([["Twitch"]], 100, "Malphite").grade).toBe("C");
  });

  it("rakip nedenini ayrı verir, rakiple bağı olmayanda boş bırakır", () => {
    const mode = catalogForMode(AUGMENT_CATALOG, "aram_mayhem");
    const versus = (id: number, enemies: Enemy[]) => recommendAugments([id], game("Ambessa", [], enemies), [], mode)[0].versus;
    expect(versus(1013, AD_BURST)).toMatch(/(Zed|Jinx|Kha'Zix).*anlık hasardan korur/);
    expect(versus(1013, TANKS)).toBeUndefined();
    expect(versus(3265, AD_BURST)).toContain("zırh");
    expect(versus(1401, AD_BURST)).toBeUndefined();
  });

  it("iki tür delme veren eklentide kullanılmayan tarafı ceza saymaz", () => {
    const tooth = (champion: string) => {
      const mode = catalogForMode(AUGMENT_CATALOG, "aram_mayhem");
      return recommendAugments([2083], game(champion, [], AD_BURST), [], mode)[0];
    };
    for (const champion of ["Ambessa", "Zed", "Lux"]) {
      expect(tooth(champion).score).toBeGreaterThanOrEqual(60);
      expect(tooth(champion).reasons.join()).not.toContain("boşa gider");
    }
    expect(tooth("Soraka").score).toBeLessThan(tooth("Ambessa").score);
  });

  it("seçilmiş eklenti eşya sırasını değiştirir", () => {
    const snap = game("Jinx", [3153], TANKS);
    expect(itemNames(snap, [augment("Dual Wield")])).not.toEqual(itemNames(snap));
  });

  it("kıyıda kalan nitelikleri eklenti sinerjisi diye göstermez", () => {
    const { snapshot } = MOCK_SCENARIOS[0];
    const picked = AUGMENT_CATALOG.filter((a) => a.id === 81);
    const [gargoyle] = recommendAugments([443193], snapshot, picked, AUGMENT_CATALOG);
    expect(gargoyle.reasons.join(" ")).not.toContain("Eklenti sinerjisi");
  });

  it("Mücevherli Eldiven alan büyücüye AD kritik eşyası önermez", () => {
    const snap = game("Brand", [4645], TANKS);
    expect(itemNames(snap, [augment("Jeweled Gauntlet")])).not.toContain("Infinity Edge");
    expect(totalStat(snap, "ad")).toBe(0);
  });
});

describe("kurallar ve dayanıklılık", () => {
  it("elde olanı ve aynı gruptan ikinci eşyayı önermez", () => {
    const snap = game("Jinx", [3036], TANKS);
    const names = itemNames(snap);
    expect(names).not.toContain("Lord Dominik's Regards");
    expect(names).not.toContain("Mortal Reminder");
    expect(new Set(names).size).toBe(names.length);
  });

  it("dolu yuvaları sayar", () => {
    expect(recommendSituationalItems(game("Jinx", [], TANKS), [])).toHaveLength(6);
    expect(recommendSituationalItems(game("Jinx", [3006, 3031], TANKS), [])).toHaveLength(4);
  });

  it("tanınmayan şampiyonda ve rakipsiz anlık görüntüde çökmez", () => {
    expect(itemNames(game("Yepyeni Şampiyon", [], TANKS)).length).toBeGreaterThan(0);
    const alone = game("Jinx", [], []);
    expect(analyzeEnemyThreats(alone).enemyCount).toBe(0);
    expect(itemNames(alone).length).toBeGreaterThan(0);
    expect(recommendSituationalItems({ ...alone, players: [] }, [])).toEqual([]);
  });

  it("simülasyon senaryolarının tüm ID'leri kendi mod kataloğunda bulunur", () => {
    for (const s of MOCK_SCENARIOS) {
      const ids = new Set(catalogForMode(AUGMENT_CATALOG, s.snapshot.gameMode).map((a) => a.id));
      for (const id of [...s.offeredAugmentIds, ...s.pickedAugmentIds]) expect(ids.has(id)).toBe(true);
      for (const p of s.snapshot.players) for (const i of p.items) expect(findItem(i.itemId)).toBeDefined();
    }
  });
});

describe("LLM koçu", () => {
  const { snapshot, offeredAugmentIds, pickedAugmentIds } = MOCK_SCENARIOS[0];
  const picked = AUGMENT_CATALOG.filter((a) => pickedAugmentIds.includes(a.id));
  const threats = analyzeEnemyThreats(snapshot);
  const request = buildCoachRequest(
    snapshot,
    picked,
    recommendSituationalItems(snapshot, picked, threats),
    recommendAugments(offeredAugmentIds, snapshot, picked, AUGMENT_CATALOG, threats),
    threats,
    buildProfile(snapshot, picked, threats)
  );
  const reply = (body: object) => parseCoachReply("```json\n" + JSON.stringify(body) + "\n```", request);

  it("modele yalnız adları değil etki metinlerini de verir", () => {
    expect(request.prompt).toContain("Dr. Mundo");
    expect(request.prompt).toContain("Ağır Yara uygular");
    expect(request.prompt).toContain("Hareket hızının %10 kadarına");
    expect(request.prompt).not.toContain("#TR1");
    expect(request.items.size).toBeGreaterThan(6);
  });

  it("kodları gerçek önerilere çevirir ve motordan ayrılan seçimi işaretler", () => {
    const advice = reply({
      kart: { kod: "K1", neden: "Dr. Mundo eritilir." },
      al: [{ kod: "E3", neden: "İyileşmeyi keser." }, { kod: "E8", neden: "Can eritir." }],
      oyna: "Önce Soraka'yı düşür.",
      dikkat: "Aatrox'a yaklaşma.",
    })!;
    expect(advice.card?.rec).toBe(request.cards.get("K1"));
    expect(advice.buys.map((b) => b.agrees)).toEqual([true, false]);
    expect(advice.dropped).toBe(0);
  });

  it("listede olmayan kodu ve uydurma eşya/şampiyon cümlesini atar", () => {
    const advice = reply({
      kart: { kod: "K9", neden: "yok" },
      al: [{ kod: "E99", neden: "yok" }, { kod: "E1", neden: "Zırhı deler." }],
      oyna: "Rabadon'un Şapkası al. Soraka'ya odaklan. Teemo'dan kaç.",
      dikkat: "",
    })!;
    expect(advice.card).toBeUndefined();
    expect(advice.buys).toHaveLength(1);
    expect(advice.play).toBe("Soraka'ya odaklan.");
    expect(advice.dropped).toBe(2);
  });

  it("bozuk ya da boş cevabı göstermez", () => {
    expect(parseCoachReply("Mahvolmuş al, bas geç.", request)).toBeNull();
    expect(parseCoachReply('{"kart":', request)).toBeNull();
    expect(reply({})).toBeNull();
  });
});
