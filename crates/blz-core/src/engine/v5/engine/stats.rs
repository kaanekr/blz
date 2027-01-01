//! 1) Ortak efektif stat hesabı.
use super::{champion_or_first, norm_level, norm_path_name, AD, AP, HEAL, TANK};
use crate::data::items::find_item;
use crate::engine::v5::types::*;
use crate::js::{clamp, unique};
use std::collections::HashMap;

const ON_HIT_NAMES: [&str; 13] = [
    "nashor",
    "mahvolmuş",
    "malz",
    "guins",
    "aklıns",
    "kraken",
    "wit's",
    "bork",
    "lich",
    "sheen",
    "üçlü",
    "trinity",
    "buzdoğan",
];

/// `a || b || 0`
fn first_nonzero(values: impl IntoIterator<Item = Option<f64>>) -> f64 {
    values.into_iter().flatten().find(|v| *v != 0.0 && !v.is_nan()).unwrap_or(0.0)
}

/// Yüzde olarak yazılmış değeri (25) orana (0.25) çevirir.
fn ratio(v: f64) -> f64 {
    if v > 1.0 {
        v / 100.0
    } else {
        v
    }
}

/// Şampiyon tanınmazsa ilk kayıt kullanılır.
pub fn compute_effective_stats(
    champ: &str,
    path: &str,
    level: f64,
    items: &[i64],
    bonus: &HashMap<String, f64>,
    owned: &[i64],
) -> EffectiveStats {
    effective_stats(champion_or_first(champ), &norm_path_name(path), level, items, bonus, owned)
}

pub(super) fn effective_stats(
    champ: &V5Champion,
    path: &str,
    level: f64,
    item_ids: &[i64],
    bonus: &HashMap<String, f64>,
    owned_ids: &[i64],
) -> EffectiveStats {
    let lvl = norm_level(level);
    let has_tag = |tag: &str| champ.tags.iter().any(|t| t == tag);
    let is_tank_base = has_tag("Tank") || has_tag("Fighter");
    let is_adc = has_tag("Marksman");
    let base_hp = (if is_tank_base { 650.0 } else { 580.0 }) + (lvl - 1.0) * (if is_tank_base { 112.0 } else { 95.0 });
    let base_ad = (if is_adc { 60.0 } else { 62.0 }) + (lvl - 1.0) * (if is_adc { 3.2 } else { 3.6 });
    let base_armor = 28.0 + (lvl - 1.0) * 4.2;
    let base_mr = 30.0 + (lvl - 1.0) * 1.45;
    let base_as = (if is_adc { 0.658 } else { 0.644 }) * (1.0 + (lvl - 1.0) * (if is_adc { 0.032 } else { 0.022 }));
    let base_mana = if champ.uses_mana { 360.0 + (lvl - 1.0) * 45.0 } else { 0.0 };

    let (mut item_ap, mut item_ad, mut item_hp, mut item_mana, mut item_armor, mut item_mr) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    let (mut item_crit, mut item_as_pct, mut item_haste) = (0.0, 0.0, 0.0);
    let (mut item_lethality, mut item_magic_pen, mut item_heal_power) = (0.0, 0.0, 0.0);
    let (mut invested_ap, mut invested_ad, mut invested_tank) = (0.0, 0.0, 0.0);
    let mut on_hit_items = 0.0;

    let valid_items: Vec<_> = item_ids.iter().filter(|id| **id > 0).filter_map(|id| find_item(*id)).collect();
    for it in &valid_items {
        let s = |key: &str| it.stats.0.get(key).copied();
        let v = |key: &str| first_nonzero([s(key)]);
        let (ap, ad, hp, mana, ar, mr) = (v("ap"), v("ad"), v("hp"), v("mana"), v("armor"), v("mr"));
        let (cr, atk_speed, leth) = (v("crit"), v("as"), v("lethality"));
        let ah = first_nonzero([s("ah"), s("haste")]);
        let mpen = first_nonzero([s("magicPen"), s("mpen")]);
        let hsp = first_nonzero([s("healShieldPower"), s("hsp")]);

        item_ap += ap;
        item_ad += ad;
        item_hp += hp;
        item_mana += mana;
        item_armor += ar;
        item_mr += mr;
        item_crit += ratio(cr);
        item_as_pct += ratio(atk_speed);
        item_haste += ah;
        item_lethality += leth;
        item_magic_pen += mpen;
        item_heal_power += ratio(hsp);

        let name = if it.name_tr.is_empty() { &it.name_en } else { &it.name_tr }.to_lowercase();
        if ON_HIT_NAMES.iter().any(|n| name.contains(n)) {
            on_hit_items += 1.0;
        }

        if ap > 0.0 {
            invested_ap += ap * 20.0;
        }
        if ad > 0.0 || leth > 0.0 || cr > 0.0 {
            invested_ad += ad * 35.0 + leth * 30.0 + (if cr > 1.0 { cr } else { cr * 100.0 }) * 40.0;
        }
        if (ar > 0.0 || mr > 0.0) || (hp > 0.0 && ap == 0.0 && ad == 0.0) {
            invested_tank += hp * 2.6 + ar * 20.0 + mr * 18.0;
        }
    }
    let item_count = valid_items.len() as f64;

    let bs = |key: &str| bonus.get(key).copied();
    let b_ap = first_nonzero([bs("ap")]);
    let b_ad = first_nonzero([bs("bonusAd"), bs("ad")]);
    let b_hp = first_nonzero([bs("bonusHp")]);
    let b_armor = first_nonzero([bs("armor")]);
    let b_mr = first_nonzero([bs("mr")]);
    let b_haste = first_nonzero([bs("abilityHaste"), bs("haste")]);
    let b_crit = first_nonzero([bs("critChance"), bs("crit")]);
    let b_as = first_nonzero([bs("attackSpeed"), bs("as")]);
    let b_mana = first_nonzero([bs("itemMana"), bs("mana")]);

    let owned = unique(owned_ids.iter().copied());
    let has = |id: i64| owned.contains(&id);

    let mut ap = item_ap + b_ap;
    let bonus_ad = item_ad + b_ad;
    let mut bonus_hp = item_hp + b_hp;
    let armor = base_armor + item_armor + b_armor;
    let mr = base_mr + item_mr + b_mr;
    let mut ability_haste = item_haste + b_haste;
    let crit_chance = clamp(item_crit + ratio(b_crit), 0.0, 1.0);
    let attack_speed = clamp(base_as * (1.0 + item_as_pct + ratio(b_as)), 0.5, 2.5);
    let eff_item_mana = item_mana + b_mana;
    let total_mana = base_mana + eff_item_mana;
    let mut move_speed = 340.0 + (if item_count > 0.0 { 35.0 } else { 0.0 });

    // Sahip olunan eklentilerin stat dönüşümleri (gerçek nedensellik zinciri!)
    let converted_pen = if has(3063) {
        bonus_hp * 0.05 + 10.0 + 15.0 * (level - 1.0) / 17.0
    } else {
        0.0
    };
    if has(3063) {
        bonus_hp = 0.0;
    }
    if has(3059) && champ.uses_mana && eff_item_mana > 0.0 {
        ap += eff_item_mana * 0.10;
    }
    if has(3094) {
        ap += 30.0 + bonus_hp * 0.04;
    }
    if has(1030) {
        ability_haste += ap * 0.30;
    }
    if has(1098) {
        move_speed += ability_haste * 0.70;
    }

    // Sahip olunan eklentilerden gelen yatırımı yumuşakça say
    for aug in owned.iter().filter_map(|id| get_augment(*id)) {
        if aug.gives("ap") && !aug.gives("ad") {
            invested_ap += 1200.0;
        }
        if aug.gives("ad") || aug.gives("lethality") || aug.gives("crit") {
            invested_ad += 1200.0;
        }
        if aug.gives("hp") || aug.gives("armor") || aug.gives("mr") {
            invested_tank += 1000.0;
        }
    }

    let investment_depth = clamp((invested_ap + invested_ad + invested_tank) / 9000.0, 0.0, 1.0);

    // Seçilen saf yolda beklenen oyun sonu statları (yalnız futurePotential için, mevcut değil!)
    let empty_slots = (6.0 - item_count).max(0.0);
    let route_ap = if path == AP { empty_slots * 82.0 } else { 0.0 };
    let route_ad = if path == AD { empty_slots * 52.0 } else { 0.0 };
    let route_hp = match path {
        TANK => empty_slots * 460.0,
        AP => empty_slots * 60.0,
        HEAL => empty_slots * 90.0,
        _ => empty_slots * 40.0,
    };
    let route_mana = if champ.uses_mana && path == AP {
        empty_slots.min(2.0) * 450.0
    } else {
        0.0
    };

    EffectiveStats {
        level: lvl,
        item_count,
        empty_slots,
        valid_items,
        on_hit_item_count: on_hit_items,
        ap,
        base_ad,
        bonus_ad,
        total_ad: base_ad + bonus_ad,
        base_hp,
        bonus_hp,
        max_hp: base_hp + bonus_hp,
        armor,
        mr,
        crit_chance,
        crit_damage: 1.75,
        attack_speed,
        ability_haste,
        lethality: item_lethality + first_nonzero([bs("lethality")]) + converted_pen,
        magic_pen: item_magic_pen,
        heal_shield_power: item_heal_power,
        item_mana: eff_item_mana,
        total_mana,
        move_speed_flat: move_speed,
        invested_ap_gold: invested_ap,
        invested_ad_gold: invested_ad,
        invested_tank_gold: invested_tank,
        investment_depth,
        route_expected_ap_gain: route_ap,
        route_expected_bonus_ad_gain: route_ad,
        route_expected_hp_gain: route_hp,
        route_expected_mana_item_gain: route_mana,
        ..Default::default()
    }
}
