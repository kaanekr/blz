//! audit-ten.cjs: sabit 10 şampiyonluk V5 örneği.
use crate::util::*;
use blz_core::data::items::find_item;
use blz_core::engine::build_styles::BuildStyle;
use blz_core::engine::v5::engine::compute_effective_stats;
use blz_core::engine::v5::runtime::rank;
use blz_core::engine::v5::types::{get_champion, CardResult, RankInput, DATA};
use std::collections::HashMap;

type Case = (&'static str, &'static str, [i64; 3]);

const CASES: [Case; 10] = [
    ("rell", "tank", [3190, 3111, 3109]),
    ("twitch", "on_hit", [3153, 3006, 3124]),
    ("zaahen", "bruiser", [3071, 3111, 6610]),
    ("kindred", "crit", [6672, 3006, 3031]),
    ("ashe", "on_hit", [3153, 3006, 3124]),
    ("renekton", "bruiser", [3071, 3111, 6610]),
    ("sivir", "crit", [3508, 3006, 3031]),
    ("brand", "ap", [6653, 3020, 3116]),
    ("irelia", "bruiser", [3153, 3111, 3071]),
    ("leblanc", "ap", [6655, 3020, 4646]),
];

const STYLE: &str = "body{max-width:800px;margin:3em auto;padding:10px;font:16px system-ui;background:#101926;color:white}summary{cursor:pointer;padding:13px;background:#203249;border-radius:8px;margin:5px 0}details details{margin-left:14px}details details summary{background:#162638}b{float:right;color:#65e8cc}p{white-space:pre-line;line-height:1.6;color:#c4d4e5}";

pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub fn run(args: &Args) -> Outcome {
    let mixed: Vec<String> = ["lux", "jinx", "jax", "garen", "ornn"].map(String::from).to_vec();
    let mut checked = 0;
    let mut report: Vec<String> = Vec::new();
    for (i, (champ, style, items)) in CASES.iter().enumerate() {
        let tier = if i % 2 == 1 { "Prismatic" } else { "Silver" };
        let offers: Vec<i64> = DATA.augments.iter().filter(|a| a.tier == tier).map(|a| a.id).collect();
        let query = RankInput {
            champ: (*champ).into(),
            build_style: Some(BuildStyle::parse(style).ok_or("bilinmeyen dizilim")?),
            items: items.to_vec(),
            level: 12.0,
            minutes: 10.0,
            enemies: mixed.clone(),
            offers,
            ..RankInput::default()
        };
        let rows = rank(&query).results;
        // Bütün eklentilerle sıralamada aynı kartlar aynı puanı almalı.
        let everything = RankInput {
            offers: DATA.augments.iter().map(|a| a.id).collect(),
            ..query.clone()
        };
        let all: Vec<CardResult> = rank(&everything).results.into_iter().filter(|r| r.tier == tier).collect();
        ensure!(rows.len() == if i % 2 == 1 { 72 } else { 71 }, "{champ}: {} kart", rows.len());
        let pairs = |list: &[CardResult]| list.iter().map(|r| (r.id, r.score)).collect::<Vec<_>>();
        ensure!(pairs(&rows) == pairs(&all), "{champ}: teklif listesine göre puan değişti");
        for (j, r) in rows.iter().enumerate() {
            let limit = if j > 0 { rows[j - 1].score } else { 100.0 };
            ensure!(
                r.score.fract() == 0.0 && r.score >= 0.0 && r.score <= limit,
                "{champ}: geçersiz puan {} ({})",
                r.score,
                r.id
            );
            checked += 1;
        }
        let get = |id: i64| rows.iter().find(|r| r.id == id).ok_or_else(|| format!("{champ}: kart yok {id}"));
        let champion = get_champion(champ).ok_or_else(|| format!("şampiyon yok: {champ}"))?;
        if i % 2 == 1 {
            ensure!(get(1134)?.eligible != champion.is_melee, "{champ}: 1134 menzil kuralı");
        } else {
            let bonus = HashMap::new();
            let stats = compute_effective_stats(champ, "Full AD", 12.0, items, &bonus, &[]);
            let after = compute_effective_stats(champ, "Full AD", 12.0, items, &bonus, &[3063]);
            ensure!(after.bonus_hp == 0.0, "{champ}: 3063 sonrası ek can");
            ensure!(
                (after.lethality - stats.lethality - stats.bonus_hp * 0.05 - 10.0 - 15.0 * 11.0 / 17.0).abs() < 0.001,
                "{champ}: 3063 zırh deşme"
            );
            ensure!(
                get(1080)?.math_lines.iter().any(|s| s.contains("olasılık") && s.contains("EHP")),
                "{champ}: 1080 hesap satırı"
            );
        }
        let top = rows.first().ok_or("boş sonuç")?;
        println!("{champ} {tier} {} {}", top.name_tr, blz_core::js::num(top.score));
        let title = format!("{} · {}", champion.name, if i % 2 == 1 { "Prizmatik" } else { "Gümüş" });
        let held: Vec<String> = items
            .iter()
            .map(|id| {
                find_item(*id)
                    .map(|it| escape(&it.name_tr))
                    .ok_or_else(|| format!("eşya yok: {id}"))
            })
            .collect::<Result<_, _>>()?;
        let mut ordered: Vec<&CardResult> = rows.iter().collect();
        ordered.sort_by_key(|r| !r.eligible);
        let mut n = 0;
        let body: String = ordered
            .iter()
            .map(|r| {
                let number = if r.eligible {
                    n += 1;
                    format!("{n}. ")
                } else {
                    String::new()
                };
                let score = if r.eligible { blz_core::js::num(r.score) } else { "Uyumsuz".into() };
                let mut lines = vec![r.desc_tr.clone(), r.summary.clone()];
                lines.extend(r.math_lines.iter().cloned());
                format!(
                    "<details><summary>{number}{} <b>{score}</b></summary><p>{}</p></details>",
                    escape(&r.name_tr),
                    escape(&lines.join("\n"))
                )
            })
            .collect();
        report.push(format!(
            "<details><summary>{} — {} · {}</summary><p>{}</p>{body}</details>",
            escape(&title),
            escape(&top.name_tr),
            blz_core::js::num(top.score),
            held.join(" · ")
        ));
    }
    ensure!(checked == 715, "715 yerine {checked} puan denetlendi");
    if args.flag("--report") {
        let html = format!(
            "<!doctype html><html lang=\"tr\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>BLZ · 10 şampiyon</title><style>{STYLE}</style><h1>10 şampiyon · 715 eklenti puanı</h1><p>BLZ 6.2 · 10. dakika · Seviye 12 · Önceden alınmış eklenti yok<br>Rakipler Lux, Jinx, Jax, Garen ve Ornn. Puanlar simülasyon tahminidir.<br>Her şampiyonu ve eklentiyi açarak hesaplamayı inceleyebilirsin.</p>{}</html>",
            report.concat()
        );
        write_text(&args.root().join("dist/10-sampiyon-v6.2.html"), &html)?;
    }
    Ok(())
}
