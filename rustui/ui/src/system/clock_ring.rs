//! The ring sheet and the running-timer pill (kind `clock`), from the helper's `clock` topic ([`crate::clock_topic`]).
//!
//! **Ring sheet.** An alarm or a timer is ringing: a sheet over everything with the time and two buttons, Snooze (the default: OK and Back
//! both snooze) and Stop; a timer's Snooze is "+1 min". An alarm whose snooze is Off has Stop only. The helper owns the ring (it stops by
//! itself after 10 minutes, with one self-snooze); the sheet only asks it to snooze or stop (`POST /v1/clock/ring`). A snoozed ring draws
//! nothing. The sheet drifts about 70 px over 90 s so a ring left unanswered does not burn one place.
//!
//! **Pill.** A small dim pill with the soonest running timer's countdown, over other apps only: shown 8 s when the timer starts, back for
//! 4 s at each minute mark and for the last 10 s, at a different one of three corners each time. It is never drawn over full-screen video
//! (an overlay's player, the `overlayVideo` topic), over Home, or while a ring sheet is up. The schedule is a function of the timer's end,
//! its length and the time, so it holds across a restart of the shell.

use crate::clock_topic::{ClockData, Kind, Phase, Ring, TOPIC, countdown, time_words};
use crate::kit::screen::{Effect, Input};
use crate::schedule::{Timer, TimerState};
use serde_json::{Value, json};

pub const RING_PATH: &str = "/v1/clock/ring";
/// How long a timer's pill stays when it first appears, and after each minute mark.
pub const FIRST_MS: u64 = 8_000;
pub const MARK_MS: u64 = 4_000;
/// The last stretch of a timer, when the pill stays.
pub const LAST_MS: u64 = 10_000;
/// The pill's corners (top left of the pill): each appearance is at the next one.
pub const SPOTS: [(f32, f32); 3] = [(64.0, 78.0), (64.0, 150.0), (150.0, 78.0)];
/// The ring sheet's drift: how far it goes (px) and how long one way takes.
const DRIFT_PX: f32 = 70.0;
const DRIFT_MS: u64 = 90_000;
/// The sheet is redrawn at its next place this often.
pub const DRIFT_STEP_MS: u64 = 15_000;

/// What the ring sheet draws.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetView {
    pub ring: Ring,
    /// Where the sheet's centre is moved to from the middle of the screen, in px.
    pub drift: (f32, f32),
    /// The buttons: Snooze (or "+1 min") first when there is one, then Stop.
    pub buttons: Vec<&'static str>,
    pub index: usize,
}

/// What the pill draws.
#[derive(Clone, Debug, PartialEq)]
pub struct PillView {
    pub text: String,
    pub spot: usize,
}

#[derive(Debug, Default)]
pub struct ClockRing {
    data: ClockData,
    /// The focused button of the ring sheet.
    index: usize,
    /// The ring that was answered, until the helper's topic says it is over or snoozed: the sheet does not wait for the round trip.
    answered: Option<(String, u64)>,
    video_full: bool,
    app_front: bool,
}

/// Where in the pill's schedule a timer is at `now`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    pub shown: bool,
    /// Which appearance (0 the first); the corner is this modulo the corners.
    pub ordinal: u64,
    /// When the pill next appears or goes, ignoring the countdown's own seconds.
    pub change: Option<u64>,
}

/// The pill's schedule of a timer that ends at `end` and was `total` long.
pub fn window(end: u64, total: u64, now: u64) -> Window {
    let left = end.saturating_sub(now);
    let started = end.saturating_sub(total);
    let minutes = total / 60_000;
    if left <= LAST_MS {
        return Window { shown: left > 0, ordinal: minutes + 1, change: Some(end) };
    }
    let first_end = started + FIRST_MS;
    // the next appearance after now: the next minute mark below the time left, or the last stretch
    let next_mark = |left: u64| -> u64 {
        let m = (left - 1) / 60_000;
        if m >= 1 && end - m * 60_000 > now && end - m * 60_000 < end - LAST_MS { end - m * 60_000 } else { end - LAST_MS }
    };
    if now < first_end {
        return Window { shown: true, ordinal: 0, change: Some(first_end) };
    }
    let m = left.div_ceil(60_000);
    let into = m * 60_000 - left;
    if m >= 1 && into < MARK_MS && m <= minutes {
        return Window { shown: true, ordinal: minutes - m + 1, change: Some(end - m * 60_000 + MARK_MS) };
    }
    Window { shown: false, ordinal: 0, change: Some(next_mark(left)) }
}

/// The timer the pill follows: the running one that ends first.
fn soonest(timers: &[Timer]) -> Option<(&Timer, u64)> {
    timers
        .iter()
        .filter_map(|t| match t.state {
            TimerState::Running { end } => Some((t, end)),
            TimerState::Paused { .. } => None,
        })
        .min_by_key(|(_, end)| *end)
}

impl ClockRing {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update(&mut self, input: &Input, now: u64) -> Vec<Effect> {
        match input {
            Input::Helper { topic, data } if topic == TOPIC => {
                let ring = ClockData::from_topic(data);
                if ring.ring.as_ref().map(|r| (&r.id, r.ringing())) != self.data.ring.as_ref().map(|r| (&r.id, r.ringing())) {
                    self.index = 0;
                }
                if self.answered.as_ref().is_some_and(|(id, _)| ring.ring.as_ref().is_none_or(|r| &r.id != id || !r.ringing())) {
                    self.answered = None;
                }
                self.data = ring;
                vec![Effect::Redraw]
            }
            Input::Topic { topic, data } if topic == "overlayVideo" => {
                self.video_full = data.get("full").and_then(Value::as_bool) == Some(true);
                vec![Effect::Redraw]
            }
            Input::Key { name, down: true, repeat: false } if self.up() => self.key(name, now),
            Input::Tick if !self.data.timers.is_empty() || self.data.ring.is_some() => vec![Effect::Redraw],
            _ => Vec::new(),
        }
    }

    /// The layer says whether an app (not Home) has the screen.
    pub fn set_app_front(&mut self, front: bool) {
        self.app_front = front;
    }

    fn ringing(&self) -> Option<&Ring> {
        self.data.ring.as_ref().filter(|r| r.ringing())
    }

    /// The sheet is up: a ring sounds and has not been answered yet.
    pub fn up(&self) -> bool {
        self.ringing().is_some_and(|r| self.answered.as_ref().is_none_or(|(id, _)| *id != r.id))
    }

    /// The sheet takes every key while it is up.
    pub fn wants(&self) -> bool {
        self.up()
    }

    fn buttons(r: &Ring) -> Vec<&'static str> {
        match (r.snooze_ms > 0, r.kind) {
            (false, _) => vec!["Stop"],
            (true, Kind::Alarm) => vec!["Snooze", "Stop"],
            (true, Kind::Timer) => vec!["+1 min", "Stop"],
        }
    }

    fn answer(&mut self, action: &str, now: u64) -> Vec<Effect> {
        if let Some(r) = self.ringing() {
            self.answered = Some((r.id.clone(), now));
        }
        vec![Effect::Post { path: RING_PATH.into(), body: json!({"action": action}) }, Effect::Redraw]
    }

    /// OK is the button in front; Back is Snooze (Stop when there is no snooze); Left and Right move between the two.
    fn key(&mut self, name: &str, now: u64) -> Vec<Effect> {
        let Some(r) = self.ringing() else { return Vec::new() };
        let buttons = Self::buttons(r);
        match name {
            "left" | "right" | "up" | "down" => {
                self.index = (self.index + 1) % buttons.len();
                vec![Effect::Redraw]
            }
            "ok" => {
                let stop = buttons[self.index.min(buttons.len() - 1)] == "Stop";
                self.answer(if stop { "stop" } else { "snooze" }, now)
            }
            "back" => self.answer(if buttons.len() == 1 { "stop" } else { "snooze" }, now),
            _ => Vec::new(),
        }
    }

    /// A click on a button of the sheet.
    pub fn press(&mut self, index: usize, now: u64) -> Vec<Effect> {
        self.index = index;
        self.key("ok", now)
    }

    pub fn sheet(&self, now: u64) -> Option<SheetView> {
        let r = self.ringing().filter(|_| self.up())?;
        let since = match r.phase {
            Phase::Ringing { since } => since,
            Phase::Snoozed { .. } => 0,
        };
        let buttons = Self::buttons(r);
        let step = now.saturating_sub(since) / DRIFT_STEP_MS * DRIFT_STEP_MS;
        Some(SheetView { ring: r.clone(), drift: drift(step), index: self.index.min(buttons.len() - 1), buttons })
    }

    /// The pill, if it is to be drawn now.
    pub fn pill(&self, now: u64) -> Option<PillView> {
        if self.video_full || !self.app_front || self.up() {
            return None;
        }
        let (t, end) = soonest(&self.data.timers)?;
        let w = window(end, t.total, now);
        w.shown.then(|| PillView { text: countdown(end.saturating_sub(now)), spot: (w.ordinal % SPOTS.len() as u64) as usize })
    }

    /// When the layer must look again: the pill's next second while it is shown, else its next appearance, and the sheet's next drift.
    pub fn due_at(&self, now: u64) -> Option<u64> {
        let next_second = now - now % 1000 + 1000;
        let sheet = self.sheet(now).map(|_| now - now % DRIFT_STEP_MS + DRIFT_STEP_MS);
        let pill = if self.video_full || !self.app_front || self.up() {
            None
        } else {
            soonest(&self.data.timers).and_then(|(t, end)| {
                let w = window(end, t.total, now);
                if w.shown { Some(next_second.min(w.change.unwrap_or(next_second))) } else { w.change }
            })
        };
        [sheet, pill].into_iter().flatten().min()
    }

    pub fn state(&self, now: u64) -> Value {
        json!({
            "sheet": self.sheet(now).map(|s| json!({"kind": if s.ring.kind == Kind::Alarm { "alarm" } else { "timer" }, "buttons": s.buttons, "index": s.index})),
            "pill": self.pill(now).map(|p| json!({"text": p.text, "spot": p.spot})),
        })
    }
}

/// The sheet's offset from the middle at a time since the ring began: a triangle wave, out to [`DRIFT_PX`] and back, over a second period
/// so the path is not a line.
pub fn drift(t: u64) -> (f32, f32) {
    let tri = |ms: u64, period: u64| {
        let p = (ms % (2 * period)) as f32 / period as f32;
        if p < 1.0 { p } else { 2.0 - p }
    };
    (DRIFT_PX * (tri(t, DRIFT_MS) - 0.5), DRIFT_PX * 0.4 * (tri(t, DRIFT_MS * 2 / 3) - 0.5))
}

/// "7:00 AM" for the sheet's big line; a timer has no clock time.
pub fn big_line(r: &Ring, twelve: bool) -> String {
    match r.kind {
        Kind::Alarm => {
            let (t, ampm) = time_words(r.hour, r.minute, twelve);
            format!("{t} {ampm}").trim().to_owned()
        }
        Kind::Timer => "Time\u{2019}s up".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: u64 = 60_000;

    fn clock(topic: Value) -> ClockRing {
        let mut c = ClockRing::new();
        c.set_app_front(true);
        c.update(&Input::Helper { topic: TOPIC.into(), data: topic }, 0);
        c
    }

    fn timer(end: u64, total: u64) -> Value {
        json!({"timers": [{"id": "t", "total": total, "end": end}]})
    }

    fn at(c: &ClockRing, now: u64) -> Option<(String, usize)> {
        c.pill(now).map(|p| (p.text, p.spot))
    }

    #[test]
    fn the_pill_shows_8_s_then_4_s_each_minute_then_the_last_10_s_each_time_elsewhere() {
        let (start, total) = (1_000_000, 3 * MIN);
        let c = clock(timer(start + total, total));
        assert_eq!(at(&c, start + 1000), Some(("2:59".into(), 0)), "when it starts");
        assert_eq!(at(&c, start + FIRST_MS - 1), Some(("2:53".into(), 0)));
        assert_eq!(at(&c, start + FIRST_MS), None, "gone after 8 s");
        assert_eq!(at(&c, start + MIN + 1), Some(("2:00".into(), 2)), "back at the 2 minute mark, in another corner");
        assert_eq!(at(&c, start + MIN + MARK_MS), None, "for 4 s");
        assert_eq!(at(&c, start + 2 * MIN + 1000), Some(("0:59".into(), 0)), "and at the minute mark after");
        assert_eq!(at(&c, start + total - LAST_MS - 1), None, "hidden between the marks");
        assert_eq!(at(&c, start + total - LAST_MS), Some(("0:10".into(), 1)), "the last 10 s are one more appearance");
        assert_eq!(at(&c, start + total - 1000), Some(("0:01".into(), 1)), "and stay in one place");
        assert_eq!(at(&c, start + total), None, "it rings now");
    }

    #[test]
    fn consecutive_appearances_never_share_a_corner() {
        let total = 6 * MIN;
        let end = 10_000_000;
        let mut spots = Vec::new();
        for m in (1..=6).rev() {
            let w = window(end, total, end - m * MIN + 1);
            if w.shown {
                spots.push(w.ordinal % SPOTS.len() as u64);
            }
        }
        spots.push(window(end, total, end - 5000).ordinal % SPOTS.len() as u64);
        assert!(spots.len() >= 7 && spots.windows(2).all(|p| p[0] != p[1]), "{spots:?}");
    }

    #[test]
    fn the_pill_waits_for_the_next_appearance_and_never_shows_over_video_home_or_a_ring() {
        let total = 3 * MIN;
        let mut c = clock(timer(total, total));
        assert_eq!(window(total, total, FIRST_MS).change, Some(total - 2 * MIN), "next at the 2 minute mark");
        assert_eq!(c.due_at(FIRST_MS), Some(total - 2 * MIN));
        c.update(&Input::Topic { topic: "overlayVideo".into(), data: json!({"full": true}) }, 0);
        assert_eq!(at(&c, 1000), None, "full-screen video has nothing over it");
        c.update(&Input::Topic { topic: "overlayVideo".into(), data: json!({"full": false}) }, 0);
        c.set_app_front(false);
        assert_eq!(at(&c, 1000), None, "Home has its own clock page");
        c.set_app_front(true);
        c.update(&Input::Helper { topic: TOPIC.into(), data: json!({"timers": [{"id": "t", "total": total, "end": total}], "ring": {"kind": "alarm", "id": "a", "h": 7, "m": 0, "phase": "ringing", "since": 0, "snoozeMs": 600_000}}) }, 0);
        assert_eq!(at(&c, 1000), None, "the ring sheet is up");
    }

    fn ringing(kind: &str, snooze_ms: u64) -> ClockRing {
        clock(json!({"ring": {"kind": kind, "id": "a", "label": "Up", "h": 7, "m": 0, "phase": "ringing", "since": 0, "snoozeMs": snooze_ms}}))
    }

    fn key(c: &mut ClockRing, name: &str) -> Vec<Effect> {
        c.update(&Input::Key { name: name.into(), down: true, repeat: false }, 100)
    }

    fn action(e: &[Effect]) -> Option<&str> {
        match e {
            [Effect::Post { path, body }, Effect::Redraw] if path == RING_PATH => body["action"].as_str(),
            _ => None,
        }
    }

    #[test]
    fn snooze_is_the_default_ok_and_back_snooze_and_stop_is_one_step_over() {
        let mut c = ringing("alarm", 600_000);
        assert_eq!(c.sheet(100).map(|s| (s.buttons, s.index)), Some((vec!["Snooze", "Stop"], 0)));
        assert_eq!(action(&key(&mut c, "ok")), Some("snooze"));
        assert!(!c.up(), "the sheet goes at the answer, before the helper says so");
        let mut c = ringing("alarm", 600_000);
        assert_eq!(action(&key(&mut c, "back")), Some("snooze"));
        let mut c = ringing("alarm", 600_000);
        key(&mut c, "right");
        assert_eq!(action(&key(&mut c, "ok")), Some("stop"));
    }

    #[test]
    fn an_alarm_without_snooze_has_stop_only_and_a_timer_offers_one_more_minute() {
        let mut c = ringing("alarm", 0);
        assert_eq!(c.sheet(0).map(|s| s.buttons), Some(vec!["Stop"]));
        assert_eq!(action(&key(&mut c, "back")), Some("stop"), "Back has nothing to snooze");
        assert_eq!(ringing("timer", 60_000).sheet(0).map(|s| s.buttons), Some(vec!["+1 min", "Stop"]));
    }

    #[test]
    fn a_snoozed_ring_draws_no_sheet_and_the_sheet_drifts_within_its_range() {
        let c = clock(json!({"ring": {"kind": "alarm", "id": "a", "h": 7, "m": 0, "phase": "snoozed", "until": 9, "snoozeMs": 1}}));
        assert!(c.sheet(0).is_none() && !c.wants());
        let moved = (0..40).map(|i| drift(i * DRIFT_STEP_MS)).fold((0.0_f32, 0.0_f32), |m, d| (m.0.max(d.0.abs()), m.1.max(d.1.abs())));
        assert!(moved.0 <= DRIFT_PX / 2.0 + 0.01 && moved.0 > DRIFT_PX / 4.0, "{moved:?}");
        assert_ne!(drift(0), drift(DRIFT_STEP_MS));
    }
}
