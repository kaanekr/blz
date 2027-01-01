import type { LiveGameSnapshot } from "../types/game";

// A missed HTTP poll is not a match boundary. Never invent a match on startup.
export function scanSession(last:LiveGameSnapshot|null,next:LiveGameSnapshot,now:number,queue?:string|null){
  if(next.connected && next.activeChampion && next.players.some(p=>p.isActivePlayer)){
    const same=last?.activeChampion===next.activeChampion && next.gameTime>=last.gameTime-30;
    const mode=queue==="aram_mayhem" || (same && last?.gameMode==="aram_mayhem");
    return mode && ["aram","unknown"].includes(next.gameMode)?{...next,gameMode:"aram_mayhem" as const}:next;
  }
  if(!last?.connected)return next;
  if(next.activeChampion && next.activeChampion!==last.activeChampion)return next;
  const staleSince=last.staleSince??now;
  if(!next.gameWindowOpen && now-staleSince>=5000)return next;
  return {...last,staleSince,gameWindowOpen:next.gameWindowOpen,error:next.error};
}
