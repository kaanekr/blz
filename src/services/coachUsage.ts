import type { LlmAdviceResponse } from "../types/game";
const day=()=>new Date().toLocaleDateString("sv-SE");
const key=(p:string)=>"blz.calls."+p;
export const capKey=(p:string)=>"blz.limit."+p;
export const cap=(p:string)=>Number(localStorage.getItem(capKey(p))??30);
export function usage(p:string){
  const blank={day:day(),requests:0,input:0,output:0,thinking:0,total:0,unknown:0,estimatedInput:0};
  const v=JSON.parse(localStorage.getItem(key(p))||"null");
  return (v?.day===blank.day?v:blank) as typeof blank;
}
export function countTokens(u:NonNullable<LlmAdviceResponse["usage"]>){
  const input=u.promptTokenCount??u.prompt_tokens, output=u.candidatesTokenCount??u.completion_tokens;
  const thinking=u.thoughtsTokenCount??0;
  const total=u.totalTokenCount??u.total_tokens??(input+output+thinking);
  return Number.isFinite(total)?{input:input??0,output:output??0,thinking,total}:null;
}
export async function metered(provider:string,prompt:string,send:()=>Promise<LlmAdviceResponse>){
  let v=usage(provider);
  if(v.requests>=cap(provider))throw Error("Bu sağlayıcının günlük soru sınırı doldu.");
  v.requests++;
  v.unknown++;
  v.estimatedInput+=Math.ceil(prompt.length/4);
  const write=()=>{localStorage.setItem(key(provider),JSON.stringify(v));window.dispatchEvent(new Event("blz-usage"));};
  write();
  const r=await send();
  const t=r.usage&&countTokens(r.usage);
  if(t && day()===v.day){
    v=usage(provider);
    v.input+=t.input;v.output+=t.output;v.thinking+=t.thinking;v.total+=t.total;
    v.unknown--;v.estimatedInput-=Math.ceil(prompt.length/4);
    write();
  }
  return r;
}
