import { expect,it } from "vitest";
import { scanSession } from "./scanSession";
import { startSimulation } from "./simulation";

const live=startSimulation("aram_mayhem","Ziggs",["Lux"]);
const lost={...live,connected:false,activeChampion:"",players:[],gameWindowOpen:true};
it("retains the confirmed card catalog when LCU and game data drop separately",()=>{
  const raw={...live,gameMode:"aram" as const,gameTime:300};
  const confirmed=scanSession(null,raw,0,"aram_mayhem");
  const stale=scanSession(confirmed,lost,5);
  expect(scanSession(stale,raw,10,"unknown").gameMode).toBe("aram_mayhem");
  expect(scanSession(stale,{...raw,gameTime:1},15).gameMode).toBe("aram");
});
it("keeps the last observed context during a live API outage, not on startup",()=>{
  expect(scanSession(null,lost,1)).toBe(lost);
  const stale=scanSession(live,lost,100);
  expect(stale.staleSince).toBe(100);
  const later=scanSession(stale,lost,60000);
  expect(later.activeChampion).toBe(live.activeChampion);
  expect(later.gameTime).toBe(live.gameTime);
  expect(later.staleSince).toBe(100);
  expect(scanSession(later,live,60005)).toBe(live);
});
it("survives one missing window but releases a closed match",()=>{
  const ended={...lost,gameWindowOpen:false};
  const stale=scanSession(live,ended,10);
  expect(stale.connected).toBe(true);
  expect(scanSession(stale,ended,5010)).toBe(ended);
  const next=startSimulation("arena","Jhin",["Karma"]);
  expect(scanSession(stale,next,20)).toBe(next);
});
