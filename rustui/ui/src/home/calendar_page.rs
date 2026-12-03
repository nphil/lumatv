//! The full calendar: day, week and month on the glass slider, and an event's details. It opens over Home (`Layer::Calendar`) through
//! [`super::model::Home::open_calendar`] and reads the helper's `calendar` topic (`schedule::events_from_topic`; times are epoch
//! milliseconds, an all-day event is two UTC midnights with the end exclusive). Read-only: nothing here changes an event.
//!
//! This model is pure: the view, the day, where the focus is and the events as days and minutes of the TV's own zone. [`super::calendar_surface`]
//! draws it. Focus is one place at a time: the controls along the top (the three views, then Previous, Today and Next), or the body, where
//! Left and Right walk the days, Up and Down walk the events of the day, and OK opens an event's sheet (on a day with none, a week's day
//! opens as a day).

use super::clock::{self, WeekStart};
use crate::schedule::{DAY_MS, Event};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Day,
    Week,
    Month,
}

pub const VIEWS: [View; 3] = [View::Day, View::Week, View::Month];

impl View {
    pub fn title(self) -> &'static str {
        match self {
            View::Day => "Day",
            View::Week => "Week",
            View::Month => "Month",
        }
    }

    pub fn index(self) -> usize {
        VIEWS.iter().position(|v| *v == self).unwrap_or(1)
    }
}

/// The controls along the top: the three views, then Previous, Today and Next.
pub const HEAD: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Head(usize),
    /// A day, and one of its events (an index into [`Page::on`]) or the day itself.
    Body(Option<usize>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Done {
    Nothing,
    Redraw,
    Close,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Calendar {
    pub id: String,
    pub name: String,
    /// Home Assistant could not read it at the last try: the events shown are the last ones it gave.
    pub available: bool,
}

/// An event placed on the TV's days: the first and last day it touches (day numbers since 1970-01-01) and the minute of each end.
#[derive(Clone, Debug)]
pub struct Item {
    pub ev: Event,
    pub first: i64,
    pub last: i64,
    /// Minutes from midnight on `first` and on `last` (1440 for an event that runs to the midnight).
    pub from: u32,
    pub to: u32,
}

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

/// Day number (days since 1970-01-01) of a civil date.
pub fn day_of(year: i32, month: u32, day: u32) -> i64 {
    let y = i64::from(if month <= 2 { year - 1 } else { year });
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = i64::from(month);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The civil date of a day number: year, month (1 to 12), day.
pub fn date_of(days: i64) -> (i32, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = (yoe + era * 400) as i32 + i32::from(m <= 2);
    (y, m, d)
}

/// 0 is Sunday (1970-01-01 was a Thursday).
pub fn weekday(day: i64) -> u32 {
    (day + 4).rem_euclid(7) as u32
}

pub fn day_name(day: i64) -> &'static str {
    DAYS[weekday(day) as usize]
}

pub fn month_name(month: u32) -> &'static str {
    MONTHS[(month as usize).clamp(1, 12) - 1]
}

/// The TV's local day and minute of an instant.
fn local(ms: u64) -> (i64, u32) {
    let c = clock::civil(ms);
    (day_of(c.year, c.month, c.day), c.hour * 60 + c.minute)
}

/// "3:30 PM", or "15:30" on a 24-hour clock.
pub fn hm(minute: u32, twelve: bool) -> String {
    let (h, m) = ((minute / 60) % 24, minute % 60);
    if twelve { format!("{}:{m:02} {}", if h % 12 == 0 { 12 } else { h % 12 }, if h < 12 { "AM" } else { "PM" }) } else { format!("{h:02}:{m:02}") }
}

/// "2 December" for a day number.
pub fn long_date(day: i64) -> String {
    let (_, m, d) = date_of(day);
    format!("{d} {}", month_name(m))
}

fn place(ev: Event) -> Item {
    if ev.all_day {
        let first = (ev.start / DAY_MS) as i64;
        let last = if ev.end > ev.start { (ev.end / DAY_MS) as i64 - 1 } else { first }.max(first);
        return Item { ev, first, last, from: 0, to: 1440 };
    }
    let (first, from) = local(ev.start);
    let (end_day, end_min) = local(ev.end.max(ev.start));
    let (last, mut to) = if end_day > first && end_min == 0 { (end_day - 1, 1440) } else { (end_day, end_min) };
    // an event of no length is drawn as half an hour
    if last == first && to <= from {
        to = (from + 30).min(1440);
    }
    Item { ev, first, last, from, to }
}

pub struct Page {
    pub view: View,
    pub day: i64,
    pub focus: Focus,
    /// The event whose sheet is up.
    pub sheet: Option<usize>,
    items: Vec<Item>,
    pub calendars: Vec<Calendar>,
    pub connected: bool,
    pub on: bool,
    /// When the helper last had the events (its `at`), epoch milliseconds.
    pub synced: u64,
    pub today: i64,
    pub now_minute: u32,
    pub start: WeekStart,
    pub twelve: bool,
    /// Counts what changed under the drawing (events, the clock, the week start): the surface draws again when it moves.
    pub rev: u32,
}

impl Default for Page {
    fn default() -> Self {
        Self {
            view: View::Week,
            day: 0,
            focus: Focus::Body(None),
            sheet: None,
            items: Vec::new(),
            calendars: Vec::new(),
            connected: false,
            on: false,
            synced: 0,
            today: 0,
            now_minute: 0,
            start: WeekStart::Monday,
            twelve: true,
            rev: 0,
        }
    }
}

impl Page {
    /// Opens on today, in the week view, with the focus on today.
    pub fn open(&mut self, now: u64, start: WeekStart, twelve: bool) {
        self.start = start;
        self.twelve = twelve;
        self.clock(now);
        self.view = View::Week;
        self.day = self.today;
        self.focus = Focus::Body(None);
        self.sheet = None;
        self.rev += 1;
    }

    /// The clock: the day and minute of now. Returns whether the minute (so the line of now) moved.
    pub fn clock(&mut self, now: u64) -> bool {
        let (today, minute) = local(now);
        let moved = (today, minute) != (self.today, self.now_minute);
        self.today = today;
        self.now_minute = minute;
        if moved {
            self.rev += 1;
        }
        moved
    }

    /// The helper's `calendar` topic.
    pub fn set_topic(&mut self, topic: &Value) {
        self.items = crate::schedule::events_from_topic(topic).into_iter().map(place).collect();
        self.calendars = topic
            .get("calendars")
            .and_then(Value::as_array)
            .map(|l| {
                l.iter()
                    .filter_map(|c| {
                        let id = c.get("id")?.as_str()?.to_owned();
                        let name = c.get("name").and_then(Value::as_str).filter(|n| !n.is_empty()).unwrap_or(&id).to_owned();
                        Some(Calendar { id, name, available: c.get("available").and_then(Value::as_bool).unwrap_or(true) })
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.connected = topic.get("connected").and_then(Value::as_bool).unwrap_or(false);
        self.on = topic.get("on").and_then(Value::as_bool).unwrap_or(false);
        self.synced = topic.get("at").and_then(Value::as_u64).unwrap_or(0);
        self.sheet = None;
        self.fix_focus();
        self.rev += 1;
    }

    /// Whether there is anything to show: the plugin on, the link up and at least one calendar.
    pub fn live(&self) -> bool {
        self.on && self.connected && !self.calendars.is_empty()
    }

    pub fn item(&self, i: usize) -> &Item {
        &self.items[i]
    }

    /// The index of the calendar an event is in, which picks its colour.
    pub fn calendar_of(&self, ev: &Event) -> usize {
        self.calendars.iter().position(|c| c.id == ev.calendar).unwrap_or(0)
    }

    pub fn stale(&self) -> bool {
        self.calendars.iter().any(|c| !c.available)
    }

    /// The events touching `day`: all-day ones first, then by start. Indices for [`Page::item`].
    pub fn on(&self, day: i64) -> Vec<usize> {
        let touching = |i: &usize| self.items[*i].first <= day && day <= self.items[*i].last;
        let all: Vec<usize> = (0..self.items.len()).filter(touching).collect();
        let (mut out, timed): (Vec<usize>, Vec<usize>) = all.into_iter().partition(|i| self.items[*i].ev.all_day);
        out.extend(timed);
        out
    }

    /// The first day of the week `day` is in.
    pub fn week_first(&self, day: i64) -> i64 {
        day - i64::from(self.start.column(weekday(day)))
    }

    /// The first day of the month grid (six weeks) of the month `day` is in.
    pub fn grid_first(&self, day: i64) -> i64 {
        let (y, m, _) = date_of(day);
        self.week_first(day_of(y, m, 1))
    }

    /// The days the view shows, first and last.
    pub fn shown(&self) -> (i64, i64) {
        match self.view {
            View::Day => (self.day, self.day),
            View::Week => (self.week_first(self.day), self.week_first(self.day) + 6),
            View::Month => (self.grid_first(self.day), self.grid_first(self.day) + 41),
        }
    }

    /// The words over the page: the day, the week's range or the month.
    pub fn title(&self) -> String {
        match self.view {
            View::Day => {
                let (y, m, d) = date_of(self.day);
                let _ = y;
                format!("{} {d} {}", day_name(self.day), month_name(m))
            }
            View::Week => {
                let first = self.week_first(self.day);
                let (y0, m0, d0) = date_of(first);
                let (y1, m1, d1) = date_of(first + 6);
                let short = |m: u32| &month_name(m)[..3];
                if y0 != y1 {
                    format!("{d0} {} {y0} \u{2013} {d1} {} {y1}", short(m0), short(m1))
                } else if m0 != m1 {
                    format!("{d0} {} \u{2013} {d1} {}", short(m0), short(m1))
                } else {
                    format!("{d0} \u{2013} {d1} {} {y0}", short(m0))
                }
            }
            View::Month => {
                let (y, m, _) = date_of(self.day);
                format!("{} {y}", month_name(m))
            }
        }
    }

    /// When an event is, in words, for its sheet: "Wednesday 2 December, 3:30 PM \u{2013} 4:30 PM".
    pub fn when(&self, i: usize) -> String {
        let it = &self.items[i];
        let date = |d: i64| format!("{} {}", day_name(d), long_date(d));
        if it.ev.all_day {
            return if it.first == it.last { format!("{} \u{b7} All day", date(it.first)) } else { format!("{} \u{2013} {}", date(it.first), date(it.last)) };
        }
        let (a, b) = (hm(it.from, self.twelve), hm(if it.to >= 1440 { 0 } else { it.to }, self.twelve));
        if it.first == it.last { format!("{} \u{b7} {a} \u{2013} {b}", date(it.first)) } else { format!("{} {a} \u{2013} {} {b}", date(it.first), date(it.last)) }
    }

    fn period(&mut self, n: i64) {
        match self.view {
            View::Day => self.day += n,
            View::Week => self.day += 7 * n,
            View::Month => {
                let (y, m, d) = date_of(self.day);
                let index = i64::from(y) * 12 + i64::from(m) - 1 + n;
                let (y, m) = ((index.div_euclid(12)) as i32, (index.rem_euclid(12)) as u32 + 1);
                self.day = day_of(y, m, d.min(clock::days_in_month(y, m)));
            }
        }
        self.fix_focus();
    }

    /// The event of `day` that starts nearest `minute`, for a focus that moves sideways onto a day.
    fn nearest(&self, day: i64, minute: u32) -> Option<usize> {
        let on = self.on(day);
        (0..on.len()).min_by_key(|n| {
            let it = &self.items[on[*n]];
            (i64::from(if it.ev.all_day { 0 } else { it.from }) - i64::from(minute)).abs()
        })
    }

    fn focused_minute(&self) -> Option<u32> {
        let Focus::Body(Some(n)) = self.focus else { return None };
        let i = *self.on(self.day).get(n)?;
        Some(if self.items[i].ev.all_day { 0 } else { self.items[i].from })
    }

    /// The event the focus is on, if it is on one.
    pub fn focused(&self) -> Option<usize> {
        let Focus::Body(Some(n)) = self.focus else { return None };
        self.on(self.day).get(n).copied()
    }

    /// A topic or a move of the period can leave the focus on an event that is not there.
    fn fix_focus(&mut self) {
        if let Focus::Body(Some(n)) = self.focus
            && (self.view == View::Month || n >= self.on(self.day).len())
        {
            self.focus = Focus::Body(None);
        }
    }

    fn move_day(&mut self, by: i64) {
        let minute = self.focused_minute();
        self.day += by;
        self.focus = Focus::Body(minute.and_then(|m| self.nearest(self.day, m)));
        self.fix_focus();
    }

    /// A key: `dx` and `dy` are the arrows (-1, 0 or 1), `name` the key's own name. `chup` and `chdown` (Page Up and Down) move a period.
    pub fn key(&mut self, name: &str, dx: i32, dy: i32) -> Done {
        if self.sheet.is_some() {
            return if matches!(name, "back" | "ok") {
                self.sheet = None;
                Done::Redraw
            } else {
                Done::Nothing
            };
        }
        match name {
            "back" => return Done::Close,
            "chup" | "chdown" => {
                self.period(if name == "chup" { -1 } else { 1 });
                return Done::Redraw;
            }
            _ => {}
        }
        match self.focus {
            Focus::Head(i) => self.head_key(i, name, dx, dy),
            Focus::Body(n) => self.body_key(n, name, dx, dy),
        }
    }

    fn head_key(&mut self, i: usize, name: &str, dx: i32, dy: i32) -> Done {
        if dy > 0 {
            self.focus = Focus::Body(None);
            return Done::Redraw;
        }
        if dx != 0 {
            let to = (i as i32 + dx).clamp(0, HEAD as i32 - 1) as usize;
            if to == i {
                return Done::Nothing;
            }
            self.focus = Focus::Head(to);
            // the views are tabs: the one the focus is on is the one shown
            if to < 3 {
                self.view = VIEWS[to];
            }
            return Done::Redraw;
        }
        if name != "ok" {
            return Done::Nothing;
        }
        match i {
            3 => self.period(-1),
            4 => {
                self.day = self.today;
                self.fix_focus();
            }
            5 => self.period(1),
            _ => self.view = VIEWS[i],
        }
        Done::Redraw
    }

    fn body_key(&mut self, n: Option<usize>, name: &str, dx: i32, dy: i32) -> Done {
        if self.view == View::Month {
            return self.month_key(name, dx, dy);
        }
        if dx != 0 {
            self.move_day(i64::from(dx));
            return Done::Redraw;
        }
        let count = self.on(self.day).len();
        match (dy, n) {
            (-1, None) => self.focus = Focus::Head(self.view.index()),
            (-1, Some(0)) => self.focus = Focus::Body(None),
            (-1, Some(k)) => self.focus = Focus::Body(Some(k - 1)),
            (1, None) if count > 0 => self.focus = Focus::Body(Some(0)),
            (1, Some(k)) if k + 1 < count => self.focus = Focus::Body(Some(k + 1)),
            (0, _) if name == "ok" => match (n, self.view) {
                (Some(k), _) => self.sheet = self.on(self.day).get(k).copied(),
                (None, View::Week) => self.view = View::Day,
                _ => return Done::Nothing,
            },
            _ => return Done::Nothing,
        }
        Done::Redraw
    }

    fn month_key(&mut self, name: &str, dx: i32, dy: i32) -> Done {
        if dy < 0 && self.day - 7 < self.grid_first(self.day) {
            self.focus = Focus::Head(self.view.index());
            return Done::Redraw;
        }
        if dx != 0 || dy != 0 {
            self.day += i64::from(dx) + 7 * i64::from(dy);
            return Done::Redraw;
        }
        if name == "ok" {
            self.view = View::Day;
            return Done::Redraw;
        }
        Done::Nothing
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const NOON: u64 = 1_796_040_000_000; // 2026-11-30 12:00 UTC

    fn page() -> Page {
        let topic: Value = serde_json::from_str(include_str!("../../../../tests/fixtures/calendar.json")).expect("the fixture is JSON");
        let mut p = Page::default();
        p.open(NOON, WeekStart::Monday, true);
        p.set_topic(&topic);
        p
    }

    #[test]
    fn day_numbers_and_dates_agree() {
        for (y, m, d) in [(1970, 1, 1), (2000, 2, 29), (2026, 12, 2), (2027, 1, 1)] {
            assert_eq!(date_of(day_of(y, m, d)), (y, m, d));
        }
        assert_eq!(weekday(day_of(2026, 12, 2)), 3, "2 December 2026 is a Wednesday");
    }

    #[test]
    fn an_all_day_event_is_its_utc_days_and_a_timed_one_is_in_the_tvs_zone() {
        let p = page();
        let trash = (0..p.items.len()).map(|i| p.item(i)).find(|i| i.ev.title == "Trash day").expect("the fixture's all-day event");
        assert_eq!((trash.first, trash.last, trash.from, trash.to), (trash.first, trash.first, 0, 1440), "end exclusive: one day");
        let timed = (0..p.items.len()).map(|i| p.item(i)).find(|i| !i.ev.all_day).expect("a timed event");
        let c = clock::civil(timed.ev.start);
        assert_eq!((timed.first, timed.from), (day_of(c.year, c.month, c.day), c.hour * 60 + c.minute));
    }

    #[test]
    fn an_event_ending_at_midnight_stays_on_its_day_and_one_of_no_length_has_a_body() {
        let c = clock::civil(NOON);
        let mid = |m: u64| {
            let t = json!({"events": [{"id": "a", "calendar": "c", "title": "x", "start": NOON, "end": NOON + m, "allDay": false}]});
            let mut p = Page::default();
            p.set_topic(&t);
            let it = p.item(0).clone();
            (it.last - it.first, (it.to, it.from))
        };
        let noon = c.hour * 60 + c.minute;
        assert_eq!(mid(0), (0, (noon + 30, noon)));
        let to_midnight = (24 * 60 - (c.hour * 60 + c.minute)) as u64 * 60_000;
        assert_eq!(mid(to_midnight).0, 0, "an end at 00:00 belongs to the day before");
        assert_eq!(mid(to_midnight + 60_000).0, 1);
    }

    #[test]
    fn the_week_follows_the_week_start_and_the_month_grid_is_six_weeks() {
        let mut p = page();
        let wed = day_of(2026, 12, 2);
        p.day = wed;
        assert_eq!(p.shown(), (day_of(2026, 11, 30), day_of(2026, 12, 6)));
        p.start = WeekStart::Sunday;
        assert_eq!(p.shown(), (day_of(2026, 11, 29), day_of(2026, 12, 5)));
        p.view = View::Month;
        let (a, b) = p.shown();
        assert_eq!((b - a, weekday(a)), (41, 0));
        assert!(a <= day_of(2026, 12, 1) && b >= day_of(2026, 12, 31));
    }

    #[test]
    fn titles_say_the_period() {
        let mut p = page();
        p.start = WeekStart::Sunday;
        p.day = day_of(2026, 12, 2);
        assert_eq!(p.title(), "29 Nov \u{2013} 5 Dec");
        p.view = View::Day;
        assert_eq!(p.title(), "Wednesday 2 December");
        p.view = View::Month;
        assert_eq!(p.title(), "December 2026");
        p.view = View::Week;
        p.day = day_of(2026, 12, 9);
        assert_eq!(p.title(), "6 \u{2013} 12 Dec 2026");
    }

    #[test]
    fn the_months_step_and_keep_the_day_inside_them() {
        let mut p = page();
        p.view = View::Month;
        p.day = day_of(2026, 1, 31);
        p.key("chdown", 0, 0);
        assert_eq!(date_of(p.day), (2026, 2, 28), "31 January plus a month is the end of February");
        p.key("chup", 0, 0);
        p.key("chup", 0, 0);
        assert_eq!(date_of(p.day), (2025, 12, 28));
    }

    #[test]
    fn up_and_down_walk_the_days_events_and_left_and_right_the_days() {
        let mut p = page();
        p.view = View::Day;
        p.day = day_of(2026, 12, 7);
        let n = p.on(p.day).len();
        assert!(n >= 2, "the fixture's Monday has events");
        assert_eq!(p.focus, Focus::Body(None));
        for k in 0..n {
            p.key("down", 0, 1);
            assert_eq!(p.focus, Focus::Body(Some(k)));
        }
        p.key("down", 0, 1);
        assert_eq!(p.focus, Focus::Body(Some(n - 1)), "nothing under the last one");
        p.key("right", 1, 0);
        assert_eq!(p.day, day_of(2026, 12, 8));
        for _ in 0..8 {
            p.key("up", 0, -1);
        }
        assert_eq!(p.focus, Focus::Head(View::Day.index()), "Up past the day itself reaches the controls");
    }

    #[test]
    fn ok_opens_the_sheet_and_back_closes_the_sheet_before_the_page() {
        let mut p = page();
        p.view = View::Day;
        p.day = day_of(2026, 12, 7);
        p.key("down", 0, 1);
        assert_eq!(p.key("ok", 0, 0), Done::Redraw);
        assert!(p.sheet.is_some());
        assert_eq!(p.key("left", -1, 0), Done::Nothing, "the sheet holds the keys");
        assert_eq!(p.key("back", 0, 0), Done::Redraw);
        assert!(p.sheet.is_none());
        assert_eq!(p.key("back", 0, 0), Done::Close);
    }

    #[test]
    fn the_views_are_tabs_and_ok_on_a_week_day_opens_the_day() {
        let mut p = page();
        p.day = day_of(2026, 12, 2);
        p.key("up", 0, -1);
        assert_eq!(p.focus, Focus::Head(1));
        p.key("right", 1, 0);
        assert_eq!((p.view, p.focus), (View::Month, Focus::Head(2)), "moving onto a view shows it");
        p.key("right", 1, 0);
        p.key("ok", 0, 0);
        assert_eq!(date_of(p.day), (2026, 11, 2), "Previous steps a month");
        p.focus = Focus::Head(1);
        p.view = View::Week;
        p.key("down", 0, 1);
        p.key("ok", 0, 0);
        assert_eq!(p.view, View::Day, "OK on a day of the week opens it");
    }

    #[test]
    fn a_month_walks_by_days_and_weeks_and_the_top_row_reaches_the_controls() {
        let mut p = page();
        p.view = View::Month;
        p.day = day_of(2026, 12, 9);
        p.key("down", 0, 1);
        assert_eq!(p.day, day_of(2026, 12, 16));
        p.key("left", -1, 0);
        assert_eq!(p.day, day_of(2026, 12, 15));
        p.day = day_of(2026, 12, 2);
        p.key("up", 0, -1);
        assert_eq!(p.focus, Focus::Head(2));
    }

    #[test]
    fn a_new_topic_closes_the_sheet_and_drops_a_focus_that_is_gone() {
        let mut p = page();
        p.view = View::Day;
        p.day = day_of(2026, 12, 7);
        p.focus = Focus::Body(Some(1));
        p.set_topic(&json!({"on": true, "connected": true, "calendars": [], "events": []}));
        assert_eq!(p.focus, Focus::Body(None));
        assert!(!p.live(), "no calendars is nothing to show");
    }
}
