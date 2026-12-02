use super::*;
use crate::profiles::Store;
use std::fs;

fn card(id: &str, kind: &str, col: i64, row: i64, span: i64, rows: i64) -> Value {
    json!({"id": id, "type": kind, "col": col, "row": row, "span": span, "rows": rows})
}

fn layout_of(widgets: Vec<Value>) -> Value {
    json!({"grid": {"cols": 12, "rows": 16}, "widgets": widgets})
}

fn kinds(layout: &Value) -> Vec<(String, String)> {
    grid::widgets(layout).iter().map(|w| (w["id"].as_str().unwrap().to_owned(), w["type"].as_str().unwrap().to_owned())).collect()
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter().map(|(a, b)| ((*a).to_owned(), (*b).to_owned())).collect()
}

#[test]
fn the_first_retired_card_becomes_smart_home_in_its_place_and_the_other_goes() {
    let before = layout_of(vec![
        card("clock", "clock", 0, 0, 3, 4),
        card("home", "homeassistant", 3, 0, 4, 5),
        card("cams", "cameras", 7, 0, 5, 5),
    ]);
    let after = layout(&before).unwrap();
    assert_eq!(kinds(&after), pairs(&[("clock", "clock"), ("onhome", "onhome")]));
    let smart = &grid::widgets(&after)[1];
    assert_eq!([&smart["col"], &smart["row"], &smart["span"], &smart["rows"]], [&json!(3), &json!(0), &json!(4), &json!(5)]);
    assert!(smart.get("title").is_none(), "the At home title does not carry over");
    let cameras_first = layout_of(vec![card("cams", "cameras", 0, 0, 6, 5), card("home", "homeassistant", 6, 0, 6, 5)]);
    assert_eq!(kinds(&layout(&cameras_first).unwrap()), pairs(&[("onhome", "onhome")]));
    assert_eq!(grid::widgets(&layout(&cameras_first).unwrap())[0]["span"], 6, "the first retired card's place, whichever type");
}

#[test]
fn a_dashboard_with_smart_home_only_loses_its_retired_cards() {
    let before = layout_of(vec![card("home", "homeassistant", 0, 0, 4, 4), card("smart", "onhome", 4, 0, 4, 4), card("cams", "cameras", 8, 0, 4, 4)]);
    assert_eq!(kinds(&layout(&before).unwrap()), pairs(&[("smart", "onhome")]));
}

#[test]
fn a_small_card_is_raised_to_the_minimum_when_there_is_room_and_removed_when_there_is_not() {
    let min = grid::type_of("onhome").unwrap().min;
    let roomy = layout_of(vec![card("home", "homeassistant", 0, 0, 2, 2)]);
    let smart = &grid::widgets(&layout(&roomy).unwrap())[0].clone();
    assert_eq!((smart["span"].as_i64(), smart["rows"].as_i64()), (Some(min.0), Some(min.1)));
    let hemmed = layout_of(vec![card("home", "homeassistant", 0, 0, 2, 2), card("weather", "weather", 2, 0, 4, 4)]);
    assert_eq!(kinds(&layout(&hemmed).unwrap()), pairs(&[("weather", "weather")]));
    let at_the_edge = layout_of(vec![card("home", "homeassistant", 11, 0, 1, 3)]);
    assert!(grid::widgets(&layout(&at_the_edge).unwrap()).is_empty());
}

#[test]
fn a_hidden_card_stays_hidden_and_a_layout_in_pixel_rows_keeps_them_while_the_card_is_big_enough() {
    let mut hidden = card("home", "homeassistant", 0, 0, 4, 4);
    hidden["hidden"] = json!(true);
    assert_eq!(grid::widgets(&layout(&layout_of(vec![hidden])).unwrap())[0]["hidden"], true);
    let shipped_like = json!({"grid": {"cols": 12, "gutter": 20, "rows": [222, 238, 392]}, "widgets": [
        card("clock", "clock", 0, 0, 4, 1), card("home", "homeassistant", 0, 1, 4, 1)]});
    let after = layout(&shipped_like).unwrap();
    assert_eq!(after["grid"]["rows"], json!([222, 238, 392]));
    assert_eq!(grid::widgets(&after)[1], json!({"id": "onhome", "type": "onhome", "col": 0, "row": 1, "span": 4, "rows": 1}));
}

#[test]
fn a_migrated_layout_and_one_without_retired_cards_are_left_alone() {
    let before = layout_of(vec![card("home", "homeassistant", 0, 0, 4, 4), card("cams", "cameras", 4, 0, 4, 4)]);
    assert!(layout(&layout(&before).unwrap()).is_none());
    assert!(layout(&layout_of(vec![card("clock", "clock", 0, 0, 3, 4)])).is_none());
    assert!(layout(&json!({"settings": {}})).is_none(), "no widgets list inherits the shipped one");
}

#[test]
fn every_profiles_working_copy_stored_copy_and_other_dashboards_are_migrated_once() {
    let dir = tempfile::tempdir().unwrap();
    let theme = dir.path().join("theme");
    fs::create_dir(&theme).unwrap();
    fs::write(theme.join("theme.json"), r#"{"material":"light"}"#).unwrap();
    let old = layout_of(vec![card("home", "homeassistant", 0, 0, 4, 4), card("dock", "dock", 0, 4, 12, 4)]);
    fs::write(theme.join("layout.json"), serde_json::to_vec(&old).unwrap()).unwrap();
    let mut store = Store::open(dir.path());
    assert!(store.ready());
    let working = || -> Value { serde_json::from_slice(&fs::read(theme.join("layout.json")).unwrap()).unwrap() };
    assert_eq!(kinds(&working()), pairs(&[("onhome", "onhome"), ("dock", "dock")]));
    let owner = store.active_id().to_owned();
    let profile = dir.path().join("profiles").join(&owner);
    let stored: Value = serde_json::from_slice(&fs::read(profile.join("layout.json")).unwrap()).unwrap();
    assert_eq!(kinds(&stored), pairs(&[("onhome", "onhome"), ("dock", "dock")]));

    let evening = layout_of(vec![card("cams", "cameras", 0, 0, 6, 5), card("dock", "dock", 0, 5, 12, 4)]);
    let bank = json!({"generation": 1, "active": "home", "dashboards": [
        {"id": "home", "name": "Home"}, {"id": "dashboard-1", "name": "Evening", "layout": evening}]});
    fs::write(profile.join("dashboards.json"), serde_json::to_vec(&bank).unwrap()).unwrap();
    store.index.cards = 0;
    store.take_cards().unwrap();
    let bank: Value = serde_json::from_slice(&fs::read(profile.join("dashboards.json")).unwrap()).unwrap();
    assert_eq!(kinds(&bank["dashboards"][1]["layout"]), pairs(&[("onhome", "onhome"), ("dock", "dock")]));
    let (before, after) = (fs::read(profile.join("dashboards.json")).unwrap(), fs::read(theme.join("layout.json")).unwrap());
    store.take_cards().unwrap();
    assert_eq!((fs::read(profile.join("dashboards.json")).unwrap(), fs::read(theme.join("layout.json")).unwrap()), (before, after));
}
