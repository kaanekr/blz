import { expect,it } from "vitest";
import { startSimulation } from "./simulation";
import { alternativeItems, recommendSituationalItems } from "./items";
import { analyzeEnemyThreats } from "./threats";
import { freezeDecision, replay, shadowSamples } from "./replay";
import { findItem } from "../data/itemCatalog";
import { benchmark } from "./compare";
import { countTokens } from "../services/coachUsage";

const start=()=>startSimulation("aram_mayhem","Caitlyn",["Lux","Ornn","Jinx","Riven","Karma"]);
it("keeps the team damage split independent of defensive purchases",()=>{
  for(const id of [1031,1057]){
    const s=start();
    const before=analyzeEnemyThreats(s).scores;
    for(const p of s.players.filter(p=>p.team!==s.activeTeam)){
      p.items.push({itemId:id,count:1,displayName:"",price:0});
      const after=analyzeEnemyThreats(s).scores;
      expect(after.apDamage).toBe(before.apDamage);
      expect(after.adDamage).toBe(before.adDamage);
    }
    const key=id===1031?"armorStack":"mrStack";
    expect(analyzeEnemyThreats(s).scores[key]).toBeGreaterThan(before[key]);
  }
});
it("rejects across the path and alternatives and honors an inventory-safe lock",()=>{
  const s=start(),t=analyzeEnemyThreats(s),base=recommendSituationalItems(s,[],t);
  const [a,b]=base.filter(x=>findItem(x.itemId)?.kind==="legendary");
  s.plan={locked:[b.itemId],rejected:[a.itemId]};
  const path=recommendSituationalItems(s,[],t);
  expect(path[0].itemId).toBe(b.itemId);
  expect([...path,...alternativeItems(s,[],t,path,null,200)].map(x=>x.itemId)).not.toContain(a.itemId);
});
it("replays the saved focus, inventory and choice independently of later state",()=>{
  const s=start(),focus=[s.players[1].riotId];
  const items=recommendSituationalItems(s,[],analyzeEnemyThreats(s,focus));
  const tick=structuredClone(freezeDecision(s,[],[],{},focus,items,[],null));
  s.currentGold=0;s.players[1].items=[];
  expect(tick.focus).toEqual(["1"]);
  expect(replay(tick,null).items).toEqual(tick.items);
});
it("uses equal targets and consumes owned components once",()=>{
  const s=start(),a=benchmark(s,[],findItem(3084));
  expect(a).toEqual(benchmark(s,[findItem(1011)!],findItem(3084)));
  expect(a.physical).toBeGreaterThan(benchmark(s,[]).physical);
  expect(benchmark(s,[],findItem(3031)).aa).toBeGreaterThan(a.aa);
  expect(benchmark(s,[],findItem(6655)).spell).toBeGreaterThan(a.spell);
});
it("isolates shadow observations and refuses missing windows",()=>{
  const ticks=Array.from({length:22},(_,i)=>{
    const s=start();s.gameTime=i*10;
    const p=s.players.find(p=>p.isActivePlayer)!;
    p.items=i<10?[]:[{itemId:3031,count:1,displayName:"",price:0}];
    return freezeDecision(s,[],[],{},[],[],[],null);
  });
  expect(shadowSamples(ticks.slice(0,13))).toEqual([]);
  expect(shadowSamples(ticks)).toMatchObject([{delta:0}]);
  expect(shadowSamples(ticks.filter((_,i)=>i!==5))).toEqual([]);
  const changed=structuredClone(ticks);
  changed[16].snapshot.buildStyle="tank";
  expect(shadowSamples(changed)).toEqual([]);
  const temporary=structuredClone(ticks);
  temporary[16].snapshot.players.find(p=>p.isActivePlayer)!.items=[];
  expect(shadowSamples(temporary)).toEqual([]);
  expect(ticks.every(t=>!t.snapshot.learned)).toBe(true);
});
it("measures skill coefficients and target resistance separately",()=>{
  const s=startSimulation("aram_mayhem","Sylas",["Lux","Ornn","Jinx","Riven","Karma"]);
  const read=()=>benchmark(s,[],findItem(6655)).skills;
  const base=benchmark(s,[]).skills;
  const w=(a:typeof base,k:string)=>a.find(r=>r.slot==="W"&&r.kind===k)!.value;
  const geared=read();
  expect(w(geared,"heal")).toBeGreaterThan(w(base,"heal"));
  expect(w(geared,"magic")).toBeGreaterThan(w(base,"magic"));
  s.players.filter(p=>p.team!==s.activeTeam).forEach(p=>p.items.push({itemId:1057,count:1,displayName:"",price:0}));
  expect(w(read(),"magic")).toBeLessThan(w(geared,"magic"));
  expect(w(read(),"heal")).toBe(w(geared,"heal"));
});
it("counts provider totals once including reasoning and preserves unknown usage",()=>{
  expect(countTokens({promptTokenCount:50,candidatesTokenCount:20,thoughtsTokenCount:10,totalTokenCount:80})?.total).toBe(80);
  expect(countTokens({prompt_tokens:40,completion_tokens:10})?.total).toBe(50);
  expect(countTokens({})).toBeNull();
});
