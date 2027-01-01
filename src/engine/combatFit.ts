import type { ChampionMeta } from "../data/championProfiles";
import { findItem } from "../data/itemCatalog";

// Tetik koşulu etki etiketinden farklı olabilir. Örneğin #2005'in can çalması
// bir sonuçtur, tetikleyicisi iyileştirme değildir. Yalnız Şamata kimlikleri.
export const conditions = {
  direct: [1005, 1006, 1007, 1013, 1022, 1026, 1030, 1034, 1038, 1041, 1046, 1047, 1053, 1056, 1057, 1060, 1062, 1068, 1071, 1080, 1084, 1097, 1098, 1103, 1105, 1115, 1116, 1138, 1150, 1151, 1170, 1180, 1195, 1205, 1206, 1237, 1238, 1243, 1301, 1305, 1311, 1325, 1329, 1331, 1335, 1337, 1347, 1348, 1358, 1384, 1386, 1389, 1402, 1403, 1404, 1416, 1420, 1421, 2009, 2018, 2043, 2119, 2127, 2132, 2134, 3004, 3059, 3063, 3071, 3094, 3132, 3263, 3264, 3265, 12317],
  item: [1002, 1152, 1156, 1318, 1320, 1336, 1996, 2140, 2141, 2143, 2157, 3150],
  close: [1025, 1061, 1134, 1187, 1308, 1319, 1361, 1401, 2032, 2065, 2091, 2115, 2139, 3039, 3134, 3262],
  aura: [2102],
  style: [2005],
  engage: [1310, 1392, 2088, 3079, 2080, 2098, 2026],
  attack: [1036, 1074, 1087, 1129, 1181, 1225, 1379, 2016, 2096, 3058, 3085, 3129],
  rapid: [1079, 1081, 1328, 2126, 2135, 3131],
  third: [3016],
  fourth: [1051],
  weave: [1054, 1058, 3048, 3049, 3078],
  farAttack: [3052],
  crit: [1077, 2010, 3018],
  sustained: [1001, 1028, 1045, 2107, 3116],
  long: [1113, 2103],
  spell: [1029, 1048, 1072, 1133, 1390, 1415, 2087, 3086],
  two: [3036],
  cc: [1018, 1136, 1149, 1323, 1375],
  slow: [1044],
  dash: [1019, 1027, 1063, 1073, 1315],
  channel: [2131],
  ally: [1076, 1141, 2004, 2133, 3149, 3163],
  shield: [1314, 2144],
  sustain: [1037, 1118, 1324, 1095, 2104],
  heal: [1015],
  ult: [1011, 1088, 1112, 1194, 1211, 1344, 1349, 1413, 3055, 3118],
  takedown: [1154, 1322, 1326, 1353, 1373, 1388, 2099, 3081, 3121, 3159],
  low: [1020, 1332, 1333],
  mana: [3051],
  bound: [1067, 2054, 2055, 2062, 2064, 2072, 2073, 2076, 2077, 2078, 2100, 2111, 2116, 2123, 2125, 2129, 2136, 2138, 3053, 3060, 3075, 3088, 3123, 3170, 3171, 3172, 3173],
  kit: [1004, 1092, 1104, 1204, 1214, 2083],
  allyShield: [3025],
};
type Condition = keyof typeof conditions;
const byId = new Map<number, Condition>();
for (const key of Object.keys(conditions) as Condition[]) {
  for (const id of conditions[key]) byId.set(id, key);
}

interface Ability {
  slot: string; rawRange: number; cooldowns: number[]; damageTypes: string[];
  healType: string; shieldType: string; ccType: string; isChannel: boolean;
  mobilityType: string; isEmpoweredAttack: boolean; isAoE: boolean; scalings: string[];
}
interface Fight {
  allies?:ChampionMeta[]; sword?:Record<string,number>; totalAd?:number; maxHp?:number;
  champ: ChampionMeta; enemies: ChampionMeta[]; abilities?: Record<string, Ability>;
  level: number; path?: string; style?: string; attackSpeed: number; abilityHaste: number;
  ap?: number; attackRange?: number;
  bonusHp: number; armor: number; mr: number; critChance: number;
  enemyBuilds?: string[]; owned: number[]; items: number[]; minutes: number;
}
// Tek bir eşyanın yeterli olduğu yükseltmeler ve birden fazla eşya isteyen görevler.
const requiredItems: Record<number, number[]> = {
  1152: [3084], 1156: [3089, 3157], 1318: [3157], 1319: [3068, 6664],
  1320: [6676], 1336: [3031], 1361: [3068, 6664], 1379: [4011],
  1996: [3078, 3100, 6662, 2510, 3508], 2140: [3074], 2141: [3074, 6698, 3748],
  2143: [6610], 2157: [6333], 3150: [4646],
};
const unit = (n: number) => Math.max(0, Math.min(1, n));
const mean = (values: number[], fallback: number) =>
  values.length ? values.reduce((sum, v) => sum + v, 0) / values.length : fallback;

// Bunlar göreli kullanım katsayılarıdır. Canlı konum veya ölçülmüş olasılık değildir.
// V5 zaten stat, eşya, bekleme süresi ve uyumluluk hesaplar. Burada sadece
// ideal fırsatın ne kadarının kullanılabileceği, ilgili etki payına uygulanır.
export function combatContext(f: Fight) {
  const c = f.champ;
  const inventory = f.items.flatMap(id => findItem(id) ?? []);
  const spaces = Math.max(0, 6 - inventory.filter(i => ["legendary", "boots", "prismatic"].includes(i.kind)).length);
  const has = (tag: string) => c.traits.includes(tag);
  const kit = Object.values(f.abilities ?? {});
  const basics = kit.filter(a => "QWE".includes(a.slot) && a.damageTypes.length);
  const far = basics.filter(a => a.rawRange > 600 && a.rawRange < 10000);
  const poke = c.ranged && has("poke") && c.role === "mage";
  const front = !c.ranged || f.path === "Full Tank" || f.style === "bruiser";
  const speedScaling = kit.some(a => a.scalings.includes("saldiri_hizi"));
  const onHits = inventory.filter(i => i.passives.includes("on_hit")).length;
  const auto = c.role === "marksman" || has("on_hit") || has("attack_speed") ||
    f.style === "crit" || f.style === "on_hit" || (f.path === "Full AD" && f.style !== "lethality" && f.style !== "bruiser");
  const dive = mean(f.enemies.map(e => !e.id ? 0.45 :
    (!e.ranged ? 0.72 : 0.08) + (e.traits.includes("dash") ? 0.25 : 0)), 0.45);
  const enemyBulk = mean(f.enemies.map((e,i) => {
    const path=f.enemyBuilds?.[i];
    if (path && path!=="Bilinmiyor") return path==="Full Tank" ? 1 : 0.2;
    return e.role==="tank" ? 1 : e.role === "bruiser" ? 0.75 : e.id ? 0.2 : 0.5;
  }), 0.5);
  const pressure = mean(f.enemies.map(e => (e.traits.includes("burst") ? 0.55 : 0)
    + (e.traits.includes("hard_cc") ? 0.45 : 0)), 0.5);
  const reach = basics.length ? far.length / basics.length : poke ? 1 : 0.5;
  const shortRange = basics.filter(a => a.rawRange > 0 && a.rawRange <= 600).length;
  const entersMelee = basics.some(a => ["dash", "blink"].includes(a.mobilityType) && a.rawRange <= 600);
  const natural = front ? 0.95 : c.role === "assassin" ? 0.8 : poke ? 0.35 - 0.2 * reach
    : unit(0.45 + shortRange * 0.09 + (entersMelee ? 0.16 : 0));
  const close = natural + (1 - natural) * dive;
  const tank = unit((f.bonusHp / 1800) + Math.max(0, f.armor + f.mr - 65 - f.level * 4) / 220);
  const selfHeal = kit.find(a => ["self", "both"].includes(a.healType));
  const empowered = kit.some(a => a.isEmpoweredAttack);
  const recovery = selfHeal ? 0.12 + 0.08 * unit(f.abilityHaste / 60)
    + (selfHeal.scalings?.includes("ap") ? 0.08 * unit((f.ap ?? 0) / 350) : 0)
    : has("healing") || has("shielding") ? 0.08 : 0;
  const drain = inventory.reduce((sum,i) => sum + (i.stats.lifesteal || 0) * (auto ? 1 : 0.4) + (i.stats.omnivamp || 0), 0);
  // Koruma yalnızca rakipten gelen baskının bir bölümünü geri kazandırır.
  const peel=unit((f.allies??[]).reduce((n,a)=>n+(a.traits.includes("ally_support")?0.25:a.traits.includes("hard_cc")?0.1:0),0));
  const relief=pressure*peel*0.55;
  const survive = unit(0.78 + (front ? 0.14 : 0) + tank * 0.35 - (pressure-relief) * 0.24 + recovery + drain / 100);
  const target = unit(0.67 + 0.33 * enemyBulk - (has("burst") ? 0.13 : 0));
  const attacks = auto ? 0.98 : front ? (empowered ? 0.98 : 0.83) : (poke ? 0.23 : 0.44) + 0.42 * dive;
  const attackRate = f.attackSpeed * attacks;
  const longRange = unit((0.4 + 0.6 * reach) * (poke ? 1 : front ? 0.56 : 0.86) * (1 - 0.35 * dive));
  const castCount = (a: Ability, seconds: number) => {
    const rank = Math.min(a.cooldowns.length - 1, Math.floor((f.level - 1) / 4));
    const cd = (a.cooldowns[rank] || 8) / (1 + f.abilityHaste / 100);
    return 1 + Math.floor((seconds - 0.01) / Math.max(0.5, cd));
  };
  const reliable = (a: Ability) => a.rawRange > 600 && a.rawRange < 10000 && c.ranged
    ? 0.76 : (front && ["dash", "blink"].includes(a.mobilityType) ? 0.97 : 0.9) * close;
  const skills = basics.length ? basics.reduce((sum,a) => sum + reliable(a), 0) : kit.length ? 0 : 1.6;
  const different = unit(skills / 2);
  const weave = Math.sqrt(attacks * unit(skills));
  const hasAlly = (v: string) => v === "ally" || v === "both";
  const canHeal = has("healing") || kit.some(a => a.healType !== "none");
  const canShield = has("shielding") || kit.some(a => a.shieldType !== "none");
  const hasSupport = kit.some(a => hasAlly(a.healType) || hasAlly(a.shieldType)) || has("ally_support");
  const nearReason = `Yakın temas · ${f.enemies.filter(e => e.id && !e.ranged).length} yakın dövüşçü, ${f.enemies.filter(e => e.traits.includes("dash")).length} atılabilen rakip`;
  const factor = (label: string, value: number) => ({ label, value: unit(value) });
  const contact = factor(nearReason, close);
  const staying = factor(relief?"Çatışmada kalma (takım koruması dahil)":"Çatışmada kalma", survive);
  const alive = factor("Hedefin komboya dayanması", target);
  const aa = factor("Normal saldırı fırsatı", attacks);
  const distant = factor("Uzaktan isabet fırsatı", longRange);
  const ult = f.abilities?.R;
  const ultimate = factor("Ulti kullanımı", f.owned.includes(1004) ? 0 : 1);
  const spells = kit.filter(a => ["Q","W","E"].includes(a.slot));
  const apSkills = spells.filter(a => a.scalings.includes("ap"));
  const allySkills = spells.filter(a => hasAlly(a.healType) || hasAlly(a.shieldType));
  const cooldown = (a: Ability) => {
    const i = Math.min(a.cooldowns.length - 1, Math.floor((f.level - 1) / 4));
    return Math.max(0.5, (a.cooldowns[i] || 8) / (1 + f.abilityHaste / 100));
  };
  // Zaman pencereleri aynı ağırlıkta. Güvenli menzil ve iyileşme saldırı
  // süresini korur. Aynı riski sonradan ikinci kez puandan düşmeyiz.
  const uptime = survive + (1 - survive) * (c.ranged && !front ? 1 - dive : 0);
  const windows = [3, 6, 10].map(seconds => {
    const busy = basics.reduce((n,a) => n + castCount(a, seconds) * (a.isChannel ? 1.25 : 0.25), 0);
    const time = Math.max(0, seconds - busy) * (1 - (1 - uptime) * seconds / 10);
    return time * attackRate;
  });
  const hits = mean(windows, 0);
  const attackNote = `3 / 6 / 10 sn tahmini saldırı · ${windows.map(n => n.toFixed(1)).join(" / ")} · ${onHits} isabet eşyası`;
  // Kesirli son saldırı için iki komşu tam saldırı sayısının beklentisi.
  const cycles = (size: number) => mean(windows.map(n => {
    const k = Math.floor(n);
    return Math.floor(k / size) * (1 - n + k) + Math.floor((k + 1) / size) * (n - k);
  }), 0);

  return (id: number, score: number, slot?: string | null) => {
    const condition = byId.get(id);
    const bound = slot ? f.abilities?.[slot] : undefined;
    let parts: ReturnType<typeof factor>[] = [];
    let share = 1;
    let note = "";
    const original = score;
    // Tekrarlı etkilerde ortalama verimi karşılaştır. Göreli değer
    // puanın olasılık oranını ölçekler, sabit puan eklemez.
    const scale = (ratio: number) => {
      score = Math.round(100 * score * ratio / Math.max(0.001, 100 - score + score * ratio));
    };

    switch (condition) {
      case "style": {
        // Her hasar kaynağının ardışık tekrarını çıkar. Her saldırı için
        // araya başka bir hasar kaynağı girmeli. Çoklu isabet yeni tuş sayılmaz.
        const sources = basics.map(a => castCount(a, 6) * reliable(a));
        if (!kit.length) sources.push(skills);
        // Yetenekleri ve normal saldırıları aynı anda kullanmış sayma.
        // Süreler yaklaşık; kanal süresi bilinmiyorsa tek bir kısa kanal varsay.
        const castTime = basics.reduce((sum, a) => sum + (a.isChannel ? 1.25 : 0.25) * castCount(a, 6), 0);
        const attackWindow = Math.max(0, 6 - castTime);
        sources.push(attackWindow * attackRate);
        const total = sources.reduce((sum, n) => sum + n, 0);
        const alternating = Math.min(total, 2 * (total - Math.max(...sources)) + 1);
        const style = unit(alternating / 6);
        // Stil hareket hızı, salvo menziline girmeden de kullanılabilir.
        // Alan saldırısı ilk hedef ölünce de çevredeki diğer hedeflere ulaşabilir.
        const others = Math.max(0, f.enemies.filter(e => e.id).length - 1);
        const replacement = 1 - (1 - close * (0.18 + 0.34 * dive)) ** others;
        const available = target + (1 - target) * replacement;
        const salvo = close * survive * available;
        parts = [factor("Farklı saldırı ve yetenek zinciri", style), contact, staying,
          factor("Salvo için en az bir hedef kalması", available)];
        const note = `S stiline hazırlık · 6 sn içinde yaklaşık ${alternating.toFixed(1)} dönüşümlü isabet. Salvo için hedef yakında kalmalı.`;
        const fit = result(score, style * (0.15 + 0.85 * salvo), parts, note);
        fit.details.push(`${basics.map(a => a.slot).join(" / ") || "Temel yetenekler"} ve ${empowered ? "güçlendirilmiş " : ""}normal saldırılar${selfHeal ? " · " + selfHeal.slot + " ile kendini iyileştirme" : ""}`,
          `Saldırılar için tahmini süre ${attackWindow.toFixed(1)} sn`);
        return fit;
      }
      case "close":
        if (id === 1134 && c.ranged) {
          const b=f.sword;
          const melee=b?.MeleeAttackRange??200;
          const range=Math.max(melee,f.attackRange||c.attackRange||500);
          const lost=1-melee/range;
          const access=unit(close+(1-close)*((b?.BonusMS??0.2)+peel*0.35));
          const hp=f.maxHp??(580+95*(f.level-1)+f.bonusHp);
          const before=5*attackRate*(f.totalAd??60+3*f.level)*(1+0.75*f.critChance/100)*survive;
          // Katsayı tablosundaki temel kazançlar. Menzile bağlı ek yükün formülü bilinmiyor.
          const raw=before*(1+(b?.BonusAD??0.24))*(1+(b?.BonusAS??0.2));
          const contactTime=1-lost*(1-access);
          const sustain=raw*contactTime*0.6*(b?.BonusLifesteal??0.2);
          const bulk=1+(b?.BonusHP??0.24)+sustain/Math.max(1,hp);
          const exposure=1+lost*(1+pressure)*(1-peel*0.55)*(1-tank*0.55);
          const safe=unit(bulk/exposure);
          const after=raw*contactTime*safe;
          // Carbon teorik artışı zaten sayıyor. Kaybedilen vuruş süresinden sonra
          // sadece kullanılabilir kısmı koru. Saldırmayan kitlerde savunma ayrı değer taşır.
          const damageUse=raw>0?unit(after/raw):0;
          const attackShare=unit(attacks*(auto?1:1-reach*0.5));
          const defenseUse=unit(bulk/exposure);
          const retained=attackShare*damageUse+(1-attackShare)*defenseUse;
          const statShare=((b?.BonusAD??0.24)+(b?.BonusAS??0.2)+(b?.BonusLifesteal??0.2))/
            ((b?.BonusAD??0.24)+(b?.BonusAS??0.2)+(b?.BonusLifesteal??0.2)+(b?.BonusHP??0.24)+(b?.BonusMS??0.2));
          parts=[factor("Erişim ve hayatta kalma",retained),factor("Saldırı niteliklerini kullanma",1-statShare*(1-attackShare))];
          note=`Menzil ${range} → ${melee} · 5 sn tahmini normal saldırı hasarı (zırh öncesi) ${Math.round(before)} → ${Math.round(after)} · can ${Math.round(hp)} → ${Math.round(hp*(1+(b?.BonusHP??0.24)))} · erişim ${contactTime.toFixed(2)} · güvenli süre oranı ${safe.toFixed(2)}`;
        } else { parts = [contact,factor("Temas sırasında hayatta kalma",1-(1-survive)*(1-natural))]; share = [1134,1308,1401,3039].includes(id) ? 0.55 : 0.9; }
        break;
      case "aura": parts = [contact, staying]; break;
      case "engage": parts = [staying, factor("İçeri girme uyumu", front || has("dash") ? 1 : 0.68)]; share = 0.7; break;
      case "attack": parts = [aa]; share = id === 3129 ? 0.45 : 0.85; break;
      case "rapid": {
        const volume = id === 1079 ? mean(windows.map(n => Math.min(6,n)),0) : hits;
        const speedValue = 1 + Number(speedScaling) / 3 + onHits / 6;
        scale(volume / (id === 1079 ? 4 : 6) * ([1079,1081,3131].includes(id) ? speedValue : 1));
        note = attackNote + (speedScaling ? " · saldırı hızı ölçeklenmesi" : "");
        break;
      }
      case "third": case "fourth": {
        const needed = condition === "third" ? 3 : 4;
        const count = cycles(needed);
        const same = needed === 3 ? target * unit(attackRate * 4 / (needed - 1)) : 1;
        const procs = count * same;
        scale(Math.max(1, procs));
        parts = [factor("İlk seriyi tamamlama", Math.sqrt(unit(procs)))];
        note = attackNote + ` · ortalama ${procs.toFixed(2)} tam seri`;
        break;
      }
      case "weave": parts = [factor("Yetenek arasına saldırı ekleme", weave)]; share = 0.9; break;
      case "farAttack": parts = [aa, factor("Mesafeyi koruma", 1 - 0.4 * dive)]; break;
      case "crit":
        if (id === 2010) {
          const repeats = hits * unit((f.critChance + 25) / 100);
          const sources = onHits + Number(has("on_hit") || kit.some(a => a.isEmpoweredAttack));
          // Normal kritik katkısı korunur, yalnız tekrar kısmı kaynak ister.
          scale(0.55 + 0.45 * repeats * sources / 2);
          note = attackNote + ` · ${repeats.toFixed(1)} kritik fırsatı`;
        } else { parts = [aa, factor("Kritik fırsatı", f.critChance / 50)]; share = 0.45; }
        break;
      case "sustained": parts = [staying, alive]; share = 0.6; break;
      case "long": parts = [distant]; break;
      case "spell": parts = [factor("Hasar yeteneğiyle isabet", unit(skills))]; share = 0.6; break;
      case "two": parts = [factor("Farklı hasar yetenekleri", basics.length === 1 ? 0 : different)]; break;
      case "cc": parts = [factor("Hareketsiz bırakma", has("hard_cc") || kit.some(a => a.ccType === "hard_cc") ? 1 : 0.25)]; break;
      case "slow": parts = [factor("Yavaşlatma kaynağı", kit.some(a => a.ccType === "soft_cc") ? 1 : 0.65)]; break;
      case "dash": parts = [factor("Atılma fırsatı", has("dash") ? 1 : kit.some(a => ["dash","blink"].includes(a.mobilityType)) ? 0.75 : 0.25)]; break;
      case "channel": parts = [factor("Yoğunlaşma", kit.some(a => a.isChannel) ? 1 : 0.3), staying]; break;
      case "ally": {
        const rate = allySkills.reduce((n,a) => n + (a.isAoE ? 2 : 1) / cooldown(a), 0);
        const coverage = id === 2004 ? unit(8 * rate) : unit(6 * rate);
        parts = [factor("Takım arkadaşına etki sıklığı", rate ? Math.sqrt(coverage) : hasSupport ? 0.6 : 0.3)];
        note = rate ? `10 sn başına tahmini ${(10*rate).toFixed(1)} iyileştirme veya kalkan hedefi` : "";
        if (id === 2004 && rate) note += " · 50 yük için takımın hasar isabetleri gerekir";
        break;
      }
      case "allyShield": parts = [factor("Takım arkadaşına kalkan", kit.some(a => hasAlly(a.shieldType)) ? 1 : 0.3)]; break;
      case "shield": parts = [factor("Kalkan kaynağı", canShield ? 1 : 0.65)]; break;
      case "sustain": parts = [factor("İyileştirme veya kalkan", canHeal || canShield ? 1 : 0.45)]; share = 0.7; break;
      case "heal": parts = [factor("İyileştirme", canHeal ? 1 : 0.6)]; break;
      case "ult":
        parts = [ultimate];
        if (ult && id === 1088) {
          const damage = ult.damageTypes.length > 0;
          const defensive = ult.healType !== "none" || ult.shieldType !== "none";
          const repeat = damage || defensive ? 1 : close;
          const access = ult.rawRange > 0 && ult.rawRange <= 600 ? close : 1;
          parts.push(factor("İkinci ulti için hedef ve süre", repeat * access * uptime));
          note = damage ? "İkinci ulti · tekrar isabet ve çatışma süresi" :
            "İkinci ulti · doğrudan hasar yok, yeniden kullanım fırsatı tahmini";
        }
        if (id === 1349) {
          const follow = mean(basics.map(a => reliable(a) * unit(6 / (cooldown(a) / 4))), 0);
          parts.push(factor("Ulti sonrası temel yetenekler", 0.25 + 0.75 * follow * uptime));
        }
        break;
      case "takedown": parts = [factor("Alt etme fırsatı", 1 - 0.3 * enemyBulk)]; share = 0.55; break;
      case "low": parts = [staying]; share = 0.4; break;
      case "mana": parts = [factor("Mana harcama", c.usesMana ? 1 : 0)]; break;
      case "bound":
        if (bound && bound.damageTypes.length && bound.rawRange > 0 && bound.rawRange <= 600 && c.ranged)
          parts = [contact];
        share = 0.45;
        break;
      // Sayısal katkı ve özel yetenek koşulları zaten V5'te.
      // Bunlara ikinci bir genel yakın dövüş veya saldırı indirimi uygulanmaz.
      case "direct": case "item": case "kit":
        if (id === 1022) {
          const extraHits = Math.min(0.60 * 0.65, Math.max(0, 2.5 - f.attackSpeed)) * hits / f.attackSpeed;
          const sources = onHits + Number(speedScaling) + Number(f.style === "on_hit");
          scale(extraHits / 2 * (1 + sources / 3));
          note = attackNote + ` · yaklaşık ${extraHits.toFixed(1)} ek saldırı`;
        }
        if (id === 1030 && spells.length) {
          const haste = (f.ap || 0) * 0.30;
          const casts = apSkills.reduce((n,a) => n + 10 / cooldown(a) * haste / (100 + f.abilityHaste), 0);
          const heal = apSkills.find(a => ["self","both"].includes(a.healType));
          // Hız tüm temel yeteneklere yarar. YG yatırımıyla büyüyen
          // tekrarların payını, normal saldırıların kapladığı süreyle tart.
          const frequency = (a: Ability) => 10 / cooldown(a);
          const total = spells.reduce((n,a) => n + frequency(a), 0);
          const scaled = apSkills.reduce((n,a) => n + frequency(a), 0);
          const dependence = windows[2] / (windows[2] + total);
          parts.push(factor("Yetenek hızından yararlanma", 1 - dependence * (1 - scaled / total)));
          note = `YG ile güçlenen ${apSkills.length} temel yetenek · 10 sn başına yaklaşık ${casts.toFixed(2)} ek kullanım` +
            (heal ? ` · ${heal.slot} ile kendini iyileştirme` : "");
          scale(1 + casts / spells.length * (heal ? 1 + (1 - survive) : 1));
        }
        break;
      default: return null;
    }
    const required = requiredItems[id];
    if (required) {
      const all = [1156, 1361, 2141].includes(id);
      const missing = required.filter(base => !inventory.some(i => i.baseId === base));
      const needed = all ? missing.length : Number(missing.length === required.length);
      if (needed) {
        const future = Math.min(1, spaces / needed) * unit((24 - f.minutes) / (6 * needed));
        const names = missing.map(id => findItem(id)?.nameTr).filter(Boolean).join(all ? " + " : " / ");
        // Hemen gelen altın, bileşen ve niteliklerin değeri korunur.
        const immediate = id === 1379 ? 0.65 : [1152, 1996, 3150].includes(id) ? 0 : 0.25;
        parts.push(factor(`Eksik eşya · ${names}`, immediate + (1 - immediate) * 0.75 * future));
      }
    }
    const use = parts.reduce((n, p) => n * p.value, 1);
    const fit = result(score, 1 - share + share * use, parts, note);
    if (note) fit.details.push(note);
    if (original !== score) fit.details.push(`Çatışma verimi · ${original} → ${score}`);
    return fit;
  };
}

function result(base: number, use: number, parts: {label: string; value: number}[], note: string) {
  const score = Math.round(base * unit(use));
  const weakest = [...parts].sort((a,b) => a.value - b.value)[0];
  return {
    score, base, use,
    summary: note || (weakest && score < base ? weakest.label : ""),
    details: [`Model puanı ${base} × kullanım katsayısı ${use.toFixed(2)} → ${score}`,
      ...parts.map(p => `${p.label} · ${p.value.toFixed(2)}`)]
  };
}
