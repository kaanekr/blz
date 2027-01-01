import { expect, it } from "vitest";
import { AUGMENT_CATALOG, catalogForMode } from "../data/augmentCatalog";
import { MOCK_SCENARIOS } from "../data/mockScenarios";
import { canRecommendItem } from "../data/itemCatalog";
import { analyzeEnemyThreats } from "./threats";
import { coachTopics, matchedTopics, parseQuestionReply, questionPrompt } from "./coachChat";

const s=MOCK_SCENARIOS[1].snapshot;
const catalog=catalogForMode(AUGMENT_CATALOG,s.gameMode);
const topics=coachTopics(s.gameMode,catalog);
const ids=(q:string)=>matchedTopics(topics,q).map(t=>t.id);

it("ARAM koçunda kaldırılan eşyanın yerine geçerli maç önerisini verir",()=>{
  for(const mode of ["aram","aram_mayhem"] as const) {
    for(const answer of ["Fırsat al.","**Fırsat**’ı öneririm.","Önce Opportunity.","İlk eşyan Firsat olsun.","Youmuu → Fırsat → Serylda"]) {
      expect(parseQuestionReply(JSON.stringify({cevap:answer}),mode,3071)).toBe("Fırsat ARAM mağazasında yok. Bu maç için sıradaki büyük eşya önerim Kara Balta.");
    }
    expect(parseQuestionReply("Fırsat bulunca gir.",mode)).toBe("Fırsat bulunca gir.");
    expect(parseQuestionReply("Fırsat al.",mode,226701)).toBe("Fırsat ARAM mağazasında yok.");
    expect(canRecommendItem(6701,mode)).toBe(false);
    expect(canRecommendItem(226701,mode)).toBe(false);
  }
  expect(canRecommendItem(226701,"arena")).toBe(true);
  expect(parseQuestionReply("Fırsat al.","arena")).toBe("Fırsat al.");
});

it("resolves Turkish and English comparisons without matching unrelated cards",()=>{
  expect(ids("Çelik Yürek mi Liandry mi?")).toEqual([3084,6653]);
  expect(ids("Heartsteel")).toEqual([3084]);
  expect(ids("Luden mi Morello mu")).toEqual([6655,3165]);
  expect(ids("Evreka mı Mücevherli Eldiven mi?")).toEqual([1030,1048]);
});

it("uses current match facts and earlier subjects for a follow-up without leaking Riot IDs",()=>{
  const prompt=questionPrompt("İkinci eşya olarak?",[{question:"Çelikyürek ve Evreka olur mu?",answer:"Duruma bağlı."}],
    topics,s,[],[],catalog,analyzeEnemyThreats(s),{},new Map(),[]);
  expect(prompt).toContain("Çelikyürek");
  expect(prompt).toContain("Evreka!");
  expect(prompt).toContain('"sunuldu":false');
  expect(prompt).toContain("Brand");
  expect(prompt).not.toContain("KART SEÇENEKLERİ");
  for(const p of s.players)if(p.riotId)expect(prompt).not.toContain(p.riotId);
});

it("handles plain and JSON replies separately from the general coach",()=>{
  expect(parseQuestionReply('{"cevap":"İkinci al."}')).toBe("İkinci al.");
  expect(parseQuestionReply("İkinci al.")).toBe("İkinci al.");
  expect(parseQuestionReply('{"kart":null,"al":[]}')).toBe("");
});
