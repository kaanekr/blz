import type { GameMode } from "../types/game";
import { findItem, shopPool, type CatalogItem } from "../data/itemCatalog";

const isAram = (mode: GameMode) => mode==="aram" || mode==="aram_mayhem";
export const aramShopRule = (mode: GameMode) =>
  isAram(mode) ? "Fırsat (Opportunity) ARAM mağazasında yok. Satın almayı önerme." : "";

// Gündelik “fırsat bulunca” gibi ifadeler eşya adıyla karışmamalı.
export function suggestsRemovedItem(text: string, mode: GameMode) {
  if (!isAram(mode)) return false;
  const plain=text.toLocaleLowerCase("tr").replace(/ı/g,"i").replace(/[*_`]/g,"")
    .replace(/\bfirsat(?:i|ini)?\s+(?:bul|yakal|kolla|ver|yarat|doğ|çikarsa|olur|bekle|ara|gör|tani|pencere|değerlendir|kaçir|gel)\p{L}*/gu,"")
    .replace(/\b(?:bir|bu|her|iyi|güzel) firsat(?:i|ta|tir)?\b/gu,"");
  const mentions=plain.matchAll(/(?<!\p{L})(?:opportunity|firsat)(?:['’]?(?:i|a|in|la|tan|ta|tir|ini|ina))?(?!\p{L})/gu);
  for (const m of mentions) {
    const after=plain.slice(m.index!+m[0].length).replace(/^\)/,"");
    if (/^\s*(?:\(firsat\)|\(opportunity\))?\s*(?:(?:bu modda|aram['’]?da|aram|mağazada|mağazasinda|mağazadan|artik|bu maçta)\s+)*(?:yok|bulunm|olmadi|alinam|alamaz|alma\b|kaldiril|mevcut değil|aksine|yerine|önermiyorum)/u.test(after)) continue;
    return true;
  }
  return false;
}

export function conflicts(a:CatalogItem,b:CatalogItem) {
  return a.baseId!==b.baseId && a.groups.some(g=>b.groups.includes(g));
}

const fold=(s:string)=>s.toLocaleLowerCase("tr").normalize("NFD").replace(/[\u0300-\u036f]/g,"").replace(/ı/g,"i").replace(/[^a-z0-9]+/g," ").trim();

/** Serbest metinde yalnız tam eşya adlarıyla karar ver. */
export function checkPurchases(text:string,mode:GameMode,owned:CatalogItem[],fallback?:number) {
  if (!isAram(mode)) return text;
  const answer=text.replace(/Ölümlü Hatırat(?:ı)?/gu,"Fani Hatıratı").replace(/Aytaşı Yenileyici/gu,"Dinçleştirici Aytaşı").replace(/Manamune/g,"Manaveren");
  const words=" "+fold(answer)+" ";
  const mentioned=shopPool(mode).filter(i=>[i.nameTr,i.nameEn].some(name=>words.includes(" "+fold(name)+" ")));
  const next=fallback ? findItem(fallback) : undefined;
  const alternative=next && shopPool(mode).includes(next) ? " Motorun önerisi "+next.nameTr+"." : "";
  for (const item of mentioned) {
    const other=owned.find(i=>conflicts(item,i)) ?? mentioned.find(i=>conflicts(item,i));
    if (other && !/birlikte alınamaz|birlikte alamaz|aynı grupta/iu.test(answer) &&
      ![item,other].some((a,i)=>words.includes(" "+fold(a.nameTr)+" yerine "+fold((i?item:other).nameTr)+" ") ||
        ["veya","ya da"].some(op=>words.includes(" "+fold(a.nameTr)+" "+op+" "+fold((i?item:other).nameTr)+" "))))
      return item.nameTr+" ve "+other.nameTr+" aynı grupta. Birlikte alınamaz."+alternative;
  }
  if (mode!=="aram_mayhem") return answer;
  const first=fold(answer.split(/[.!?]/)[0]);
  const primary=mentioned.filter(i=>first.includes(fold(i.nameTr))||first.includes(fold(i.nameEn)));
  if(primary.some(i=>i.passives.includes("cleanse"))) return "Tek kullanımlık arındırmayı ana sıraya koyma."+alternative;
  if(primary.some(i=>i.passives.includes("anti_heal")) && !/gerekiyorsa|gerekirse| alma\b|önermiyorum|isteğe bağlı|durumsal|yerine/iu.test(answer.split(/[.!?]/)[0])) {
    return "Ağır Yara’yı takımda kimse uygulamıyorsa ve iyileşme sorun oluyorsa değerlendir."+alternative;
  }
  return answer;
}
