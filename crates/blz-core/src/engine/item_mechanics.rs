//! Mayhem-only purchase rules. A stat appearing in a tooltip is not necessarily a shopping goal.
use super::items::ItemContext;
use crate::data::augments::{augment_catalog, augment_profile, catalog_for_mode, AugmentProfile};
use crate::data::items::{
    CatalogItem, ItemKind, RawStats,
    StatKey::{self, *},
};
use crate::types::{AugmentCatalogEntry, CardKind, GameMode};
use std::{
    collections::HashMap,
    sync::{Arc, LazyLock},
};

static RULES: LazyLock<HashMap<i64, Vec<String>>> =
    LazyLock::new(|| serde_json::from_str(include_str!("item_rules.json")).expect("invalid item rules"));
static NAMES: LazyLock<HashMap<i64, String>> = LazyLock::new(|| {
    catalog_for_mode(augment_catalog(), GameMode::AramMayhem)
        .into_iter()
        .map(|a| (a.id, a.api_name))
        .collect()
});
fn rule(a: &AugmentCatalogEntry, mode: GameMode) -> Option<&'static Vec<String>> {
    if mode != GameMode::AramMayhem
        || a.mode.as_deref() == Some("arena")
        || a.kind.unwrap_or_default() != CardKind::Augment
        || NAMES.get(&a.id) != Some(&a.api_name)
    {
        return None;
    }
    RULES.get(&a.id)
}
pub fn has_rule(a: &AugmentCatalogEntry, mode: GameMode) -> bool {
    rule(a, mode).is_some()
}
pub fn reason(id: i64) -> Option<&'static str> {
    RULES.get(&id)?.first().map(String::as_str)
}
pub fn item_profile(a: &AugmentCatalogEntry, mode: GameMode) -> Arc<AugmentProfile> {
    let mut p = augment_profile(a);
    let Some(row) = rule(a, mode) else { return p };
    if row.iter().any(|t| t == "special") {
        return p;
    }
    let profile = Arc::make_mut(&mut p);
    profile.wants.retain(|w| row.iter().skip(1).any(|x| x == w));
    profile.item_ids = row
        .iter()
        .skip(1)
        .filter(|_| a.id != 1047)
        .filter_map(|t| t.strip_prefix("id:")?.parse().ok())
        .collect();
    if row.len() < 2 || row[1] == "unknown" {
        profile.needs.clear();
        profile.effects.clear();
    }
    p
}
fn has(ctx: &ItemContext, id: i64) -> bool {
    ctx.picked.iter().any(|a| a.id == id && has_rule(a, ctx.snapshot.game_mode))
}
pub fn crit_grant(ctx: &ItemContext) -> f64 {
    if ctx.signals.is_none() {
        return 0.0;
    }
    ctx.picked
        .iter()
        .filter(|a| has_rule(a, ctx.snapshot.game_mode))
        .map(|a| match a.id {
            1047 => 50.0,
            1048 => 25.0 + 0.045 * ctx.inventory.iter().map(|i| i.stats.val(Ap)).sum::<f64>(),
            1077 | 1080 | 1092 | 1118 | 1328 | 1415 | 3123 => 25.0,
            _ => 0.0,
        })
        .sum()
}
/// Price only the converted stat, never both input and output.
pub fn effective_stats(item: &CatalogItem, ctx: &ItemContext) -> RawStats {
    let mut s = item.stats.clone();
    if ctx.signals.is_none() || ctx.picked.is_empty() {
        return s;
    }
    let mut convert = |from: StatKey, to: StatKey, factor: f64| {
        if let Some(n) = s.0.shift_remove(from.as_str()) {
            *s.0.entry(to.as_str().to_owned()).or_default() += n * factor
        }
    };
    match (has(ctx, 1205), has(ctx, 1206)) {
        (true, false) => convert(Ad, Ap, Ad.gold() / Ap.gold()),
        (false, true) => convert(Ap, Ad, 0.6),
        _ => (),
    }
    if has(ctx, 2018) {
        convert(As, Haste, As.gold() / Haste.gold())
    }
    if has(ctx, 3063) {
        convert(Hp, Lethality, 0.05)
    }
    if has(ctx, 3059) {
        convert(Mana, Ap, 0.1)
    }
    s
}
fn cap(x: f64) -> f64 {
    x.clamp(0.0, 1.0)
}
fn yes(b: bool) -> f64 {
    u8::from(b) as f64
}
fn strength(tag: &str, item: &CatalogItem, ctx: &ItemContext, id: i64) -> f64 {
    let w = &ctx.build.weights;
    let s = |k| item.stats.val(k);
    let p = |k: &str| item.has_passive(k);
    let base = item.base_id;
    if let Some(raw) = tag.strip_prefix("id:") {
        return yes(raw.parse() == Ok(base));
    }
    match tag {
        "hpConversion" => return yes(!has(ctx, 3063) && ((base == 4633 && w[Ap] >= 0.6) || (base == 2501 && w[Ad] >= 0.6))),
        "cooldown" => {
            return yes(["lifeline", "spellblade", "stasis", "spell_shield", "anti_burst"]
                .into_iter()
                .any(p)
                || item.desc_tr.to_lowercase().contains("bekleme süresi"))
        }
        "first" => return yes(!ctx.inventory.iter().any(|i| i.kind == ItemKind::Legendary) && s(Mana) == 0.0 && s(Ap).max(s(Ad)) >= 45.0),
        "burst" => {
            return (cap(s(MagicPen) / 12.0) * w[Ap])
                .max(cap(s(Lethality) / 15.0) * w[Ad])
                .max(yes(p("spellblade")) * ctx.build.passives.spellblade)
        }
        "slow" => return yes(matches!(base, 3116 | 6694 | 6662)),
        "shield" | "sustain" if matches!(id, 1005 | 1076 | 1095 | 1141 | 2004) => {
            if !p("ally") {
                return 0.0;
            }
            if s(HealPower) > 0.0 {
                return s(HealPower);
            }
            return yes(p("shield") || base == 4011);
        }
        // 6.14.6 uses the first nonzero sustain amount. Synergy caps the combined bonus.
        "sustain" => {
            return [s(Lifesteal), s(Omnivamp), s(HealPower)]
                .into_iter()
                .find(|n| *n > 0.0)
                .unwrap_or_else(|| yes(base == 4633 || p("heal_amp")))
        }
        "shield" => return yes(p("shield") || p("lifeline")),
        "attack" => return cap(s(As) / 40.0) * ctx.build.attack_reliance,
        "ability" => return cap(s(Haste) / 20.0) * ctx.build.ability_reliance,
        "ult_haste" if id != 1004 && has(ctx, 1004) => return 0.0,
        "on_hit" if id == 3086 => return yes(p("on_hit")) * 0.5,
        _ => (),
    }
    let Some(k) = StatKey::parse(tag) else { return yes(p(tag)) };
    let mut n = s(k);
    if n == 0.0 {
        return 0.0;
    }
    match k {
        As if id != 2018 && has(ctx, 2018) => return 0.0,
        Hp if id != 3063 && has(ctx, 3063) => return 0.0,
        Mana if !ctx.build.champ.uses_mana || has(ctx, 3059) => return 0.0,
        Crit => {
            let held = crit_grant(ctx)
                + ctx
                    .inventory
                    .iter()
                    .filter(|i| matches!(i.kind, ItemKind::Legendary | ItemKind::Prismatic))
                    .map(|i| i.stats.val(Crit))
                    .sum::<f64>();
            let limit = if id == 1080 { 50.0 } else { 100.0 };
            n = n.min((limit - held).max(0.0));
        }
        Ap if id == 1180 => return cap(n / 80.0),
        Ap if id == 1206 => return cap(n / 80.0) * cap(w[Ad]),
        Ad if id == 1205 => return cap(n / 50.0) * cap(w[Ap]),
        As if id == 2018 => return cap(n / 50.0) * cap(w[Haste]),
        Hp if id == 3063 => return cap(n / 450.0) * cap(w[Ad]),
        Mana if id == 1056 => return cap(n / 600.0) * cap(w[Hp]),
        Armor if ctx.threats.enemy_count > 0 && ctx.threats.scores.ad_damage < 25.0 && id != 3049 => return 0.0,
        Mr if ctx.threats.enemy_count > 0 && ctx.threats.scores.ap_damage < 25.0 => return 0.0,
        Ap | Ad if w[k] < 0.45 => return 0.0,
        _ => (),
    }
    cap(n * k.gold() / 1000.0) * cap(w[k] * 1.4)
}
pub fn rule_adjustment(a: &AugmentCatalogEntry, item: &CatalogItem, ctx: &ItemContext) -> Option<(f64, String)> {
    let row = rule(a, ctx.snapshot.game_mode)?;
    if row.get(1).is_some_and(|s| s == "special") {
        return None;
    }
    let (mut pos, mut neg) = (0.0_f64, 0.0_f64);
    for tag in row.iter().skip(1).filter(|x| *x != "unknown") {
        let key = tag.strip_prefix('-').unwrap_or(tag);
        let weight = match a.id {
            1996 => 28.0,
            id if id != 1047 && key.starts_with("id:") => 28.0,
            1004 => 32.0,
            1030 | 1056 | 2016 | 2018 | 3049 | 3060 | 3063 => 16.0,
            1098 | 1401 | 1084 | 3055 | 1375 | 1047 | 2107 => 5.0,
            _ if matches!(key, "on_hit" | "dot" | "spellblade" | "heal_amp" | "ult_haste" | "cooldown") => 10.0,
            _ => 7.0,
        };
        let n = strength(key, item, ctx, a.id) * weight;
        if tag.starts_with('-') {
            neg = neg.max(n)
        } else {
            pos = pos.max(n)
        }
    }
    Some((pos - neg, format!("{} · {}", a.name_tr, row[0])))
}
