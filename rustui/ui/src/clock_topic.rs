//! The helper's `clock` topic as the clock page, the ring sheet and the timer pill read it: the house's alarms and timers (the records of
//! [`crate::schedule`]), the next alarm and the ring sounding now. Both the Home process and the system layer follow the topic, so the parse
//! and the words for times live here once.

use crate::schedule::{Alarm, Timer};
use serde_json::Value;

pub const TOPIC: &str = "clock";
/// The alarm sounds by index, in the order of the helper's `clock_ring::SOUNDS`.
pub const SOUNDS: [&str; 4] = ["Chime", "Sunrise", "Pulse", "Birds"];
/// The snooze lengths an alarm offers, in minutes; 0 is Off.
pub const SNOOZES: [u8; 4] = [0, 5, 10, 15];
/// Days as the editor's seven toggles, Monday first (bit 0 of an alarm's `days`).
pub const DAY_INITIALS: [&str; 7] = ["M", "T", "W", "T", "F", "S", "S"];
pub const DAY_NAMES: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Alarm,
    Timer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Ringing { since: u64 },
    Snoozed { until: u64 },
}

/// The ring sounding now (or waiting out its snooze).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ring {
    pub kind: Kind,
    pub id: String,
    pub label: String,
    pub hour: u8,
    pub minute: u8,
    pub phase: Phase,
    /// 0 when the ring has no Snooze (an alarm whose snooze is Off).
    pub snooze_ms: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClockData {
    pub alarms: Vec<Alarm>,
    pub timers: Vec<Timer>,
    /// The alarm that rings next and when.
    pub next: Option<(String, u64)>,
    pub ring: Option<Ring>,
}

impl ClockData {
    pub fn from_topic(v: &Value) -> Self {
        let list = |k: &str| v.get(k).and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
        let next = v.get("next").and_then(|n| Some((n.get("id")?.as_str()?.to_owned(), n.get("at")?.as_u64()?)));
        Self {
            alarms: list("alarms").iter().filter_map(Alarm::from_json).take(crate::schedule::MAX_ALARMS).collect(),
            timers: list("timers").iter().filter_map(Timer::from_json).take(crate::schedule::MAX_TIMERS).collect(),
            next,
            ring: v.get("ring").and_then(Ring::from_json),
        }
    }

    pub fn alarm(&self, id: &str) -> Option<&Alarm> {
        self.alarms.iter().find(|a| a.id == id)
    }
}

impl Ring {
    fn from_json(v: &Value) -> Option<Self> {
        let kind = match v.get("kind")?.as_str()? {
            "alarm" => Kind::Alarm,
            "timer" => Kind::Timer,
            _ => return None,
        };
        let phase = match v.get("phase")?.as_str()? {
            "ringing" => Phase::Ringing { since: v.get("since")?.as_u64()? },
            "snoozed" => Phase::Snoozed { until: v.get("until")?.as_u64()? },
            _ => return None,
        };
        let small = |k: &str| v.get(k).and_then(Value::as_u64).unwrap_or(0).min(59) as u8;
        Some(Self {
            kind,
            id: v.get("id")?.as_str()?.to_owned(),
            label: v.get("label").and_then(Value::as_str).unwrap_or("").to_owned(),
            hour: small("h").min(23),
            minute: small("m"),
            phase,
            snooze_ms: v.get("snoozeMs").and_then(Value::as_u64).unwrap_or(0),
        })
    }

    pub fn ringing(&self) -> bool {
        matches!(self.phase, Phase::Ringing { .. })
    }
}

/// "7:05" and "AM" for a twelve-hour clock, "07:05" and "" for a twenty-four-hour one.
pub fn time_words(hour: u8, minute: u8, twelve: bool) -> (String, &'static str) {
    if twelve {
        let h = if hour % 12 == 0 { 12 } else { hour % 12 };
        (format!("{h}:{minute:02}"), if hour < 12 { "AM" } else { "PM" })
    } else {
        (format!("{hour:02}:{minute:02}"), "")
    }
}

/// "Once", "Every day", "Weekdays", "Weekends" or the days' names.
pub fn days_words(days: u8) -> String {
    match days & 0x7f {
        0 => "Once".into(),
        0x7f => "Every day".into(),
        0b001_1111 => "Weekdays".into(),
        0b110_0000 => "Weekends".into(),
        d => (0..7).filter(|i| d >> i & 1 == 1).map(|i| DAY_NAMES[i]).collect::<Vec<_>>().join(", "),
    }
}

/// "5:09" or "1:05:09": a countdown, rounded up to the second so a timer reads 0:01 until it rings.
pub fn countdown(ms: u64) -> String {
    let s = ms.div_ceil(1000);
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// "14 h 18 min", "5 min" or "under a minute": how long until an instant, for the "next alarm" line.
pub fn until_words(ms: u64) -> String {
    let min = ms.div_ceil(60_000);
    match (min / 60, min % 60) {
        (0, 0) | (0, 1) => "1 min".into(),
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_topic_reads_alarms_timers_and_a_ring_and_drops_damaged_records() {
        let d = ClockData::from_topic(&json!({
            "alarms": [{"id": "a", "hour": 7, "minute": 5, "days": 31, "sound": 1, "snooze": 10, "on": true}, {"hour": 1}],
            "timers": [{"id": "t", "total": 60000, "end": 90000}, {"id": "p", "total": 5, "left": 3}, {"id": "x"}],
            "next": {"id": "a", "at": 5},
            "ring": {"kind": "alarm", "id": "a", "label": "Up", "h": 7, "m": 5, "phase": "snoozed", "until": 9, "snoozeMs": 600000},
        }));
        assert_eq!((d.alarms.len(), d.timers.len(), d.next), (1, 2, Some(("a".into(), 5))));
        assert_eq!(d.ring.map(|r| (r.phase, r.snooze_ms)), Some((Phase::Snoozed { until: 9 }, 600_000)));
    }

    #[test]
    fn times_days_and_countdowns_read_as_words() {
        assert_eq!(time_words(0, 5, true), ("12:05".into(), "AM"));
        assert_eq!(time_words(13, 30, false), ("13:30".into(), ""));
        assert_eq!((days_words(0), days_words(31), days_words(0b100_0001)), ("Once".into(), "Weekdays".into(), "Mon, Sun".into()));
        assert_eq!((countdown(1), countdown(65_000), countdown(3_725_000)), ("0:01".into(), "1:05".into(), "1:02:05".into()));
        assert_eq!((until_words(14 * 3_600_000 + 18 * 60_000), until_words(3_600_000), until_words(1000)), ("14 h 18 min".into(), "1 h".into(), "1 min".into()));
    }
}
