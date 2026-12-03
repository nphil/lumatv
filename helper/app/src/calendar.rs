//! The calendar events Home Assistant shares with the TV: module `calendar` of the LumaShow integration (its protocol §10e), kept in memory
//! with a size cap and published as the `calendar` topic in the shape of [`crate::schedule`] (epoch milliseconds, an all-day event's dates as
//! UTC midnights).
//!
//! The TV only listens: Home Assistant decides which calendars the TV gets and sends them when the session begins, when they change and
//! every 15 minutes. A calendar's events arrive as one set, in parts; the set replaces that calendar's events when its last part is in, and
//! a half-received one is dropped after 10 s. Like everything the integration gave the TV, the events are dropped when the session ends
//! (protocol §3), and nothing is kept on disk. Nothing is heard while the Home Assistant plugin is off: the listener does not run.

use crate::ha_weather::{day_number, parse_iso};
use crate::hub::Hub;
use crate::schedule::{DAY_MS, Event, MAX_EVENTS, MAX_NOTE, MAX_TITLE, events_to_topic};
use parking_lot::Mutex;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// The module of the LumaShow integration that carries calendars, and the version the TV speaks.
pub const MODULE: &str = "calendar";
pub const MODULE_VERSION: u32 = 1;
pub const TOPIC: &str = "calendar";
/// A set of parts that is not complete this long after it began is dropped.
const HALF: Duration = Duration::from_secs(10);
/// The most calendars one session lists, and the most bytes of events kept (the topic goes to every reader, whole): over it, the oldest
/// events go first.
const MAX_CALENDARS: usize = 8;
const MAX_BYTES: usize = 768 * 1024;

/// One calendar the integration shares.
struct Set {
    name: String,
    /// `false`: the integration could not read it; the events are the last it sent.
    available: bool,
    events: Vec<Event>,
    /// When the last complete set arrived (Unix ms); 0 before one has.
    at_ms: u64,
}

/// The parts of one send that have come.
struct Half {
    rev: u64,
    next: u64,
    began: Instant,
    events: Vec<Event>,
}

#[derive(Default)]
struct Heard {
    carried: bool,
    /// The calendars the integration listed, in its order.
    order: Vec<String>,
    sets: BTreeMap<String, Set>,
    halves: BTreeMap<String, Half>,
    /// Counts every change of what the topic says.
    rev: u64,
    /// What the topic last said: its `rev`, whether the plugin is on and whether a session carries the module.
    published: Option<(u64, bool, bool)>,
}

/// The module as the On Home listener hears it: filled by the listener, read for the topic.
#[derive(Default)]
pub struct Relay {
    heard: Mutex<Heard>,
}

/// A stable 16-hex id for an event: the calendar and the integration's id for the occurrence (the TV's records cut an id at 120 characters,
/// and a calendar's own uid can be as long).
fn id_of(calendar: &str, wire_id: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in calendar.bytes().chain(*b"|").chain(wire_id.bytes()) {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

fn cut(v: &Value, key: &str, max: usize) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or("").chars().take(max).collect()
}

/// A date `YYYY-MM-DD` as the milliseconds of its UTC midnight.
fn date_ms(text: &str) -> Option<u64> {
    if text.len() != 10 {
        return None;
    }
    u64::try_from(day_number(text)?).ok().map(|day| day * DAY_MS)
}

/// A time with an offset as epoch milliseconds.
fn instant_ms(text: &str) -> Option<u64> {
    u64::try_from(parse_iso(text)?).ok().map(|s| s * 1000)
}

/// One event of a snapshot part; `None` for one without an id or usable times.
fn event_of(calendar: &str, v: &Value) -> Option<Event> {
    let wire_id = v.get("id").and_then(Value::as_str).filter(|id| !id.is_empty())?;
    let all_day = v.get("all_day").and_then(Value::as_bool).unwrap_or(false);
    let when = |key: &str| {
        let text = v.get(key).and_then(Value::as_str)?;
        if all_day { date_ms(text) } else { instant_ms(text) }
    };
    let start = when("start")?;
    let end = when("end")?.max(start);
    Some(Event {
        id: id_of(calendar, wire_id),
        calendar: calendar.to_owned(),
        title: cut(v, "title", MAX_TITLE),
        start,
        end,
        all_day,
        place: cut(v, "place", MAX_TITLE),
        note: cut(v, "note", MAX_NOTE),
    })
}

fn size_of(e: &Event) -> usize {
    96 + e.id.len() + e.calendar.len() + e.title.len() + e.place.len() + e.note.len()
}

impl Heard {
    /// Drops what is half received and has waited too long.
    fn expire(&mut self, now: Instant) {
        self.halves.retain(|_, half| now.duration_since(half.began) < HALF);
    }

    /// Keeps the events under the caps, the oldest first to go.
    fn trim(&mut self) {
        let mut count: usize = self.sets.values().map(|s| s.events.len()).sum();
        let mut bytes: usize = self.sets.values().flat_map(|s| &s.events).map(size_of).sum();
        while count > MAX_EVENTS || bytes > MAX_BYTES {
            let oldest = self.sets.iter().filter_map(|(id, s)| Some((s.events.first()?.start, id))).min().map(|(_, id)| id.clone());
            let Some(set) = oldest.and_then(|id| self.sets.get_mut(&id)) else { return };
            bytes -= size_of(&set.events.remove(0));
            count -= 1;
        }
    }

    fn list(&mut self, body: &Map<String, Value>) {
        let listed = body.get("calendars").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
        let mut order: Vec<String> = Vec::new();
        for item in listed {
            let Some(id) = item.get("id").and_then(Value::as_str).filter(|id| id.starts_with("calendar.")) else { continue };
            if order.iter().any(|o| o == id) {
                continue;
            }
            if order.len() == MAX_CALENDARS {
                break;
            }
            let name = item.get("name").and_then(Value::as_str).filter(|n| !n.trim().is_empty()).unwrap_or(id);
            let name: String = name.chars().take(MAX_TITLE).collect();
            self.sets.entry(id.to_owned()).or_insert_with(|| Set { name: String::new(), available: false, events: Vec::new(), at_ms: 0 }).name = name;
            order.push(id.to_owned());
        }
        // a calendar the person took off the list is gone with its events
        self.sets.retain(|id, _| order.contains(id));
        self.halves.retain(|id, _| order.contains(id));
        self.order = order;
    }

    /// One part of a snapshot; whether it changed what the topic says.
    fn snapshot(&mut self, body: &Map<String, Value>, now: Instant, now_ms: u64) -> bool {
        let Some(calendar) = body.get("calendar").and_then(Value::as_str).filter(|c| self.sets.contains_key(*c)).map(str::to_owned) else { return false };
        if body.get("available").and_then(Value::as_bool) == Some(false) {
            self.halves.remove(&calendar);
            let set = self.sets.get_mut(&calendar).expect("checked above");
            return std::mem::replace(&mut set.available, false);
        }
        let rev = body.get("rev").and_then(Value::as_u64).unwrap_or(0);
        let part = body.get("part").and_then(Value::as_u64).unwrap_or(0);
        let more = body.get("more").and_then(Value::as_bool).unwrap_or(false);
        let listed = body.get("events").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
        let mut gathered = if part == 0 {
            Vec::new()
        } else {
            // another send's part leaves the set being gathered alone
            if !self.halves.get(&calendar).is_some_and(|half| half.rev == rev && half.next == part) {
                return false;
            }
            self.halves.remove(&calendar).map(|half| half.events).unwrap_or_default()
        };
        gathered.extend(listed.iter().filter_map(|e| event_of(&calendar, e)));
        if more {
            self.halves.insert(calendar, Half { rev, next: part + 1, began: now, events: gathered });
            return false;
        }
        gathered.sort_by(|a, b| (a.start, &a.id).cmp(&(b.start, &b.id)));
        gathered.dedup_by(|a, b| a.id == b.id);
        let set = self.sets.get_mut(&calendar).expect("checked above");
        (set.events, set.available, set.at_ms) = (gathered, true, now_ms);
        self.trim();
        true
    }
}

impl Relay {
    /// A session began (`carried`: it agreed on the module) or ended (`false`): what the last one said is dropped.
    pub fn session(&self, carried: bool) {
        let mut heard = self.heard.lock();
        let changed = heard.carried != carried || !heard.sets.is_empty();
        *heard = Heard { carried, rev: heard.rev + u64::from(changed), published: heard.published, ..Heard::default() };
    }

    /// Whether the active session carries the module.
    pub fn carried(&self) -> bool {
        self.heard.lock().carried
    }

    /// One message of the module from the integration; whether what the topic says changed.
    pub fn heard(&self, kind: &str, body: &Map<String, Value>, now: Instant, now_ms: u64) -> bool {
        let mut heard = self.heard.lock();
        if !heard.carried {
            return false;
        }
        heard.expire(now);
        let changed = match kind {
            "list" => {
                heard.list(body);
                true
            }
            "snapshot" => heard.snapshot(body, now, now_ms),
            _ => false,
        };
        heard.rev += u64::from(changed);
        changed
    }

    /// The topic's document: the events of every calendar by start, and which calendars they are from. `on`: the Home Assistant plugin is on.
    fn document(heard: &Heard, on: bool, now_ms: u64) -> Value {
        let mut events: Vec<Event> = heard.sets.values().flat_map(|s| s.events.iter().cloned()).collect();
        events.sort_by(|a, b| (a.start, &a.id).cmp(&(b.start, &b.id)));
        let mut topic = events_to_topic(&events);
        let calendars: Vec<Value> = heard
            .order
            .iter()
            .filter_map(|id| {
                let s = heard.sets.get(id)?;
                Some(json!({"id": id, "name": s.name, "available": s.available, "events": s.events.len(), "updated": s.at_ms}))
            })
            .collect();
        if let Value::Object(map) = &mut topic {
            map.insert("on".into(), json!(on));
            map.insert("connected".into(), json!(heard.carried));
            map.insert("calendars".into(), Value::Array(calendars));
            map.insert("at".into(), json!(now_ms));
        }
        topic
    }

    /// The topic's document as it stands.
    pub fn topic(&self, on: bool, now_ms: u64) -> Value {
        Self::document(&self.heard.lock(), on, now_ms)
    }

    /// Puts the topic on the hub when it has changed since it was last put there.
    pub fn publish(&self, hub: &Hub, on: bool, now_ms: u64) {
        let mut heard = self.heard.lock();
        let key = (heard.rev, on, heard.carried);
        if heard.published == Some(key) {
            return;
        }
        heard.published = Some(key);
        let doc = Self::document(&heard, on, now_ms);
        drop(heard);
        hub.set(TOPIC, doc);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Value {
        serde_json::from_str(include_str!("../tests/fixtures/ha_calendar_snapshot.json")).unwrap()
    }

    fn snapshot(calendar: &str, rev: u64, part: u64, more: bool, events: &[Value]) -> Map<String, Value> {
        json!({"calendar": calendar, "rev": rev, "part": part, "more": more, "available": true, "events": events}).as_object().unwrap().clone()
    }

    fn list(ids: &[&str]) -> Map<String, Value> {
        json!({"calendars": ids.iter().map(|id| json!({"id": id, "name": id.trim_start_matches("calendar.")})).collect::<Vec<_>>()}).as_object().unwrap().clone()
    }

    fn relay(ids: &[&str]) -> (Relay, Instant) {
        let relay = Relay::default();
        relay.session(true);
        let now = Instant::now();
        assert!(relay.heard("list", &list(ids), now, 0));
        (relay, now)
    }

    #[test]
    fn a_recorded_snapshot_becomes_the_contracts_events_with_dates_as_utc_midnights_and_times_as_instants() {
        let recorded = fixture();
        let sent = recorded["snapshot"].as_array().unwrap();
        let (relay, now) = relay(&["calendar.family"]);
        assert!(relay.heard("snapshot", &snapshot("calendar.family", 1, 0, false, sent), now, 5_000));
        let topic = relay.topic(true, 9_000);
        let events = crate::schedule::events_from_topic(&topic);
        assert_eq!(events.len(), sent.len());
        let trash = &events[0];
        // 2026-12-03 is day 20,790 since the epoch
        assert_eq!((trash.title.as_str(), trash.all_day, trash.start, trash.end), ("Trash day", true, 20_790 * DAY_MS, 20_791 * DAY_MS));
        let dentist = events.iter().find(|e| e.title == "Dentist").unwrap();
        assert_eq!((dentist.start, dentist.end, dentist.all_day), (1_796_484_600_000, 1_796_488_200_000, false), "10:30 at -05:00 is 15:30 UTC");
        assert_eq!((dentist.place.as_str(), dentist.note.as_str()), ("12 Oak St", "Bring the forms.\nSecond floor."));
        let pianos: Vec<_> = events.iter().filter(|e| e.title == "Piano").collect();
        assert!(pianos.len() == 2 && pianos[0].id != pianos[1].id, "two occurrences of one series are two events");
        assert_eq!(topic["calendars"], json!([{"id": "calendar.family", "name": "family", "available": true, "events": sent.len(), "updated": 5_000}]));
        assert_eq!((topic["on"].clone(), topic["connected"].clone()), (json!(true), json!(true)));
    }

    #[test]
    fn a_calendar_in_parts_replaces_the_old_events_only_when_the_last_part_is_in_and_a_stray_part_is_ignored() {
        let recorded = fixture();
        let sent = recorded["snapshot"].as_array().unwrap();
        let (relay, now) = relay(&["calendar.family", "calendar.work"]);
        assert!(relay.heard("snapshot", &snapshot("calendar.family", 1, 0, false, &sent[..1]), now, 1));
        assert!(!relay.heard("snapshot", &snapshot("calendar.family", 2, 0, true, &sent[..2]), now, 2), "half a set changes nothing");
        assert_eq!(relay.topic(true, 3)["events"].as_array().unwrap().len(), 1, "what was there stays until the set is whole");
        assert!(!relay.heard("snapshot", &snapshot("calendar.family", 9, 1, false, &sent[2..3]), now, 3), "another send's part is not this one's");
        assert!(relay.heard("snapshot", &snapshot("calendar.family", 2, 1, false, &sent[2..4]), now, 4));
        assert_eq!(relay.topic(true, 5)["events"].as_array().unwrap().len(), 4);
        assert!(relay.heard("snapshot", &snapshot("calendar.work", 1, 0, false, &sent[4..5]), now, 6));
        assert_eq!(relay.topic(true, 7)["events"].as_array().unwrap().len(), 5, "calendars are kept apart");
        assert!(!relay.heard("snapshot", &snapshot("calendar.other", 1, 0, false, &sent[..1]), now, 8), "a calendar that was not listed is not kept");
    }

    #[test]
    fn a_half_received_set_is_dropped_after_ten_seconds() {
        let recorded = fixture();
        let sent = recorded["snapshot"].as_array().unwrap();
        let (relay, now) = relay(&["calendar.family"]);
        relay.heard("snapshot", &snapshot("calendar.family", 1, 0, true, &sent[..2]), now, 1);
        assert!(!relay.heard("snapshot", &snapshot("calendar.family", 1, 1, false, &sent[2..3]), now + Duration::from_secs(11), 2));
        assert_eq!(relay.topic(true, 3)["events"], json!([]));
    }

    #[test]
    fn an_unavailable_calendar_keeps_its_events_and_says_so_and_one_taken_off_the_list_goes() {
        let recorded = fixture();
        let sent = recorded["snapshot"].as_array().unwrap();
        let (relay, now) = relay(&["calendar.family", "calendar.work"]);
        relay.heard("snapshot", &snapshot("calendar.family", 1, 0, false, &sent[..2]), now, 1);
        relay.heard("snapshot", &snapshot("calendar.work", 1, 0, false, &sent[2..3]), now, 1);
        let gone = json!({"calendar": "calendar.family", "available": false}).as_object().unwrap().clone();
        assert!(relay.heard("snapshot", &gone, now, 2) && !relay.heard("snapshot", &gone, now, 3), "said once is news, twice is not");
        let topic = relay.topic(true, 4);
        assert_eq!((topic["events"].as_array().unwrap().len(), topic["calendars"][0]["available"].clone()), (3, json!(false)));
        assert!(relay.heard("list", &list(&["calendar.work"]), now, 5));
        assert_eq!(relay.topic(true, 6)["events"].as_array().unwrap().len(), 1, "the unticked calendar's events are gone");
    }

    #[test]
    fn the_events_are_dropped_when_the_session_ends_and_nothing_is_heard_without_one() {
        let recorded = fixture();
        let sent = recorded["snapshot"].as_array().unwrap();
        let (relay, now) = relay(&["calendar.family"]);
        relay.heard("snapshot", &snapshot("calendar.family", 1, 0, false, sent), now, 1);
        relay.session(false);
        let topic = relay.topic(true, 2);
        assert_eq!((topic["events"].clone(), topic["connected"].clone(), topic["calendars"].clone()), (json!([]), json!(false), json!([])));
        assert!(!relay.heard("snapshot", &snapshot("calendar.family", 2, 0, false, sent), now, 3));
    }

    #[test]
    fn a_calendar_over_the_caps_loses_its_oldest_events_first_and_a_damaged_event_is_dropped() {
        let (relay, now) = relay(&["calendar.family"]);
        let many: Vec<Value> = (0..MAX_EVENTS + 10)
            .map(|n| json!({"id": format!("u{n}"), "title": "x", "start": format!("2026-12-{:02}", n % 28 + 1), "end": "2027-01-01", "all_day": true}))
            .chain([json!({"id": "bad", "start": "nonsense", "end": "x"}), json!({"title": "no id", "start": "2026-12-01", "end": "2026-12-02", "all_day": true})])
            .collect();
        assert!(relay.heard("snapshot", &snapshot("calendar.family", 1, 0, false, &many), now, 1));
        let events = relay.topic(true, 2)["events"].as_array().unwrap().len();
        assert_eq!(events, MAX_EVENTS);
    }
}
