mod common;
use blz_core::data::{champions::*, items::*, mock::mock_scenarios};
use blz_core::engine::v5::types::*;
use blz_core::types::GameMode;
use common::*;

#[test]
fn champions_pools_and_mocks_match() {
    let want = golden("data");
    let mut out = vec![];
    compare("champions", &want["champions"], &champions(), &mut out);
    for (name, mode) in [
        ("arena", GameMode::Arena),
        ("aram", GameMode::Aram),
        ("aram_mayhem", GameMode::AramMayhem),
        ("classic", GameMode::Classic),
        ("unknown", GameMode::Unknown),
    ] {
        let ids: Vec<i64> = shop_pool(mode).iter().map(|i| i.id).collect();
        compare(name, &want["pools"][name], &ids, &mut out);
    }
    compare("mocks", &want["mocks"], &mock_scenarios(), &mut out);
    finish(out);
}

#[test]
fn lookups() {
    assert_eq!(
        lookup_champion(&["game_character_displayname_MonkeyKing", "Vukong"]).key,
        "monkeyking"
    );
    assert_eq!(lookup_champion(&["", "Nunu & Willump"]).key, "nunu");
    assert_eq!(lookup_champion(&["", ""]).name, "Bilinmeyen");
    assert_eq!(find_item(223_031).map(|i| i.base_id), Some(3031));
    assert_eq!((DATA.augments.len(), DATA.champions.len()), (241, 173));
    assert!(get_coeff_record(1134).is_some() && get_champion("AATROX").is_some() && get_augment(1001).is_some());
}
