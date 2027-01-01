import { expect,it } from "vitest";
import { MOCK_SCENARIOS } from "../data/mockScenarios";
import { findItem } from "../data/itemCatalog";
import { matchFrame,ReviewLog } from "./review";
import { parseQuestionReply } from "./coachChat";

it("keeps purchases, removals and decisions with their original match time",()=>{
  const log=new ReviewLog();
  const start=matchFrame(MOCK_SCENARIOS[0].snapshot,[]);
  start.second=260;
  start.players[1].items=[{id:3802,name:"Kayıp Cilt",count:1,price:0}];
  log.observe(start);
  log.observe(start);
  expect(log.changes.length).toBeGreaterThan(0);
  expect(log.changes.every(c=>c.event==="ilk görüldü")).toBe(true);
  const later=structuredClone(start);
  later.second=302;
  later.players[1].items=[{id:3118,name:"Habaset",count:1,price:0}];
  later.picked=[{id:101,name:"Kart"}];
  log.observe(later);
  expect(log.changes).toContainEqual(expect.objectContaining({second:302,name:"Habaset",event:"envantere girdi"}));
  expect(log.changes.some(c=>c.event==="envanterden çıktı")).toBe(true);
  expect(log.changes.some(c=>c.event==="eklenti seçildi")).toBe(true);
  log.record(260,"item","1",start);
  log.record(302,"item","1",later);
  expect(log.decisions.map(d=>d.second)).toEqual([260]);
  expect(JSON.stringify(log)).not.toContain("riotId");
});

it("preserves refusals and checks inventory, conflicts and optional counters",()=>{
  const answer=(text:string)=>parseQuestionReply(text,"aram_mayhem",3748);
  for(const text of ["Fırsat ARAM mağazasında olmadığı için alamazsın. Youmuu al.","Opportunity (Fırsat) ARAM mağazasında bulunmadığı için alınamaz. Youmuu al."])
    expect(answer(text)).toBe(text);
  expect(answer("Kara Balta al. Sonra Fani Hatıratı veya Çivili Zırh al.")).toContain("Birlikte alınamaz");
  expect(answer("Kara Balta veya Fani Hatıratı al.")).not.toContain("Birlikte alınamaz");
  expect(parseQuestionReply("Fani Hatıratı al.","aram_mayhem",3748,[findItem(3071)!])).toContain("Birlikte alınamaz");
  expect(answer("Habaset sonrası Morellonomikon almalısın.")).toContain("Haşmetli Hydra");
  expect(answer("Çelikyürek olmaz, Çivili Zırh al.")).not.toContain("Çelikyürek ile başla");
});
