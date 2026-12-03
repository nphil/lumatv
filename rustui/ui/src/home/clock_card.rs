//! The clock card: eight faces, each drawn for any size the card is given (`docs`: `round2/SPEC-clock.md`, mock-up `mock/clock/`). A face has
//! three plans, drawn at the mock-up's small, medium and large card (218 by 95, 369 by 152 and 520 by 152 px of content), and a card takes the
//! richest plan it holds at 85 % of its size or more, scaled to fill it. Where the text is scaled up a part too small to read across a room
//! (under 14 px as the owner set the text) is left out and the time stays.
//!
//! One layer of words, a layer behind them for the plates, ticks and glyphs, and a layer in front for the hands: three layers however many
//! numerals, digits or places the face has. Nothing in a face is brighter than the ink the clock has always been drawn in, no line is thinner than
//! 3 px, and the picture is a plate at a few percent of the ink (the glass a focus raises is quiet in the same way).

use super::clock::{self, Civil, Pix, WeekStart};
use super::widgets::{Words, art, warm};
use super::zones::{self, Zone};
use crate::kit::Kit;
use compositor_protocol::{Props, Rgba};
use lumatv_tokens::TypeRole;
use serde_json::Value;
use ui::components::{Align, Style};
use ui::geometry::Frame;
use ui::scene::ImageLayer;
use ui::text::Weight;

const HIDDEN: Props = Props { opacity: 0.0, visible: false, ..Props::at(0.0, 0.0) };
/// The content boxes of the mock-up's three cards (282 by 151, 433 by 208 and 584 by 208 px, less the card's padding of 32 and 28 px) that its plans are drawn in.
const DESIGN: [(f32, f32); 3] = [(218.0, 95.0), (369.0, 152.0), (520.0, 152.0)];
/// A plan is taken while the card holds it at this much of its drawn size.
const HOLDS: f32 = 0.85;
/// The least a plan is scaled up to, to fill a big card: no face grows past this and fills the card with one number.
const MOST: f32 = 2.2;
/// The smallest text the owner reads across a room, in the px of his text size; a part drawn smaller is left out.
const FLOOR: f32 = 14.0;
/// The least px of a month's numbers, which stand small beside the time.
const MONTH_FLOOR: f32 = 12.0;
/// The least px of text in a picture of a card: it is looked at, and the card's own floor is the card's.
const PREVIEW_LEAST_PX: f32 = 5.0;
/// Digits stand this tall in their em, and a line's lowest strokes hang this far under its baseline.
const CAP: f32 = 0.72;
const DESC: f32 = 0.22;
/// The smallest time, in the px of the owner's text size, a face shrinks to to keep its date.
const LEAST_TIME: f32 = 20.0;

/// The eight faces; each profile keeps its own in `clock.style`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    Big,
    Split,
    Minimal,
    Numerals,
    World,
    Words,
    Flip,
    Month,
}

impl Face {
    pub const ALL: [Face; 8] = [Face::Big, Face::Split, Face::Minimal, Face::Numerals, Face::World, Face::Words, Face::Flip, Face::Month];

    /// What `clock.style` holds; `digital` and `analog` are the two faces the clock had before the others, so a profile that kept either still has it.
    pub fn id(self) -> &'static str {
        match self {
            Face::Big => "digital",
            Face::Split => "split",
            Face::Minimal => "minimal",
            Face::Numerals => "analog",
            Face::World => "world",
            Face::Words => "words",
            Face::Flip => "flip",
            Face::Month => "month",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Face::Big => "Big digital",
            Face::Split => "Split with date",
            Face::Minimal => "Minimal analogue",
            Face::Numerals => "Analogue with numerals",
            Face::World => "World clocks",
            Face::Words => "Word clock",
            Face::Flip => "Flip",
            Face::Month => "Clock and calendar",
        }
    }

    /// The name under the face's picture in the editor's menu, which is a few letters wide.
    pub fn short(self) -> &'static str {
        match self {
            Face::Big => "Digital",
            Face::Split => "Split",
            Face::Minimal => "Minimal",
            Face::Numerals => "Numerals",
            Face::World => "World",
            Face::Words => "Words",
            Face::Flip => "Flip",
            Face::Month => "Calendar",
        }
    }

    /// The face a `clock.style` names; the clock's first face for anything else.
    pub fn of(style: Option<&str>) -> Self {
        Self::ALL.into_iter().find(|f| Some(f.id()) == style).unwrap_or(Face::Big)
    }

    /// The face of a card: the one its own settings name, else (the old card drew a month wherever it had the room for one) the month where `w` by
    /// `h` px of content at `text_scale` would have held it, else the profile's.
    pub fn of_card(entry: Option<&str>, profile: Option<&str>, w: f32, h: f32, text_scale: f32) -> Self {
        let k = text_scale.max(1.0);
        let (w, h) = (w / k, h / k);
        let roomy = if w >= 560.0 { h >= 150.0 } else { h >= 300.0 };
        match entry {
            Some(_) => Self::of(entry),
            None if roomy => Face::Month,
            None => Self::of(profile),
        }
    }

    /// Whether the face has a dial the second hand can sweep.
    pub fn has_dial(self) -> bool {
        matches!(self, Face::Minimal | Face::Numerals)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    Small,
    Medium,
    Large,
}

/// The plan a card of `w` by `h` (in the px of its text size: the card's px over the text scale) takes, and how many px it draws for each of the plan's.
fn pick(w: f32, h: f32) -> (Size, f32) {
    let fit = |s: Size| {
        let (dw, dh) = DESIGN[s as usize];
        (w / dw).min(h / dh)
    };
    let size = [Size::Large, Size::Medium].into_iter().find(|s| fit(*s) >= HOLDS).unwrap_or(Size::Small);
    (size, fit(size).min(MOST))
}

// ---- what a face is made of
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tone {
    Ink,
    Ink2,
    Ink3,
}

/// What a line of words says; it is looked up each minute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    Greeting,
    Time,
    AmPm,
    /// The AM or PM that follows the time: one of two, by whether the hour is two digits wide, so it stands against the time as it is.
    AmPmAfter(bool),
    Weekday,
    /// `Wed`.
    WeekdayShort,
    /// `WED`.
    WeekdayCaps,
    /// `Wed Dec 2`, `Wednesday, December 2`, `December 2`, `Dec 2`.
    DateShort,
    DateLong,
    MonthDay,
    MonthDayShort,
    Month,
    DayNumber,
    Strip(usize),
    /// A day of the month grid, row by row, and the initial of a column.
    Cell(usize),
    Initial(usize),
    /// `September 2026`.
    MonthYear,
    Alarm,
    WordsHead,
    WordsHour,
    Numeral(u8),
    PlaceName(usize),
    PlaceTime(usize),
    PlaceAmPm(usize),
    PlaceDay(usize),
    Flip(usize),
}

#[derive(Clone, Copy, Debug)]
struct Text {
    slot: Slot,
    x: f32,
    /// The baseline, in design px from the top of the box.
    base: f32,
    w: f32,
    px: f32,
    weight: Weight,
    tone: Tone,
    align: Align,
}

#[derive(Clone, Copy, Debug)]
enum Art {
    /// A rounded plate, `(x, y, w, h)`, its radius, in the ink at this alpha (of 255).
    Plate((f32, f32, f32, f32), f32, u8),
    Disc((f32, f32), f32, u8),
    /// The sixty minute dots and, when `quarters`, the four hours' bigger ones; in the third ink.
    Ticks((f32, f32), f32),
    Quarters((f32, f32), f32),
    /// Today's plate in the month grid: the grid's left and top, a column's width, a row's height.
    TodayCell((f32, f32), f32, f32),
    /// Today's plate in the week strip: the strip's left and top, its cell, its height.
    Today((f32, f32), f32, f32),
    Bell((f32, f32), f32),
    /// The sun or the moon of a place, by its hour.
    DayNight((f32, f32), f32, usize),
    /// The hands: on the card's own time or a place's.
    Hands((f32, f32), f32, bool, Option<usize>),
    /// The two dots of a colon.
    Colon((f32, f32), f32),
    /// A flip card: two halves with the gap between, the card's box.
    Flip((f32, f32, f32, f32), f32),
}

struct Lay {
    texts: Vec<Text>,
    art: Vec<Art>,
}

struct Env {
    /// Design px to px, over the text scale: how large the owner's text is on this plan.
    s: f32,
    twelve: bool,
    /// The widths of `00:00` and `0:00` in the card's type, in em.
    wide: f32,
    narrow: f32,
    /// How far a line's box reaches under its baseline and over its capitals, in em: two lines stacked keep this clear of each other.
    under: f32,
    over: f32,
    /// The widest weekday (semibold) and the widest month with its day (medium), in em: what a column of the date has to hold.
    weekday: f32,
    monthday: f32,
    /// How many places the World clocks face has, the card's own included.
    places: usize,
}

impl Env {
    /// The least between the baseline of the line `above` and the capitals of the line `below`, so that their boxes do not meet.
    fn clear(&self, above: f32, below: f32) -> f32 {
        // a pixel more: the boxes sit on whole pixels
        self.under * above + self.over * below + 1.0
    }

    fn show(&self, px: f32) -> bool {
        px * self.s >= FLOOR
    }

    /// A date line's px: its plan's, or the floor where the plan's would be smaller than anyone reads. The time gives way for it, not the date.
    fn up(&self, px: f32) -> f32 {
        px.max(FLOOR / self.s)
    }

    /// The largest time of at most `px` that leaves `rest` of a box `h` high to the lines stacked with it, or `None` where it would be under the
    /// smallest time a card is worth having: the date goes then, and only then.
    fn time_in(&self, px: f32, h: f32, rest: f32) -> Option<f32> {
        let fit = px.min((h - rest) / CAP);
        (fit * self.s >= LEAST_TIME).then_some(fit)
    }
}

struct Builder {
    lay: Lay,
}

impl Builder {
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, slot: Slot, x: f32, base: f32, w: f32, px: f32, weight: Weight, tone: Tone, align: Align) {
        self.lay.texts.push(Text { slot, x, base, w, px, weight, tone, align });
    }

    fn time(&mut self, env: &Env, x: f32, base: f32, px: f32, ampm_px: f32) -> f32 {
        let w = px * env.wide;
        self.text(Slot::Time, x, base, w, px, Weight::SemiBold, Tone::Ink, Align::Left);
        if env.twelve {
            for wide in [true, false] {
                let at = x + px * if wide { env.wide } else { env.narrow } + px * 0.1;
                self.text(Slot::AmPmAfter(wide), at, base, ampm_px * 2.2, ampm_px, Weight::SemiBold, Tone::Ink2, Align::Left);
            }
            return w + px * 0.1 + ampm_px * 1.9;
        }
        w
    }
}

fn cap(px: f32) -> f32 {
    px * CAP
}

/// A face's plan of `size` for a box of `w` by `h` design px (at least the drawn size): everything laid out from the left, from the right for what is
/// anchored there, and centred on the height.
fn lay(face: Face, size: Size, w: f32, h: f32, env: &Env) -> Lay {
    let mut b = Builder { lay: Lay { texts: Vec::new(), art: Vec::new() } };
    match face {
        Face::Big => big(&mut b, size, w, h, env),
        Face::Split => split(&mut b, size, w, h, env),
        Face::Minimal => dial_face(&mut b, size, w, h, env, false),
        Face::Numerals => dial_face(&mut b, size, w, h, env, true),
        Face::World => world(&mut b, size, w, h, env),
        Face::Words => words(&mut b, size, w, h, env),
        Face::Flip => flip(&mut b, size, w, h, env),
        Face::Month => month(&mut b, size, w, h, env),
    }
    b.lay
}

/// The time large and the date under it; at the large plan the date is a column beside it, with the next alarm.
fn big(b: &mut Builder, size: Size, w: f32, h: f32, env: &Env) {
    let (px, ampm, date_px, gap): (f32, f32, f32, f32) = match size {
        Size::Small => (64.0, 20.0, 22.0, 16.0),
        Size::Medium => (100.0, 30.0, 27.0, 14.0),
        Size::Large => (118.0, 30.0, 0.0, 0.0),
    };
    let large_rows = |env: &Env| [(30.0, Weight::SemiBold, Tone::Ink, Slot::Weekday), (24.0, Weight::Medium, Tone::Ink2, Slot::MonthDay)].into_iter().filter(|r| env.show(r.0)).collect::<Vec<_>>();
    if size == Size::Large {
        // the column holds the widest date at its size, and the time takes what is left of the width
        let col = (30.0 * env.weekday).max(24.0 * env.monthday).max(190.0);
        let ampm_w = if env.twelve { ampm * 1.9 } else { 0.0 };
        let px = px.min((w - 28.0 - col - ampm_w) / (env.wide + if env.twelve { 0.1 } else { 0.0 }));
        let time_w = px * env.wide + if env.twelve { px * 0.1 + ampm * 1.9 } else { 0.0 };
        let col_x = (time_w + 28.0).max(w - col);
        let top = (h - cap(px)) / 2.0;
        b.time(env, 0.0, top + cap(px), px, ampm);
        let shown = large_rows(env);
        let alarm = env.show(23.0);
        let height = shown.iter().map(|r| cap(r.0)).sum::<f32>() + 12.0 * shown.len().saturating_sub(1) as f32 + if alarm { 14.0 + cap(23.0) } else { 0.0 };
        let mut y = (h - height) / 2.0;
        for (i, (px, weight, tone, slot)) in shown.iter().copied().enumerate() {
            y += cap(px);
            b.text(slot, col_x, y, w - col_x, px, weight, tone, Align::Left);
            y += if i + 1 < shown.len() || alarm { 12.0 } else { 0.0 };
        }
        if alarm {
            let base = y + 2.0 + cap(23.0);
            b.lay.art.push(Art::Bell((col_x + 11.0, base - cap(23.0) / 2.0), 11.0));
            b.text(Slot::Alarm, col_x + 32.0, base, w - col_x - 32.0, 22.0, Weight::Medium, Tone::Ink2, Align::Left);
        }
        return;
    }
    let date_px = env.up(date_px);
    let drawn = px;
    let (px, gap, date) = {
        let roomy = gap.max(env.clear(px, date_px));
        if cap(px) + roomy + cap(date_px) + DESC * date_px <= h {
            (px, roomy, true)
        } else {
            match env.time_in(px, h, env.clear(px, date_px) + cap(date_px) + DESC * date_px) {
                Some(fit) => (fit, env.clear(fit, date_px), true),
                None => (px, gap, false),
            }
        }
    };
    let ampm = ampm * px / drawn;
    let height = cap(px) + if date { gap + cap(date_px) + DESC * date_px } else { 0.0 };
    let top = (h - height) / 2.0;
    b.time(env, 0.0, top + cap(px), px, ampm);
    if date {
        let slot = if size == Size::Small { Slot::DateShort } else { Slot::DateLong };
        b.text(slot, 0.0, top + cap(px) + gap + cap(date_px), w, date_px, Weight::Medium, Tone::Ink2, Align::Left);
    }
}

/// The time at the left and today's date as a tile at the right; the tile grows with the card and the large plan adds the week under the time.
fn split(b: &mut Builder, size: Size, w: f32, h: f32, env: &Env) {
    let (px, ampm, tile, caps_px, day_px, month_px) = match size {
        Size::Small => (42.0, 15.0, (64.0, 78.0), 14.0, 34.0, 0.0),
        Size::Medium => (66.0, 22.0, (124.0, 136.0), 17.0, 66.0, 17.0),
        Size::Large => (78.0, 24.0, (150.0, 148.0), 18.0, 74.0, 20.0),
    };
    let tx = w - tile.0;
    let ty = (h - tile.1) / 2.0;
    b.lay.art.push(Art::Plate((tx, ty, tile.0, tile.1), tile.0.min(tile.1) * 0.16, 31));
    let month = month_px > 0.0 && env.show(month_px);
    let caps_on = env.show(caps_px);
    let inner = cap(day_px) + if caps_on { cap(caps_px) + 6.0 } else { 0.0 } + if month { cap(month_px) + 6.0 } else { 0.0 };
    let mut y = ty + (tile.1 - inner) / 2.0;
    if caps_on {
        y += cap(caps_px);
        b.text(Slot::WeekdayCaps, tx, y, tile.0, caps_px, Weight::SemiBold, Tone::Ink2, Align::Centre);
        y += 6.0;
    }
    y += cap(day_px);
    b.text(Slot::DayNumber, tx, y, tile.0, day_px, Weight::SemiBold, Tone::Ink, Align::Centre);
    if month {
        y += 6.0 + cap(month_px);
        b.text(Slot::Month, tx, y, tile.0, month_px, Weight::SemiBold, Tone::Ink2, Align::Centre);
    }
    let strip = size == Size::Large && env.show(22.0);
    let height = cap(px) + if strip { 12.0 + 32.0 } else { 0.0 };
    let top = (h - height) / 2.0;
    b.time(env, 0.0, top + cap(px), px, ampm);
    if strip {
        let cell = 34.0;
        let y = top + cap(px) + 12.0;
        b.lay.art.push(Art::Today((0.0, y), cell, 32.0));
        for i in 0..7 {
            b.text(Slot::Strip(i), i as f32 * cell, y + 16.0 + cap(22.0) / 2.0, cell, 22.0, Weight::Medium, Tone::Ink2, Align::Centre);
        }
    }
}

/// A dial at the left and the words of the day at its right, with the digital time on the numerals dial where the card is small.
fn dial_face(b: &mut Builder, size: Size, w: f32, h: f32, env: &Env, numerals: bool) {
    let (d, gap) = match size {
        Size::Small => (95.0, 18.0),
        Size::Medium => (152.0, 28.0),
        Size::Large => (152.0, 34.0),
    };
    let r = d / 2.0;
    let c = (r, h / 2.0);
    let k = r / 50.0;
    if numerals {
        b.lay.art.push(Art::Disc(c, r, 26));
        if size != Size::Small {
            b.lay.art.push(Art::Ticks(c, r));
        }
        let (all, npx, nr) = if size == Size::Small { (false, 14.0 * k, 33.0 * k) } else { (true, 11.5 * k, 34.0 * k) };
        let window = size != Size::Small;
        for n in 1..=12u8 {
            if (!all && n % 3 != 0) || (window && n == 3) {
                continue;
            }
            let a = f32::from(n % 12) * std::f32::consts::PI / 6.0;
            let (x, y) = (c.0 + nr * a.sin(), c.1 - nr * a.cos());
            b.text(Slot::Numeral(n), x - npx, y + cap(npx) / 2.0, 2.0 * npx, npx, Weight::SemiBold, Tone::Ink, Align::Centre);
        }
        if window {
            b.lay.art.push(Art::Plate((c.0 + 24.0 * k, c.1 - 6.0 * k, 17.0 * k, 12.0 * k), 3.5 * k, 46));
            b.text(Slot::DayNumber, c.0 + 24.0 * k, c.1 + cap(8.5 * k) / 2.0, 17.0 * k, 8.5 * k, Weight::SemiBold, Tone::Ink, Align::Centre);
        }
    } else {
        b.lay.art.push(Art::Quarters(c, r));
    }
    b.lay.art.push(Art::Hands(c, r, numerals, None));
    let x = d + gap;
    let wide = w - x;
    // each side's lines: (slot, px, weight, tone)
    let greet = numerals && size != Size::Small && env.show(20.0);
    let mut rows: Vec<(Slot, f32, Weight, Tone)> = Vec::new();
    match (numerals, size) {
        (true, Size::Small) => rows.extend([(Slot::Time, 26.0, Weight::SemiBold, Tone::Ink), (Slot::DateShort, 20.0, Weight::Medium, Tone::Ink2)]),
        (true, Size::Medium) => rows.extend([(Slot::Time, 32.0, Weight::SemiBold, Tone::Ink), (Slot::DateShort, 22.0, Weight::Medium, Tone::Ink2)]),
        (true, Size::Large) => rows.extend([(Slot::Weekday, 34.0, Weight::SemiBold, Tone::Ink), (Slot::MonthDay, 24.0, Weight::Medium, Tone::Ink2)]),
        (false, Size::Small) => rows.extend([(Slot::WeekdayShort, 30.0, Weight::SemiBold, Tone::Ink), (Slot::MonthDayShort, 22.0, Weight::Medium, Tone::Ink2)]),
        (false, Size::Medium) => rows.extend([(Slot::Weekday, 34.0, Weight::SemiBold, Tone::Ink), (Slot::MonthDay, 24.0, Weight::Medium, Tone::Ink2)]),
        (false, Size::Large) => rows.extend([(Slot::Weekday, 38.0, Weight::SemiBold, Tone::Ink), (Slot::MonthDay, 26.0, Weight::Medium, Tone::Ink2)]),
    }
    // the date keeps the floor's size and gives up its second line, then itself, before the time does
    for r in rows.iter_mut().filter(|r| r.0 != Slot::Time) {
        r.1 = env.up(r.1);
    }
    let between = |a: f32, b: f32| 8.0f32.max(env.clear(a, b));
    let stack = |rows: &[(Slot, f32, Weight, Tone)]| rows.iter().map(|r| cap(r.1)).sum::<f32>() + rows.windows(2).map(|p| between(p[0].1, p[1].1)).sum::<f32>();
    if stack(&rows) > h && rows.iter().filter(|r| r.0 != Slot::Time).count() == 2 {
        let one = (Slot::DateShort, env.up(22.0), Weight::Medium, Tone::Ink2);
        rows.retain(|r| r.0 == Slot::Time);
        rows.push(one);
    }
    if stack(&rows) > h {
        rows.retain(|r| r.0 == Slot::Time);
    }
    let alarm = size == Size::Large && env.show(22.0);
    let greet_px = 20.0;
    let first = rows.first().map_or(0.0, |r| r.1);
    let height = stack(&rows) + if greet { cap(greet_px) + between(greet_px, first) } else { 0.0 } + if alarm { 14.0 + cap(22.0) } else { 0.0 };
    let mut y = (h - height) / 2.0;
    if greet {
        y += cap(greet_px);
        b.text(Slot::Greeting, x, y, wide, greet_px, Weight::Medium, Tone::Ink2, Align::Left);
        y += between(greet_px, first);
    }
    for (i, (slot, px, weight, tone)) in rows.iter().copied().enumerate() {
        y += cap(px);
        if slot == Slot::Time {
            b.time(env, x, y, px, px * 0.62);
        } else {
            b.text(slot, x, y, wide, px, weight, tone, Align::Left);
        }
        if let Some(next) = rows.get(i + 1) {
            y += between(px, next.1);
        }
    }
    if alarm {
        let base = y + 14.0 + cap(22.0);
        b.lay.art.push(Art::Bell((x + 11.0, base - cap(22.0) / 2.0), 11.0));
        b.text(Slot::Alarm, x + 32.0, base, wide - 32.0, 22.0, Weight::Medium, Tone::Ink2, Align::Left);
    }
}

/// Home and the places the profile keeps: rows of name and time at the small and medium plans, a dial for each at the large one.
fn world(b: &mut Builder, size: Size, w: f32, h: f32, env: &Env) {
    let n = env.places;
    match size {
        Size::Small | Size::Medium => {
            let (rows, pitch, name_px, time_px, ampm_px) = if size == Size::Small { (n.min(2), 44.0, 21.0, 32.0, 14.0) } else { (n.min(3), 48.0, 22.0, 36.0, 15.0) };
            let top = (h - pitch * rows as f32) / 2.0;
            let glyph = size == Size::Medium;
            for i in 0..rows {
                let mid = top + pitch * (i as f32 + 0.5);
                let tw = time_px * env.wide;
                let ampm_w = if env.twelve { ampm_px * 2.0 + 4.0 } else { 0.0 };
                let left = if glyph { 34.0 } else { 0.0 };
                if glyph {
                    b.lay.art.push(Art::DayNight((11.0, mid), 11.0, i));
                }
                if glyph && env.show(15.0) {
                    b.text(Slot::PlaceName(i), left, mid - 1.0, w - tw - ampm_w - left - 8.0, name_px, Weight::SemiBold, Tone::Ink, Align::Left);
                    b.text(Slot::PlaceDay(i), left, mid + 17.0, 120.0, 15.0, Weight::Medium, Tone::Ink3, Align::Left);
                } else {
                    b.text(Slot::PlaceName(i), left, mid + cap(name_px) / 2.0, w - tw - ampm_w - left - 8.0, name_px, if glyph { Weight::SemiBold } else { Weight::Medium }, if glyph { Tone::Ink } else { Tone::Ink2 }, Align::Left);
                }
                b.text(Slot::PlaceTime(i), w - ampm_w - tw, mid + cap(time_px) / 2.0, tw, time_px, Weight::SemiBold, Tone::Ink, Align::Right);
                if env.twelve {
                    b.text(Slot::PlaceAmPm(i), w - ampm_w + 3.0, mid + cap(time_px) / 2.0, ampm_w - 3.0, ampm_px, Weight::SemiBold, Tone::Ink2, Align::Left);
                }
            }
        }
        Size::Large => {
            let cols = n.min(4);
            let cell = w / cols as f32;
            let (dial, name_px, time_px, ampm_px) = (70.0, 19.0, 24.0, 12.0);
            let height = dial + 6.0 + cap(name_px) + 6.0 + cap(time_px);
            let top = (h - height) / 2.0;
            for i in 0..cols {
                let cx = cell * (i as f32 + 0.5);
                let c = (cx, top + dial / 2.0);
                b.lay.art.push(Art::Disc(c, dial / 2.0, 26));
                b.lay.art.push(Art::Hands(c, dial / 2.0, true, Some(i)));
                let name_base = top + dial + 6.0 + cap(name_px);
                b.text(Slot::PlaceName(i), cx - cell / 2.0, name_base, cell, name_px, Weight::SemiBold, Tone::Ink2, Align::Centre);
                let base = name_base + 6.0 + cap(time_px);
                let ampm_w = if env.twelve { ampm_px * 2.0 } else { 0.0 };
                let tw = time_px * env.wide;
                b.text(Slot::PlaceTime(i), cx - (tw + ampm_w) / 2.0, base, tw, time_px, Weight::SemiBold, Tone::Ink, Align::Right);
                if env.twelve {
                    b.text(Slot::PlaceAmPm(i), cx - (tw + ampm_w) / 2.0 + tw + 3.0, base, ampm_w, ampm_px, Weight::SemiBold, Tone::Ink2, Align::Left);
                }
            }
        }
    }
}

/// The time in words, the largest the card holds: the quarter or the minutes first and the hour under it.
fn words(b: &mut Builder, size: Size, w: f32, h: f32, env: &Env) {
    let (px, head_k): (f32, f32) = match size {
        Size::Small => (28.0, 0.66),
        Size::Medium => (48.0, 0.66),
        Size::Large => (64.0, 0.62),
    };
    let date_px = env.up(if size == Size::Small { 20.0 } else { 23.0 });
    // the words' two lines take what the date under them leaves; the date goes only where they would be unreadable
    let fit = px.min((h - 6.0 - 8.0 - cap(date_px)) / (CAP * head_k + CAP + DESC));
    let date = size != Size::Large && fit * env.s >= LEAST_TIME;
    let px = if date { fit } else { px };
    let head_px = px * head_k;
    let height = cap(head_px) + 6.0 + cap(px) + DESC * px + if date { 8.0 + cap(date_px) } else { 0.0 };
    let top = (h - height) / 2.0;
    let col = if size == Size::Large { w - 230.0 } else { w };
    let head_base = top + cap(head_px);
    b.text(Slot::WordsHead, 0.0, head_base, col, head_px, Weight::SemiBold, Tone::Ink2, Align::Left);
    let hour_base = head_base + 6.0 + cap(px);
    b.text(Slot::WordsHour, 0.0, hour_base, col, px, Weight::SemiBold, Tone::Ink, Align::Left);
    if date {
        let slot = if size == Size::Small { Slot::DateShort } else { Slot::DateLong };
        b.text(slot, 0.0, hour_base + DESC * px + 8.0 + cap(date_px), w, date_px, Weight::Medium, Tone::Ink3, Align::Left);
    }
    if size == Size::Large {
        let rows = [(28.0, Weight::SemiBold, Tone::Ink, Slot::Weekday), (23.0, Weight::Medium, Tone::Ink2, Slot::MonthDay)];
        let shown: Vec<_> = rows.iter().filter(|r| env.show(r.0)).copied().collect();
        let height = shown.iter().map(|r| cap(r.0)).sum::<f32>() + 6.0 * shown.len().saturating_sub(1) as f32;
        let mut y = (h - height) / 2.0;
        for (i, (px, weight, tone, slot)) in shown.iter().copied().enumerate() {
            y += cap(px);
            b.text(slot, w - 230.0, y, 230.0, px, weight, tone, Align::Right);
            if i + 1 < shown.len() {
                y += 6.0;
            }
        }
    }
}

/// Four flip digits; the date, and from the large plan the weekday, beside or under them.
fn flip(b: &mut Builder, size: Size, w: f32, h: f32, env: &Env) {
    let (cw, ch, gap) = match size {
        Size::Small => (40.0, 64.0, 5.0),
        Size::Medium => (68.0, 100.0, 8.0),
        Size::Large => (70.0, 124.0, 10.0),
    };
    let date_px = env.up(23.0);
    // under the digits at the small and medium plans, which shrink to leave it room, and are drawn without it only where they would be tiny
    let k = ((h - 12.0 - cap(date_px)) / ch).min(1.0);
    let under = size != Size::Large && ch * k * env.s >= LEAST_TIME * 1.25;
    let k = if under { k } else { 1.0 };
    let (cw, ch, gap) = (cw * k, ch * k, gap * k);
    let dot = ch * 0.09;
    let colon = dot + gap * 1.2;
    let row_w = 4.0 * cw + 2.0 * gap + colon + gap;
    let height = ch + if under { 12.0 + cap(date_px) } else { 0.0 };
    let top = (h - height) / 2.0;
    let digit_px = (ch * 0.8).round();
    let mut x = 0.0;
    for i in 0..4 {
        b.lay.art.push(Art::Flip((x, top, cw, ch), ch * 0.1));
        b.text(Slot::Flip(i), x, top + ch / 2.0 + cap(digit_px) / 2.0, cw, digit_px, Weight::SemiBold, Tone::Ink, Align::Centre);
        x += cw + gap;
        if i == 1 {
            b.lay.art.push(Art::Colon((x - gap / 2.0 + colon / 2.0 - gap / 2.0, top + ch / 2.0), dot));
            x += colon - gap;
        }
    }
    let ampm_px = k * match size {
        Size::Small => 14.0,
        Size::Medium => 22.0,
        Size::Large => 26.0,
    };
    if env.twelve {
        match size {
            Size::Small => b.text(Slot::AmPm, row_w + 8.0, top + cap(ampm_px) + 2.0, 40.0, ampm_px, Weight::SemiBold, Tone::Ink2, Align::Left),
            Size::Medium => b.text(Slot::AmPm, row_w + 12.0, top + cap(ampm_px) + 6.0, 50.0, ampm_px, Weight::SemiBold, Tone::Ink2, Align::Left),
            Size::Large => {}
        }
    }
    if under {
        b.text(Slot::DateShort, 0.0, top + ch + 12.0 + cap(date_px), w, date_px, Weight::Medium, Tone::Ink3, Align::Left);
    }
    if size == Size::Large {
        let x = row_w + 28.0;
        let rows: Vec<(Slot, f32, Weight, Tone)> = [(Slot::AmPm, 26.0, Weight::SemiBold, Tone::Ink2), (Slot::Weekday, 24.0, Weight::SemiBold, Tone::Ink), (Slot::MonthDay, 23.0, Weight::Medium, Tone::Ink2)]
            .into_iter()
            .filter(|r| env.show(r.1) && (env.twelve || r.0 != Slot::AmPm))
            .collect();
        let height = rows.iter().map(|r| cap(r.1)).sum::<f32>() + 8.0 * rows.len().saturating_sub(1) as f32;
        let mut y = (h - height) / 2.0;
        for (i, (slot, px, weight, tone)) in rows.iter().copied().enumerate() {
            y += cap(px);
            b.text(slot, x, y, w - x, px, weight, tone, Align::Left);
            if i + 1 < rows.len() {
                y += 8.0;
            }
        }
    }
}

/// The time with the month beside it, or under it where the card is not much wider than tall; the grid takes what the time leaves and the rows
/// stand as tall as it allows. Where the numbers would be under the smallest readable the month gives way to the week under the time.
fn month(b: &mut Builder, size: Size, w: f32, h: f32, env: &Env) {
    let (px, ampm): (f32, f32) = match size {
        Size::Small => (42.0, 15.0),
        Size::Medium => (56.0, 20.0),
        Size::Large => (64.0, 22.0),
    };
    let date_px = 22.0;
    let date = env.show(date_px);
    let side = w >= 1.25 * h;
    // the time's column: the time as large as its share of the width lets it be
    let time_w = |px: f32| px * env.wide + if env.twelve { px * 0.1 + px * 0.34 * 1.9 } else { 0.0 };
    let px = px.min(w * if side { 0.4 } else { 0.8 } / time_w(1.0));
    let ampm = ampm.min(px * 0.34);
    let gap = 10.0f32.max(env.clear(px, date_px));
    let block = cap(px) + if date { gap + cap(date_px) } else { 0.0 };
    let (grid_x, grid_y, grid_w, grid_h, time_x, time_y) = if side {
        let col = time_w(px);
        (col + 24.0, 4.0, w - col - 24.0, h - 8.0, 0.0, (h - block) / 2.0)
    } else {
        let top = 8.0;
        (0.0, top + block + 14.0, w, h - top - block - 14.0 - 4.0, (w - time_w(px)) / 2.0, top)
    };
    // the month's title row is 0.8 of a row, the weekday initials 0.65 and the six weeks a row each
    let rh = (grid_h / 7.45).min(60.0);
    let cw = (grid_w / 7.0).min(rh * 4.0);
    if rh * 0.68 * env.s < MONTH_FLOOR || cw < 10.0 {
        week_under_time(b, w, h, env, px, ampm);
        return;
    }
    let (num_px, init_px, title_px) = (rh * 0.68, rh * 0.42, rh * 0.6);
    let gx = grid_x + ((grid_w - 7.0 * cw) / 2.0).max(0.0);
    let gy = grid_y + ((grid_h - 7.45 * rh) / 2.0).max(0.0);
    b.time(env, time_x, time_y + cap(px), px, ampm);
    if date {
        let x = if side { 0.0 } else { time_x };
        b.text(Slot::DateShort, x, time_y + cap(px) + gap + cap(date_px), time_w(px).max(w * 0.2), date_px, Weight::Medium, Tone::Ink2, Align::Left);
    }
    let (title_h, head_h) = (rh * 0.8, rh * 0.65);
    let mid = |top: f32, h: f32, px: f32| top + h / 2.0 + cap(px) / 2.0;
    b.text(Slot::MonthYear, gx, mid(gy, title_h, title_px), 7.0 * cw, title_px, Weight::SemiBold, Tone::Ink, Align::Left);
    let rows_y = gy + title_h + head_h;
    b.lay.art.push(Art::TodayCell((gx, rows_y), cw, rh));
    for c in 0..7 {
        b.text(Slot::Initial(c), gx + c as f32 * cw, mid(gy + title_h, head_h, init_px), cw, init_px, Weight::SemiBold, Tone::Ink3, Align::Centre);
    }
    for i in 0..42 {
        let (r, c) = (i / 7, i % 7);
        b.text(Slot::Cell(i), gx + c as f32 * cw, mid(rows_y + r as f32 * rh, rh, num_px), cw, num_px, Weight::Medium, Tone::Ink2, Align::Centre);
    }
}

/// The month's fallback in a card too small for it: the time, and the days of this week under it.
fn week_under_time(b: &mut Builder, w: f32, h: f32, env: &Env, px: f32, ampm: f32) {
    let cell = (w / 7.0).min(34.0);
    let strip = env.show(20.0) && h >= cap(px) + 12.0 + 32.0 + 4.0;
    // the week where it fits, else the day alone: the time shrinks for it and the day is kept at the floor
    let date_px = env.up(20.0);
    let (px, ampm, line) = match (strip, env.time_in(px, h, 10.0f32.max(env.clear(px, date_px)) + cap(date_px) + DESC * date_px)) {
        (false, Some(fit)) => (fit, ampm * fit / px, true),
        _ => (px, ampm, false),
    };
    let gap = 10.0f32.max(env.clear(px, date_px));
    let height = cap(px) + if strip { 12.0 + 32.0 } else if line { gap + cap(date_px) + DESC * date_px } else { 0.0 };
    let top = (h - height) / 2.0;
    b.time(env, 0.0, top + cap(px), px, ampm);
    if line {
        b.text(Slot::DateShort, 0.0, top + cap(px) + gap + cap(date_px), w, date_px, Weight::Medium, Tone::Ink2, Align::Left);
    }
    if strip {
        let y = top + cap(px) + 12.0;
        b.lay.art.push(Art::Today((0.0, y), cell, 32.0));
        for i in 0..7 {
            b.text(Slot::Strip(i), i as f32 * cell, y + 16.0 + cap(20.0) / 2.0, cell, 20.0, Weight::Medium, Tone::Ink2, Align::Centre);
        }
    }
}

// ---- the words each minute
const HOURS: [&str; 12] = ["twelve", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven"];
const HEADS: [&str; 7] = ["", "five past", "ten past", "quarter past", "twenty past", "twenty-five past", "half past"];
const TAILS: [&str; 5] = ["twenty-five to", "twenty to", "quarter to", "ten to", "five to"];
const MONTHS3: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const NUMERALS: [&str; 12] = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12"];

/// The time as the word clock says it, rounded to five minutes: the head ("Twenty to", or "It\u{2019}s" on the hour) and the hour ("five").
pub fn time_in_words(t: &Civil) -> (String, String) {
    let q = ((t.hour * 60 + t.minute + 2) / 5 * 5) % 1440;
    let (h, m) = (q / 60, q % 60);
    let (head, hour) = match m {
        0 => ("It\u{2019}s", HOURS[(h % 12) as usize].to_owned()),
        1..=30 => (HEADS[(m / 5) as usize], HOURS[(h % 12) as usize].to_owned()),
        _ => (TAILS[((m - 35) / 5) as usize], HOURS[((h + 1) % 12) as usize].to_owned()),
    };
    let mut head = head.to_owned();
    if let Some(first) = head.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    (head, hour)
}

/// One of the places a face shows: its name, and its time now.
struct Place {
    name: String,
    zone: Option<Zone>,
}

/// The places a profile keeps (`clock.places`: `[{"name": "Tokyo", "zone": "Asia/Tokyo"}]`) as (name, zone); New York, London and Tokyo until
/// the profile names its own.
pub fn places_listed(theme: &Value) -> Vec<(String, String)> {
    match theme.pointer("/clock/places").and_then(Value::as_array) {
        Some(list) => list.iter().filter_map(|p| Some((p.get("name")?.as_str()?.to_owned(), p.get("zone")?.as_str()?.to_owned()))).collect(),
        None => [("New York", "America/New_York"), ("London", "Europe/London"), ("Tokyo", "Asia/Tokyo")].map(|(n, z)| (n.to_owned(), z.to_owned())).to_vec(),
    }
}

/// How many places beside Home the World clocks card shows.
pub const MAX_PLACES: usize = 3;

/// The places the card shows: Home, then those of `places_listed` whose zones the system has.
fn places_of(theme: &Value) -> Vec<Place> {
    let mut out = vec![Place { name: "Home".into(), zone: None }];
    out.extend(places_listed(theme).into_iter().take(MAX_PLACES).filter_map(|(name, zone)| Zone::load(&zone).map(|z| Place { name, zone: Some(z) })));
    out
}

/// What a line can say at its longest, for the room it needs.
fn worst(slot: Slot, places: &[Place]) -> Vec<String> {
    let own = |s: &[&str]| s.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    match slot {
        Slot::Greeting => own(&["Good afternoon"]),
        Slot::Time | Slot::PlaceTime(_) => own(&["00:00"]),
        Slot::Weekday => own(&["Wednesday"]),
        Slot::WeekdayShort | Slot::WeekdayCaps => own(&["WED"]),
        Slot::DateShort => own(&["Wed Sep 28"]),
        Slot::DateLong => own(&["Wednesday, September 28"]),
        Slot::MonthDay => own(&["September 28"]),
        Slot::MonthDayShort => own(&["Sep 28"]),
        Slot::Month => own(&["September"]),
        Slot::DayNumber | Slot::Strip(_) | Slot::Numeral(_) | Slot::Cell(_) => own(&["00"]),
        Slot::Initial(_) => own(&["W"]),
        Slot::MonthYear => own(&["September 2026"]),
        Slot::Alarm => own(&["Wed 12:00 PM"]),
        Slot::WordsHead => HEADS[1..].iter().chain(&TAILS).map(|s| (*s).to_owned()).chain(["It\u{2019}s".to_owned()]).collect(),
        Slot::WordsHour => HOURS.iter().map(|s| (*s).to_owned()).collect(),
        Slot::PlaceName(i) => places.get(i).map(|p| vec![p.name.clone()]).unwrap_or_default(),
        Slot::Flip(_) => own(&["0"]),
        Slot::AmPm | Slot::AmPmAfter(_) | Slot::PlaceAmPm(_) | Slot::PlaceDay(_) => Vec::new(),
    }
}

struct Now<'a> {
    t: &'a Civil,
    twelve: bool,
    start: WeekStart,
    alarm: &'a str,
    places: Vec<Civil>,
    now_ms: u64,
}

fn day_word(here: &Civil, there: &Civil) -> &'static str {
    let (a, b) = (zones::days_from_civil(here.year, here.month, here.day), zones::days_from_civil(there.year, there.month, there.day));
    match b - a {
        0 => "Today",
        d if d > 0 => "Tomorrow",
        _ => "Yesterday",
    }
}

impl Now<'_> {
    fn say(&self, slot: Slot, names: &[Place]) -> String {
        let t = self.t;
        let hm = |c: &Civil| c.time_words(self.twelve);
        let cell = |i: usize| self.places.get(i);
        match slot {
            Slot::Greeting => t.greeting().to_owned(),
            Slot::Time => hm(t).0,
            Slot::AmPm => hm(t).1.to_owned(),
            Slot::AmPmAfter(wide) => {
                let h12 = if t.hour % 12 == 0 { 12 } else { t.hour % 12 };
                if (h12 >= 10) == wide { hm(t).1.to_owned() } else { String::new() }
            }
            Slot::Weekday => t.weekday_name().to_owned(),
            Slot::WeekdayShort => t.weekday_name()[..3].to_owned(),
            Slot::WeekdayCaps => t.weekday_name()[..3].to_uppercase(),
            Slot::DateShort => format!("{} {}", &t.weekday_name()[..3], self.say(Slot::MonthDayShort, names)),
            Slot::DateLong => format!("{}, {}", t.weekday_name(), t.date_line()),
            Slot::MonthDay => t.date_line(),
            Slot::MonthDayShort => format!("{} {}", MONTHS3[(t.month as usize - 1).min(11)], t.day),
            Slot::Month => t.date_line().split(' ').next().unwrap_or("").to_owned(),
            Slot::DayNumber => t.day.to_string(),
            Slot::Strip(i) => t.week(self.start)[i].0.to_string(),
            Slot::Cell(i) => t.month(self.start)[i].0.to_string(),
            Slot::Initial(c) => t.week(self.start)[c].1.to_owned(),
            Slot::MonthYear => t.month_title(),
            Slot::Alarm => self.alarm.to_owned(),
            Slot::WordsHead => time_in_words(t).0,
            Slot::WordsHour => time_in_words(t).1,
            Slot::Numeral(n) => NUMERALS[n as usize - 1].to_owned(),
            Slot::PlaceName(i) => names.get(i).map(|p| p.name.clone()).unwrap_or_default(),
            Slot::PlaceTime(i) => cell(i).map(|c| hm(c).0).unwrap_or_default(),
            Slot::PlaceAmPm(i) => cell(i).map(|c| hm(c).1.to_owned()).unwrap_or_default(),
            Slot::PlaceDay(i) => cell(i).map(|c| day_word(t, c).to_owned()).unwrap_or_default(),
            Slot::Flip(i) => {
                let (h, m) = if self.twelve { (if t.hour % 12 == 0 { 12 } else { t.hour % 12 }, t.minute) } else { (t.hour, t.minute) };
                format!("{:02}{:02}", h, m).chars().nth(i).map(String::from).unwrap_or_default()
            }
        }
    }
}

/// The next alarm as the faces say it: the time, with the weekday when it is not today.
pub fn alarm_line(at_ms: u64, now_ms: u64, twelve: bool) -> String {
    alarm_words(&clock::civil(at_ms), &clock::civil(now_ms), twelve)
}

fn alarm_words(when: &Civil, now: &Civil, twelve: bool) -> String {
    let (time, ampm) = when.time_words(twelve);
    let time = if ampm.is_empty() { time } else { format!("{time} {ampm}") };
    if (when.year, when.month, when.day) == (now.year, now.month, now.day) { time } else { format!("{} {time}", &when.weekday_name()[..3]) }
}

// ---- the card
pub struct Clock {
    pub block: Words,
    back: Option<ImageLayer>,
    front: Option<ImageLayer>,
    twelve: bool,
    start: WeekStart,
    second: Option<Rgba>,
    places: Vec<Place>,
    lay: Lay,
    /// Design px to px.
    u: f32,
    w: u32,
    h: u32,
    at: Props,
    last: Option<(u32, u32, u32, u32, u32, u64)>,
}

impl Clock {
    pub(super) fn new(kit: &mut Kit, w: f32, h: f32, z: i32, theme: &Value, entry: &Value) -> std::io::Result<Self> {
        let face = Face::of_card(entry.pointer("/settings/style").and_then(Value::as_str), theme.pointer("/clock/style").and_then(Value::as_str), w, h, kit.text_scale);
        Self::build(kit, w, h, z, theme, face, None)
    }

    /// `face` as a picture of the card it would be on, for choosing from: a card of `like` px (its content) drawn small in `w` by `h`, which have its
    /// proportions, with the plan, the parts and the date that card has and no second hand.
    pub(super) fn preview(kit: &mut Kit, w: f32, h: f32, z: i32, theme: &Value, face: Face, like: (f32, f32)) -> std::io::Result<Self> {
        Self::build(kit, w, h, z, theme, face, Some(like))
    }

    fn build(kit: &mut Kit, w: f32, h: f32, z: i32, theme: &Value, face: Face, like: Option<(f32, f32)>) -> std::io::Result<Self> {
        let preview = like.is_some();
        let twelve = theme.pointer("/clock/twelveHour").and_then(Value::as_bool) != Some(false);
        let start = WeekStart::of(theme.pointer("/clock/weekStart").and_then(Value::as_str));
        let second = if face.has_dial() && !preview { theme.pointer("/clock/secondHand").and_then(Value::as_str).and_then(lumatv_tokens::colour).map(|c| c.premultiply(0.0)) } else { None };
        let places = if face == Face::World { places_of(theme) } else { Vec::new() };
        let k = kit.text_scale.max(1.0);
        let (cw, ch) = like.unwrap_or((w, h));
        let (size, u) = pick(cw / k, ch / k);
        // `u` above is in the px of the owner's text size; the card's own px per design px is that times the text scale
        let card_u = u * k;
        let u = card_u * w / cw;
        let (under, over) = {
            let mut ty = kit.ty(TypeRole::Label);
            ty.px = 100;
            let e = kit.ui.fonts.measure("0", ty);
            ((e.height() - e.ascent) / 100.0, (e.ascent / 100.0 - CAP).max(0.0))
        };
        let mut em = |text: &str, weight: Weight| {
            let mut ty = kit.ty(TypeRole::Label);
            ty.px = 100;
            ty.weight = weight;
            kit.ui.fonts.measure(text, ty).width / 100.0
        };
        let semi = Weight::SemiBold;
        let env = Env { s: card_u / k, twelve, wide: em("00:00", semi), narrow: em("0:00", semi), under, over, weekday: em("Wednesday", semi), monthday: em("September 28", Weight::Medium), places: places.len() };
        let mut lay = lay(face, size, cw / card_u, ch / card_u, &env);
        // a line never runs past its box on the longest thing it can say: where the plan's size would, the line is set smaller
        for t in &mut lay.texts {
            let widest = worst(t.slot, &places).iter().map(|s| em(s, t.weight)).fold(0.0, f32::max);
            if widest > 0.0 {
                t.px = t.px.min(t.w / widest);
            }
        }
        let ink = kit.ui.look.ink();
        let (ink2, ink3) = (kit.ui.look.ink2(), kit.ui.look.ink3());
        let mut lines = Vec::with_capacity(lay.texts.len());
        let mut types = Vec::new();
        for t in &lay.texts {
            let mut ty = kit.ty(TypeRole::Label);
            ty.px = (t.px * u).floor().max(if preview { PREVIEW_LEAST_PX } else { 8.0 }) as u32;
            ty.weight = t.weight;
            types.push(ty);
            let extent = kit.ui.fonts.measure("0", ty);
            let tone = match t.tone {
                Tone::Ink => ink,
                Tone::Ink2 => ink2,
                Tone::Ink3 => ink3,
            };
            let style: Style = ui::components::style(ty, tone, t.align);
            lines.push((Frame::new(t.x * u, (t.base * u - extent.ascent).round(), t.w * u, extent.height()), style, String::new()));
        }
        warm(kit, types);
        let block = Words::new(kit, Frame::new(0.0, 0.0, w, h), z + 2, lines)?;
        let (pw, ph) = (w.round().max(1.0) as u32, h.round().max(1.0) as u32);
        let wants_back = lay.art.iter().any(|a| !matches!(a, Art::Hands(..)));
        let wants_front = lay.art.iter().any(|a| matches!(a, Art::Hands(..)));
        let back = if wants_back { Some(art(kit, Frame::new(0.0, 0.0, w, h), z + 1)?) } else { None };
        let front = if wants_front { Some(art(kit, Frame::new(0.0, 0.0, w, h), z + 3)?) } else { None };
        Ok(Self { block, back, front, twelve, start, second, places, lay, u, w: pw, h: ph, at: HIDDEN, last: None })
    }

    pub(super) fn show(&mut self, at: Props) {
        self.at = at;
        self.block.set_props(at);
        for layer in [&self.back, &self.front].into_iter().flatten() {
            layer.set(at);
        }
    }

    /// The time now at `now` ms, with the next alarm's time if there is one; drawn again only when a shown part changed (the minute, or the second
    /// when the hand shows).
    pub fn tick(&mut self, kit: &mut Kit, t: &Civil, now: u64, next_alarm: Option<u64>) {
        let second = if self.second.is_some() { t.second } else { 0 };
        let key = (t.day, t.hour, t.minute, second, u32::from(next_alarm.is_some()), next_alarm.unwrap_or(0));
        if self.last == Some(key) {
            return;
        }
        let minute_changed = self.last.is_none_or(|l| (l.0, l.1, l.2, l.4, l.5) != (key.0, key.1, key.2, key.4, key.5));
        self.last = Some(key);
        let alarm = next_alarm.map(|at| alarm_line(at, now, self.twelve)).unwrap_or_default();
        let places: Vec<Civil> = self.places.iter().map(|p| p.zone.as_ref().map_or(*t, |z| z.civil(now))).collect();
        let n = Now { t, twelve: self.twelve, start: self.start, alarm: &alarm, places, now_ms: now };
        let (ink, ink2, ink3) = (kit.ui.look.ink(), kit.ui.look.ink2(), kit.ui.look.ink3());
        if minute_changed {
            let month = t.month(self.start);
            let changes: Vec<(usize, String, Rgba)> = self
                .lay
                .texts
                .iter()
                .enumerate()
                .map(|(i, tx)| {
                    let tone = match (tx.slot, tx.tone) {
                        (Slot::Strip(d), _) if t.week(self.start)[d].2 => ink,
                        (Slot::Cell(i), _) => match month[i].1 {
                            clock::Day::Today => ink,
                            clock::Day::This => ink2,
                            clock::Day::Other => ink3,
                        },
                        (_, Tone::Ink) => ink,
                        (_, Tone::Ink2) => ink2,
                        (_, Tone::Ink3) => ink3,
                    };
                    (i, n.say(tx.slot, &self.places), tone)
                })
                .collect();
            let refs: Vec<(usize, &str, Rgba)> = changes.iter().map(|(i, s, c)| (*i, s.as_str(), *c)).collect();
            self.block.set_many(kit, &refs);
        }
        if let Some(layer) = &mut self.back
            && minute_changed
        {
            let colours = Colours { ink, ink2, ink3 };
            paint(Pix { px: layer.pixels_mut(), w: self.w, h: self.h }, &self.lay.art, self.u, &colours, &n, false, None);
            layer.damage(None);
        }
        if let Some(layer) = &mut self.front {
            let colours = Colours { ink, ink2, ink3 };
            paint(Pix { px: layer.pixels_mut(), w: self.w, h: self.h }, &self.lay.art, self.u, &colours, &n, true, self.second);
            layer.damage(None);
        }
    }

    pub fn second_hand(&self) -> bool {
        self.second.is_some()
    }
}

struct Colours {
    ink: Rgba,
    ink2: Rgba,
    ink3: Rgba,
}

fn alpha(c: Rgba, a: u8) -> Rgba {
    Rgba(c.0, c.1, c.2, ((u16::from(c.3) * u16::from(a)) / 255) as u8)
}

/// Paints the plates, ticks and glyphs (`front` false) or the hands (`front` true) of the plan, clearing the layer first.
fn paint(mut pix: Pix, art: &[Art], u: f32, c: &Colours, n: &Now, front: bool, second: Option<Rgba>) {
    pix.px.fill(0);
    let p = |(x, y): (f32, f32)| (x * u, y * u);
    for a in art {
        match (*a, front) {
            (Art::Hands(ctr, r, thin, place), true) => {
                let civil = place.map_or(*n.t, |i| n.places.get(i).copied().unwrap_or(*n.t));
                pix.hands(p(ctr), r * u, &civil, (c.ink, c.ink2), if place.is_none() { second } else { None }, thin);
            }
            (_, true) => {}
            (Art::Hands(..), false) => {}
            (Art::Plate((x, y, w, h), r, a), false) => pix.plate((x * u, y * u, w * u, h * u), r * u, alpha(c.ink, a)),
            (Art::Disc(ctr, r, a), false) => pix.disc(p(ctr), r * u, alpha(c.ink, a)),
            (Art::Ticks(ctr, r), false) => {
                let k = r / 50.0;
                for i in 0..60 {
                    let a = i as f32 * std::f32::consts::PI / 30.0;
                    let (rad, dot) = if i % 5 == 0 { (44.0 * k, 1.1 * k) } else { (44.0 * k, 0.55 * k) };
                    pix.disc(p((ctr.0 + rad * a.sin(), ctr.1 - rad * a.cos())), (dot * u).max(0.9), c.ink3);
                }
            }
            (Art::Quarters(ctr, r), false) => {
                let k = r / 50.0;
                for i in 0..4 {
                    let a = i as f32 * std::f32::consts::FRAC_PI_2;
                    pix.disc(p((ctr.0 + 42.0 * k * a.sin(), ctr.1 - 42.0 * k * a.cos())), 2.2 * k * u, c.ink3);
                }
            }
            (Art::Today((x, y), cell, h), false) => {
                let col = n.start.column(n.t.weekday) as f32;
                pix.plate(((x + col * cell + 2.0) * u, y * u, (cell - 4.0) * u, h * u), 8.0 * u, alpha(c.ink, 36));
            }
            (Art::TodayCell((x, y), cw, rh), false) => {
                if let Some(i) = n.t.month(n.start).iter().position(|c| c.1 == clock::Day::Today) {
                    let inset = (rh * 0.06).max(1.5);
                    let (row, col) = ((i / 7) as f32, (i % 7) as f32);
                    pix.plate(((x + col * cw + inset) * u, (y + row * rh + inset) * u, (cw - 2.0 * inset) * u, (rh - 2.0 * inset) * u), rh * 0.26 * u, alpha(c.ink, 36));
                }
            }
            (Art::Bell(ctr, r), false) => {
                if !n.alarm.is_empty() {
                    pix.bell(p(ctr), r * u, c.ink2);
                }
            }
            (Art::DayNight(ctr, r, i), false) => {
                let hour = n.places.get(i).map_or(n.t.hour, |c| c.hour);
                if !(6..18).contains(&hour) {
                    pix.crescent(p(ctr), r * u, c.ink2);
                } else {
                    pix.sun(p(ctr), r * u, c.ink2);
                }
            }
            (Art::Colon(ctr, r), false) => {
                for dy in [-1.0, 1.0] {
                    pix.disc(p((ctr.0, ctr.1 + dy * r * 2.6)), r * u, c.ink3);
                }
            }
            (Art::Flip((x, y, w, h), r), false) => {
                let gap = (h * 0.025).max(1.5);
                let half = (h - gap) / 2.0;
                pix.plate((x * u, y * u, w * u, half * u), r * u, alpha(c.ink, 31));
                pix.plate((x * u, (y + half + gap) * u, w * u, half * u), r * u, alpha(c.ink, 31));
            }
        }
    }
    let _ = n.now_ms;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_word_clock_rounds_to_five_minutes_and_reads_the_next_hour_after_the_half() {
        let at = |hour, minute| time_in_words(&Civil { year: 2026, month: 12, day: 2, hour, minute, second: 0, weekday: 3 });
        assert_eq!(at(4, 43), ("Quarter to".into(), "five".into()));
        assert_eq!(at(4, 42), ("Twenty to".into(), "five".into()), "4:42 is 4:40 to the nearest five");
        assert_eq!(at(4, 40), ("Twenty to".into(), "five".into()));
        assert_eq!(at(16, 2), ("It\u{2019}s".into(), "four".into()));
        assert_eq!(at(12, 30), ("Half past".into(), "twelve".into()));
        assert_eq!(at(23, 58), ("It\u{2019}s".into(), "twelve".into()), "rounds up across midnight");
        assert_eq!(at(11, 33), ("Twenty-five to".into(), "twelve".into()));
    }

    #[test]
    fn a_card_takes_the_richest_plan_it_holds_and_scales_it_to_fill() {
        assert_eq!(pick(218.0, 95.0), (Size::Small, 1.0), "the smallest card is the small plan as drawn");
        assert_eq!(pick(369.0, 152.0), (Size::Medium, 1.0));
        assert_eq!(pick(520.0, 152.0), (Size::Large, 1.0));
        assert_eq!(pick(369.0, 95.0), (Size::Small, 1.0), "a card too short for the medium plan takes the small one, as wide as the height lets it be");
        assert_eq!(pick(450.0, 152.0).0, Size::Large, "87 % of the large plan");
        assert_eq!(pick(5000.0, 5000.0).1, MOST, "a very big card does not fill itself with one number");
    }

    #[test]
    fn a_face_is_named_by_its_style_and_the_two_old_styles_keep_their_faces() {
        assert_eq!(Face::of(Some("analog")), Face::Numerals);
        assert_eq!(Face::of(Some("digital")), Face::Big);
        assert_eq!(Face::of(None), Face::Big);
        for f in Face::ALL {
            assert_eq!(Face::of(Some(f.id())), f);
        }
    }

    #[test]
    fn the_month_face_draws_the_month_where_its_numbers_read_and_the_week_under_the_time_where_they_do_not() {
        let env = Env { s: 1.0, twelve: true, wide: 2.6, narrow: 2.0, under: 0.3, over: 0.3, weekday: 5.0, monthday: 6.0, places: 1 };
        let count = |l: &Lay, is: &dyn Fn(Slot) -> bool| l.texts.iter().filter(|t| is(t.slot)).count();
        let cell = |s: Slot| matches!(s, Slot::Cell(_));
        let strip = |s: Slot| matches!(s, Slot::Strip(_));
        assert_eq!(count(&lay(Face::Month, Size::Medium, 433.0, 208.0, &env), &cell), 42, "the month beside the time");
        assert_eq!(count(&lay(Face::Month, Size::Medium, 300.0, 420.0, &env), &cell), 42, "a tall card has it under the time");
        let small = lay(Face::Month, Size::Small, 218.0, 95.0, &env);
        assert_eq!((count(&small, &cell), count(&small, &strip)), (0, 7), "six weeks do not read in 95 px");
    }

    #[test]
    fn a_card_that_names_no_face_takes_the_month_where_the_old_card_had_room_for_one() {
        assert_eq!(Face::of_card(None, Some("analog"), 520.0, 166.0, 1.0), Face::Numerals, "a card too small for a month keeps the profile's face");
        assert_eq!(Face::of_card(None, Some("analog"), 700.0, 200.0, 1.0), Face::Month);
        assert_eq!(Face::of_card(None, None, 400.0, 320.0, 1.0), Face::Month, "a tall card takes the month under the time");
        assert_eq!(Face::of_card(None, None, 700.0, 200.0, 2.0), Face::Big, "the same card at double text has the room of half its size");
        assert_eq!(Face::of_card(Some("flip"), None, 700.0, 400.0, 1.0), Face::Flip, "a face the card names stays");
    }

    #[test]
    fn the_alarm_is_said_with_its_weekday_only_when_it_is_not_today() {
        let at = |day, hour| Civil { year: 2026, month: 12, day, hour, minute: 0, second: 0, weekday: (day + 1) % 7 };
        let now = at(2, 6);
        assert_eq!(alarm_words(&at(2, 7), &now, true), "7:00 AM");
        assert_eq!(alarm_words(&at(3, 7), &now, true), "Thu 7:00 AM");
        assert_eq!(alarm_words(&at(3, 19), &now, false), "Thu 19:00");
    }

    #[test]
    fn no_line_of_any_face_runs_past_its_box_at_any_size_and_text_size_and_the_words_stay_one_glyph_run() {
        // the tightest card at double text, the large plan's own box on a 24 hour clock, and a card far past the drawn sizes
        for (w, hh, scale, twelve) in [(218.0, 95.0, 2.0, true), (520.0, 152.0, 1.0, false), (1126.0, 376.0, 1.0, true)] {
            for face in Face::ALL {
                // a kit of its own: a card has the atlas to itself, and a run needs room in it
                let (h, mut kit) = crate::kit::testkit::kit_in(ui::lucent::palette::Mode::Dark, scale);
                let theme = serde_json::json!({"clock": {"twelveHour": twelve}});
                let mut c = Clock::new(&mut kit, w, hh, 1, &theme, &serde_json::json!({"settings": {"style": face.id()}})).unwrap();
                for (hour, minute) in [(12, 58), (23, 35), (4, 5)] {
                    let t = Civil { year: 2026, month: 9, day: 30, hour, minute, second: 0, weekday: 3 };
                    c.tick(&mut kit, &t, 1_790_000_000_000 + u64::from(minute) * 60_000, Some(1_790_100_000_000));
                    assert_eq!(c.block.cut(&mut kit), Vec::<String>::new(), "{face:?} {w}x{hh} at {scale}x text, {hour}:{minute}");
                }
                assert!(c.block.is_glyph_run(), "{face:?} {w}x{hh} at {scale}x text: the words stay one glyph run");
                std::mem::forget(h);
            }
        }
    }

    #[test]
    fn every_face_keeps_its_date_down_to_the_smallest_card() {
        // the smallest card a clock can be (two columns by three rows) holds 218 by 95 px
        let dated = |l: &Lay| l.texts.iter().any(|t| matches!(t.slot, Slot::Weekday | Slot::WeekdayShort | Slot::WeekdayCaps | Slot::DateShort | Slot::DateLong | Slot::MonthDay | Slot::MonthDayShort | Slot::Month | Slot::DayNumber | Slot::Strip(_)));
        for face in Face::ALL.into_iter().filter(|f| *f != Face::World) {
            for (w, h) in [(218.0f32, 95.0f32), (300.0, 95.0), (520.0, 152.0), (1100.0, 95.0), (218.0, 400.0), (1100.0, 400.0)] {
                let (size, u) = pick(w, h);
                let env = Env { s: u, twelve: true, wide: 2.6, narrow: 2.0, under: 0.3, over: 0.3, weekday: 5.0, monthday: 6.0, places: 1 };
                assert!(dated(&lay(face, size, w / u, h / u, &env)), "{face:?} at {w} by {h} px has lost its date");
            }
        }
    }

    #[test]
    fn the_picture_of_a_face_says_what_the_card_says_whatever_the_picture_is_drawn_at() {
        // the card Home draws first, the smallest a clock can be, and one at double text
        for ((cw, ch), scale) in [((536.0, 149.0), 1.0), ((218.0, 95.0), 1.0), ((380.0, 120.0), 2.0)] {
            for face in Face::ALL {
                let (h, mut kit) = crate::kit::testkit::kit_in(ui::lucent::palette::Mode::Dark, scale);
                let theme = serde_json::json!({});
                let card = Clock::new(&mut kit, cw, ch, 1, &theme, &serde_json::json!({"settings": {"style": face.id()}})).unwrap();
                let picture = Clock::preview(&mut kit, 150.0, 150.0 * ch / cw, 10, &theme, face, (cw, ch)).unwrap();
                let slots = |c: &Clock| c.lay.texts.iter().map(|t| t.slot).collect::<Vec<_>>();
                assert_eq!(slots(&picture), slots(&card), "{face:?} on a {cw}x{ch} card at {scale}x text");
                std::mem::forget(h);
            }
        }
    }
}
