import {it,expect,vi} from "vitest";
import {metered,usage,capKey} from "./coachUsage";

it("blocks a zero cap and accounts for overlapping requests without calling a provider",async()=>{
  const db=new Map<string,string>();
  vi.stubGlobal("localStorage",{getItem:(k:string)=>db.get(k),setItem:(k:string,v:string)=>db.set(k,v)});
  vi.stubGlobal("window",new EventTarget());
  try{
    const send=vi.fn(async()=>({ok:true,advice:"",error:null,usage:{prompt_tokens:4,completion_tokens:6}}));
    db.set(capKey("off"),"0");
    await expect(metered("off","",send)).rejects.toThrow();
    expect(send).not.toHaveBeenCalled();
    await Promise.all([metered("local","test",send),metered("local","test",send)]);
    expect(usage("local")).toMatchObject({requests:2,total:20,unknown:0,estimatedInput:0});
    expect(usage("off").requests).toBe(0);
  }finally{vi.unstubAllGlobals();}
});
