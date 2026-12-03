//! The records the clock and calendar surfaces share: calendar events, alarms and timers, as the helper's `calendar` topic and its clock
//! store carry them. The helper includes this file (`#[path = "../../../rustui/ui/src/schedule.rs"]`), so both ends read and write one shape;
//! it uses `serde_json` only.
//!
//! Times are epoch milliseconds. A timed event's `start` and `end` are instants. An all-day event has no zone: its `start` is 00:00 UTC of its
//! first day and its `end` 00:00 UTC of the day after its last (end exclusive, as iCalendar and Home Assistant give it), and readers take the
//! UTC date of both, never the TV's zone.
//!
//! Topic `calendar`: `{"events": [{"id", "calendar", "title", "start", "end", "allDay", "place", "note"}]}`, ordered by `start`.
//! Alarms: `{"id", "label", "hour", "minute", "days", "sound", "snooze", "on"}`. Timers: `{"id", "label", "total", "end"}` while running,
//! `{"id", "label", "total", "left"}` while paused.

use serde_json::{Map, Value, json};

/// Most events a `calendar` topic keeps, most alarms and most timers the store keeps: a file and a topic that cannot grow without bound.
pub const MAX_EVENTS: usize = 4000;
pub const MAX_ALARMS: usize = 32;
pub const MAX_TIMERS: usize = 16;
/// Longest title, label, place and note (in characters); longer text is cut when a record is read.
pub const MAX_TITLE: usize = 120;
pub const MAX_NOTE: usize = 600;

pub const DAY_MS: u64 = 86_400_000;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Event {
    /// Stable for the event across refreshes (Home Assistant has none: the source derives it from the calendar, start and title).
    pub id: String,
    /// The calendar's id, which the topic's colour and name lookups are keyed by.
    pub calendar: String,
    pub title: String,
    pub start: u64,
    /// After `start`; an event of no length has `end == start`.
    pub end: u64,
    pub all_day: bool,
    pub place: String,
    pub note: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Alarm {
    pub id: String,
    pub label: String,
    /// Local wall time, 0-23 and 0-59.
    pub hour: u8,
    pub minute: u8,
    /// Bit 0 Monday to bit 6 Sunday; none set is a one-off alarm for the next time the clock reaches `hour:minute`.
    pub days: u8,
    /// Index into the alarm sounds.
    pub sound: u8,
    /// Snooze minutes; 0 is off.
    pub snooze: u8,
    pub on: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimerState {
    /// Rings at this instant.
    Running { end: u64 },
    /// Milliseconds left when it was paused.
    Paused { left: u64 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Timer {
    pub id: String,
    pub label: String,
    /// The length it was started with, for "start again" and a progress mark.
    pub total: u64,
    pub state: TimerState,
}

fn text(v: &Value, key: &str, max: usize) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or("").chars().take(max).collect()
}

fn small(v: &Value, key: &str, max: u64) -> u8 {
    v.get(key).and_then(Value::as_u64).unwrap_or(0).min(max) as u8
}

impl Event {
    /// A record from the topic's JSON; `None` without an id or a start, so a damaged entry is dropped rather than shown as a blank one.
    pub fn from_json(v: &Value) -> Option<Self> {
        let id = text(v, "id", MAX_TITLE);
        let start = v.get("start").and_then(Value::as_u64)?;
        if id.is_empty() {
            return None;
        }
        let end = v.get("end").and_then(Value::as_u64).unwrap_or(start).max(start);
        Some(Self {
            id,
            calendar: text(v, "calendar", MAX_TITLE),
            title: text(v, "title", MAX_TITLE),
            start,
            end,
            all_day: v.get("allDay").and_then(Value::as_bool).unwrap_or(false),
            place: text(v, "place", MAX_TITLE),
            note: text(v, "note", MAX_NOTE),
        })
    }

    pub fn to_json(&self) -> Value {
        json!({"id": self.id, "calendar": self.calendar, "title": self.title, "start": self.start, "end": self.end, "allDay": self.all_day, "place": self.place, "note": self.note})
    }

    /// Whether the event touches `[from, to)`; an event of no length touches the range holding its instant. For an all-day event the range
    /// is the day's UTC midnights (the same date as the local day asked about), not the local ones.
    pub fn overlaps(&self, from: u64, to: u64) -> bool {
        self.start < to && (self.end > from || self.start >= from)
    }
}

/// The events of a `calendar` topic, in order of start, at most [`MAX_EVENTS`].
pub fn events_from_topic(topic: &Value) -> Vec<Event> {
    let mut events: Vec<Event> = topic.get("events").and_then(Value::as_array).map_or_else(Vec::new, |l| l.iter().filter_map(Event::from_json).take(MAX_EVENTS).collect());
    events.sort_by(|a, b| (a.start, &a.id).cmp(&(b.start, &b.id)));
    events
}

pub fn events_to_topic(events: &[Event]) -> Value {
    let mut topic = Map::new();
    topic.insert("events".into(), Value::Array(events.iter().take(MAX_EVENTS).map(Event::to_json).collect()));
    Value::Object(topic)
}

impl Alarm {
    pub fn from_json(v: &Value) -> Option<Self> {
        let id = text(v, "id", MAX_TITLE);
        if id.is_empty() {
            return None;
        }
        Some(Self {
            id,
            label: text(v, "label", MAX_TITLE),
            hour: small(v, "hour", 23),
            minute: small(v, "minute", 59),
            days: small(v, "days", 0x7f),
            sound: small(v, "sound", u64::from(u8::MAX)),
            snooze: small(v, "snooze", u64::from(u8::MAX)),
            on: v.get("on").and_then(Value::as_bool).unwrap_or(false),
        })
    }

    pub fn to_json(&self) -> Value {
        json!({"id": self.id, "label": self.label, "hour": self.hour, "minute": self.minute, "days": self.days, "sound": self.sound, "snooze": self.snooze, "on": self.on})
    }

    /// Whether the alarm repeats on `weekday` (0 Monday to 6 Sunday).
    pub fn repeats_on(&self, weekday: u32) -> bool {
        self.days >> weekday & 1 == 1
    }
}

impl Timer {
    pub fn from_json(v: &Value) -> Option<Self> {
        let id = text(v, "id", MAX_TITLE);
        let state = match (v.get("end").and_then(Value::as_u64), v.get("left").and_then(Value::as_u64)) {
            (Some(end), _) => TimerState::Running { end },
            (None, Some(left)) => TimerState::Paused { left },
            (None, None) => return None,
        };
        if id.is_empty() {
            return None;
        }
        Some(Self { id, label: text(v, "label", MAX_TITLE), total: v.get("total").and_then(Value::as_u64).unwrap_or(0), state })
    }

    pub fn to_json(&self) -> Value {
        let mut v = json!({"id": self.id, "label": self.label, "total": self.total});
        match self.state {
            TimerState::Running { end } => v["end"] = json!(end),
            TimerState::Paused { left } => v["left"] = json!(left),
        }
        v
    }

    /// Milliseconds until it rings at `now`.
    pub fn left(&self, now: u64) -> u64 {
        match self.state {
            TimerState::Running { end } => end.saturating_sub(now),
            TimerState::Paused { left } => left,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_damaged_event_is_dropped_and_a_long_one_is_cut() {
        let topic = json!({"events": [
            {"id": "b", "start": 2000, "end": 1000, "title": "x".repeat(500)},
            {"id": "a", "start": 1000, "allDay": true},
            {"title": "no id", "start": 5},
            {"id": "c"},
        ]});
        let events = events_from_topic(&topic);
        assert_eq!(events.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["a", "b"], "ordered by start; the two without an id or a start are gone");
        assert_eq!((events[0].end, events[0].all_day), (1000, true), "no end is an event of no length");
        assert_eq!((events[1].end, events[1].title.chars().count()), (2000, MAX_TITLE), "an end before the start is the start");
        assert_eq!(events_from_topic(&events_to_topic(&events)), events);
    }

    #[test]
    fn a_timer_keeps_running_or_paused_through_json() {
        let running = Timer { id: "t".into(), label: "Tea".into(), total: 300_000, state: TimerState::Running { end: 1_000_000 } };
        let paused = Timer { state: TimerState::Paused { left: 42_000 }, ..running.clone() };
        assert_eq!(Timer::from_json(&running.to_json()), Some(running.clone()));
        assert_eq!(Timer::from_json(&paused.to_json()), Some(paused.clone()));
        assert_eq!((running.left(940_000), running.left(2_000_000), paused.left(0)), (60_000, 0, 42_000));
        assert_eq!(Timer::from_json(&json!({"id": "t", "total": 1})), None);
    }

    #[test]
    fn an_alarm_repeats_on_the_days_its_bits_name() {
        let a = Alarm::from_json(&json!({"id": "a", "hour": 99, "minute": 30, "days": 0b0010101, "on": true})).unwrap();
        assert_eq!((a.hour, a.minute), (23, 30), "out-of-range times are held to the clock");
        assert_eq!((0..7).filter(|d| a.repeats_on(*d)).collect::<Vec<_>>(), [0, 2, 4]);
        assert_eq!(Alarm::from_json(&a.to_json()), Some(a));
    }

    #[test]
    fn an_event_overlaps_the_range_it_touches_and_not_the_one_it_ends_at() {
        let e = Event { id: "e".into(), start: 1000, end: 2000, ..Event::default() };
        assert!(e.overlaps(0, 1001) && e.overlaps(1999, 3000) && e.overlaps(1000, 2000));
        assert!(!e.overlaps(2000, 3000) && !e.overlaps(0, 1000));
        let instant = Event { end: 1000, ..e };
        assert!(instant.overlaps(1000, 1001) && !instant.overlaps(1001, 2000));
    }
}
