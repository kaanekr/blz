import { cardItem } from "../data/augmentCatalog";
import { CHAMPIONS } from "../data/championProfiles";
import { CatalogItem, ITEMS, findItem, canRecommendItem } from "../data/itemCatalog";
import { aramShopRule, suggestsRemovedItem, conflicts } from "./shopRules";
import {
  AugmentCatalogEntry,
  AugmentRecommendation,
  ItemRecommendation,
  LiveGameSnapshot,
  ThreatProfile,
} from "../types/game";
import { BuildProfile } from "./buildProfile";
import { OpggData } from "../data/opgg";
import { alternativeItems } from "./items";
import { activePlayer, championOf, listEnemies, observedBuild, playerItems } from "./threats";

/**
 * LLM koçu motorun yerine geçmez: adayları motor verir, model etki metinlerini okuyup
 * seçer ve nasıl oynanacağını söyler. Seçimler kodla yapıldığından listede olmayan
 * bir eşya önerilemez.
 */
export interface CoachRequest {
  mode: LiveGameSnapshot["gameMode"];
  prompt: string;
  cards: Map<string, AugmentRecommendation>;
  items: Map<string, ItemRecommendation>;
  /** Modele verilen metin; cevaptaki adların gerçekten verildiğini denetlemek için. */
  facts: string;
}

export interface CoachAdvice {
  card?: { rec: AugmentRecommendation; why: string; agrees: boolean };
  buys: { rec: ItemRecommendation; why: string; agrees: boolean }[];
  play: string;
  danger: string;
  /** Verilmeyen bir eşya/şampiyon andığı için atılan cümle sayısı. */
  dropped: number;
}

export interface ChampionAbilities {
  key: string;
  spells: string[];
  /** Riot'un bu şampiyona karşı / bu şampiyonla oynama ipuçları. */
  against: string[];
  playing: string[];
}
export type AbilityBook = Map<string, ChampionAbilities>;

/** Yalnızca koç kullanır; açılışta yüklenmesin diye ayrı parça olarak alınır. */
export const loadAbilities = async (): Promise<AbilityBook> =>
  new Map((await import("../data/generated/abilities.json")).default.rows.map((row) => [row.key, row]));

/** Riot metinlerinde hesaplanamayan sayılar 0 ya da X gelir; modele uydurma değer gibi gitmesin. */
const cleanEffect = (text: string) => text.replace(/%?\b[X0]\b(?![.,]\d)/g, "?").replace(/\s+/g, " ").trim();

const itemLine = (item: CatalogItem) => `${item.nameTr}: ${cleanEffect(item.descTr) || "etki metni yok"}`;

export function buildCoachRequest(
  snapshot: LiveGameSnapshot,
  picked: AugmentCatalogEntry[],
  path: ItemRecommendation[],
  rankedCards: AugmentRecommendation[],
  threats: ThreatProfile,
  build: BuildProfile,
  focusIds: string[] = [],
  opgg: OpggData | null = null,
  abilities: AbilityBook = new Map()
): CoachRequest {
  const cards = new Map(rankedCards.map((rec, i) => [`K${i + 1}`, rec]));
  const options = [...path, ...alternativeItems(snapshot, picked, threats, path, opgg)]
    .filter(rec=>canRecommendItem(rec.itemId,snapshot.gameMode));
  const items = new Map(options.map((rec, i) => [`E${i + 1}`, rec]));
  const mode =
    snapshot.gameMode === "arena" ? "Arena" : snapshot.gameMode === "aram_mayhem" ? "ARAM Şamata" : snapshot.rawGameMode || "LoL";
  const me = activePlayer(snapshot);

  const enemies = listEnemies(snapshot)
    .filter((p) => focusIds.length === 0 || focusIds.includes(p.riotId))
    .map((p) => {
      const champ = championOf(p);
      const items=playerItems(p);
      const owned = items.map((i) => i.nameTr);
      const direction=observedBuild(items).label;
      const kit = abilities.get(champ.key);
      const details = kit
        ? [
            ...kit.spells.map((s) => `    ${s}`),
            ...(kit.against.length > 0 ? [`    Riot ipucu (ona karşı): ${kit.against.join(" ")}`] : []),
          ].join("\n")
        : "";
      const head = `- ${champ.name} | ${direction ? "eşya dizilimi "+direction : "dizilim belirsiz, varsayılan "+champ.deals}, ${champ.ranged ? "menzilli" : "yakın"}, özellikleri: ${champ.traits.join(", ") || "bilinmiyor"} | ${p.kills}/${p.deaths}/${p.assists}, seviye ${p.level} | eşyaları: ${owned.join(", ") || "yok"}`;
      return details ? `${head}\n${details}` : head;
    });
  const enemyIds = new Set(listEnemies(snapshot));
  const allies = snapshot.players.filter((p) => p !== me && !enemyIds.has(p)).map((p) => championOf(p).name);

  const myKit = abilities.get(build.champ.key);

  const facts = [
    `Mod: ${mode} | Süre: ${Math.round(snapshot.gameTime / 60)} dk | Altın: ${Math.round(snapshot.currentGold)}`,
    `BEN: ${build.champ.name} | ${build.champ.role}, ${build.champ.ranged ? "menzilli" : "yakın"}, özellikleri: ${build.champ.traits.join(", ") || "bilinmiyor"} | seviye ${me?.level ?? "?"} | build yönü: ${build.direction}`,
    ...(myKit ? myKit.spells.map((s) => `    ${s}`) : []),
    ...(myKit && myKit.playing.length > 0 ? [`    Riot ipucu (benimle): ${myKit.playing.join(" ")}`] : []),
    `Takım arkadaşlarım: ${allies.join(", ") || "yok"}`,
    "",
    "EŞYALARIM:",
    ...(build.owned.length > 0 ? build.owned.map((i) => `- ${itemLine(i)}`) : ["- yok"]),
    "",
    "EKLENTİLERİM:",
    ...(picked.length > 0 ? picked.map((a) => `- ${a.nameTr}: ${cleanEffect(a.descTr)}`) : ["- yok"]),
    "",
    "RAKİPLER:",
    ...enemies,
    `Tehditler (0-100 şiddet puanı, oyun içi yüzde değil): ${threats.summaryTags.join(", ").replace(/%/g, "") || "belirgin tehdit yok"}`,
    "",
    "KART SEÇENEKLERİ (birini seç):",
    ...(cards.size > 0
      ? [...cards].map(([code, { augment, score, reasons }]) => {
          const item = cardItem(augment);
          const effect = cleanEffect(item?.descTr || augment.descTr) || "etki metni yok";
          return `${code} | ${augment.nameTr} | motor puanı ${score} (${reasons[0] || ""}) | etkisi: ${effect}`;
        })
      : ["- şu an kart yok"]),
    "",
    `EŞYA SEÇENEKLERİ (E1-E${path.length} motorun alım sırası, kalanlar yedek):`,
    ...[...items].map(([code, rec]) => {
      const item = findItem(rec.itemId);
      return `${code} | kalan ${rec.remainingCost} altın | motor puanı ${rec.score} (${rec.reasons[0] || ""}) | ${item ? itemLine(item) : rec.nameTr}`;
    }),
  ].join("\n");

  const prompt = `Sen League of Legends ${mode} koçusun. Oyuncu maçın ortasında; hızlı ve somut karar istiyor. Araç kullanma, dosya okuma, soru sorma.

KURALLAR
${aramShopRule(snapshot.gameMode)}
- Yalnızca aşağıdaki verilere dayan. Bir eşyanın ya da eklentinin etkisini sadece yazan metinden aktar; metinde olmayan etki ekleme. "?" bilinmeyen sayıdır, sayı uydurma.
- Seçimleri yalnızca K ve E kodlarıyla yap; açıklama metinlerinde kod değil ad kullan. Listede olmayan eşyanın adını anma.
- Motor gerekçelerindeki yüzdeler tehdit puanıdır; oyun içi oranmış gibi yazma.
- Motor puanı kaba bir kural hesabıdır. Etki metinleri arasında motorun göremediği bir kombo ya da çelişki varsa farklı seç ve sebebini söyle; yoksa motora uy.
- Gerekçeler bu maça özgü olsun: hangi rakibin neyine karşı ya da hangi eşyam/eklentimle birlikte. "Hasarını artırır" gibi genel laf yazma.
- "oyna": bu dövüşün planı. Kaçmam gereken rakip yeteneğini adıyla söyle, o boşa gidince hangi yeteneğimle kime gireceğimi anlat. Yetenekler hakkında yalnız yazan metne ve Riot ipuçlarına dayan. "Kontrolden kaç" gibi genel laf yazma. En çok 3 kısa cümle.
- "dikkat": bu rakiplere özgü tek en büyük hata; yetenek ya da eşya adıyla. 1 kısa cümle.
- Türkçe yaz, emoji ve markdown kullanma, abartma. Her gerekçe en çok 20 kelime.

VERİ
${facts}

Yalnızca şu biçimde JSON döndür, başka hiçbir şey yazma. "al" sıradaki en çok 3 alımdır${cards.size > 0 ? "" : '; kart olmadığı için "kart" null olsun'}:
{"kart":{"kod":"K1","neden":"..."},"al":[{"kod":"E1","neden":"..."}],"oyna":"...","dikkat":"..."}`;

  return { prompt, cards, items, facts, mode:snapshot.gameMode };
}

const fold = (text: string) => text.toLocaleLowerCase("tr").replace(/[’`´]/g, "'");
const escapeRe = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
const namePattern = (name: string) => new RegExp(`(?<![\\p{L}\\p{N}])${escapeRe(fold(name))}(?![\\p{L}\\p{N}])`, "u");

// Kısa adlar gündelik kelimelerle çakışır; yalnızca ayırt edici olanlar denetlenir.
const CHECKED_NAMES = [
  ...new Set([
    ...ITEMS.flatMap((i) => [i.nameTr, i.nameEn]).filter((n) => n.length >= 8),
    ...CHAMPIONS.map((c) => c.name).filter((n) => n.length >= 4),
  ]),
].map((name) => ({ name: fold(name), re: namePattern(name) }));

/** Verilmeyen bir eşya ya da şampiyon adını anan cümleleri atar. */
function keepGrounded(text: unknown, facts: string): { text: string; dropped: number } {
  if (typeof text !== "string") return { text: "", dropped: 0 };
  const known = fold(facts);
  const sentences = text.replace(/[*_#`]/g, "").trim().split(/(?<=[.!?])\s+/).filter(Boolean);
  const kept = sentences.filter((sentence) => {
    const folded = fold(sentence);
    return !CHECKED_NAMES.some(({ name, re }) => folded.includes(name) && re.test(folded) && !re.test(known));
  });
  return { text: kept.join(" "), dropped: sentences.length - kept.length };
}

/** Geçersiz ya da boş cevapta null döner; kullanıcıya ham model çıktısı gösterilmez. */
export function parseCoachReply(raw: string, request: CoachRequest): CoachAdvice | null {
  const start = raw.indexOf("{");
  const end = raw.lastIndexOf("}");
  if (start < 0 || end <= start) return null;
  let json: Record<string, unknown> | null;
  try {
    json = JSON.parse(raw.slice(start, end + 1));
  } catch {
    return null;
  }
  if (!json) return null;

  let dropped = 0;
  const clean = (value: unknown) => {
    if (typeof value==="string" && suggestsRemovedItem(value,request.mode)) {
      dropped++;
      return "";
    }
    const result = keepGrounded(value, request.facts);
    dropped += result.dropped;
    return result.text;
  };
  const choice = (value: unknown) => {
    const { kod, neden } = (value && typeof value === "object" ? value : {}) as { kod?: unknown; neden?: unknown };
    return { code: String(kod ?? "").trim().toUpperCase(), why: neden };
  };

  const cardChoice = choice(json.kart);
  const cardRec = request.cards.get(cardChoice.code);
  const seen = new Set<string>();
  const buys: CoachAdvice["buys"] = [];
  // Yalnızca sıra farkı ayrılık sayılmaz; motorun ilk üç alımında olması yeter.
  const engineTop = [...request.items.values()].slice(0, 3);
  for (const entry of Array.isArray(json.al) ? json.al : []) {
    const { code, why } = choice(entry);
    const rec = request.items.get(code);
    if (!rec || seen.has(code) || buys.length >= 3) continue;
    const candidate=findItem(rec.itemId);
    if (candidate && buys.some(b=>{const i=findItem(b.rec.itemId); return i && conflicts(i,candidate);})) {
      dropped++;
      continue;
    }
    seen.add(code);
    buys.push({ rec, why: clean(why), agrees: engineTop.includes(rec) });
  }
  const card = cardRec && { rec: cardRec, why: clean(cardChoice.why), agrees: cardChoice.code === "K1" };
  const play = clean(json.oyna);
  const danger = clean(json.dikkat);
  if (!card && buys.length === 0 && !play) return null;
  return { card, buys, play, danger, dropped };
}
