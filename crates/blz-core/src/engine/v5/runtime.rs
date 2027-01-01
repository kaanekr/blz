//! V5 zinciri (v5Runtime.js): engine -> carbon -> describe (combat_fit) -> gelecek aşamaları.
//! Carbon bağdaştırıcısı puanları değiştirir ama eski özeti devralır; overlay ve ayrıntı paneli son sayıları kullanır.
use super::types::*;
use super::{carbon, engine};
use crate::data::champions::lookup_champion;
use crate::data::items::{find_item, ItemKind};
use crate::engine::build_styles::{manual_path, style_label, BuildStyle};
use crate::engine::combat_fit::{CombatContext, Fight};
use crate::js::{clamp, desc, num, round};
use indexmap::IndexMap;
use std::collections::HashMap;
use std::sync::LazyLock;

fn grade_of(score: f64) -> &'static str {
    match score {
        s if s >= 88.0 => "S+",
        s if s >= 78.0 => "S",
        s if s >= 66.0 => "A",
        s if s >= 52.0 => "B",
        s if s >= 38.0 => "C",
        _ => "D",
    }
}

/// Alt tür, ortak SG/YG katkısını korur. Birden çok eşleşme üst üste puan getirmez.
fn specialty(style: Option<BuildStyle>, card: Option<&V5Augment>) -> bool {
    let Some(card) = card else { return false };
    if card.id == 3063 {
        return style == Some(BuildStyle::Lethality);
    }
    match style {
        Some(BuildStyle::Lethality) => card.gives("lethality") || card.wants("lethality"),
        Some(BuildStyle::Crit) => card.gives("crit") || card.wants("crit") || card.trigger_family == "crit_hit",
        Some(BuildStyle::Bruiser) => card.wants("hp") || card.gives("sustain") || card.gives("armor") || card.gives("mr"),
        _ => false,
    }
}

fn sort_and_lead(out: &mut RankOutput) {
    out.results.sort_by(|a, b| desc(a.score, b.score).then(a.id.cmp(&b.id)));
    out.best_id = out.results.first().map(|c| c.id);
    out.margin = match out.results.as_slice() {
        [best, second, ..] => best.score - second.score,
        _ => 0.0,
    };
}

static SWORD: LazyLock<Option<HashMap<String, f64>>> = LazyLock::new(|| {
    let values = get_coeff_record(1134)?.get("values")?.as_object()?;
    Some(values.iter().filter_map(|(k, v)| Some((k.clone(), v.as_f64()?))).collect())
});

/// `ap`: çıktının gösterdiği yuvarlanmış YG; yoksa (rankAll) yuvarlanmamışı hesaplanır.
fn describe(mut out: RankOutput, input: &RankInput, ap: Option<f64>) -> RankOutput {
    let champion = get_champion(&out.champ);
    let owned = &input.owned_augments;
    let stats = engine::compute_effective_stats(&out.champ, &out.path, out.level, &input.items, &input.bonus_stats, owned);
    let ap = ap.unwrap_or_else(|| carbon::enrich_stats_with_items(&stats, &input.items, owned).ap);
    let meta = |key: &String| lookup_champion(&[key]);
    let context = CombatContext::new(Fight {
        ap: Some(ap),
        crit_chance: stats.crit_chance * 100.0,
        total_ad: Some(stats.total_ad),
        max_hp: Some(stats.max_hp),
        attack_speed: stats.attack_speed,
        ability_haste: stats.ability_haste,
        bonus_hp: stats.bonus_hp,
        armor: stats.armor,
        mr: stats.mr,
        champ: lookup_champion(&[&out.champ]),
        abilities: champion.map(|c| c.abilities.clone()),
        attack_range: champion.map(|c| c.range),
        allies: input.allies.iter().map(meta).collect(),
        sword: SWORD.clone(),
        enemies: input.enemies.iter().map(meta).collect(),
        enemy_builds: Some(input.enemy_builds.clone()),
        level: out.level,
        path: Some(out.path.clone()),
        style: input.build_style.map(|s| s.as_str().to_string()),
        owned: owned.clone(),
        items: input.items.clone(),
        minutes: out.minutes,
    });
    let label = input.build_style.and_then(style_label);
    let mut adjusted = false;
    for r in &mut out.results {
        if !r.eligible {
            continue;
        }
        if r.id == 1134 && champion.is_some_and(|c| c.is_melee) {
            r.eligible = false;
            r.score = 0.0;
            r.score_range = [0.0, 0.0];
            r.grade = "D".into();
            r.summary = "Yalnız menzilli şampiyonlara sunulur.".into();
            r.math_lines = vec![r.summary.clone()];
            adjusted = true;
            continue;
        }
        if let Some(label) = label {
            let extra = if specialty(input.build_style, get_augment(r.id)) {
                f64::min(4.0, 100.0 - r.score)
            } else {
                0.0
            };
            let bonus = if extra != 0.0 {
                format!(" · özel uyum +{}", num(extra))
            } else {
                String::new()
            };
            r.math_lines.insert(0, format!("Seçilen dizilim · {label}{bonus}"));
            r.score += extra;
            r.score_range = r.score_range.map(|value| f64::min(100.0, value + extra));
            adjusted |= extra > 0.0;
        }
        if let Some(fit) = context.evaluate(r.id, r.score, r.bound_slot.as_deref()) {
            let change = fit.base - r.score;
            r.theoretical_score = Some(fit.base);
            r.realization = Some(fit.used);
            r.score = fit.score;
            r.score_range = r.score_range.map(|value| round(clamp(value + change, 0.0, 100.0) * fit.used));
            r.grade = grade_of(r.score).into();
            let mut lines = fit.details;
            lines.append(&mut r.math_lines);
            r.math_lines = lines;
            adjusted |= fit.score != fit.base || change != 0.0;
            if !fit.summary.is_empty() {
                r.summary = fit.summary;
                continue;
            }
        }
        if r.carbon.is_none() {
            continue;
        }
        let c = &r.components;
        let mut reasons: Vec<String> = Vec::new();
        if let Some(combo) = r.active_combos.first() {
            reasons.push(combo.label.clone());
        }
        if let Some(anti) = r.anti_hits.first() {
            reasons.push(format!("uyumsuz kombinasyon {}", anti.label));
        }
        if r.confidence == "belirsiz" || r.formula_mode == "bilgisi_yetersiz" {
            reasons.push("Etkileşim doğrulanmadı, puan tahmini".into());
        }
        let mut effects = [
            ("mekanik uyum", c.mechanic_fit),
            ("tetikleme", c.trigger_freq),
            ("eşyalar", c.item_contribution),
            ("oynanış", c.build_fit),
            ("rakipler", c.enemy_impact),
            ("uyumsuzluk", c.incompatibilities),
            ("gelecek potansiyeli", c.future_potential),
        ]
        .into_iter()
        .filter(|(_, v)| v.is_finite() && v.abs() >= 1.0)
        .collect::<Vec<_>>();
        effects.sort_by(|a, b| desc(a.1.abs(), b.1.abs()));
        for (name, value) in effects.into_iter().take(2) {
            let sign = if value > 0.0 { "+" } else { "" };
            reasons.push(format!("{name} {sign}{}", num(value)));
        }
        r.summary = if r.id == 1004 {
            r.math_lines
                .iter()
                .find(|line| line.contains("mühürlenir."))
                .cloned()
                .unwrap_or_else(|| std::mem::take(&mut r.summary))
        } else {
            std::iter::once(label.map_or_else(|| out.path.clone(), str::to_string))
                .chain(reasons)
                .collect::<Vec<_>>()
                .join(" · ")
        };
    }
    if adjusted {
        sort_and_lead(&mut out);
    }
    out
}

/// Senaryo varsayımları. Gelecek eşyaları satın alınmış saymadan seçilen
/// yolun ortalama niteliklerini ekle. Özel eşya pasiflerini uydurma.
fn growth(path: &str) -> Option<&'static [(&'static str, f64)]> {
    Some(match path {
        "Full AP" => &[("ap", 82.0), ("abilityHaste", 12.0), ("bonusHp", 60.0)],
        "Full AD" => &[("bonusAd", 52.0), ("abilityHaste", 8.0), ("bonusHp", 40.0)],
        "Full Tank" => &[("bonusHp", 460.0), ("armor", 18.0), ("mr", 18.0), ("abilityHaste", 10.0)],
        "Aşırı İyileştirme / Destek" => &[("ap", 40.0), ("bonusHp", 90.0), ("abilityHaste", 15.0)],
        _ => return None,
    })
}

type Route = IndexMap<&'static str, f64>;

fn growth_for(path: &str, style: Option<BuildStyle>) -> Option<Route> {
    let base = growth(path);
    let with = |extra: &[(&'static str, f64)]| -> Route {
        let mut route: Route = base.unwrap_or_default().iter().copied().collect();
        route.extend(extra.iter().copied());
        route
    };
    Some(match style {
        Some(BuildStyle::Lethality) => with(&[("lethality", 15.0)]),
        Some(BuildStyle::Crit) => with(&[("critChance", 0.20), ("attackSpeed", 0.1), ("abilityHaste", 2.0)]),
        Some(BuildStyle::OnHit) => [("bonusAd", 32.0), ("ap", 24.0), ("attackSpeed", 0.25), ("bonusHp", 40.0)]
            .into_iter()
            .collect(),
        Some(BuildStyle::Bruiser) if path == "Full AP" => [("ap", 62.0), ("abilityHaste", 14.0), ("bonusHp", 260.0)].into_iter().collect(),
        Some(BuildStyle::Bruiser) => [("bonusAd", 42.0), ("abilityHaste", 14.0), ("bonusHp", 260.0)]
            .into_iter()
            .collect(),
        _ => base?.iter().copied().collect(),
    })
}

struct Stage {
    units: f64,
    level: f64,
    minutes: f64,
    rows: HashMap<i64, CardResult>,
}

fn stat_name(key: &str) -> &'static str {
    match key {
        "ap" => "YG",
        "bonusAd" => "SG",
        "bonusHp" => "can",
        "lethality" => "zırh deşme",
        "critChance" => "% kritik",
        "attackSpeed" => "% saldırı hızı",
        _ => "",
    }
}

/// Carbon uygulamasının iki girişi: teklif edilen kartlar ya da bütün kartlar.
#[derive(Clone, Copy, PartialEq)]
enum Scope {
    Offers,
    All,
}

fn described(scope: Scope, input: &RankInput) -> RankOutput {
    let base = match scope {
        Scope::Offers => engine::rank(input),
        Scope::All => engine::rank_all_output(input),
    };
    let out = carbon::upgrade(base, input);
    // rankAll çıktısında effectiveStats özeti yoktur.
    let ap = match scope {
        Scope::Offers => out.effective_stats.get("ap").copied(),
        Scope::All => None,
    };
    describe(out, input, ap)
}

fn rank_over_time(scope: Scope, input: &RankInput) -> RankOutput {
    let manual = manual_path(input.build_style, &lookup_champion(&[&input.champ]));
    let overridden;
    let input = match manual {
        Some(path) => {
            overridden = RankInput {
                path: Some(path.into()),
                ..input.clone()
            };
            &overridden
        }
        None => input,
    };
    let mut out = described(scope, input);
    let Some(route) = growth_for(&out.path, input.build_style) else {
        return out;
    };
    if out.results.is_empty() {
        return out;
    }
    let held = input.items.iter().filter_map(|id| find_item(*id));
    let (mut finished, mut components) = (0.0, 0.0);
    for i in held {
        if matches!(i.kind, ItemKind::Legendary | ItemKind::Prismatic) || i.base_id == 3040 {
            finished += 1.0;
        }
        if i.kind == ItemKind::Component {
            components += i.cost;
        }
    }
    let capacity = f64::max(0.0, 5.0 - finished - components / 3000.0);
    let levels_left = f64::max(0.0, 18.0 - out.level);
    // Maçın biteceği dakikayı bilmeyiz. Gelişim alanı azaldıkça ve maç
    // uzadıkça tahmine daha az güven, dolu dizilime fazladan eşya ekleme.
    let progress = f64::max(capacity / 5.0, levels_left / 15.0);
    let remaining = (capacity * 4.0).max(levels_left / 0.8).min((23.0 - out.minutes).max(3.0)).min(20.0);
    let weight = 0.7 * (remaining / 12.0).min(progress.sqrt()).min(1.0);
    if weight == 0.0 || weight.is_nan() {
        return out;
    }
    let stages = [0.35, 0.8].map(|fraction| {
        let elapsed = remaining * fraction;
        let units = capacity.min(input.gold.max(0.0) / 3000.0 + elapsed / 4.0);
        let mut bonus_stats = input.bonus_stats.clone();
        for (&key, &amount) in &route {
            let mut prior = bonus_stats.get(key).copied().filter(|v| !v.is_nan()).unwrap_or(0.0);
            let value = if key == "attackSpeed" || key == "critChance" {
                if prior > 1.0 {
                    prior /= 100.0;
                }
                let total = prior + units * amount;
                if key == "critChance" {
                    total.min(1.0)
                } else if total > 1.0 {
                    total * 100.0
                } else {
                    total
                }
            } else {
                prior + units * amount
            };
            bonus_stats.insert(key.to_string(), value);
        }
        let future = RankInput {
            path: Some(out.path.clone()),
            bonus_stats,
            minutes: out.minutes + elapsed,
            level: f64::min(18.0, out.level + round(elapsed * 0.8)),
            ..input.clone()
        };
        let rows = described(scope, &future).results;
        Stage {
            units,
            level: future.level,
            minutes: round(future.minutes),
            rows: rows.into_iter().map(|row| (row.id, row)).collect(),
        }
    });
    let label = input
        .build_style
        .and_then(style_label)
        .map_or_else(|| out.path.clone(), str::to_string);
    let special = match input.build_style {
        Some(BuildStyle::Lethality) => Some("lethality"),
        Some(BuildStyle::Crit) => Some("critChance"),
        Some(BuildStyle::OnHit) => Some("attackSpeed"),
        Some(BuildStyle::Bruiser) => Some("bonusHp"),
        _ => None,
    };
    let keys: Vec<&str> = route.keys().next().copied().into_iter().chain(special).collect();
    // Aynı puana ikinci bir gelecek bonusu eklemek yerine zaman dilimlerini ağırlıklandır.
    for r in &mut out.results {
        if !r.eligible {
            continue;
        }
        let (Some(mid), Some(late)) = (stages[0].rows.get(&r.id), stages[1].rows.get(&r.id)) else {
            continue;
        };
        if !mid.eligible || !late.eligible {
            continue;
        }
        let mix = |a: f64, b: f64, c: f64| round((1.0 - weight) * a + weight * (0.55 * b + 0.45 * c));
        let current = r.score;
        r.current_score = Some(current);
        r.score = mix(current, mid.score, late.score);
        r.score_range = [0, 1].map(|i| mix(r.score_range[i], mid.score_range[i], late.score_range[i]));
        r.grade = grade_of(r.score).into();
        let forecasts: Vec<String> = stages
            .iter()
            .zip([mid.score, late.score])
            .map(|(s, score)| {
                let gain: Vec<String> = keys
                    .iter()
                    .map(|k| {
                        let name = stat_name(k);
                        let scale = if name.starts_with('%') { 100.0 } else { 1.0 };
                        let amount = route.get(k).copied().unwrap_or(f64::NAN);
                        format!("+{} {name}", num(round(s.units * amount * scale)))
                    })
                    .collect();
                format!(
                    "{}. dk, sv. {} ({}) → {}",
                    num(s.minutes),
                    num(s.level),
                    gain.join(", "),
                    num(score)
                )
            })
            .collect();
        let lines = [
            format!("Şimdi {} · {label} tahmini · {}", num(current), forecasts.join(" · ")),
            format!(
                "Şimdiki ağırlık %{}, gelecek %{} · Son puan {}",
                num(round(100.0 * (1.0 - weight))),
                num(round(100.0 * weight)),
                num(r.score)
            ),
        ];
        r.math_lines.splice(0..0, lines);
    }
    sort_and_lead(&mut out);
    out
}

/// Tam zincir: engine::rank -> carbon::upgrade -> describe (combat_fit) -> gelecek aşamaları (v5Runtime.js).
pub fn rank(input: &RankInput) -> RankOutput {
    rank_over_time(Scope::Offers, input)
}

/// `rank` ile aynı zincir, 241 kartın tamamı için (SamataV5.rankAll).
pub fn rank_all(input: &RankInput) -> RankOutput {
    rank_over_time(Scope::All, input)
}
