//! combat-preview.cjs: dist/Prizmatikler-v6.html. Motor tarayıcıya gömülemediği için seçilen
//! şampiyonların bütün dizilim/aşama/rakip sonuçları önceden hesaplanıp sayfaya yazılır.
use crate::combat::{champion_rows, rank_everything, BUILDS, SCENARIOS};
use crate::ten::escape;
use crate::util::*;
use blz_core::data::items::find_item;
use serde_json::{json, Map, Value};

const NAMES: [&str; 8] = ["AD", "Kritik", "İsabet", "Zırh deşme", "AP", "Dövüşçü", "Tank", "Destek"];
/// Sayfadaki aşama sırası: başlangıç, 10 dk, 20 dk.
const STAGES: [usize; 3] = [1, 0, 2];

const STYLE: &str = "body{background:#0e1522;color:#eee;font:16px system-ui;margin:3rem auto;max-width:820px;padding:0 14px}select,input,details{background:#182337;border:1px solid #304059;border-radius:8px;padding:12px;color:inherit;margin-bottom:5px}summary{display:grid;grid-template-columns:45px 1fr auto;cursor:pointer}summary:hover,span:last-child{color:#54ebcd}p{white-space:pre-line;color:#c2cfdf;line-height:1.6}small{color:#54ebcd}";

const SCRIPT: &str = r#"
const el = id => document.getElementById(id);
function draw(){
  const run = DATA.runs[[el("champ").value, el("style").value, el("stage").selectedIndex, el("enemy").selectedIndex].join("|")];
  el("info").textContent = "Örnek eşyalar · " + run.items;
  el("list").replaceChildren();
  let rank = 0;
  const data = run.rows.filter(r => DATA.cards[r[0]].tier === el("tier").value);
  for (const [id, eligible, score, summary, lines] of data.sort((a, b) => Number(b[1]) - Number(a[1]))) {
    const card = DATA.cards[id];
    if (eligible) rank++;
    if (!card.nameTr.toLocaleLowerCase("tr").includes(el("filter").value.toLocaleLowerCase("tr"))) continue;
    const row = document.createElement("details"), title = document.createElement("summary");
    for (const value of [eligible ? rank : "–", card.nameTr, eligible ? score : "Uyumsuz"]) {
      const cell = document.createElement("span"); cell.textContent = value; title.append(cell);
    }
    const notes = document.createElement("p");
    notes.textContent = [card.descTr, summary, ...lines].join("\n");
    row.append(title, notes); el("list").append(row);
  }
}
document.addEventListener("input", draw); draw();
"#;

pub fn run(args: &Args) -> Outcome {
    let rows = champion_rows(args)?;
    let mut wanted = args.values("--champ");
    if wanted.is_empty() {
        wanted = vec!["kalista"];
    }
    let mut cards = Map::new();
    let mut runs = Map::new();
    let mut champ_options = String::new();
    for champ in &wanted {
        let (key, name) = rows
            .iter()
            .find(|(key, _)| key == champ)
            .ok_or_else(|| format!("bilinmeyen şampiyon: {champ}"))?;
        champ_options.push_str(&format!("<option value=\"{}\">{}</option>", escape(key), escape(name)));
        for (style, items) in BUILDS {
            for (stage, &scenario) in STAGES.iter().enumerate() {
                let (level, minutes, _) = SCENARIOS[scenario];
                let held: &[i64] = if minutes != 0.0 { items } else { &[] };
                let names: Vec<String> = held
                    .iter()
                    .map(|id| find_item(*id).map_or_else(|| id.to_string(), |i| i.name_tr.clone()))
                    .collect();
                let label = if names.is_empty() {
                    "Henüz eşya yok".into()
                } else {
                    names.join(", ")
                };
                for (enemy, (_, _, enemies)) in SCENARIOS.iter().enumerate() {
                    let out = rank_everything(key, style, level, minutes, enemies, held)?;
                    let list: Vec<Value> = out
                        .results
                        .iter()
                        .map(|r| {
                            cards
                                .entry(r.id.to_string())
                                .or_insert_with(|| json!({ "nameTr": r.name_tr, "descTr": r.desc_tr, "tier": r.tier }));
                            json!([r.id, r.eligible, jnum(r.score), r.summary, r.math_lines])
                        })
                        .collect();
                    runs.insert(format!("{key}|{style}|{stage}|{enemy}"), json!({ "items": label, "rows": list }));
                }
            }
        }
    }
    let styles: String = BUILDS
        .iter()
        .zip(NAMES)
        .map(|((style, _), name)| {
            let selected = if *style == "on_hit" { " selected" } else { "" };
            format!("<option value=\"{style}\"{selected}>{name}</option>")
        })
        .collect();
    let data = stringify(json!({ "cards": cards, "runs": runs })).replace("</", "<\\/");
    let html = format!(
        r#"<!doctype html><html lang="tr"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>BLZ · Prizmatikler</title><style>{STYLE}</style>
<small>BLZ 6.2 · ÖNİZLEME</small><h1>Eklenti sıralaması</h1>
<select aria-label="Eklenti türü" id="tier"><option value="Prismatic">Prizmatik</option><option value="Silver">Gümüş</option><option value="Gold">Altın</option></select>
<p>Örnek maç tahmini. Dizilimle birlikte eşyalar da değişir. Hesabı görmek için satırı aç.</p>
<select aria-label="Şampiyon" id="champ">{champ_options}</select>
<select aria-label="Dizilim" id="style">{styles}</select>
<select aria-label="Aşama" id="stage"><option>Başlangıç · Sv 3</option><option selected>10 dk · Sv 12</option><option>20 dk · Sv 18</option></select>
<select aria-label="Rakipler" id="enemy"><option>Lux, Jinx, Jax, Garen, Ornn</option><option>Lux, Jinx, Xerath, Ashe, Ziggs</option><option>Amumu, Shen, Malphite, Zac, Sejuani</option></select>
<p id="info"></p><input id="filter" placeholder="Eklenti ara"><section id="list"></section>
<script>const DATA={data};{SCRIPT}</script></html>"#
    );
    let path = args.root().join("dist/Prizmatikler-v6.html");
    write_text(&path, &html)?;
    println!("{}", path.display());
    Ok(())
}
