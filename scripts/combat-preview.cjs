require("node:fs").mkdirSync("dist", { recursive: true });
const es = require("esbuild");
const fs = require("node:fs");
const {rows} = require("../src/data/generated/champions.json");
const bundle = es.buildSync({entryPoints:["src/engine/v5Runtime.js"],bundle:true,
  write:false,platform:"browser",minify:true}).outputFiles[0].text;
function render(){
  const el = id => document.getElementById(id);
  const v = globalThis.SamataV5;
  const builds = {ad:[3072],crit:[3031,3006],on_hit:[3153,3006,3124],lethality:[3142],
    ap:[6655,3089,3020],bruiser:[3071],tank:[3190,3111,3109],support:[6617]};
  const names = ["AD","Kritik","İsabet","Zırh deşme","AP","Dövüşçü","Tank","Destek"];
  for(const [i,b] of Object.keys(builds).entries()) el("style").add(new Option(names[i],b));
  el("style").value="on_hit";
  el("champ").value="kalista";
  function draw(){
    const champ=el("champ").value, buildStyle=el("style").value;
    const [level,minutes]=[[3,0],[12,10],[18,20]][el("stage").selectedIndex];
    const items=minutes ? builds[buildStyle] : [];
    const enemies=[["lux","jinx","jax","garen","ornn"],["lux","jinx","xerath","ashe","ziggs"],["amumu","shen","malphite","zac","sejuani"]][el("enemy").selectedIndex];
    el("info").textContent="Örnek eşyalar · "+(items.map(i=>v.findItem(i)?.nameTr || i).join(", ")||"Henüz eşya yok");
    const data=v.rankAll({champ,buildStyle,level,minutes,items,enemies}).results.filter(r=>r.tier===el("tier").value);
    el("list").replaceChildren();
    let rank=0;
    for(const r of data.sort((a,b)=>Number(b.eligible)-Number(a.eligible))){
      if(r.eligible)rank++;
      if(!r.nameTr.toLocaleLowerCase("tr").includes(el("filter").value.toLocaleLowerCase("tr")))continue;
      const row=document.createElement("details"),title=document.createElement("summary");
      for(const value of [r.eligible?rank:"–",r.nameTr,r.eligible?r.score:"Uyumsuz"]){
        const cell=document.createElement("span");cell.textContent=value;title.append(cell);
      }
      const notes=document.createElement("p");
      notes.textContent=[r.descTr,r.summary,...r.mathLines||[]].join("\n");
      row.append(title,notes);el("list").append(row);
    }
  }
  document.addEventListener("input",draw);draw();
}
const html=`<!doctype html><html lang="tr"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>BLZ · Prizmatikler</title><style>body{background:#0e1522;color:#eee;font:16px system-ui;margin:3rem auto;max-width:820px;padding:0 14px}select,input,details{background:#182337;border:1px solid #304059;border-radius:8px;padding:12px;color:inherit;margin-bottom:5px}summary{display:grid;grid-template-columns:45px 1fr auto;cursor:pointer}summary:hover,span:last-child{color:#54ebcd}p{white-space:pre-line;color:#c2cfdf;line-height:1.6}small{color:#54ebcd}</style>
<small>BLZ 6.2 · ÖNİZLEME</small><h1>Eklenti sıralaması</h1>
<select aria-label="Eklenti türü" id="tier"><option value="Prismatic">Prizmatik</option><option value="Silver">Gümüş</option><option value="Gold">Altın</option></select>
<p>Örnek maç tahmini. Dizilimle birlikte eşyalar da değişir. Hesabı görmek için satırı aç.</p>
<select aria-label="Şampiyon" id="champ">${rows.map(r=>'<option value="'+r.key+'">'+r.name+'</option>').join("")}</select>
<select aria-label="Dizilim" id="style"></select>
<select aria-label="Aşama" id="stage"><option>Başlangıç · Sv 3</option><option selected>10 dk · Sv 12</option><option>20 dk · Sv 18</option></select>
<select aria-label="Rakipler" id="enemy"><option>Lux, Jinx, Jax, Garen, Ornn</option><option>Lux, Jinx, Xerath, Ashe, Ziggs</option><option>Amumu, Shen, Malphite, Zac, Sejuani</option></select>
<p id="info"></p><input id="filter" placeholder="Eklenti ara"><section id="list"></section>
<script>${bundle.replace(/<\/script/gi,"<\\/script")}</script><script>(${render})();</script></html>`;
fs.writeFileSync("dist/Prizmatikler-v6.html",html);
