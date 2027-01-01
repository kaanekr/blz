//! Eşya alanı: kaydedilmiş çıktılar ve *.test.ts beklentileri.
mod common;

use blz_core::data::augments::{augment_catalog, augment_profile, catalog_for_mode};
use blz_core::data::champions::{champions, DamageClass};
use blz_core::data::items::{find_item, StatKey};
use blz_core::data::mock::mock_scenarios;
use blz_core::data::opgg::*;
use blz_core::engine::build_profile::build_profile;
use blz_core::engine::build_styles::{manual_path, style_options, BuildStyle};
use blz_core::engine::items::*;
use blz_core::engine::learning::*;
use blz_core::engine::shop_rules::{check_purchases, suggests_removed_item};
use blz_core::engine::simulation::start_simulation;
use blz_core::engine::threats::*;
use blz_core::types::*;
use common::{compare, finish, golden};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

// ------------------------------------------------------------- Kayıtlı çıktılar

#[test]
fn golden_static_data() {
    let data = golden("data");
    let catalog = augment_catalog();
    let mut out = Vec::new();
    let profiles: Vec<Value> = catalog
        .iter()
        .map(|a| json!({"id": a.id, "mode": a.mode, "kind": a.kind, "p": &*augment_profile(a)}))
        .collect();
    compare("profiles", &data["profiles"], &profiles, &mut out);
    compare("catalogSize", &data["catalogSize"], &catalog.len(), &mut out);
    compare("catalogHead", &data["catalogHead"], &catalog[..3].to_vec(), &mut out);
    compare(
        "catalogTail",
        &data["catalogTail"],
        &catalog[catalog.len() - 25..].to_vec(),
        &mut out,
    );
    for (name, mode) in [
        ("arena", GameMode::Arena),
        ("aram", GameMode::Aram),
        ("aram_mayhem", GameMode::AramMayhem),
        ("classic", GameMode::Classic),
    ] {
        let deck: Vec<Value> = catalog_for_mode(catalog, mode)
            .iter()
            .map(|a| json!([a.id, a.spell_bound]))
            .collect();
        compare(&format!("decks.{name}"), &data["decks"][name], &deck, &mut out);
    }
    finish(out);
}

fn from<T: serde::de::DeserializeOwned>(v: &Value) -> T {
    serde_json::from_value(v.clone()).unwrap()
}

#[test]
fn golden_cases() {
    let cases = golden("cases");
    let cases = cases.as_array().unwrap();
    let mut out = Vec::new();
    for (i, case) in cases.iter().enumerate() {
        let (input, want) = (&case["input"], &case["out"]);
        let mut s: LiveGameSnapshot = from(&input["snapshot"]);
        if !input["learned"].is_null() {
            let matches: Vec<MatchRecord> = from(&input["learned"]["matches"]);
            let tracked: HashSet<String> = from(&input["learned"]["tracked"]);
            s.learned = Some(train_model(&matches, &tracked));
        }
        let deck = catalog_for_mode(augment_catalog(), s.game_mode);
        let by: HashMap<i64, &AugmentCatalogEntry> = deck.iter().map(|a| (a.id, a)).collect();
        let picked: Vec<AugmentCatalogEntry> = from::<Vec<i64>>(&input["picked"])
            .iter()
            .filter_map(|id| by.get(id).map(|a| (*a).clone()))
            .collect();
        let opgg: Option<OpggData> = from(&input["opgg"]);
        let opgg = opgg.as_ref();
        let focus: Vec<String> = from(&input["focus"]);
        let path = |name: &str| format!("case{i}.{name}");

        compare(&path("learnedModel"), &want["learnedModel"], &s.learned, &mut out);
        let t = analyze_enemy_threats(&s, &focus);
        compare(&path("threats"), &want["threats"], &t, &mut out);
        compare(&path("build"), &want["build"], &build_profile(&s, &picked, &t), &mut out);
        let items = recommend_situational_items(&s, &picked, &t, opgg);
        compare(&path("items"), &want["items"], &items, &mut out);
        if items.len() > 1 {
            let mut planned = s.clone();
            planned.plan = Some(ItemPlan {
                rejected: vec![find_item(items[0].item_id).unwrap().base_id],
                locked: vec![find_item(items[1].item_id).unwrap().base_id],
            });
            let got = recommend_situational_items(&planned, &picked, &t, opgg);
            compare(&path("itemsWithPlan"), &want["itemsWithPlan"], &got, &mut out);
        }
        let alternatives = alternative_items(&s, &picked, &t, &items, opgg, 6);
        compare(&path("alternatives"), &want["alternatives"], &alternatives, &mut out);
        compare(
            &path("optional"),
            &want["optional"],
            &optional_buys(&s, &picked, &t, &items),
            &mut out,
        );
        let rates: Vec<(i64, f64)> = want["rates"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| {
                let id = row[0].as_i64().unwrap();
                (id, rate_item(find_item(id).unwrap(), &s, &picked, &t, opgg))
            })
            .collect();
        compare(&path("rates"), &want["rates"], &rates, &mut out);
        let champ = champion_of(active_player(&s).unwrap());
        compare(&path("styles"), &want["styles"], &style_options(&champ), &mut out);
        compare(&path("manual"), &want["manual"], &manual_path(s.build_style, &champ), &mut out);
        let observed: Vec<ObservedBuild> = s.players.iter().map(|p| observed_build(&player_items(Some(p)))).collect();
        compare(&path("observed"), &want["observed"], &observed, &mut out);
    }
    assert!(cases.len() > 100);
    finish(out);
}

// ------------------------------------------------------------- opgg.test.ts

const RAW_AUGMENTS: &str = "class LolListAramAugments: data
class Data: augments
class Augment: id,tier,performance,popular

LolListAramAugments(Data([Augment(1058,3,80,0.2),Augment(1092,5,70,0.01),Augment(1026,4,80,0.1)]))";
const RAW_ITEMS: &str = r#"class LolGetChampionAnalysis: data
class Data: summary,boots,last_items,fourth_items,counters_meta
class Summary: average_stats
class AverageStats: play,win_rate
class CoreItems: ids,play,win,pick_rate
class CountersMeta: message

LolGetChampionAnalysis(Data(Summary(AverageStats(143530,0.49)),CoreItems([3020],30820,15246,0.9),[CoreItems([6653],4451,2235,0.82),CoreItems([2503],45,40,0.63)],[CoreItems([4645],9378,4547,0.23)],CountersMeta("a (b), \"c\"")))"#;

#[test]
fn opgg_data() {
    let data = parse_opgg_stats(RAW_AUGMENTS, RAW_ITEMS).unwrap();
    // Alan sırasını başlıktan okur, küçük örnekleri atar.
    let first = OpggAugment {
        tier: 3.0,
        performance: 80.0,
        popular: 0.2,
    };
    assert_eq!(data.augments.get(&1058), Some(&first));
    assert_eq!(data.items.get(&6653).map(|r| r.pick_rate), Some(0.82));
    assert!(!data.items.contains_key(&2503));
    let swapped = parse_opgg_stats(
        "class R: data\nclass Data: augments\nclass Augment: popular,id,performance,tier\n\nR(Data([Augment(0.2,1058,80,3)]))",
        RAW_ITEMS,
    )
    .unwrap();
    assert_eq!(swapped.augments.get(&1058), Some(&first));

    // Bozuk yanıtta hata verir, sonsuz döngüye girmez.
    assert!(parse_opgg_text("class A: b\n\nA([1,2").is_err());
    assert!(parse_opgg_stats("", "").is_err());

    // Dolu listede olmayanı gözde sayar, tanımadığına ve kısa listeye dokunmaz, zayıfı geri iter.
    let mut full = data.clone();
    for i in 0..45 {
        full.augments.insert(
            90000 + i,
            OpggAugment {
                tier: 4.0,
                performance: 80.0,
                popular: 0.1,
            },
        );
    }
    let value = |d: &OpggData, id| opgg_augment_effect(Some(d), id, "Brand").value;
    assert!(value(&full, 3086) > value(&full, 1058));
    assert_eq!(value(&full, 777777), 0.0);
    assert_eq!(value(&data, 3086), 0.0);
    assert!(value(&data, 1092) < -3.0);
    assert!(value(&data, 1058) > 0.0);
    assert!(opgg_item_effect(Some(&data), 6653, "Brand").value > opgg_item_effect(Some(&data), 4645, "Brand").value);

    // Gerekçede kazanma oranı göstermez.
    for reason in [
        opgg_augment_effect(Some(&data), 1058, "Brand").reason,
        opgg_item_effect(Some(&data), 6653, "Brand").reason,
    ] {
        assert!(!reason.unwrap_or_default().chars().any(|c| c.is_ascii_digit()));
    }

    // Arena önerilerini değiştirmez.
    let arena = &mock_scenarios()[0].snapshot;
    let t = analyze_enemy_threats(arena, &[]);
    assert_eq!(
        recommend_situational_items(arena, &[], &t, Some(&data)),
        recommend_situational_items(arena, &[], &t, None)
    );

    // Şampiyon adını OP.GG biçimine çevirir.
    let names = ["Dr. Mundo", "Kai'Sa", "Nunu & Willump", "Jarvan IV", "Miss Fortune"].map(opgg_champion_name);
    assert_eq!(names, ["DR_MUNDO", "KAISA", "NUNU_WILLUMP", "JARVAN_IV", "MISS_FORTUNE"]);
}

// ------------------------------------------------------------- learning.test.ts

#[test]
fn learning_from_matches() {
    let catalog = catalog_for_mode(augment_catalog(), GameMode::AramMayhem);
    let silver: Vec<i64> = catalog
        .iter()
        .filter(|a| a.tier == "Silver" && a.kind.unwrap_or_default() == CardKind::Augment)
        .map(|a| a.id)
        .collect();
    let (liked, ignored) = (silver[0], silver[1]);
    let twitch = blz_core::data::champions::lookup_champion(&["Twitch"]);
    let game = |id: i64, augment: i64, result: f64, by: Option<&str>, patch: &str| MatchRecord {
        id,
        at: id as f64,
        patch: patch.into(),
        mode: GameMode::AramMayhem,
        rows: vec![MatchRow {
            champion: twitch.id,
            result,
            augments: vec![augment],
            items: vec![],
            by: by.map(String::from),
        }],
    };
    let model = |matches: &[MatchRecord], tracked: &[&str]| train_model(matches, &tracked.iter().map(|s| s.to_string()).collect());
    let value = |matches: &[MatchRecord], id: i64, tracked: &[&str]| {
        learned_augment_effect(Some(&model(matches, tracked)), GameMode::AramMayhem, &twitch, id).value
    };
    let dost: &[&str] = &["dost"];

    // Sık seçileni öne alır, arkadaşın seçimini daha ağır sayar.
    let friend: Vec<_> = (0..6).map(|i| game(i, liked, (i % 2) as f64, Some("dost"), "16.24")).collect();
    assert!(value(&friend, liked, dost) > value(&friend, ignored, dost));
    assert!(value(&friend, liked, dost) > value(&friend, liked, &[]));

    // Aynı sıklıkta kazandıranı kaybettirene tercih eder.
    let mixed: Vec<_> = (0..15)
        .map(|i| game(i, liked, 1.0, None, "16.24"))
        .chain((0..15).map(|i| game(50 + i, ignored, 0.0, None, "16.24")))
        .collect();
    assert!(value(&mixed, liked, dost) > value(&mixed, ignored, dost) + 2.0);

    // Eski yamanın sözü azalır, tek maç puanı devirmez, veri yoksa etkisizdir.
    let many = |patch: &str| -> Vec<MatchRecord> {
        (0..6)
            .map(|i| game(i, liked, 1.0, None, patch))
            .chain([game(99, ignored, 1.0, None, "16.24")])
            .collect()
    };
    assert!(value(&many("16.21"), liked, dost) < value(&many("16.24"), liked, dost));
    assert!(value(&many("15.20"), liked, dost) <= 0.0);
    assert!(value(&[game(1, liked, 1.0, None, "16.24")], liked, dost).abs() < 3.0);
    assert_eq!(learned_augment_effect(None, GameMode::AramMayhem, &twitch, liked).value, 0.0);
    let recent: Vec<_> = (0..6).map(|i| game(i, liked, 1.0, None, "16.24")).collect();
    assert_eq!(
        learned_augment_effect(Some(&model(&recent, &[])), GameMode::Arena, &twitch, liked).value,
        0.0
    );
}

// ------------------------------------------------------------- offline.test.ts

fn offline_start() -> LiveGameSnapshot {
    let enemies = ["Lux", "Ornn", "Jinx", "Riven", "Karma"].map(String::from);
    start_simulation(GameMode::AramMayhem, "Caitlyn", &enemies)
}

#[test]
fn keeps_team_damage_split_independent_of_defensive_purchases() {
    for id in [1031, 1057] {
        let mut s = offline_start();
        let before = analyze_enemy_threats(&s, &[]).scores;
        for i in 0..s.players.len() {
            if s.players[i].team == s.active_team {
                continue;
            }
            s.players[i].items.push(LiveItem {
                item_id: id,
                count: 1,
                ..Default::default()
            });
            let after = analyze_enemy_threats(&s, &[]).scores;
            assert_eq!((after.ap_damage, after.ad_damage), (before.ap_damage, before.ad_damage));
        }
        let key = if id == 1031 { ThreatKey::ArmorStack } else { ThreatKey::MrStack };
        assert!(analyze_enemy_threats(&s, &[]).scores.get(key) > before.get(key));
    }
}

#[test]
fn rejects_across_path_and_alternatives_and_honors_lock() {
    let mut s = offline_start();
    let t = analyze_enemy_threats(&s, &[]);
    let base = recommend_situational_items(&s, &[], &t, None);
    let legendary: Vec<i64> = base
        .iter()
        .filter(|x| find_item(x.item_id).unwrap().kind == blz_core::data::items::ItemKind::Legendary)
        .map(|x| x.item_id)
        .collect();
    let (a, b) = (legendary[0], legendary[1]);
    s.plan = Some(ItemPlan {
        locked: vec![b],
        rejected: vec![a],
    });
    let path = recommend_situational_items(&s, &[], &t, None);
    assert_eq!(path[0].item_id, b);
    let alternatives = alternative_items(&s, &[], &t, &path, None, 200);
    assert!(path.iter().chain(&alternatives).all(|x| x.item_id != a));
}

// ------------------------------------------------------------- recommender.test.ts (eşya/tehdit/profil)

type Enemy = (&'static str, &'static [i64]);

const TANKS: &[Enemy] = &[
    ("Dr. Mundo", &[3084, 3065]),
    ("Ornn", &[3075, 3068]),
    ("Soraka", &[6617]),
    ("Malphite", &[3143]),
];
const AP_BURST: &[Enemy] = &[("Lux", &[6655]), ("Syndra", &[6655, 3089]), ("LeBlanc", &[4645])];
const AD_BURST: &[Enemy] = &[("Zed", &[6698]), ("Jinx", &[3031, 3085]), ("Kha'Zix", &[6697])];
const FRONT: &[Enemy] = &[("Ornn", &[]), ("Shen", &[]), ("Garen", &[]), ("Lux", &[]), ("Jinx", &[])];
const FAR: &[Enemy] = &[("Lux", &[]), ("Jinx", &[]), ("Xerath", &[]), ("Caitlyn", &[]), ("Ziggs", &[])];

fn player(champion: &str, items: &[i64], active: bool) -> LivePlayer {
    LivePlayer {
        riot_id: format!("{champion}#TR1"),
        champion_name: champion.into(),
        team: if active { "ORDER" } else { "CHAOS" }.into(),
        is_active_player: active,
        level: 12.0,
        kills: 4.0,
        deaths: 4.0,
        assists: 4.0,
        items: items
            .iter()
            .map(|&item_id| LiveItem {
                item_id,
                count: 1,
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    }
}

fn game_in(champion: &str, items: &[i64], enemies: &[Enemy], mode: GameMode) -> LiveGameSnapshot {
    let mut players = vec![player(champion, items, true)];
    players.extend(enemies.iter().map(|(name, owned)| player(name, owned, false)));
    LiveGameSnapshot {
        connected: true,
        game_mode: mode,
        game_time: 600.0,
        current_gold: 3000.0,
        active_champion: champion.into(),
        active_team: "ORDER".into(),
        players,
        ..Default::default()
    }
}

fn game(champion: &str, items: &[i64], enemies: &[Enemy]) -> LiveGameSnapshot {
    game_in(champion, items, enemies, GameMode::AramMayhem)
}

fn augment(name_en: &str) -> AugmentCatalogEntry {
    augment_catalog()
        .iter()
        .find(|a| a.name_en == name_en && a.mode.as_deref() == Some("aram"))
        .unwrap_or_else(|| panic!("Katalogda yok: {name_en}"))
        .clone()
}

fn threats(s: &LiveGameSnapshot) -> ThreatProfile {
    analyze_enemy_threats(s, &[])
}

fn recs(s: &LiveGameSnapshot, picked: &[AugmentCatalogEntry]) -> Vec<ItemRecommendation> {
    recommend_situational_items(s, picked, &threats(s), None)
}

fn item_names(s: &LiveGameSnapshot, picked: &[AugmentCatalogEntry]) -> Vec<String> {
    recs(s, picked).into_iter().map(|i| i.name_en).collect()
}

fn has_name(names: &[String], name: &str) -> bool {
    names.iter().any(|n| n == name)
}

fn total_stat(s: &LiveGameSnapshot, stat: StatKey) -> f64 {
    recs(s, &[]).iter().map(|r| find_item(r.item_id).unwrap().stats.val(stat)).sum()
}

#[test]
fn mayhem_ap_item_order() {
    let fragile: &[Enemy] = &[("Ashe", &[]), ("Jinx", &[]), ("Lux", &[]), ("Syndra", &[]), ("Ezreal", &[])];
    let mixed: &[Enemy] = &[("Ashe", &[]), ("Jinx", &[]), ("Lux", &[]), ("Ornn", &[]), ("Shen", &[])];
    let ids = |owned: &[i64], mana: bool, enemies: &[Enemy], champ: &str| -> Vec<i64> {
        let picked = if mana { vec![augment("No Mana, No Problem")] } else { vec![] };
        recs(&game(champ, owned, enemies), &picked).iter().map(|i| i.item_id).collect()
    };
    let top = |list: Vec<i64>, n: usize| list[..n].to_vec();
    let first = top(ids(&[], false, fragile, "Lux"), 3);
    assert!(first.contains(&4646) && first.contains(&6655), "{first:?}");
    assert_eq!(ids(&[6655], false, fragile, "Lux")[0], 4646);
    assert!(!top(ids(&[], false, TANKS, "Lux"), 2).contains(&4646));
    assert_eq!(ids(&[], false, mixed, "Xerath")[0], 6655);
    assert!(!top(ids(&[6655], false, mixed, "Lux"), 3).contains(&4646));
    assert_eq!(ids(&[], false, fragile, "Akali")[0], 4646);
    assert_eq!(ids(&[], true, fragile, "Brand")[0], 6653);
    assert_eq!(ids(&[], true, mixed, "Ahri")[0], 3118);
    assert!(top(ids(&[], true, mixed, "Karthus"), 2).contains(&3118));
    assert_eq!(ids(&[], true, mixed, "Xerath")[0], 6655);
    assert!(!ids(&[3040], true, fragile, "Lux").contains(&3003));
    let tanks: &[Enemy] = &[
        ("Ornn", &[3065, 3084]),
        ("Shen", &[3065]),
        ("Sion", &[3065, 3084]),
        ("Lux", &[]),
        ("Jinx", &[]),
    ];
    let list = top(ids(&[6655], true, tanks, "Lux"), 2);
    assert!(list.contains(&6653) && list.contains(&3135), "{list:?}");
}

#[test]
fn mayhem_heavy_cc_does_not_suggest_cleanse() {
    for champ in ["Sett", "Jinx", "Soraka"] {
        let enemies: &[Enemy] = &[("Leona", &[]), ("Morgana", &[]), ("Lux", &[]), ("Nautilus", &[]), ("Ashe", &[])];
        let s = game(champ, &[], enemies);
        let t = threats(&s);
        let path = recommend_situational_items(&s, &[], &t, None);
        let alternatives = alternative_items(&s, &[], &t, &path, None, 200);
        let options = optional_buys(&s, &[], &t, &path).options;
        assert!(t.scores.hard_cc > 45.0);
        assert_eq!(path.len(), 6);
        let all = path
            .iter()
            .chain(&alternatives)
            .map(|i| i.item_id)
            .chain(options.iter().map(|o| o.item_id));
        for id in all {
            assert!(!find_item(id).unwrap().has_passive("cleanse"));
        }
        assert!(!options.iter().any(|o| o.purpose == "Kontrole karşı"));
    }
}

fn scenario(champion: &str, enemies: &[Enemy], owned: &[i64], minutes: f64) -> LiveGameSnapshot {
    LiveGameSnapshot {
        game_time: minutes * 60.0,
        ..game(champion, owned, enemies)
    }
}

fn score_of(id: i64, s: &LiveGameSnapshot) -> ItemScore {
    let t = threats(s);
    score_item(find_item(id).unwrap(), &create_item_context(s, &[], &t, None))
}

#[test]
fn sett_full_w() {
    for style in [BuildStyle::Auto, BuildStyle::FullW] {
        for owned in [&[][..], &[3084], &[3084, 2501]] {
            let s = LiveGameSnapshot {
                build_style: Some(style),
                ..scenario("Sett", FRONT, owned, 6.0)
            };
            let t = threats(&s);
            let path = recommend_situational_items(&s, &[], &t, None);
            assert!(build_profile(&s, &[], &t).full_w);
            assert!(path.iter().any(|i| i.item_id == 3748));
            let alternatives = alternative_items(&s, &[], &t, &path, None, 200);
            let options = optional_buys(&s, &[], &t, &path).options;
            assert!(path.iter().chain(&alternatives).all(|i| i.item_id != 6333));
            assert!(options.iter().all(|i| i.item_id != 6333));
        }
    }
    let s = LiveGameSnapshot {
        build_style: Some(BuildStyle::Bruiser),
        ..scenario("Sett", FRONT, &[], 6.0)
    };
    assert!(!build_profile(&s, &[], &threats(&s)).full_w);
}

#[test]
fn heartsteel() {
    let lobby = |gear: &'static [i64]| {
        let enemies: Vec<Enemy> = vec![("Bard", &[]), ("Quinn", &[]), ("Brand", &[]), ("Malphite", gear), ("Jhin", &[])];
        scenario("Sett", &enemies, &[], 5.0)
    };
    assert_eq!(item_names(&lobby(&[3075]), &[])[0], "Heartsteel");
    assert!(!has_name(&item_names(&lobby(&[6655]), &[]), "Heartsteel"));
    assert!(has_name(&item_names(&lobby(&[3075]), &[])[..3], "Overlord's Bloodmail"));

    // Biriken canı uygun hasar türüne dönüştürür.
    for (champ, id) in [("Sett", 2501), ("Mordekaiser", 4633)] {
        let evaluate = |owned: &[i64]| score_of(id, &scenario(champ, FRONT, owned, 6.0));
        assert!(evaluate(&[3084]).score > evaluate(&[]).score);
        assert!(evaluate(&[3084]).reasons.join(",").contains("can dönüşümü"));
        assert!(!evaluate(&[]).reasons.join(",").contains("can dönüşümü"));
    }

    let score = |s: &LiveGameSnapshot| score_of(3084, s).score;
    for champion in ["Urgot", "Sett", "Ornn", "Dr. Mundo"] {
        let early = scenario(champion, FRONT, &[], 6.0);
        assert!(has_name(&item_names(&early, &[])[..2], "Heartsteel"), "{champion}");
        assert!(score(&early) > score(&scenario(champion, FAR, &[], 6.0)));
        assert!(score(&early) > score(&scenario(champion, FRONT, &[], 18.0)));
    }
    assert!(has_name(
        &item_names(&scenario("Urgot", FRONT, &[3071], 8.0), &[])[..2],
        "Heartsteel"
    ));
    assert!(!has_name(&item_names(&scenario("Urgot", FAR, &[], 6.0), &[]), "Heartsteel"));
    assert!(!has_name(&item_names(&scenario("Jinx", FRONT, &[], 6.0), &[]), "Heartsteel"));
    assert!(!has_name(&item_names(&scenario("Urgot", FRONT, &[3084], 6.0), &[]), "Heartsteel"));
    let counters: &[Enemy] = &[("Ornn", &[]), ("Shen", &[]), ("Garen", &[]), ("Lux", &[6653]), ("Jinx", &[3153])];
    assert!(score(&scenario("Urgot", counters, &[], 6.0)) < score(&scenario("Urgot", FRONT, &[], 6.0)));
}

#[test]
fn reads_direction_from_items_for_all_champions() {
    for c in champions() {
        for (id, kind) in [(3802, "AP"), (3118, "AP"), (1037, "AD"), (3031, "AD"), (3124, "Karma")] {
            let mut s = game("Caitlyn", &[], &[]);
            s.players.push(player(&c.name, &[id], false));
            s.players[1].kills = 8.0;
            let seen = observed_build(&player_items(Some(&s.players[1])));
            assert_eq!(seen.label.as_deref(), Some(kind), "{}", c.name);
            let t = threats(&s);
            let expected = match kind {
                "AP" => DamageClass::Ap,
                "AD" => DamageClass::Ad,
                _ => DamageClass::Hybrid,
            };
            assert_eq!(t.fed_threats[0].damage_type, expected, "{}", c.name);
            match kind {
                "AP" => assert_eq!(t.scores.ap_damage, 100.0),
                "AD" => assert_eq!(t.scores.ad_damage, 100.0),
                _ => {}
            }
        }
    }
}

#[test]
fn focus_and_shopping_follow_the_same_direction() {
    let mut s = game("Caitlyn", &[], &[("Ezreal", &[3118, 1052, 1001, 2022]), ("Lux", &[3031])]);
    let focus = vec![s.players[1].riot_id.clone()];
    let t = analyze_enemy_threats(&s, &focus);
    assert!(t.sources.ad_damage.is_empty());
    assert_eq!(t.sources.ap_damage, ["Ezreal"]);
    assert_eq!(analyze_enemy_threats(&s, &[s.players[2].riot_id.clone()]).scores.ad_damage, 100.0);
    s.players[1].items = player("Ezreal", &[3031], false).items;
    assert_eq!(analyze_enemy_threats(&s, &focus).scores.ad_damage, 100.0);
    s.players[1].items = player("Ezreal", &[1001, 1042, 1027], false).items;
    assert_eq!(observed_build(&player_items(Some(&s.players[1]))).label, None);
    assert_eq!(analyze_enemy_threats(&s, &focus).scores.ad_damage, 100.0);
    assert_eq!(observed_build(&[find_item(3075).unwrap()]).label.as_deref(), Some("Tank"));
}

#[test]
fn reads_the_enemy_lobby() {
    let arena = &mock_scenarios()[0].snapshot;
    let t = threats(arena);
    assert!(t.scores.healing >= 50.0);
    assert!(t.scores.tank_hp >= 50.0);
    let list = recs(arena, &[]);
    assert!(list.iter().any(|r| r.priority == RecommendationPriority::MustCounter));
    assert!(list.iter().all(|r| r.item_id >= 220000));

    // Şamata dışında yoğun iyileşmeye karşı tek bir Ağır Yara eşyası koyar.
    let mut snaps = vec![arena.clone()];
    snaps.extend(["Jinx", "Brand", "Darius", "Zed", "Ornn", "Ezreal", "Gwen"].map(|c| game_in(c, &[], TANKS, GameMode::Aram)));
    for s in &snaps {
        let count = recs(s, &[]).iter().filter(|r| r.tags.iter().any(|t| t == "anti_heal")).count();
        assert_eq!(count, 1, "{}", s.active_champion);
    }

    assert!(has_name(&item_names(&mock_scenarios()[2].snapshot, &[]), "Serpent's Fang"));

    let vs_ap = game("Ornn", &[3084], AP_BURST);
    let vs_ad = game("Ornn", &[3084], AD_BURST);
    assert!(total_stat(&vs_ap, StatKey::Mr) > total_stat(&vs_ap, StatKey::Armor));
    assert!(total_stat(&vs_ad, StatKey::Armor) > total_stat(&vs_ad, StatKey::Mr));

    let snap = game("Jinx", &[], &[("Soraka", &[]), ("Zed", &[])]);
    let zed = analyze_enemy_threats(&snap, &["Zed#TR1".into()]);
    assert_eq!(zed.enemy_count, 1);
    assert!(zed.scores.healing < analyze_enemy_threats(&snap, &["Soraka#TR1".into()]).scores.healing);
}

#[test]
fn mayhem_anti_heal_is_optional() {
    for (champ, part) in [("Brand", 3916), ("Jinx", 3123), ("Ornn", 3076), ("Urgot", 3123)] {
        let s = game(champ, &[], TANKS);
        let t = threats(&s);
        let main = recommend_situational_items(&s, &[], &t, None);
        let alternatives = alternative_items(&s, &[], &t, &main, None, 6);
        assert!(!main.iter().chain(&alternatives).any(|i| i.tags.iter().any(|t| t == "anti_heal")));
        let options = optional_buys(&s, &[], &t, &main).options;
        assert_eq!((options[0].item_id, options[0].cost), (part, 800.0));
        assert!(options.len() <= 2);
        assert!(!options.iter().any(|o| main.iter().any(|i| i.item_id == o.item_id)));
    }

    let choices = |s: &LiveGameSnapshot| optional_buys(s, &[], &threats(s), &recs(s, &[]));
    let mut s = game("Brand", &[], TANKS);
    let mut ashe = player("Ashe", &[3123], false);
    ashe.team = "ORDER".into();
    s.players.push(ashe);
    assert!(choices(&s).note.contains("Takım arkadaşında"));
    for snap in [s, game("Brand", &[3916], TANKS), game("Brand", &[], AP_BURST)] {
        assert!(!choices(&snap)
            .options
            .iter()
            .any(|o| find_item(o.item_id).unwrap().has_passive("anti_heal")));
    }
    assert!(choices(&game_in("Brand", &[], TANKS, GameMode::Arena)).options.is_empty());
}

#[test]
fn recommends_for_the_build() {
    let ap = game("Kai'Sa", &[3115, 4645], TANKS);
    let ad = game("Kai'Sa", &[3124, 6672], TANKS);
    assert!(total_stat(&ap, StatKey::Ap) > total_stat(&ad, StatKey::Ap));
    assert!(total_stat(&ad, StatKey::Ad) > total_stat(&ap, StatKey::Ad));

    for enemies in [TANKS, AP_BURST, AD_BURST] {
        let snap = game("Kha'Zix", &[], enemies);
        assert_eq!(total_stat(&snap, StatKey::Ap), 0.0);
        let names = item_names(&snap, &[]);
        for banned in ["Heartsteel", "Kaenic Rookern", "Cryptbloom"] {
            assert!(!has_name(&names, banned));
        }
    }

    // Seçilen build eşyaları değiştirir, eldeki eşya seçimi ezmez.
    let build = |style: Option<BuildStyle>, champion: &str, items: &[i64]| {
        let s = LiveGameSnapshot {
            build_style: style,
            ..game(champion, items, AD_BURST)
        };
        recs(&s, &[])
            .iter()
            .map(|r| find_item(r.item_id).unwrap())
            .filter(|i| i.kind != blz_core::data::items::ItemKind::Boots)
            .take(3)
            .collect::<Vec<_>>()
    };
    let every = |style, champion: &str, items: &[i64], keys: &[StatKey]| {
        build(Some(style), champion, items)
            .iter()
            .filter(|i| keys.iter().any(|k| i.stats.val(*k) != 0.0))
            .count()
    };
    assert_eq!(every(BuildStyle::Ap, "Twitch", &[], &[StatKey::Ap]), 3);
    assert_eq!(every(BuildStyle::Ap, "Twitch", &[3031, 3085], &[StatKey::Ap]), 3);
    assert!(every(BuildStyle::Crit, "Twitch", &[], &[StatKey::Crit]) >= 2);
    assert!(every(BuildStyle::Lethality, "Twitch", &[], &[StatKey::Lethality]) >= 2);
    assert_eq!(
        every(BuildStyle::Tank, "Ambessa", &[], &[StatKey::Hp, StatKey::Armor, StatKey::Mr]),
        3
    );
    assert_eq!(build(Some(BuildStyle::Auto), "Twitch", &[]), build(None, "Twitch", &[]));

    let snap = game("Jinx", &[3153], TANKS);
    assert_ne!(item_names(&snap, &[augment("Dual Wield")]), item_names(&snap, &[]));

    let brand = game("Brand", &[4645], TANKS);
    assert!(!has_name(&item_names(&brand, &[augment("Jeweled Gauntlet")]), "Infinity Edge"));
    assert_eq!(total_stat(&brand, StatKey::Ad), 0.0);
}

#[test]
fn mayhem_uses_only_v5_cards() {
    let cards = catalog_for_mode(augment_catalog(), GameMode::AramMayhem);
    assert_eq!(cards.iter().map(|c| c.id).collect::<HashSet<_>>().len(), 241);
    assert_eq!(cards.iter().filter(|c| c.spell_bound.as_deref() == Some("spell")).count(), 32);
    assert_eq!(
        cards
            .iter()
            .filter(|c| c.spell_bound.as_deref().is_some_and(|s| s != "spell"))
            .count(),
        4
    );
    assert!(!cards.iter().any(|c| c.id == 2006));
}

#[test]
fn rules_and_robustness() {
    let names = item_names(&game("Jinx", &[3036], TANKS), &[]);
    assert!(!has_name(&names, "Lord Dominik's Regards"));
    assert!(!has_name(&names, "Mortal Reminder"));
    assert_eq!(names.iter().collect::<HashSet<_>>().len(), names.len());

    assert_eq!(recs(&game("Jinx", &[], TANKS), &[]).len(), 6);
    assert_eq!(recs(&game("Jinx", &[3006, 3031], TANKS), &[]).len(), 4);

    assert!(!item_names(&game("Yepyeni Şampiyon", &[], TANKS), &[]).is_empty());
    let mut alone = game("Jinx", &[], &[]);
    assert_eq!(threats(&alone).enemy_count, 0);
    assert!(!item_names(&alone, &[]).is_empty());
    alone.players.clear();
    assert!(recs(&alone, &[]).is_empty());

    for m in mock_scenarios() {
        let ids: HashSet<i64> = catalog_for_mode(augment_catalog(), m.snapshot.game_mode)
            .iter()
            .map(|a| a.id)
            .collect();
        for id in m.offered_augment_ids.iter().chain(&m.picked_augment_ids) {
            assert!(ids.contains(id));
        }
        for item in m.snapshot.players.iter().flat_map(|p| &p.items) {
            assert!(find_item(item.item_id).is_some());
        }
    }
}

// Kaynakta bu kuralların testi yok; beklentiler shopRules.ts'in node çıktısıyla aynıdır.
#[test]
fn shop_rules() {
    assert!(suggests_removed_item("Fırsat al.", GameMode::Aram));
    assert!(!suggests_removed_item("Fırsat bulunca saldır.", GameMode::Aram));
    assert!(!suggests_removed_item("Fırsat (Opportunity) ARAM mağazasında yok.", GameMode::Aram));
    assert!(!suggests_removed_item("Fırsat al.", GameMode::Arena));
    assert_eq!(check_purchases("Manamune al.", GameMode::Aram, &[], None), "Manaveren al.");
    assert_eq!(check_purchases("Manamune al.", GameMode::Arena, &[], None), "Manamune al.");
}
