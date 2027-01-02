use blz_core::{
    data::{
        augments::{augment_catalog, catalog_for_mode},
        items::{find_item, shop_pool, ItemKind, StatKey},
    },
    engine::{
        build_styles::BuildStyle,
        item_mechanics::{crit_grant, effective_stats, has_rule},
        items::{create_item_context, recommend_situational_items, score_item},
        simulation::start_simulation,
        threats::analyze_enemy_threats,
    },
    types::{AugmentCatalogEntry, GameMode, GameMode::AramMayhem, ItemPlan, LiveGameSnapshot, LiveItem},
};
use std::collections::{HashMap, HashSet};

fn game(name: &str, gear: &[i64], enemies: &[&str]) -> LiveGameSnapshot {
    let mut s = start_simulation(AramMayhem, name, &enemies.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    s.players[0].items = gear
        .iter()
        .map(|&item_id| LiveItem {
            item_id,
            count: 1,
            ..Default::default()
        })
        .collect();
    s
}
fn order(s: &LiveGameSnapshot, picks: &[AugmentCatalogEntry]) -> Vec<i64> {
    recommend_situational_items(s, picks, &analyze_enemy_threats(s, &[]), None)
        .iter()
        .map(|r| r.item_id)
        .collect()
}
#[test]
fn catalog_and_conversions() {
    use StatKey::*;
    let cards = catalog_for_mode(augment_catalog(), AramMayhem);
    let rows: HashMap<i64, Vec<String>> = serde_json::from_str(include_str!("../src/engine/item_rules.json")).unwrap();
    assert_eq!(rows.len(), 241);
    assert_eq!(cards.iter().map(|c| c.id).collect::<HashSet<_>>().len(), 241);
    for a in &cards {
        assert!(has_rule(a, AramMayhem) && rows[&a.id][0].len() > 12);
        assert!(!has_rule(a, GameMode::Aram));
        let mut other = a.clone();
        other.mode = Some("arena".into());
        assert!(!has_rule(&other, AramMayhem));
        other = a.clone();
        other.api_name.push('x');
        assert!(!has_rule(&other, AramMayhem));
        for tag in rows[&a.id].iter().skip(1) {
            if let Some(id) = tag.strip_prefix("id:") {
                assert!(shop_pool(AramMayhem).iter().any(|i| i.base_id == id.parse::<i64>().unwrap()))
            }
        }
    }
    let s = game("Lux", &[], &["Rammus", "Soraka", "Lux", "Darius", "MasterYi"]);
    let threats = analyze_enemy_threats(&s, &[]);
    let ctx = |ids: &[i64]| {
        create_item_context(
            &s,
            &cards.iter().filter(|a| ids.contains(&a.id)).cloned().collect::<Vec<_>>(),
            &threats,
            None,
        )
    };
    assert_eq!(crit_grant(&ctx(&[1047, 1048])), 75.0);
    let stats = effective_stats(find_item(3083).unwrap(), &ctx(&[3063]));
    assert_eq!(stats.val(Lethality), 50.0);
    assert_eq!(stats.get(Hp), None);
    for (id, card, key) in [(3089, 1206, Ap), (3072, 1205, Ad), (3118, 3059, Mana)] {
        assert_eq!(effective_stats(find_item(id).unwrap(), &ctx(&[card])).get(key), None);
    }
    let value = |id, ids: &[i64]| score_item(find_item(id).unwrap(), &ctx(ids)).score;
    assert!(value(3118, &[1004]) < value(3118, &[]));
    for (id, card) in [(3157, 1156), (4011, 1379), (4646, 3150)] {
        assert!(value(id, &[card]) > value(id, &[]));
    }
    assert!((value(3083, &[3094, 3063]) - value(3083, &[3063])).abs() < 0.0001);
    assert_eq!(value(3072, &[1141]), value(3072, &[]));
    assert_eq!(value(3118, &[1237]), value(3118, &[]));
}

#[test]
fn purchase_order_and_overrides() {
    for champ in ["Samira", "Jhin", "Jarvan IV"] {
        for (gear, expected) in [(&[][..], 6676), (&[1018, 3134], 6676), (&[3006, 6676], 3031), (&[6676, 3036], 3031)] {
            let mut s = game(champ, gear, &["Zed", "Jinx", "Kha'Zix"]);
            if champ == "Jarvan IV" {
                s.build_style = Some(BuildStyle::Crit)
            }
            let path = order(&s, &[])
                .into_iter()
                .filter(|id| find_item(*id).unwrap().kind == ItemKind::Legendary)
                .collect::<Vec<_>>();
            assert_eq!(path[0], expected, "{champ} {gear:?}");
            if gear.is_empty() {
                assert_eq!(path[1], 3031);
            }
            s.plan = Some(ItemPlan {
                locked: vec![3031],
                rejected: vec![6676],
            });
            let locked = order(&s, &[]);
            assert_eq!(locked[0], 3031);
            assert!(!locked.contains(&6676));
        }
    }
    let mut s = game("Ashe", &[], &["Zed"]);
    s.build_style = Some(BuildStyle::Ap);
    assert_ne!(order(&s, &[])[0], 6676);
    let cards = catalog_for_mode(augment_catalog(), AramMayhem);
    for (names, gear, label, expected) in [
        (&["Lucian", "Caitlyn", "Jinx"][..], &[6676, 3031, 3036, 3032][..], "İtibarlı", 3046),
        (&["Vladimir", "Mordekaiser"], &[3084, 4633], "Lokomotif", 3083),
    ] {
        let card = cards.iter().find(|c| c.name_tr == label).unwrap();
        for name in names {
            let s = game(name, gear, &["Lux", "Riven", "Rammus"]);
            assert_eq!(order(&s, std::slice::from_ref(card))[0], expected, "{name}");
            assert_ne!(order(&s, &[])[0], expected);
        }
    }
}

#[test]
fn toggle_each_augment_in_eight_builds() {
    let cards = catalog_for_mode(augment_catalog(), AramMayhem);
    let rows: HashMap<i64, Vec<String>> = serde_json::from_str(include_str!("../src/engine/item_rules.json")).unwrap();
    let mut changed = HashSet::new();
    for (champ, gear) in [
        ("Jinx", &[6676, 3031][..]),
        ("Zed", &[3142]),
        ("Brand", &[6653]),
        ("Sona", &[]),
        ("Ornn", &[3084]),
        ("Gwen", &[3115]),
        ("Darius", &[3071]),
        ("Ezreal", &[]),
    ] {
        let s = game(champ, gear, &["Rammus", "Soraka", "Lux", "Darius", "MasterYi"]);
        let threats = analyze_enemy_threats(&s, &[]);
        let base = order(&s, &[]);
        let ctx = create_item_context(&s, &[], &threats, None);
        let scores = shop_pool(AramMayhem)
            .iter()
            .filter(|i| i.kind != ItemKind::Boots)
            .map(|&i| (i, score_item(i, &ctx).score))
            .collect::<Vec<_>>();
        for a in &cards {
            let picks = std::slice::from_ref(a);
            let next = recommend_situational_items(&s, picks, &threats, None);
            let mut unique = HashSet::new();
            assert!(!next.is_empty());
            for rec in &next {
                let id = find_item(rec.item_id).unwrap().base_id;
                assert!(
                    rec.score.is_finite() && !gear.contains(&id) && unique.insert(id),
                    "{champ} {} {id}",
                    a.id
                );
            }
            let picked = create_item_context(&s, picks, &threats, None);
            if scores.iter().any(|(i, n)| (score_item(i, &picked).score - n).abs() > 0.001) {
                changed.insert(a.id);
            }
            if rows[&a.id].get(1).is_none_or(|t| t == "unknown") {
                assert!(!changed.contains(&a.id), "{champ} {}", a.id);
                assert!(
                    next.iter().take(3).map(|r| r.item_id).eq(base.iter().take(3).copied()),
                    "{champ} {}",
                    a.id
                );
            }
        }
    }
    for (id, row) in rows {
        if row.get(1).is_some_and(|k| k != "unknown") {
            assert!(changed.contains(&id), "no effect {id}")
        }
    }
}
