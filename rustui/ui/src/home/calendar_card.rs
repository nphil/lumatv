//! The calendar card: three designs (a month grid, an agenda, a week strip under the day's big date), each laid out for whatever size the
//! card is given and per profile (`settings.design` of the card's entry in the profile's layout). It reads the events the full calendar
//! reads ([`Page`], the helper's `calendar` topic through the event contract) and OK on it opens the full calendar ([`super::model::Home::open_calendar`]).
//!
//! Two layers however many days or events: one block of words and one picture (today's plate, the days' dots and the events' colour dots).
//! Type sizes come from the theme's roles at the owner's text size; where the card is too small for a role's size a part is set smaller, and
//! where even that does not hold, the part is left out: the month grid gives way to the agenda below 10 px numerals. Colours are the ink and the
//! calendars' colours of the full calendar; nothing is brighter than the ink, and the card does not move.

use super::calendar_page::{Item, Page, date_of, day_name, day_of, hm, month_name, weekday};
use super::calendar_surface::calendar_colour;
use super::clock::{self, WeekStart};
use super::widgets::{Canvas, Words, art};
use crate::kit::Kit;
use compositor_protocol::{Props, Rgba};
use lumatv_tokens::TypeRole;
use serde_json::Value;
use ui::components::text::ellipsise;
use ui::components::{Align, line_height, style};
use ui::geometry::Frame;
use ui::scene::ImageLayer;
use ui::text::{Type, Weight};

/// The smallest numeral the month grid is read at; below it the card shows the agenda.
const MONTH_FLOOR: f32 = 10.0;
/// The least px of type in a picture of a card, which is looked at and not read.
const PREVIEW_LEAST_PX: u32 = 5;
/// Most rows an agenda lists, and most events the month's next-up column lists.
const MOST_ROWS: usize = 6;
const MOST_NEXT: usize = 3;
/// The days ahead the card looks for the next events.
const AHEAD: i64 = 60;
/// Today's plate, of 255, in the ink (the full calendar's focus pane is quiet in the same way).
const PLATE: u8 = 36;

/// The three designs; each profile keeps its own in the card's `settings.design`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Design {
    Month,
    Agenda,
    Week,
}

impl Design {
    pub const ALL: [Design; 3] = [Design::Month, Design::Agenda, Design::Week];

    pub fn id(self) -> &'static str {
        match self {
            Design::Month => "month",
            Design::Agenda => "agenda",
            Design::Week => "week",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Design::Month => "Month",
            Design::Agenda => "Agenda",
            Design::Week => "Week",
        }
    }

    /// The design a `settings.design` names; the month grid for anything else.
    pub fn of(id: Option<&str>) -> Self {
        Self::ALL.into_iter().find(|d| Some(d.id()) == id).unwrap_or(Design::Month)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tone {
    Ink,
    Ink2,
    Ink3,
}

/// What a line of words says; it is looked up each minute and when the events change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    Title,
    Initial(usize),
    Cell(usize),
    Big,
    Weekday,
    Summary,
    StripInitial(usize),
    StripNum(usize),
    /// The head of the agenda's small plan ("NEXT · IN 1 H"), of the month's next-up column and of the agenda's list (the day).
    Next,
    NextUp,
    Day,
    Time(usize),
    Name(usize),
    Sub(usize),
    More,
}

struct Line {
    frame: Frame,
    ty: Type,
    tone: Tone,
    align: Align,
    slot: Slot,
}

/// Shapes that depend on the data: today's plate, a day's dots and an event's dot, each tied to a cell or a row.
#[derive(Clone, Copy, Debug)]
enum Mark {
    Today(usize, Frame, f32),
    /// The dots of a cell's day, centred on `(x, y)`.
    Dots(usize, f32, f32, f32),
    Dot(usize, f32, f32, f32),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Cells {
    None,
    Month,
    Strip,
}

struct Lay {
    design: Design,
    lines: Vec<Line>,
    marks: Vec<Mark>,
    /// How many upcoming events the plan lists.
    rows: usize,
    cells: Cells,
}

impl Lay {
    fn new(design: Design) -> Self {
        Self { design, lines: Vec::new(), marks: Vec::new(), rows: 0, cells: Cells::None }
    }

    fn put(&mut self, slot: Slot, frame: Frame, ty: Type, tone: Tone, align: Align) -> usize {
        self.lines.push(Line { frame, ty, tone, align, slot });
        self.lines.len() - 1
    }

    /// The plan drawn `f` times the size, for a picture of the card it was made for.
    fn scale(&mut self, f: f32) {
        let fr = |r: Frame| Frame::new(r.x * f, r.y * f, r.w * f, r.h * f);
        for l in &mut self.lines {
            l.frame = fr(l.frame);
            l.ty.px = ((l.ty.px as f32 * f).round() as u32).max(PREVIEW_LEAST_PX);
        }
        for m in &mut self.marks {
            *m = match *m {
                Mark::Today(i, r, rad) => Mark::Today(i, fr(r), rad * f),
                Mark::Dots(i, x, y, r) => Mark::Dots(i, x * f, y * f, r * f),
                Mark::Dot(i, x, y, r) => Mark::Dot(i, x * f, y * f, r * f),
            };
        }
    }
}

/// The sizes of the card's type at the owner's text size, in px: the mock-up's (`mock/clock/`, drawn for the card boxes of the grid, which are small
/// beside a role's size on the 1080p stage), times the text scale.
#[derive(Clone, Copy)]
struct Sizes {
    /// The size the type is of the owner's, the least a month's numerals are drawn at following it.
    k: f32,
    title: f32,
    name: f32,
    body: f32,
    cap: f32,
    num: f32,
    big: f32,
}

impl Sizes {
    fn of(k: f32) -> Self {
        Self { k, title: 16.0 * k, name: 17.0 * k, body: 15.0 * k, cap: 12.0 * k, num: 14.0 * k, big: 56.0 * k }
    }
}

fn ty(kit: &Kit, weight: Weight, px: f32) -> Type {
    let mut t = kit.ty(TypeRole::Label);
    t.px = px.round().max(8.0) as u32;
    t.weight = weight;
    t
}

/// The plan of `design` in a box of `w` by `h`.
fn lay(kit: &mut Kit, design: Design, w: f32, h: f32) -> Lay {
    let whole = Frame::new(0.0, 0.0, w, h);
    let z = Sizes::of(kit.text_scale.max(1.0));
    match design {
        Design::Month => month_plan(kit, whole, z).unwrap_or_else(|| agenda_plan(kit, whole, z)),
        Design::Agenda => agenda_plan(kit, whole, z),
        Design::Week => week_plan(kit, whole, z),
    }
}

/// Whether a box is wide enough to hold a design's wide plan: the mock-up's large card (520 by 152), not its medium (369 by 152).
fn wide(f: Frame) -> bool {
    f.w >= f.h * 2.9
}

// ---- the month grid
/// The grid in `f`, with its title or without: `None` when its numerals would be under [`MONTH_FLOOR`].
fn grid(kit: &Kit, l: &mut Lay, f: Frame, title: bool, z: Sizes) -> Option<()> {
    let title_ty = ty(kit, Weight::SemiBold, z.title);
    let th = if title { line_height(title_ty) + 2.0 } else { 0.0 };
    let init_h = line_height(ty(kit, Weight::Medium, z.cap));
    let pitch = ((f.h - th - init_h) / 6.0).floor();
    let px = z.num.min(pitch * 0.62).min(f.w / 7.0 * 0.5);
    if px < MONTH_FLOOR * z.k.min(1.0) {
        return None;
    }
    let num = ty(kit, Weight::Medium, px);
    let init = ty(kit, Weight::Medium, z.cap.min(px * 0.85));
    let cw = f.w / 7.0;
    if title {
        l.put(Slot::Title, Frame::new(f.x, f.y, f.w, line_height(title_ty)), title_ty, Tone::Ink, Align::Left);
    }
    let top = f.y + th;
    for i in 0..7 {
        l.put(Slot::Initial(i), Frame::new(f.x + i as f32 * cw, top, cw, init_h), init, Tone::Ink3, Align::Centre);
    }
    let nh = line_height(num);
    let r = (pitch * 0.08).clamp(1.5, 3.0);
    let dots = pitch - nh >= 2.0 * r + 2.0;
    for i in 0..42 {
        let (x, y) = (f.x + (i % 7) as f32 * cw, top + init_h + (i / 7) as f32 * pitch);
        l.marks.push(Mark::Today(i, Frame::new(x + 2.0, y, cw - 4.0, pitch - 2.0), (cw.min(pitch) * 0.28).round()));
        l.put(Slot::Cell(i), Frame::new(x, y, cw, nh), num, Tone::Ink, Align::Centre);
        if dots {
            l.marks.push(Mark::Dots(i, x + cw / 2.0, y + nh + r, r));
        }
    }
    l.cells = Cells::Month;
    Some(())
}

/// The events after now in a column: a head, and each event's colour dot, title and time. `false` when not even one fits.
fn next_up(kit: &Kit, l: &mut Lay, f: Frame, z: Sizes) -> bool {
    let head = ty(kit, Weight::SemiBold, z.cap);
    let name = ty(kit, Weight::SemiBold, z.name);
    let sub = ty(kit, Weight::Regular, z.cap);
    let (hh, nh, sh) = (line_height(head), line_height(name), line_height(sub));
    let pitch = nh + sh + 8.0;
    let n = (((f.h - hh - 6.0) / pitch).floor().max(0.0) as usize).min(MOST_NEXT);
    if n == 0 {
        return false;
    }
    l.put(Slot::NextUp, Frame::new(f.x, f.y, f.w, hh), head, Tone::Ink3, Align::Left);
    for i in 0..n {
        let y = f.y + hh + 6.0 + i as f32 * pitch;
        l.marks.push(Mark::Dot(i, f.x + 4.0, y + nh / 2.0, 3.5));
        l.put(Slot::Name(i), Frame::new(f.x + 16.0, y, f.w - 16.0, nh), name, Tone::Ink, Align::Left);
        l.put(Slot::Sub(i), Frame::new(f.x + 16.0, y + nh, f.w - 16.0, sh), sub, Tone::Ink2, Align::Left);
    }
    l.rows = n;
    true
}

fn month_plan(kit: &mut Kit, f: Frame, z: Sizes) -> Option<Lay> {
    if wide(f) {
        let left = Frame::new(f.x, f.y, (f.w * 0.56).min(f.h * 1.9).floor(), f.h);
        let right = Frame::new(left.right() + 20.0, f.y, f.w - left.w - 20.0, f.h);
        let mut l = Lay::new(Design::Month);
        if grid(kit, &mut l, left, true, z).is_some() && next_up(kit, &mut l, right, z) {
            return Some(l);
        }
    }
    let mut l = Lay::new(Design::Month);
    grid(kit, &mut l, f, true, z).or_else(|| {
        l = Lay::new(Design::Month);
        grid(kit, &mut l, f, false, z)
    })?;
    Some(l)
}

// ---- the agenda
fn agenda_plan(kit: &mut Kit, f: Frame, z: Sizes) -> Lay {
    let mut l = Lay::new(Design::Agenda);
    let head = ty(kit, Weight::SemiBold, z.cap);
    let hh = line_height(head);
    if f.w < 300.0 || f.h < 124.0 {
        // a head over the next event's title, its time and how many more today, each where it fits; the title is the one that stays
        let name = ty(kit, Weight::SemiBold, z.name.min(f.h / 1.45));
        let nh = line_height(name);
        let mut y = f.y;
        if hh + 4.0 + nh <= f.h {
            l.put(Slot::Next, Frame::new(f.x, y, f.w, hh), head, Tone::Ink3, Align::Left);
            y += hh + 4.0;
        }
        l.marks.push(Mark::Dot(0, f.x + 4.0, y + nh / 2.0, 3.5));
        l.put(Slot::Name(0), Frame::new(f.x + 16.0, y, f.w - 16.0, nh), name, Tone::Ink, Align::Left);
        y += nh;
        for (slot, t, tone) in [(Slot::Sub(0), ty(kit, Weight::Regular, z.body), Tone::Ink2), (Slot::More, ty(kit, Weight::Regular, z.cap), Tone::Ink3)] {
            if y + line_height(t) <= f.bottom() + 0.5 {
                l.put(slot, Frame::new(f.x + 16.0, y, f.w - 16.0, line_height(t)), t, tone, Align::Left);
                y += line_height(t);
            }
        }
        l.rows = 1;
        return l;
    }
    let name = ty(kit, Weight::SemiBold, z.name);
    let time = ty(kit, Weight::Regular, z.body);
    let nh = line_height(name);
    let pitch = nh + 10.0;
    let n = (((f.h - hh - 8.0) / pitch).floor().max(1.0) as usize).min(MOST_ROWS);
    let time_w = (kit.ui.fonts.measure("Wed 12:30 PM", time).width.ceil() + 4.0).min(f.w * 0.45);
    l.put(Slot::Day, Frame::new(f.x, f.y, f.w, hh), head, Tone::Ink3, Align::Left);
    for i in 0..n {
        let y = f.y + hh + 8.0 + i as f32 * pitch;
        if y + nh > f.bottom() + 0.5 {
            break;
        }
        l.put(Slot::Time(i), Frame::new(f.x, y, time_w, nh), time, Tone::Ink2, Align::Left);
        let dot = f.x + time_w + 14.0;
        l.marks.push(Mark::Dot(i, dot, y + nh / 2.0, 3.5));
        l.put(Slot::Name(i), Frame::new(dot + 12.0, y, f.right() - dot - 12.0, nh), name, Tone::Ink, Align::Left);
        l.rows = i + 1;
    }
    l
}

// ---- the week strip
fn week_plan(kit: &mut Kit, f: Frame, z: Sizes) -> Lay {
    let mut l = Lay::new(Design::Week);
    let wide = wide(f);
    let (date, strip) = if wide {
        let dw = (f.w * 0.4).floor();
        (Frame::new(f.x, f.y, dw, f.h), Frame::new(f.x + dw + 16.0, f.y, f.w - dw - 16.0, f.h))
    } else {
        let top = (f.h * 0.48).floor();
        (Frame::new(f.x, f.y, f.w, top), Frame::new(f.x, f.y + top + 4.0, f.w, f.h - top - 4.0))
    };
    let week = ty(kit, Weight::SemiBold, z.name);
    let sum = ty(kit, Weight::Regular, z.cap);
    let (wh, sh) = (line_height(week), line_height(sum));
    // the big number's line is 1.4 of its size
    if wide {
        // the number over the weekday and the count
        let big = ty(kit, Weight::SemiBold, z.big.min((date.h - wh - sh) / 1.4));
        let bh = line_height(big);
        let top = date.y + ((date.h - bh - wh - sh) / 2.0).max(0.0);
        l.put(Slot::Big, Frame::new(date.x, top, date.w, bh), big, Tone::Ink, Align::Left);
        l.put(Slot::Weekday, Frame::new(date.x, top + bh, date.w, wh), week, Tone::Ink, Align::Left);
        l.put(Slot::Summary, Frame::new(date.x, top + bh + wh, date.w, sh), sum, Tone::Ink2, Align::Left);
    } else {
        let big = ty(kit, Weight::SemiBold, z.big.min(date.h / 1.4));
        let bh = line_height(big);
        let nw = kit.ui.fonts.measure("28", big).width.ceil() + 2.0;
        l.put(Slot::Big, Frame::new(date.x, date.y, nw, bh), big, Tone::Ink, Align::Left);
        let x = date.x + nw + 14.0;
        let y = date.y + ((bh - wh - sh) / 2.0).max(0.0);
        if y + wh <= date.bottom() + 0.5 {
            l.put(Slot::Weekday, Frame::new(x, y, date.right() - x, wh), week, Tone::Ink, Align::Left);
        }
        if y + wh + sh <= date.bottom() + 0.5 {
            l.put(Slot::Summary, Frame::new(x, y + wh, date.right() - x, sh), sum, Tone::Ink2, Align::Left);
        }
    }
    strip_plan(kit, &mut l, strip, z, wide);
    l.cells = Cells::Strip;
    l
}

fn strip_plan(kit: &Kit, l: &mut Lay, s: Frame, z: Sizes, centre: bool) {
    let cw = s.w / 7.0;
    let px = z.num.min(cw * 0.5);
    let num = ty(kit, Weight::Medium, px);
    let init = ty(kit, Weight::Medium, z.cap.min(px * 0.85));
    let (ih, nh) = (line_height(init), line_height(num));
    let r = 2.2;
    let dots = 2.0 * r + 3.0;
    let with_initials = ih + nh <= s.h;
    let initials_h = if with_initials { ih } else { 0.0 };
    let with_dots = initials_h + nh + dots <= s.h;
    let block = initials_h + nh + if with_dots { dots } else { 0.0 };
    let top = if centre { s.y + ((s.h - block) / 2.0).max(0.0) } else { s.y };
    for i in 0..7 {
        let x = s.x + i as f32 * cw;
        let mut y = top;
        if with_initials {
            l.put(Slot::StripInitial(i), Frame::new(x, y, cw, ih), init, Tone::Ink3, Align::Centre);
            y += ih;
        }
        l.put(Slot::StripNum(i), Frame::new(x, y, cw, nh), num, Tone::Ink, Align::Centre);
        y += nh;
        if with_dots {
            l.marks.push(Mark::Dots(i, x + cw / 2.0, y + r + 1.0, r));
        }
        l.marks.push(Mark::Today(i, Frame::new(x + 2.0, top, cw - 4.0, block), (cw.min(block) * 0.28).round()));
    }
}

// ---- what the plan says
/// The facts a minute of the card is made from.
struct View {
    now: u64,
    today: i64,
    month: u32,
    twelve: bool,
    start: WeekStart,
    live: bool,
    /// The day of each cell of the month grid or the week strip.
    cells: Vec<i64>,
    /// The calendars (by index) with events on each cell's day, at most three.
    dots: Vec<Vec<usize>>,
    /// The upcoming events: indices for [`Page::item`], and each one's calendar.
    up: Vec<(usize, usize)>,
    rest_today: usize,
    today_count: usize,
}

fn over(it: &Item, now: u64) -> bool {
    !it.ev.all_day && it.ev.end < now
}

/// The events not over at `now`, in order, from today on: each once (on the day it starts, or today when it is under way).
fn upcoming(p: &Page, now: u64, today: i64, most: usize) -> Vec<usize> {
    let mut out = Vec::new();
    for d in today..today + AHEAD {
        for i in p.on(d) {
            let it = p.item(i);
            if (it.first != d && d != today) || over(it, now) || out.contains(&i) {
                continue;
            }
            out.push(i);
        }
        if out.len() >= most {
            break;
        }
    }
    out.truncate(most);
    out
}

impl View {
    fn of(p: &Page, cells: Cells, rows: usize, now: u64, twelve: bool, start: WeekStart) -> Self {
        let c = clock::civil(now);
        let today = day_of(c.year, c.month, c.day);
        let live = p.live();
        let cells: Vec<i64> = match cells {
            Cells::None => Vec::new(),
            Cells::Month => {
                let first = day_of(c.year, c.month, 1);
                let from = first - i64::from(start.column(weekday(first)));
                (0..42).map(|i| from + i).collect()
            }
            Cells::Strip => (-3..=3).map(|i| today + i).collect(),
        };
        let dots = cells
            .iter()
            .map(|d| {
                let mut seen: Vec<usize> = Vec::new();
                if live {
                    for i in p.on(*d) {
                        let c = p.calendar_of(&p.item(i).ev);
                        if !seen.contains(&c) && seen.len() < 3 {
                            seen.push(c);
                        }
                    }
                }
                seen
            })
            .collect();
        let up = if live { upcoming(p, now, today, rows.max(1)) } else { Vec::new() };
        let up = up.into_iter().map(|i| (i, p.calendar_of(&p.item(i).ev))).collect();
        let (rest_today, today_count) = if live { (p.on(today).into_iter().filter(|i| !over(p.item(*i), now)).count(), p.on(today).len()) } else { (0, 0) };
        Self { now, today, month: c.month, twelve, start, live, cells, dots, up, rest_today, today_count }
    }

    /// The words for a slot, longest first: the line takes the first that fits its box, the last cut with an ellipsis.
    fn say(&self, p: &Page, slot: Slot) -> Vec<String> {
        let one = |s: String| vec![s];
        let event = |i: usize| self.up.get(i).map(|(k, _)| p.item(*k));
        match slot {
            Slot::Title => {
                let (y, m, _) = date_of(self.today);
                one(format!("{} {y}", month_name(m)))
            }
            Slot::Initial(i) => one(self.start.initials()[i].to_owned()),
            Slot::Cell(i) => {
                let (_, m, d) = date_of(self.cells[i]);
                one(if m == self.month { d.to_string() } else { String::new() })
            }
            Slot::Big => one(date_of(self.today).2.to_string()),
            Slot::Weekday => one(day_name(self.today).to_owned()),
            Slot::Summary => {
                let (_, m, _) = date_of(self.today);
                let count = match (self.live, self.today_count) {
                    (false, _) => "No events".to_owned(),
                    (true, 0) => "No events today".to_owned(),
                    (true, 1) => "1 event today".to_owned(),
                    (true, n) => format!("{n} events today"),
                };
                if self.live { vec![format!("{} \u{b7} {count}", month_name(m)), format!("{} \u{b7} {count}", &month_name(m)[..3]), count] } else { one(count) }
            }
            Slot::StripInitial(i) => one(day_name(self.cells[i])[..1].to_owned()),
            Slot::StripNum(i) => one(date_of(self.cells[i]).2.to_string()),
            Slot::Next => match event(0) {
                Some(it) => vec![format!("NEXT \u{b7} {}", self.till(it)), "NEXT".to_owned()],
                None => one("NEXT".to_owned()),
            },
            Slot::NextUp => one("NEXT UP".to_owned()),
            Slot::Day => {
                let (_, m, d) = date_of(self.today);
                one(format!("{} {d} {}", day_name(self.today)[..3].to_uppercase(), month_name(m)[..3].to_uppercase()))
            }
            Slot::Time(i) | Slot::Sub(i) => one(event(i).map(|it| self.when(it)).unwrap_or_default()),
            Slot::Name(i) => match event(i) {
                Some(it) => one(if it.ev.title.is_empty() { "Untitled".to_owned() } else { it.ev.title.clone() }),
                None if i == 0 => one("No events".to_owned()),
                None => one(String::new()),
            },
            Slot::More => match event(0) {
                Some(it) if it.first <= self.today && self.rest_today > 1 => one(format!("+{} more today", self.rest_today - 1)),
                _ => one(String::new()),
            },
        }
    }

    /// "IN 1 H 25 MIN", "NOW", "TODAY", "TOMORROW" or the day, for the agenda's head.
    fn till(&self, it: &Item) -> String {
        let day = |d: i64| {
            let (_, m, n) = date_of(d);
            format!("{} {n} {}", day_name(d)[..3].to_uppercase(), month_name(m)[..3].to_uppercase())
        };
        if it.ev.all_day {
            return if it.first <= self.today { "TODAY".into() } else if it.first == self.today + 1 { "TOMORROW".into() } else { day(it.first) };
        }
        if it.ev.start <= self.now {
            return "NOW".into();
        }
        let mins = (it.ev.start - self.now) / 60_000;
        match mins {
            0 => "IN 1 MIN".into(),
            1..=59 => format!("IN {mins} MIN"),
            60..=1439 if mins % 60 == 0 => format!("IN {} H", mins / 60),
            60..=1439 => format!("IN {} H {} MIN", mins / 60, mins % 60),
            _ if it.first == self.today + 1 => "TOMORROW".into(),
            _ => day(it.first),
        }
    }

    /// An event's time, with its weekday when it is not today's.
    fn when(&self, it: &Item) -> String {
        let t = if it.ev.all_day { "All day".to_owned() } else { hm(it.from, self.twelve) };
        if it.first <= self.today { t } else { format!("{} {t}", &day_name(it.first)[..3]) }
    }
}

/// The next event as one line, for the Add widget grid's picture: "Lunch with Priya \u{b7} 12:30 PM", or why there is none.
pub fn next_line(page: &Page, now: u64, twelve: bool) -> String {
    let view = View::of(page, Cells::None, 1, now, twelve, WeekStart::Monday);
    match view.up.first() {
        Some((i, _)) => {
            let it = page.item(*i);
            format!("{} \u{b7} {}", it.ev.title, view.when(it))
        }
        None => view.say(page, Slot::Name(0)).remove(0),
    }
}

// ---- the card
pub struct CalendarCard {
    pub block: Words,
    art: ImageLayer,
    lay: Lay,
    twelve: bool,
    start: WeekStart,
    w: u32,
    h: u32,
    last: Option<(u32, u64)>,
}

impl CalendarCard {
    pub(super) fn new(kit: &mut Kit, w: f32, h: f32, z: i32, theme: &Value, entry: &Value) -> std::io::Result<Self> {
        let design = Design::of(entry.pointer("/settings/design").and_then(Value::as_str));
        Self::build(kit, w, h, z, theme, design, None)
    }

    /// `design` as a picture of the card it would be on, for choosing from: a card of `like` px (its content) drawn small in `w` by `h`, which have its
    /// proportions, with the plan that card has.
    pub(super) fn preview(kit: &mut Kit, w: f32, h: f32, z: i32, theme: &Value, design: Design, like: (f32, f32)) -> std::io::Result<Self> {
        Self::build(kit, w, h, z, theme, design, Some(like))
    }

    fn build(kit: &mut Kit, w: f32, h: f32, z: i32, theme: &Value, design: Design, like: Option<(f32, f32)>) -> std::io::Result<Self> {
        let twelve = theme.pointer("/clock/twelveHour").and_then(Value::as_bool) != Some(false);
        let start = WeekStart::of(theme.pointer("/clock/weekStart").and_then(Value::as_str));
        let (cw, ch) = like.unwrap_or((w, h));
        let mut lay = lay(kit, design, cw, ch);
        if like.is_some() {
            lay.scale(w / cw);
        }
        let mut lines = Vec::with_capacity(lay.lines.len());
        let mut types = Vec::new();
        for l in &lay.lines {
            types.push(l.ty);
            lines.push((l.frame, style(l.ty, tone(kit, l.tone), l.align), String::new()));
        }
        super::widgets::warm(kit, types);
        let block = Words::new(kit, Frame::new(0.0, 0.0, w, h), z + 2, lines)?;
        let art = art(kit, Frame::new(0.0, 0.0, w, h), z + 1)?;
        Ok(Self { block, art, lay, twelve, start, w: w.round().max(1.0) as u32, h: h.round().max(1.0) as u32, last: None })
    }

    pub(super) fn show(&mut self, at: Props) {
        self.block.set_props(at);
        self.art.set(at);
    }

    /// The design the plan is of: the one chosen, or the agenda where the month grid had no room.
    pub fn design(&self) -> Design {
        self.lay.design
    }

    /// The card at `now` ms with the page's events; drawn again only when the minute or the events changed.
    pub fn tick(&mut self, kit: &mut Kit, page: &Page, now: u64) {
        let key = (page.rev, now / 60_000);
        if self.last == Some(key) {
            return;
        }
        self.last = Some(key);
        let view = View::of(page, self.lay.cells, self.lay.rows, now, self.twelve, self.start);
        let mut changes: Vec<(usize, String, Rgba)> = Vec::with_capacity(self.lay.lines.len());
        for (i, l) in self.lay.lines.iter().enumerate() {
            let candidates = view.say(page, l.slot);
            let fits = candidates.iter().find(|c| kit.ui.fonts.measure(c, l.ty).width <= l.frame.w);
            let text = match fits {
                Some(c) => c.clone(),
                None => ellipsise(&mut kit.ui.fonts, candidates.last().map_or("", String::as_str), l.ty, l.frame.w),
            };
            changes.push((i, text, tone(kit, l.tone)));
        }
        let refs: Vec<(usize, &str, Rgba)> = changes.iter().map(|(i, s, c)| (*i, s.as_str(), *c)).collect();
        self.block.set_many(kit, &refs);
        self.paint(kit, &view);
    }

    fn paint(&mut self, kit: &Kit, view: &View) {
        let ink = kit.ui.look.ink();
        let plate = Rgba(ink.0, ink.1, ink.2, ((u16::from(ink.3) * u16::from(PLATE)) / 255) as u8);
        self.art.clear();
        let mut canvas = Canvas { px: self.art.pixels_mut(), w: self.w, h: self.h };
        for m in &self.lay.marks {
            match *m {
                Mark::Today(i, f, r) => {
                    if view.cells.get(i) == Some(&view.today) {
                        canvas.rounded(f, r, plate);
                    }
                }
                Mark::Dots(i, x, y, r) => {
                    let Some(set) = view.dots.get(i) else { continue };
                    let pitch = 2.0 * r + 2.5;
                    let left = x - (set.len().saturating_sub(1)) as f32 * pitch / 2.0;
                    for (k, c) in set.iter().enumerate() {
                        canvas.disc(left + k as f32 * pitch, y, r, calendar_colour(kit, *c));
                    }
                }
                Mark::Dot(i, x, y, r) => {
                    if let Some((_, c)) = view.up.get(i) {
                        canvas.disc(x, y, r, calendar_colour(kit, *c));
                    }
                }
            }
        }
        self.art.damage(None);
    }
}

fn tone(kit: &Kit, t: Tone) -> Rgba {
    match t {
        Tone::Ink => kit.ui.look.ink(),
        Tone::Ink2 => kit.ui.look.ink2(),
        Tone::Ink3 => kit.ui.look.ink3(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const NOW: u64 = 1_796_644_800_000;

    fn page(now: u64) -> Page {
        let today = {
            let c = clock::civil(now);
            day_of(c.year, c.month, c.day)
        };
        let utc_day = today as u64 * crate::schedule::DAY_MS;
        let mut p = Page::default();
        p.set_topic(&json!({
            "on": true, "connected": true, "at": now,
            "calendars": [{"id": "a", "name": "Family", "available": true}, {"id": "b", "name": "Work", "available": true}],
            "events": [
                {"id": "1", "calendar": "a", "title": "Trash day", "start": utc_day, "end": utc_day + crate::schedule::DAY_MS, "allDay": true},
                {"id": "2", "calendar": "b", "title": "Standup, already over", "start": now - 3_600_000, "end": now - 1_800_000, "allDay": false},
                {"id": "3", "calendar": "b", "title": "Sprint review", "start": now + 85 * 60_000, "end": now + 145 * 60_000, "allDay": false},
                {"id": "4", "calendar": "a", "title": "Dentist", "start": now + 90 * 60_000, "end": now + 120 * 60_000, "allDay": false},
            ],
        }));
        p
    }

    #[test]
    fn the_next_events_skip_what_is_over_and_the_head_says_how_long_to_wait() {
        let p = page(NOW);
        let view = View::of(&p, Cells::None, 5, NOW, true, WeekStart::Monday);
        let titles: Vec<&str> = view.up.iter().map(|(i, _)| p.item(*i).ev.title.as_str()).collect();
        assert_eq!(titles, ["Trash day", "Sprint review", "Dentist"], "the all-day event first, the one that ended left out");
        assert_eq!(view.say(&p, Slot::Next)[0], "NEXT \u{b7} TODAY");
        let sprint = p.item(view.up[1].0);
        assert_eq!(view.till(sprint), "IN 1 H 25 MIN");
        assert_eq!(view.when(p.item(view.up[0].0)), "All day");
        assert_eq!(view.rest_today, 3, "three of today's four events are not over");
        let quiet = View::of(&Page::default(), Cells::None, 3, NOW, true, WeekStart::Monday);
        assert_eq!(quiet.say(&Page::default(), Slot::Name(0)), ["No events"], "no link, no events");
    }

    #[test]
    fn a_days_dots_are_its_calendars_once_each_and_the_month_marks_only_its_own_days() {
        let p = page(NOW);
        let view = View::of(&p, Cells::Month, 0, NOW, true, WeekStart::Sunday);
        let today = view.cells.iter().position(|d| *d == view.today).expect("today is in the grid");
        assert_eq!(view.dots[today], [0, 1], "family and work, in the owner's order");
        assert_eq!(view.say(&p, Slot::Cell(today)), [date_of(view.today).2.to_string()]);
        let outside = view.cells.iter().position(|d| date_of(*d).1 != view.month).expect("the grid has days of the next or last month");
        assert_eq!(view.say(&p, Slot::Cell(outside)), [String::new()]);
        assert_eq!(next_line(&p, NOW, true), "Trash day \u{b7} All day");
    }

    #[test]
    fn the_design_is_the_cards_own_setting_and_the_month_gives_way_where_it_has_no_room() {
        assert_eq!(Design::of(Some("agenda")), Design::Agenda);
        assert_eq!(Design::of(Some("nope")), Design::Month);
        let (h, mut kit) = crate::kit::testkit::kit_in(ui::lucent::palette::Mode::Dark, 1.0);
        assert!(lay(&mut kit, Design::Month, 520.0, 152.0).rows >= 1, "the large month lists the next events beside it");
        assert_eq!(lay(&mut kit, Design::Month, 369.0, 152.0).design, Design::Month);
        assert_eq!(lay(&mut kit, Design::Month, 218.0, 95.0).design, Design::Agenda, "six weeks do not fit 95 px at a readable size");
        std::mem::forget(h);
    }

    #[test]
    fn no_line_runs_past_its_box_in_any_design_at_any_size_and_text_size_with_events_or_without() {
        for (w, h, scale) in [(218.0, 95.0, 2.0), (218.0, 95.0, 1.0), (369.0, 152.0, 1.0), (369.0, 152.0, 2.0), (520.0, 152.0, 1.0), (1126.0, 376.0, 1.0)] {
            for design in Design::ALL {
                for live in [true, false] {
                    // a kit of its own: a card has the atlas to itself, and a run needs room in it
                    let (hh, mut kit) = crate::kit::testkit::kit_in(ui::lucent::palette::Mode::Dark, scale);
                    let mut c = CalendarCard::new(&mut kit, w, h, 1, &json!({}), &json!({"settings": {"design": design.id()}})).unwrap();
                    for l in &c.lay.lines {
                        let f = l.frame;
                        assert!(f.x >= -0.5 && f.y >= -0.5 && f.right() <= w + 0.5 && f.bottom() <= h + 0.5, "{design:?} {w}x{h} at {scale}x: {:?} in {f:?}", l.slot);
                    }
                    c.tick(&mut kit, &if live { page(NOW) } else { Page::default() }, NOW);
                    assert_eq!(c.block.cut(&mut kit), Vec::<String>::new(), "{design:?} {w}x{h} at {scale}x text, live {live}");
                    assert!(c.block.is_glyph_run(), "{design:?} {w}x{h} at {scale}x text: the words stay one glyph run");
                    std::mem::forget(hh);
                }
            }
        }
    }

    #[test]
    fn the_picture_of_a_design_is_the_card_drawn_small_with_the_card_s_own_plan() {
        for (cw, ch) in [(536.0, 149.0), (218.0, 95.0), (300.0, 300.0)] {
            for design in Design::ALL {
                let (h, mut kit) = crate::kit::testkit::kit_in(ui::lucent::palette::Mode::Dark, 1.0);
                let theme = json!({});
                let card = CalendarCard::new(&mut kit, cw, ch, 1, &theme, &json!({"settings": {"design": design.id()}})).unwrap();
                let picture = CalendarCard::preview(&mut kit, 150.0, 150.0 * ch / cw, 10, &theme, design, (cw, ch)).unwrap();
                let slots = |c: &CalendarCard| c.lay.lines.iter().map(|l| l.slot).collect::<Vec<_>>();
                assert_eq!(slots(&picture), slots(&card), "{design:?} on a {cw}x{ch} card");
                assert!(picture.lay.lines.iter().all(|l| l.frame.right() <= 150.5 && l.frame.bottom() <= 150.0 * ch / cw + 0.5), "{design:?}: the picture stays in its box");
                std::mem::forget(h);
            }
        }
    }
}
