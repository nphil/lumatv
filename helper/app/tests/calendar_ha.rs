//! The `calendar` topic against a fake LumaShow integration: what the integration sends of the calendars the owner shared is the topic's
//! events, nothing of it is kept or served while the plugin is off or the session is over, and the UI's fixture is what the topic says.

use ha_bridge::fake::FakeIntegration;
use ha_bridge::wire::Message;
use lumatv_helper::calendar::Relay;
use lumatv_helper::config::{Config, Paths};
use lumatv_helper::control::Stop;
use lumatv_helper::ctx::Ctx;
use lumatv_helper::ha_plugin;
use lumatv_helper::hub::Hub;
use lumatv_helper::onhome::{OnHome, testing};
use lumatv_helper::plugins::{roster, session};
use lumatv_helper::schedule::{DAY_MS, Event, events_from_topic};
use lumatv_helper::settings::SettingsStore;
use serde_json::{Map, Value, json};
use std::sync::Arc;
use std::time::{Duration, Instant};

const KEY: [u8; 32] = [7; 32];
const WITHIN: Duration = Duration::from_secs(5);
/// The moment the fixture is made at: 2026-11-30 12:00 UTC, so its December events are ahead of it.
const FIXTURE_NOW_MS: u64 = 1_796_040_000_000;

struct Rig {
    _dir: tempfile::TempDir,
    hub: Arc<Hub>,
    onhome: OnHome,
    switch: Arc<session::Shared>,
    calendar: Arc<Relay>,
}

fn set(shared: &session::Shared, on: bool) {
    let approved = roster::Approved { id: ha_plugin::ID.into(), approve: ha_plugin::OPT_IN.approval() };
    shared.set_roster(&roster::Roster { first_party: if on { vec![approved] } else { Vec::new() }, ..roster::Roster::default() }, None);
}

fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let hub = Arc::new(Hub::new(1));
    let settings = Arc::new(SettingsStore::new(dir.path().join("settings"), hub.clone()));
    let config = Config { onhome: lumatv_helper::config::OnHomeConfig { port: 0 }, ..Config::default() };
    let ctx = Ctx { config: Arc::new(config), paths: Paths::new(dir.path()), hub: hub.clone(), settings, stop: Stop::new() };
    let switch = session::Shared::new(ctx.hub.clone(), ctx.settings.clone(), Duration::from_secs(1), Arc::new(|| 0));
    switch.offer(&ha_plugin::OPT_IN, Arc::new(|| {}));
    set(&switch, true);
    let deps = testing::keyed_deps(Some(KEY));
    let calendar = deps.calendar.clone();
    let onhome = OnHome::new(&ctx, deps, &switch);
    Rig { _dir: dir, hub, onhome, switch, calendar }
}

fn recorded() -> Value {
    serde_json::from_str(include_str!("fixtures/ha_calendar_snapshot.json")).unwrap()
}

fn body(v: Value) -> Map<String, Value> {
    v.as_object().unwrap().clone()
}

fn wait_for(rig: &Rig, what: &str, check: impl Fn(&Value) -> bool) -> Value {
    let until = Instant::now() + WITHIN;
    loop {
        let doc = rig.hub.get("calendar").unwrap_or(Value::Null);
        if check(&doc) {
            return doc;
        }
        assert!(Instant::now() < until, "{what}: the topic is {doc}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn the_calendars_the_integration_shares_become_the_calendar_topic_and_go_with_the_session_and_the_switch() {
    let r = rig();
    r.onhome.look();
    let addr = r.onhome.local_addr().unwrap();
    let mut it = FakeIntegration::connect(addr, &KEY).unwrap();
    let welcome = it.hello(&[("states", 1), ("actions", 1), ("calendar", 1)]).unwrap();
    assert!(welcome.modules.contains_key("calendar"), "the TV speaks the calendar module");
    let idle = wait_for(&r, "published", |d| d["connected"] == true);
    assert_eq!((idle["on"].clone(), idle["events"].clone()), (json!(true), json!([])));

    let sent = recorded()["snapshot"].clone();
    let list = body(json!({"calendars": [{"id": "calendar.family", "name": "Family"}]}));
    it.send(&Message::Other { module: "calendar".into(), kind: "list".into(), body: list }).unwrap();
    let (first, rest) = sent.as_array().unwrap().split_at(2);
    // a calendar over a message's size arrives in parts: nothing is shown until the last one
    let part = |rev: u64, n: u64, more: bool, events: &[Value]| body(json!({"calendar": "calendar.family", "rev": rev, "part": n, "more": more, "available": true, "name": "Family", "events": events}));
    it.send(&Message::Other { module: "calendar".into(), kind: "snapshot".into(), body: part(1, 0, true, first) }).unwrap();
    it.send(&Message::Other { module: "calendar".into(), kind: "snapshot".into(), body: part(1, 1, false, rest) }).unwrap();
    let doc = wait_for(&r, "events", |d| d["events"].as_array().is_some_and(|e| e.len() == 6));
    let events = events_from_topic(&doc);
    let titles: Vec<&str> = events.iter().map(|e| e.title.as_str()).collect();
    assert_eq!(titles, ["Trash day", "Dentist", "Piano", "Book club at Jo's", "Piano", "Grandma visits"]);
    assert_eq!(doc["calendars"][0]["name"], "Family");

    // the switch goes off: the listener stops, and the topic says it holds nothing
    set(&r.switch, false);
    r.onhome.look();
    let off = wait_for(&r, "off", |d| d["on"] == false);
    assert_eq!((off["events"].clone(), off["calendars"].clone(), off["connected"].clone()), (json!([]), json!([]), json!(false)));
    assert!(!r.calendar.carried());
}

#[test]
fn a_session_that_ends_takes_its_events_with_it() {
    let r = rig();
    r.onhome.look();
    let mut it = FakeIntegration::connect(r.onhome.local_addr().unwrap(), &KEY).unwrap();
    it.hello(&[("states", 1), ("actions", 1), ("calendar", 1)]).unwrap();
    let list = body(json!({"calendars": [{"id": "calendar.family", "name": "Family"}]}));
    it.send(&Message::Other { module: "calendar".into(), kind: "list".into(), body: list }).unwrap();
    let events = recorded()["snapshot"].clone();
    let snap = body(json!({"calendar": "calendar.family", "rev": 1, "part": 0, "more": false, "available": true, "events": events}));
    it.send(&Message::Other { module: "calendar".into(), kind: "snapshot".into(), body: snap }).unwrap();
    wait_for(&r, "events", |d| d["events"].as_array().is_some_and(|e| !e.is_empty()));
    it.bye("unloaded").unwrap();
    let gone = wait_for(&r, "gone", |d| d["connected"] == false);
    assert_eq!(gone["events"], json!([]));
}

/// `tests/fixtures/calendar.json`: the `calendar` topic of two shared calendars, for the surfaces that read it before the TV has calendars of
/// its own (the Home card and the calendar page). Two calendars, a long note, a multi-day all-day event, one of no length, and two events
/// that overlap. A test fails when it and the code differ; `BLESS=1` rewrites it when that is meant.
#[test]
fn the_ui_fixture_is_what_the_topic_says() {
    let relay = Relay::default();
    relay.session(true);
    let now = Instant::now();
    let list = body(json!({"calendars": [{"id": "calendar.family", "name": "Family"}, {"id": "calendar.work", "name": "Work"}]}));
    assert!(relay.heard("list", &list, now, FIXTURE_NOW_MS));
    let family = recorded()["snapshot"].clone();
    let snap = |calendar: &str, events: Value| body(json!({"calendar": calendar, "rev": 1, "part": 0, "more": false, "available": true, "events": events}));
    assert!(relay.heard("snapshot", &snap("calendar.family", family), now, FIXTURE_NOW_MS));
    let work = json!([
        {"id": "w1|2026-12-07T09:00:00-05:00", "title": "Standup", "start": "2026-12-07T09:00:00-05:00", "end": "2026-12-07T09:15:00-05:00", "all_day": false},
        {"id": "w2|2026-12-07T09:00:00-05:00", "title": "Quarterly planning with the whole team, both offices and the people joining from the road", "start": "2026-12-07T09:00:00-05:00", "end": "2026-12-07T12:00:00-05:00", "all_day": false, "place": "Room 4B, second floor, the old building", "note": "Agenda: roadmap, hiring, budget.\nBring last quarter's numbers.\nLunch is provided."},
        {"id": "w3|2026-12-11", "title": "Release", "start": "2026-12-11T17:00:00-05:00", "end": "2026-12-11T17:00:00-05:00", "all_day": false},
        {"id": "w4|2026-12-21", "title": "Office closed", "start": "2026-12-21", "end": "2027-01-02", "all_day": true}
    ]);
    assert!(relay.heard("snapshot", &snap("calendar.work", work), now, FIXTURE_NOW_MS));
    let doc = relay.topic(true, FIXTURE_NOW_MS);
    let events = events_from_topic(&doc);
    assert_eq!(events.len(), 10);
    let closed: &Event = events.iter().find(|e| e.title == "Office closed").unwrap();
    assert_eq!((closed.end - closed.start) / DAY_MS, 12, "all-day events are UTC midnights, the end after the last day");
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/calendar.json");
    let text = serde_json::to_string_pretty(&doc).unwrap() + "\n";
    if std::env::var_os("BLESS").is_some() {
        std::fs::write(&file, &text).unwrap();
    }
    let kept: Value = serde_json::from_str(&std::fs::read_to_string(&file).expect("tests/fixtures/calendar.json (BLESS=1 writes it)")).unwrap();
    assert_eq!(doc, kept, "the helper's calendar topic differs from tests/fixtures/calendar.json; BLESS=1 rewrites it when that is meant");
}
