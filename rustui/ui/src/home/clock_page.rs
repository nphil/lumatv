//! The clock page (`Layer::Clock`): OK on the clock card opens it. Three tabs on the glass slider (Alarms, Timers, Stopwatch). The alarms and
//! timers are the house's, kept by the helper (`clock_store.rs`); this model only reads the `clock` topic and asks the helper for changes.
//! The stopwatch is the page's own and stops when the page closes.
//!
//! The model is pure: the tab, the window of a long list, the stopwatch, the sheet over the page (the alarm editor and the custom timer, both
//! on the pop-up scaffold) and the keys. What can be focused is [`items`]; the surface draws them in that order and reports their frames, and
//! the focus engine moves between them by geometry.

use super::popup::{self, Ask, Btn, Head, Row, Spec};
use crate::clock_topic::{ClockData, DAY_NAMES, SNOOZES, SOUNDS, days_words, time_words};
use crate::kit::segmented::Label;
use crate::schedule::{Alarm, Timer, TimerState};
use serde_json::{Value, json};
use std::ops::Range;

/// Focus ids of the page's items, and their region.
pub const ID: u32 = 1000;
pub const MAX_ITEMS: u32 = 40;
/// Longest list the page shows at once; a longer one scrolls under the focus.
pub const ALARM_ROWS: usize = 5;
pub const TIMER_ROWS: usize = 4;
/// Laps the stopwatch keeps and shows.
pub const MAX_LAPS: usize = 99;
pub const LAPS_SHOWN: usize = 4;
/// The tag of the helper requests the page makes whose answers it drops.
pub const TAG: u64 = 0x636c_6f63;
/// The ready timers: a label and a length.
pub const PRESETS: [(&str, u64); 7] = [("1 min", 60_000), ("3 min", 180_000), ("5 min", 300_000), ("10 min", 600_000), ("15 min", 900_000), ("30 min", 1_800_000), ("1 h", 3_600_000)];
pub const TABS: [&str; 3] = ["Alarms", "Timers", "Stopwatch"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Alarms,
    Timers,
    Stopwatch,
}

impl Tab {
    pub fn index(self) -> usize {
        self as usize
    }

    fn of(i: usize) -> Self {
        [Tab::Alarms, Tab::Timers, Tab::Stopwatch][i.min(2)]
    }
}

/// What a focusable of the page is; the numbers are positions in the helper's lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Alarm(usize),
    Switch(usize),
    NewAlarm,
    Preset(usize),
    Custom,
    Pause(usize),
    More(usize),
    Cancel(usize),
    Start,
    Lap,
    Reset,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stopwatch {
    /// When it was last started, if it runs.
    pub since: Option<u64>,
    /// What it had counted before that.
    pub base: u64,
    pub laps: Vec<u64>,
}

impl Stopwatch {
    pub fn elapsed(&self, now: u64) -> u64 {
        self.base + self.since.map_or(0, |s| now.saturating_sub(s))
    }
}

/// A sheet over the page.
#[derive(Clone, Debug, PartialEq)]
pub enum Sheet {
    Alarm { alarm: Alarm, new: bool, state: popup::State, typed: String },
    Timer { h: u32, m: u32, s: u32, state: popup::State, refused: bool },
}

#[derive(Clone, Debug)]
pub struct ClockPage {
    pub tab: Tab,
    /// The focus is on the tabs rather than on an item.
    pub on_tabs: bool,
    /// The first alarm or timer shown of a list that scrolls.
    pub first: usize,
    pub sw: Stopwatch,
    pub sheet: Option<Sheet>,
}

impl Default for ClockPage {
    fn default() -> Self {
        Self { tab: Tab::Alarms, on_tabs: false, first: 0, sw: Stopwatch::default(), sheet: None }
    }
}

/// What a key asked of Home.
#[derive(Clone, Debug, PartialEq)]
pub enum Out {
    Post(String, Value),
    Delete(String),
    Close,
    /// Focus the first item, or the tabs.
    Down,
    Redraw,
}

pub fn window(len: usize, first: usize, rows: usize) -> Range<usize> {
    let from = first.min(len.saturating_sub(rows));
    from..(from + rows).min(len)
}

/// The focusables of a tab, in the order the surface draws and registers them.
pub fn items(tab: Tab, data: &ClockData, first: usize) -> Vec<Item> {
    match tab {
        Tab::Alarms => window(data.alarms.len(), first, ALARM_ROWS).flat_map(|i| [Item::Alarm(i), Item::Switch(i)]).chain([Item::NewAlarm]).collect(),
        Tab::Timers => (0..PRESETS.len()).map(Item::Preset).chain([Item::Custom]).chain(window(data.timers.len(), first, TIMER_ROWS).flat_map(|i| [Item::Pause(i), Item::More(i), Item::Cancel(i)])).collect(),
        Tab::Stopwatch => vec![Item::Start, Item::Lap, Item::Reset],
    }
}

fn step(v: u32, dir: i32, wrap: u32) -> u32 {
    (v as i32 + dir).rem_euclid(wrap as i32) as u32
}

/// A new alarm starts at the next whole hour, for weekdays.
pub fn fresh_alarm(now_hour: u32) -> Alarm {
    Alarm { id: String::new(), label: "Alarm".into(), hour: ((now_hour + 1) % 24) as u8, minute: 0, days: 0b001_1111, sound: 0, snooze: 10, on: true }
}

fn alarm_body(a: &Alarm) -> Value {
    let mut v = a.to_json();
    if a.id.is_empty() {
        v.as_object_mut().map(|o| o.remove("id"));
    }
    v
}

pub fn alarm_spec(a: &Alarm, new: bool, twelve: bool) -> Spec {
    let (time, ampm) = time_words(a.hour, a.minute, twelve);
    let word = |s: &str| Label::Word(s.into());
    let hour_text = if twelve { time.split(':').next().unwrap_or("").to_owned() } else { format!("{:02}", a.hour) };
    let snooze = SNOOZES.iter().position(|s| *s == a.snooze);
    Spec {
        head: Head { glyph: "alarm-clock".into(), tint: None, name: if new { "New alarm" } else { "Alarm" }.into(), line: format!("{time} {ampm} \u{b7} {}", days_words(a.days)).replace("  ", " "), picture: None },
        rows: vec![
            Row::Stepper { id: "hour".into(), title: "Hour".into(), text: hour_text, under: ampm.to_owned(), ends: (true, true) },
            Row::Stepper { id: "minute".into(), title: "Minute".into(), text: format!("{:02}", a.minute), under: String::new(), ends: (true, true) },
            Row::Bar { id: "days".into(), buttons: DAY_NAMES.iter().enumerate().map(|(i, n)| Btn { label: (*n).into(), glyph: "", on: a.days >> i & 1 == 1 }).collect(), choice: None, rule: false },
            Row::Segments { id: "sound".into(), title: "Sound".into(), labels: SOUNDS.iter().map(|s| word(s)).collect(), chosen: Some(usize::from(a.sound).min(SOUNDS.len() - 1)), on_move: false },
            Row::Segments { id: "snooze".into(), title: "Snooze".into(), labels: SNOOZES.iter().map(|s| word(&if *s == 0 { "Off".to_owned() } else { format!("{s} min") })).collect(), chosen: snooze, on_move: false },
            Row::Action { id: "save".into(), label: "Save".into(), danger: false },
            Row::Action { id: "cancel".into(), label: "Cancel".into(), danger: false },
        ]
        .into_iter()
        .chain((!new).then(|| Row::Action { id: "delete".into(), label: "Delete".into(), danger: true }))
        .collect(),
        notice: None,
    }
}

pub fn timer_spec(h: u32, m: u32, s: u32, refused: bool) -> Spec {
    let stepper = |id: &str, title: &str, v: u32| Row::Stepper { id: id.into(), title: title.into(), text: format!("{v:02}"), under: String::new(), ends: (true, true) };
    Spec {
        head: Head { glyph: "timer".into(), tint: None, name: "Timer".into(), line: format!("{h}:{m:02}:{s:02}"), picture: None },
        rows: vec![
            stepper("hours", "Hours", h),
            stepper("minutes", "Minutes", m),
            stepper("seconds", "Seconds", s),
            Row::Action { id: "start".into(), label: "Start".into(), danger: false },
            Row::Action { id: "cancel".into(), label: "Cancel".into(), danger: false },
        ],
        notice: refused.then(|| "Pick a time first".to_owned()),
    }
}

impl ClockPage {
    pub fn sheet_view(&self, twelve: bool) -> Option<(Spec, &popup::State)> {
        Some(match self.sheet.as_ref()? {
            Sheet::Alarm { alarm, new, state, .. } => (alarm_spec(alarm, *new, twelve), state),
            Sheet::Timer { h, m, s, state, refused } => (timer_spec(*h, *m, *s, *refused), state),
        })
    }

    pub fn set_tab(&mut self, tab: Tab) {
        if self.tab != tab {
            self.tab = tab;
            self.first = 0;
        }
    }

    /// Does what the item is: the sheets open, the helper is asked, the stopwatch runs. `hour` is the TV's hour, for a new alarm.
    pub fn activate(&mut self, item: Item, data: &ClockData, now: u64, hour: u32) -> Vec<Out> {
        let timer_path = |i: usize, verb: &str| data.timers.get(i).map(|t| format!("/v1/clock/timers/{}/{verb}", t.id));
        match item {
            Item::Alarm(i) => {
                if let Some(a) = data.alarms.get(i) {
                    self.open_alarm(a.clone(), false);
                }
                vec![Out::Redraw]
            }
            Item::NewAlarm => {
                self.open_alarm(fresh_alarm(hour), true);
                vec![Out::Redraw]
            }
            Item::Switch(i) => data.alarms.get(i).map(|a| Out::Post("/v1/clock/alarms".into(), alarm_body(&Alarm { on: !a.on, ..a.clone() }))).into_iter().collect(),
            Item::Preset(i) => vec![Out::Post("/v1/clock/timers".into(), json!({"ms": PRESETS[i.min(PRESETS.len() - 1)].1}))],
            Item::Custom => {
                let spec = timer_spec(0, 5, 0, false);
                self.sheet = Some(Sheet::Timer { h: 0, m: 5, s: 0, state: popup::State::new(&spec), refused: false });
                vec![Out::Redraw]
            }
            Item::Pause(i) => {
                let verb = if data.timers.get(i).is_some_and(|t| matches!(t.state, TimerState::Paused { .. })) { "resume" } else { "pause" };
                timer_path(i, verb).map(|p| Out::Post(p, json!({}))).into_iter().collect()
            }
            Item::More(i) => timer_path(i, "add").map(|p| Out::Post(p, json!({"ms": 60_000}))).into_iter().collect(),
            Item::Cancel(i) => data.timers.get(i).map(|t| Out::Delete(format!("/v1/clock/timers/{}", t.id))).into_iter().collect(),
            Item::Start => {
                match self.sw.since.take() {
                    Some(s) => self.sw.base += now.saturating_sub(s),
                    None => self.sw.since = Some(now),
                }
                vec![Out::Redraw]
            }
            Item::Lap => {
                if self.sw.since.is_some() && self.sw.laps.len() < MAX_LAPS {
                    let at = self.sw.elapsed(now);
                    self.sw.laps.push(at);
                }
                vec![Out::Redraw]
            }
            Item::Reset => {
                self.sw = Stopwatch::default();
                vec![Out::Redraw]
            }
        }
    }

    fn open_alarm(&mut self, alarm: Alarm, new: bool) {
        let spec = alarm_spec(&alarm, new, true);
        self.sheet = Some(Sheet::Alarm { alarm, new, state: popup::State::new(&spec), typed: String::new() });
    }

    /// A key while a sheet is open; `twelve` is the clock's setting (the rows' words depend on it).
    pub fn sheet_key(&mut self, name: &str, twelve: bool) -> Vec<Out> {
        let Some((spec, _)) = self.sheet_view(twelve) else { return Vec::new() };
        let ask = match self.sheet.as_mut() {
            Some(Sheet::Alarm { state, typed, .. }) => {
                typed.clear();
                state.key(&spec, name)
            }
            Some(Sheet::Timer { state, .. }) => state.key(&spec, name),
            None => None,
        };
        self.asked(ask, twelve)
    }

    pub fn sheet_ask(&mut self, ask: Option<Ask>, twelve: bool) -> Vec<Out> {
        self.asked(ask, twelve)
    }

    fn asked(&mut self, ask: Option<Ask>, twelve: bool) -> Vec<Out> {
        let Some(ask) = ask else { return vec![Out::Redraw] };
        let mut outs = vec![Out::Redraw];
        match (&mut self.sheet, ask) {
            (_, Ask::Close) => self.sheet = None,
            (Some(Sheet::Alarm { alarm, .. }), Ask::Step { id, dir }) => match id.as_str() {
                "hour" => alarm.hour = step(u32::from(alarm.hour), dir, 24) as u8,
                "minute" => alarm.minute = step(u32::from(alarm.minute), dir, 60) as u8,
                _ => {}
            },
            (Some(Sheet::Alarm { alarm, .. }), Ask::Pick { id, index }) => match id.as_str() {
                "days" if index < 7 => alarm.days ^= 1 << index,
                "sound" => alarm.sound = index.min(SOUNDS.len() - 1) as u8,
                "snooze" => alarm.snooze = SNOOZES[index.min(SNOOZES.len() - 1)],
                "save" => {
                    let body = alarm_body(alarm);
                    outs.insert(0, Out::Post("/v1/clock/alarms".into(), body));
                    self.sheet = None;
                }
                "delete" => {
                    outs.insert(0, Out::Delete(format!("/v1/clock/alarms/{}", alarm.id)));
                    self.sheet = None;
                }
                "cancel" => self.sheet = None,
                _ => {}
            },
            (Some(Sheet::Timer { h, m, s, refused, .. }), Ask::Step { id, dir }) => {
                *refused = false;
                match id.as_str() {
                    "hours" => *h = step(*h, dir, 100),
                    "minutes" => *m = step(*m, dir, 60),
                    "seconds" => *s = step(*s, dir, 60),
                    _ => {}
                }
            }
            (Some(Sheet::Timer { h, m, s, refused, .. }), Ask::Pick { id, .. }) => match id.as_str() {
                "start" if *h + *m + *s == 0 => *refused = true,
                "start" => {
                    let ms = (u64::from(*h) * 3600 + u64::from(*m) * 60 + u64::from(*s)) * 1000;
                    outs.insert(0, Out::Post("/v1/clock/timers".into(), json!({"ms": ms})));
                    self.sheet = None;
                }
                "cancel" => self.sheet = None,
                _ => {}
            },
            _ => {}
        }
        let _ = twelve;
        outs
    }

    /// A digit typed in the alarm editor sets the time: one or two digits are the hour, three or four are the hour and the minutes.
    pub fn digit(&mut self, d: char) -> bool {
        let Some(Sheet::Alarm { alarm, typed, .. }) = &mut self.sheet else { return false };
        if typed.len() >= 4 {
            typed.clear();
        }
        typed.push(d);
        let n: u32 = typed.parse().unwrap_or(0);
        let (h, m) = match typed.len() {
            1 => (n, u32::from(alarm.minute)),
            // two digits are an hour, or an hour and the first digit of the minutes when they are no hour ("73" is 7:3x)
            2 if n < 24 => (n, u32::from(alarm.minute)),
            2 => (n / 10, n % 10 * 10),
            _ => (n / 100, n % 100),
        };
        if h < 24 && m < 60 {
            (alarm.hour, alarm.minute) = (h as u8, m as u8);
        } else {
            typed.clear();
        }
        true
    }

    /// The page's own key (no sheet open). `moved` says whether the focus engine moved for an arrow; `at_edge` that it had nowhere to go.
    pub fn key(&mut self, name: &str, dir: Option<super::super::kit::focus::Dir>, edge: bool, data: &ClockData) -> Vec<Out> {
        use super::super::kit::focus::Dir;
        if matches!(name, "back" | "menu") {
            return vec![Out::Close];
        }
        if self.on_tabs {
            return match dir {
                Some(Dir::Left) => {
                    self.set_tab(Tab::of(self.tab.index().saturating_sub(1)));
                    vec![Out::Redraw]
                }
                Some(Dir::Right) => {
                    self.set_tab(Tab::of(self.tab.index() + 1));
                    vec![Out::Redraw]
                }
                Some(Dir::Down) => {
                    self.on_tabs = false;
                    vec![Out::Down]
                }
                _ => Vec::new(),
            };
        }
        match (dir, edge) {
            (Some(Dir::Up), true) if self.first > 0 && self.tab != Tab::Stopwatch => {
                self.first -= 1;
                vec![Out::Redraw]
            }
            (Some(Dir::Up), true) => {
                self.on_tabs = true;
                vec![Out::Redraw]
            }
            (Some(Dir::Down), true) => {
                let (len, rows) = if self.tab == Tab::Alarms { (data.alarms.len(), ALARM_ROWS) } else { (data.timers.len(), TIMER_ROWS) };
                if self.tab != Tab::Stopwatch && self.first + rows < len {
                    self.first += 1;
                    vec![Out::Redraw]
                } else {
                    Vec::new()
                }
            }
            _ => Vec::new(),
        }
    }
}

/// The line over the alarms: "Next alarm Thu 7:00 AM \u{b7} in 14 h 18 min", or that none is set.
pub fn next_line(data: &ClockData, now: u64, twelve: bool) -> String {
    let Some((id, at)) = &data.next else { return "No alarm is set".into() };
    let a = data.alarm(id);
    let c = super::clock::civil(*at);
    let (time, ampm) = time_words(a.map_or(c.hour as u8, |a| a.hour), a.map_or(c.minute as u8, |a| a.minute), twelve);
    format!("Next alarm {} {time} {ampm} \u{b7} in {}", c.weekday_name(), crate::clock_topic::until_words(at.saturating_sub(now))).replace("  ", " ")
}

/// The words of a timer row: its label and what is left.
pub fn timer_words(t: &Timer, now: u64) -> (String, String) {
    let left = crate::clock_topic::countdown(t.left(now));
    match t.state {
        TimerState::Running { .. } => (t.label.clone(), left),
        TimerState::Paused { .. } => (format!("{} \u{b7} paused", t.label), left),
    }
}

/// "1:02.3": the stopwatch's reading to a tenth.
pub fn watch_words(ms: u64) -> String {
    let t = ms / 100;
    let (m, s, tenth) = (t / 600, t / 10 % 60, t % 10);
    if m >= 60 { format!("{}:{:02}:{:02}.{tenth}", m / 60, m % 60, s) } else { format!("{m}:{s:02}.{tenth}") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::focus::Dir;
    use serde_json::json;

    fn data(alarms: usize, timers: usize) -> ClockData {
        ClockData::from_topic(&json!({
            "alarms": (0..alarms).map(|i| json!({"id": format!("a{i}"), "hour": 7, "minute": i, "days": 31, "sound": 0, "snooze": 10, "on": true})).collect::<Vec<_>>(),
            "timers": (0..timers).map(|i| json!({"id": format!("t{i}"), "total": 60000, "end": 100_000 + i})).collect::<Vec<_>>(),
        }))
    }

    #[test]
    fn a_long_list_scrolls_under_the_focus_and_the_new_alarm_stays() {
        let d = data(8, 0);
        let mut p = ClockPage::default();
        let shown = |p: &ClockPage| items(p.tab, &d, p.first);
        assert_eq!(shown(&p).len(), ALARM_ROWS * 2 + 1);
        for _ in 0..10 {
            p.key("down", Some(Dir::Down), true, &d);
        }
        assert_eq!(p.first, 3, "scrolled to the end and no further");
        assert_eq!(shown(&p).first(), Some(&Item::Alarm(3)));
        assert_eq!(shown(&p).last(), Some(&Item::NewAlarm));
    }

    #[test]
    fn up_from_the_first_row_reaches_the_tabs_and_left_right_there_change_the_tab() {
        let d = data(1, 0);
        let mut p = ClockPage::default();
        p.key("up", Some(Dir::Up), true, &d);
        assert!(p.on_tabs);
        p.key("right", Some(Dir::Right), false, &d);
        p.key("right", Some(Dir::Right), false, &d);
        p.key("right", Some(Dir::Right), false, &d);
        assert_eq!(p.tab, Tab::Stopwatch, "the last tab is the end");
        assert_eq!(p.key("down", Some(Dir::Down), false, &d), vec![Out::Down]);
        assert!(!p.on_tabs);
        assert_eq!(p.key("back", None, false, &d), vec![Out::Close]);
    }

    #[test]
    fn the_alarm_editor_toggles_days_steps_the_time_and_saves_one_request() {
        let d = data(1, 0);
        let mut p = ClockPage::default();
        p.activate(Item::Alarm(0), &d, 0, 9);
        let spec = |p: &ClockPage| p.sheet_view(true).unwrap().0;
        assert!(spec(&p).rows.iter().any(|r| r.id() == Some("delete")), "an existing alarm can be deleted");
        let asks = [Ask::Pick { id: "days".into(), index: 5 }, Ask::Step { id: "hour".into(), dir: -1 }, Ask::Step { id: "minute".into(), dir: -1 }, Ask::Pick { id: "snooze".into(), index: 0 }];
        for a in asks {
            p.sheet_ask(Some(a), true);
        }
        let outs = p.sheet_ask(Some(Ask::Pick { id: "save".into(), index: 0 }), true);
        let Some(Out::Post(path, body)) = outs.first() else { panic!("a save is a post: {outs:?}") };
        assert_eq!(path, "/v1/clock/alarms");
        assert_eq!((body["id"].as_str(), body["hour"].as_u64(), body["minute"].as_u64(), body["days"].as_u64(), body["snooze"].as_u64()), (Some("a0"), Some(6), Some(59), Some(31 | 1 << 5), Some(0)));
        assert!(p.sheet.is_none());
    }

    #[test]
    fn a_new_alarm_has_no_id_and_typed_digits_set_the_time() {
        let mut p = ClockPage::default();
        p.activate(Item::NewAlarm, &data(0, 0), 0, 9);
        for c in "730".chars() {
            assert!(p.digit(c));
        }
        let outs = p.sheet_ask(Some(Ask::Pick { id: "save".into(), index: 0 }), true);
        let Some(Out::Post(_, body)) = outs.first() else { panic!("{outs:?}") };
        assert_eq!((body.get("id"), body["hour"].as_u64(), body["minute"].as_u64()), (None, Some(7), Some(30)));
        assert!(!p.digit('1'), "digits go nowhere without the editor");
    }

    #[test]
    fn timers_start_pause_add_and_cancel_through_the_helper_and_a_zero_timer_is_refused() {
        let d = data(0, 1);
        let mut p = ClockPage::default();
        let post = |o: Vec<Out>| match o.into_iter().next() {
            Some(Out::Post(path, body)) => (path, body),
            other => panic!("{other:?}"),
        };
        assert_eq!(post(p.activate(Item::Preset(2), &d, 0, 0)).1["ms"], 300_000);
        assert_eq!(post(p.activate(Item::Pause(0), &d, 0, 0)).0, "/v1/clock/timers/t0/pause");
        assert_eq!(post(p.activate(Item::More(0), &d, 0, 0)).1["ms"], 60_000);
        assert_eq!(p.activate(Item::Cancel(0), &d, 0, 0), vec![Out::Delete("/v1/clock/timers/t0".into())]);
        p.activate(Item::Custom, &d, 0, 0);
        for id in ["minutes", "minutes", "minutes", "minutes", "minutes"] {
            p.sheet_ask(Some(Ask::Step { id: id.into(), dir: -1 }), true);
        }
        let outs = p.sheet_ask(Some(Ask::Pick { id: "start".into(), index: 0 }), true);
        assert!(matches!(p.sheet, Some(Sheet::Timer { refused: true, .. })) && !outs.iter().any(|o| matches!(o, Out::Post(..))), "no time, no timer");
    }

    #[test]
    fn the_stopwatch_counts_across_a_stop_and_keeps_laps_while_it_runs() {
        let mut p = ClockPage::default();
        let d = ClockData::default();
        p.activate(Item::Lap, &d, 500, 0);
        assert!(p.sw.laps.is_empty(), "a lap needs it running");
        p.activate(Item::Start, &d, 1000, 0);
        p.activate(Item::Lap, &d, 4500, 0);
        p.activate(Item::Start, &d, 6000, 0);
        p.activate(Item::Start, &d, 10_000, 0);
        assert_eq!((p.sw.laps.clone(), p.sw.elapsed(12_000)), (vec![3500], 7000));
        assert_eq!(watch_words(3_723_400), "1:02:03.4");
        p.activate(Item::Reset, &d, 0, 0);
        assert_eq!(p.sw, Stopwatch::default());
    }
}
