//! The full calendar, drawn ([`super::calendar_page`] is its model). One scrim over Home, the title and the glass sliders along the top (the
//! three views; Previous, Today and Next), and under them the view: its grid and its events are painted into one image layer and all of its
//! words are one block, so a month of events costs two layers whatever it holds. The focus is one lit glass pane that moves to the cell or
//! event it is on; an event's sheet is a pane of its own over a scrim, with its own Close control.
//!
//! Colours are the theme's (a calendar takes the accent, info, warning and positive colours in the owner's order); nothing here is painted in a
//! fixed colour. The plan of a view ([`Plan`]) is made first, from the page and the type's measure, so that what is drawn and what the focus
//! lands on are the same frames.

use super::calendar_page::{self as cal, Focus, HEAD, Page, View};
use super::model::Home;
use super::widgets::{Canvas, Words};
use crate::kit::Kit;
use crate::kit::icon;
use crate::kit::pane::{PaneKind, glass_of};
use crate::kit::segmented::{self, Ask, Label, Segmented};
use crate::kit::text::{Text, role_style};
use compositor_protocol::{Props, Rgba};
use lumatv_tokens::{Radius, TypeRole};
use ui::components::text::{ellipsise, wrap};
use ui::components::{Align, Style, line_height, plate};
use ui::geometry::Frame;
use ui::lucent::palette::PaletteRole;
use ui::scene::{GlassLayer, ImageLayer, ShapeLayer};
use ui::text::Weight;

const MARGIN: f32 = 64.0;
const WIDTH: f32 = 1792.0;
const TOP: f32 = 56.0;
const FOOT: f32 = 56.0;
const GAP: f32 = 24.0;
/// The hours a day shows when its events do not ask for more.
const HOURS: (u32, u32) = (8, 21);

type Line = (Frame, Style, String);

/// What a view paints and says, in the space of the body (its top left is 0, 0), and the frames the focus can land on.
#[derive(Default)]
pub struct Plan {
    rects: Vec<(Frame, f32, Rgba)>,
    discs: Vec<(f32, f32, f32, Rgba)>,
    lines: Vec<Line>,
    /// A day and one of its events (an index into `Page::on`), or the day itself.
    targets: Vec<(i64, Option<usize>, Frame)>,
}

fn tint(c: Rgba, a: f32) -> Rgba {
    Rgba(c.0, c.1, c.2, (a * 255.0).round() as u8)
}

pub(super) fn calendar_colour(kit: &Kit, i: usize) -> Rgba {
    let role = [PaletteRole::Accent, PaletteRole::Info, PaletteRole::Warning, PaletteRole::Positive][i % 4];
    kit.ui.look.colour(role)
}

fn style(kit: &Kit, role: TypeRole, weight: Weight, colour: Rgba, align: Align) -> Style {
    role_style(kit, role, Some(weight), colour, align)
}

fn put(lines: &mut Vec<Line>, x: f32, y: f32, w: f32, s: Style, text: String) {
    if !text.is_empty() {
        lines.push((Frame::new(x.round(), y.round(), w.floor().max(1.0), line_height(s.ty)), s, text));
    }
}

fn fit(kit: &mut Kit, s: &Style, text: &str, w: f32) -> String {
    ellipsise(&mut kit.ui.fonts, text, s.ty, w)
}

/// Everything the plan needs from the kit: the inks and the type, read once.
struct Ctx {
    ink: Rgba,
    ink2: Rgba,
    ink3: Rgba,
    accent: Rgba,
    /// A small word, a line's word and a number.
    cap: Style,
    cap_b: Style,
    label: Style,
    label_b: Style,
    radius: f32,
}

impl Ctx {
    fn new(kit: &Kit) -> Self {
        let (ink, ink2, ink3, accent) = (kit.ui.look.ink(), kit.ui.look.ink2(), kit.ui.look.ink3(), kit.ui.look.accent());
        Self {
            ink,
            ink2,
            ink3,
            accent,
            cap: style(kit, TypeRole::Caption, Weight::Regular, ink2, Align::Left),
            cap_b: style(kit, TypeRole::Caption, Weight::SemiBold, ink, Align::Left),
            label: style(kit, TypeRole::Label, Weight::Regular, ink, Align::Left),
            label_b: style(kit, TypeRole::Label, Weight::SemiBold, ink, Align::Left),
            radius: (kit.tokens.radius(Radius::Control) * 0.6).round().max(6.0),
        }
    }
}

fn aligned(s: &Style, align: Align, colour: Rgba) -> Style {
    Style { align, colour, ..*s }
}

fn coloured(s: &Style, colour: Rgba) -> Style {
    Style { colour, ..*s }
}

/// The hour labels' words: "9 AM", or "09:00".
fn hour_word(h: u32, twelve: bool) -> String {
    if twelve { format!("{} {}", if h % 12 == 0 { 12 } else { h % 12 }, if h % 24 < 12 { "AM" } else { "PM" }) } else { format!("{:02}:00", h % 24) }
}

struct Timed {
    day: i64,
    n: usize,
    item: usize,
    y: f32,
    h: f32,
}

/// The rows of a day's timed events laid out side by side where they overlap: `(lane, lanes)` for each.
fn lanes(blocks: &[Timed]) -> Vec<(usize, usize)> {
    let mut out = vec![(0usize, 1usize); blocks.len()];
    let mut ends: Vec<f32> = Vec::new();
    let mut cluster_start = 0;
    for i in 0..blocks.len() {
        if ends.iter().all(|e| *e <= blocks[i].y) {
            for o in &mut out[cluster_start..i] {
                o.1 = ends.len().max(1);
            }
            ends.clear();
            cluster_start = i;
        }
        let lane = ends.iter().position(|e| *e <= blocks[i].y).unwrap_or_else(|| {
            ends.push(0.0);
            ends.len() - 1
        });
        ends[lane] = blocks[i].y + blocks[i].h;
        out[i].0 = lane;
    }
    for o in &mut out[cluster_start..] {
        o.1 = ends.len().max(1);
    }
    out
}

/// The hours a span of days shows: the usual ones, and more when an event starts before them or ends after them.
fn hour_range(p: &Page, first: i64, last: i64) -> (u32, u32) {
    let (mut a, mut b) = HOURS;
    for day in first..=last {
        for i in p.on(day) {
            let it = p.item(i);
            if it.ev.all_day {
                continue;
            }
            let from = if it.first == day { it.from } else { 0 };
            let to = if it.last == day { it.to } else { 1440 };
            a = a.min(from / 60);
            b = b.max(to.div_ceil(60).min(24));
        }
    }
    (a, b.max(a + 6).min(24))
}

/// The timeline of one or more day columns: the hour lines and labels, the all-day bars, the timed events and the line of now. `x0` is where the
/// columns begin, `cw` a column's width, `top` where its header ends. Returns the bottom of the all-day band's room used.
#[allow(clippy::too_many_arguments)]
fn timeline(kit: &mut Kit, p: &Page, c: &Ctx, plan: &mut Plan, days: &[i64], gutter: f32, x0: f32, cw: f32, top: f32, height: f32, roomy: bool) {
    let twelve = p.twelve;
    // the all-day band
    let bar_h = line_height(c.cap.ty) + 6.0;
    let rows = days.iter().map(|d| p.on(*d).iter().filter(|i| p.item(**i).ev.all_day).count()).max().unwrap_or(0).min(3);
    let mut y = top;
    if rows > 0 {
        for (col, day) in days.iter().enumerate() {
            let all: Vec<(usize, usize)> = p.on(*day).into_iter().enumerate().filter(|(_, i)| p.item(*i).ev.all_day).collect();
            for (r, (n, i)) in all.iter().enumerate().take(rows) {
                let f = Frame::new(x0 + col as f32 * cw + 3.0, y + r as f32 * (bar_h + 3.0), cw - 6.0, bar_h);
                let last = r + 1 == rows && all.len() > rows;
                let colour = calendar_colour(kit, p.calendar_of(&p.item(*i).ev));
                if last {
                    plan.rects.push((f, c.radius, tint(c.ink, 0.10)));
                    let s = aligned(&c.cap, Align::Left, c.ink2);
                    let text = format!("+{} more", all.len() - rows + 1);
                    put(&mut plan.lines, f.x + 8.0, f.y + 3.0, f.w - 16.0, s, text);
                    plan.targets.push((*day, Some(*n), f));
                } else {
                    plan.rects.push((f, c.radius, tint(colour, 0.5)));
                    let text = fit(kit, &c.cap_b, &p.item(*i).ev.title, f.w - 16.0);
                    put(&mut plan.lines, f.x + 8.0, f.y + 3.0, f.w - 16.0, c.cap_b, text);
                    plan.targets.push((*day, Some(*n), f));
                }
            }
        }
        y += rows as f32 * (bar_h + 3.0) + 8.0;
    }
    let (h0, h1) = hour_range(p, days[0], days[days.len() - 1]);
    let hpx = (top + height - y) / (h1 - h0) as f32;
    let lh = line_height(c.cap.ty);
    // an hour label only where there is room for the next: every hour, or every second, third hour at a large text size
    let every = (1..=6u32).find(|k| hpx * *k as f32 >= lh + 6.0).unwrap_or(6);
    let label_w = gutter - 14.0;
    let mut h = h0;
    while h <= h1 {
        let ly = y + (h - h0) as f32 * hpx;
        plan.rects.push((Frame::new(gutter, ly.round(), x0 + cw * days.len() as f32 - gutter, 1.0), 0.0, tint(c.ink, 0.10)));
        if (h - h0) % every == 0 && ly + lh <= top + height + 2.0 {
            put(&mut plan.lines, 0.0, (ly - lh / 2.0).max(y - lh / 2.0), label_w, aligned(&c.cap, Align::Right, c.ink3), hour_word(h, twelve));
        }
        h += 1;
    }
    for col in 0..=days.len() {
        plan.rects.push((Frame::new(x0 + col as f32 * cw - 1.0, y, 1.0, top + height - y), 0.0, tint(c.ink, 0.06)));
    }
    let min_h = lh + 6.0;
    for (col, day) in days.iter().enumerate() {
        let mut blocks: Vec<Timed> = Vec::new();
        for (n, i) in p.on(*day).into_iter().enumerate() {
            let it = p.item(i);
            if it.ev.all_day {
                continue;
            }
            let from = if it.first == *day { it.from } else { 0 };
            let to = if it.last == *day { it.to } else { 1440 };
            let y0 = (y + (from as f32 / 60.0 - h0 as f32) * hpx).clamp(y, top + height - min_h);
            let y1 = y + (to as f32 / 60.0 - h0 as f32) * hpx;
            let bh = (y1 - y0).max(min_h).min(top + height - y0);
            blocks.push(Timed { day: *day, n, item: i, y: y0, h: bh });
        }
        let lanes = lanes(&blocks);
        for (b, (lane, count)) in blocks.iter().zip(lanes) {
            let it = p.item(b.item);
            let slot = (cw - 6.0) / count as f32;
            let f = Frame::new((x0 + col as f32 * cw + 3.0 + lane as f32 * slot).round(), b.y.round(), (slot - 2.0).floor(), b.h.round());
            let colour = calendar_colour(kit, p.calendar_of(&it.ev));
            plan.rects.push((f, c.radius, tint(colour, 0.40)));
            let text_w = f.w - 16.0;
            let title = fit(kit, &c.cap_b, &it.ev.title, text_w);
            put(&mut plan.lines, f.x + 8.0, f.y + 3.0, text_w, c.cap_b, title);
            if f.h >= 2.0 * lh + 6.0 {
                let mut sub = cal::hm(it.from, twelve);
                if roomy && !it.ev.place.is_empty() {
                    sub = format!("{sub} \u{b7} {}", it.ev.place);
                }
                let sub = fit(kit, &c.cap, &sub, text_w);
                put(&mut plan.lines, f.x + 8.0, f.y + 3.0 + lh, text_w, c.cap, sub);
            }
            plan.targets.push((b.day, Some(b.n), f));
        }
    }
    // the line of now: a dot and a line across today's column
    if let Some(col) = days.iter().position(|d| *d == p.today) {
        let m = p.now_minute as f32 / 60.0;
        if m >= h0 as f32 && m <= h1 as f32 {
            let ny = (y + (m - h0 as f32) * hpx).round();
            plan.rects.push((Frame::new(x0 + col as f32 * cw, ny - 1.0, cw, 2.0), 1.0, tint(c.accent, 0.85)));
            plan.discs.push((x0 + col as f32 * cw, ny, 5.0, c.accent));
        }
    }
}

fn week_plan(kit: &mut Kit, p: &Page, c: &Ctx, width: f32, height: f32) -> Plan {
    let mut plan = Plan::default();
    let first = p.week_first(p.day);
    let days: Vec<i64> = (first..first + 7).collect();
    let gutter = ["12 AM", "12 PM", "00:00"].iter().map(|w| kit.ui.fonts.measure(w, c.cap.ty).width.ceil()).fold(0.0, f32::max) + 28.0;
    let cw = ((width - gutter) / 7.0).floor();
    let head_h = line_height(c.cap.ty) + line_height(c.label_b.ty) + 14.0;
    let initials = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];
    for (col, day) in days.iter().enumerate() {
        let f = Frame::new(gutter + col as f32 * cw + 3.0, 0.0, cw - 6.0, head_h);
        if *day == p.today {
            plan.rects.push((f, c.radius, tint(c.accent, 0.22)));
        }
        let (_, _, d) = cal::date_of(*day);
        put(&mut plan.lines, f.x, 6.0, f.w, aligned(&c.cap, Align::Centre, c.ink2), initials[cal::weekday(*day) as usize].into());
        let num = if *day == p.today { Style { colour: c.accent, ..c.label_b } } else { c.label_b };
        put(&mut plan.lines, f.x, 8.0 + line_height(c.cap.ty), f.w, Style { align: Align::Centre, ..num }, d.to_string());
        plan.targets.push((*day, None, f));
    }
    timeline(kit, p, c, &mut plan, &days, gutter, gutter, cw, head_h + 8.0, height - head_h - 8.0, false);
    plan
}

fn day_plan(kit: &mut Kit, p: &Page, c: &Ctx, width: f32, height: f32) -> Plan {
    let mut plan = Plan::default();
    let scale = kit.text_scale.clamp(1.0, 1.7);
    let side = (360.0 * scale).round().min(620.0);
    let tl_w = width - side - GAP;
    let gutter = ["12 AM", "12 PM", "00:00"].iter().map(|w| kit.ui.fonts.measure(w, c.cap.ty).width.ceil()).fold(0.0, f32::max) + 28.0;
    timeline(kit, p, c, &mut plan, &[p.day], gutter, gutter, tl_w - gutter, 0.0, height, true);

    // the month beside it: the day in it, and what the day holds
    let sx = width - side;
    let pad = 16.0;
    let cell = ((side - 2.0 * pad) / 7.0).floor();
    let row_h = line_height(c.cap.ty) + 8.0;
    let (y, m, _) = cal::date_of(p.day);
    let card_h = pad + line_height(c.label_b.ty) + 8.0 + row_h + 6.0 * row_h + pad;
    plan.rects.push((Frame::new(sx, 0.0, side, card_h), kit.tokens.radius(Radius::Card).min(28.0), tint(c.ink, 0.06)));
    put(&mut plan.lines, sx + pad, pad, side - 2.0 * pad, c.label_b, format!("{} {y}", cal::month_name(m)));
    let grid_y = pad + line_height(c.label_b.ty) + 8.0;
    for (i, name) in p.start.initials().iter().enumerate() {
        put(&mut plan.lines, sx + pad + i as f32 * cell, grid_y, cell, aligned(&c.cap, Align::Centre, c.ink3), (*name).into());
    }
    let first = p.grid_first(p.day);
    for k in 0..42i64 {
        let day = first + k;
        let (_, dm, dd) = cal::date_of(day);
        let f = Frame::new(sx + pad + (k % 7) as f32 * cell, grid_y + row_h + (k / 7) as f32 * row_h, cell, row_h);
        let ink = if day == p.today { c.accent } else if dm == m { c.ink } else { c.ink3 };
        if day == p.day {
            plan.rects.push((Frame::new(f.x + 2.0, f.y, f.w - 4.0, f.h - 2.0), c.radius, tint(c.accent, 0.30)));
            plan.targets.push((day, None, Frame::new(f.x + 2.0, f.y, f.w - 4.0, f.h - 2.0)));
        }
        put(&mut plan.lines, f.x, f.y + 2.0, f.w, Style { align: Align::Centre, colour: ink, ..if day == p.today { c.cap_b } else { c.cap } }, dd.to_string());
    }
    // the day's events as a list, under the month
    let mut ly = card_h + 18.0;
    let on = p.on(p.day);
    let each = line_height(c.cap.ty) + line_height(c.label.ty) + 12.0;
    let fits = (((height - ly) / each).floor() as usize).max(1);
    if on.is_empty() {
        put(&mut plan.lines, sx, ly, side, c.cap, "Nothing on this day".into());
    }
    for (k, i) in on.iter().enumerate() {
        let it = p.item(*i);
        if k + 1 == fits && on.len() > fits {
            put(&mut plan.lines, sx + 24.0, ly, side - 24.0, c.cap, format!("+{} more", on.len() - k));
            break;
        }
        let colour = calendar_colour(kit, p.calendar_of(&it.ev));
        plan.discs.push((sx + 6.0, ly + line_height(c.cap.ty) + 4.0, 5.0, colour));
        let when = if it.ev.all_day { "All day".to_owned() } else { cal::hm(it.from, p.twelve) };
        put(&mut plan.lines, sx + 24.0, ly, side - 24.0, c.cap, when);
        let title = fit(kit, &c.label, &it.ev.title, side - 24.0);
        put(&mut plan.lines, sx + 24.0, ly + line_height(c.cap.ty), side - 24.0, c.label, title);
        ly += each;
    }
    plan
}

fn month_plan(kit: &mut Kit, p: &Page, c: &Ctx, width: f32, height: f32) -> Plan {
    let mut plan = Plan::default();
    let gap = 6.0;
    let cw = ((width - 6.0 * gap) / 7.0).floor();
    let head_h = line_height(c.cap.ty) + 10.0;
    let ch = ((height - head_h - 5.0 * gap) / 6.0).floor();
    let names = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];
    let first = p.grid_first(p.day);
    let (_, month, _) = cal::date_of(p.day);
    for col in 0..7 {
        let wd = (cal::weekday(first) + col) % 7;
        put(&mut plan.lines, col as f32 * (cw + gap) + 12.0, 2.0, cw - 12.0, aligned(&c.cap, Align::Left, c.ink3), names[wd as usize].into());
    }
    let ev_h = line_height(c.cap.ty) + 2.0;
    for k in 0..42i64 {
        let day = first + k;
        let (_, dm, dd) = cal::date_of(day);
        let f = Frame::new((k % 7) as f32 * (cw + gap), head_h + (k / 7) as f32 * (ch + gap), cw, ch);
        let here = dm == month;
        let fill = if day == p.today { tint(c.accent, 0.20) } else { tint(c.ink, if here { 0.07 } else { 0.03 }) };
        plan.rects.push((f, kit.tokens.radius(Radius::Control).min(18.0), fill));
        plan.targets.push((day, None, f));
        let num = if day == p.today { c.accent } else if here { c.ink } else { c.ink3 };
        put(&mut plan.lines, f.x + 12.0, f.y + 6.0, cw - 24.0, coloured(&c.label_b, num), dd.to_string());
        let on = p.on(day);
        let room = f.h - 6.0 - line_height(c.label_b.ty) - 6.0;
        let k_fit = (room / ev_h).floor().max(0.0) as usize;
        let ink = if here { c.ink } else { c.ink3 };
        if k_fit == 0 {
            // no room for a line: a dot for each calendar's event, in the calendar's colour
            for (n, i) in on.iter().take(5).enumerate() {
                let colour = calendar_colour(kit, p.calendar_of(&p.item(*i).ev));
                plan.discs.push((f.x + 16.0 + n as f32 * 14.0, f.bottom() - 12.0, 4.0, colour));
            }
            continue;
        }
        let more = on.len() > k_fit;
        let shown = if more { k_fit - 1 } else { on.len() };
        let top = f.y + 6.0 + line_height(c.label_b.ty) + 4.0;
        for (n, i) in on.iter().take(shown).enumerate() {
            let it = p.item(*i);
            let colour = calendar_colour(kit, p.calendar_of(&it.ev));
            let ly = top + n as f32 * ev_h;
            plan.discs.push((f.x + 17.0, ly + line_height(c.cap.ty) / 2.0 + 1.0, 4.0, colour));
            let text = if it.ev.all_day { it.ev.title.clone() } else { format!("{} {}", cal::hm(it.from, p.twelve), it.ev.title) };
            let s = coloured(&c.cap, ink);
            let text = fit(kit, &s, &text, cw - 36.0);
            put(&mut plan.lines, f.x + 28.0, ly, cw - 36.0, s, text);
        }
        if more {
            put(&mut plan.lines, f.x + 28.0, top + shown as f32 * ev_h, cw - 36.0, coloured(&c.cap, c.ink2), format!("+{} more", on.len() - shown));
        }
    }
    plan
}

/// Words in the middle of the body for a page with nothing to show.
fn empty_plan(kit: &mut Kit, p: &Page, c: &Ctx, width: f32, height: f32) -> Plan {
    let mut plan = Plan::default();
    let (head, body) = if !p.on {
        ("The calendar is off", "Turn on the Home Assistant plugin in Settings to see your calendars here.")
    } else if !p.connected {
        ("Waiting for Home Assistant", "The calendars appear as soon as the TV is linked to Home Assistant.")
    } else {
        ("No calendars yet", "In Home Assistant, open the LumaShow settings and choose the calendars the TV shows.")
    };
    let w = (width * 0.6).min(900.0);
    let head_s = Style { align: Align::Centre, ..c.label_b };
    let body_s = Style { align: Align::Centre, ..c.cap };
    let lines = wrap(&mut kit.ui.fonts, body, body_s.ty, w);
    let total = line_height(head_s.ty) + 8.0 + lines.len() as f32 * line_height(body_s.ty);
    let mut y = ((height - total) / 2.0).max(0.0);
    put(&mut plan.lines, (width - w) / 2.0, y, w, head_s, head.into());
    y += line_height(head_s.ty) + 8.0;
    for l in lines {
        put(&mut plan.lines, (width - w) / 2.0, y, w, body_s, l);
        y += line_height(body_s.ty);
    }
    plan
}

/// The calendars' names with their dots, along the foot of the page.
fn legend(kit: &mut Kit, p: &Page, c: &Ctx, plan: &mut Plan, y: f32, width: f32) {
    let mut x = 0.0;
    for (i, cal) in p.calendars.iter().enumerate() {
        let name = if cal.available { cal.name.clone() } else { format!("{} (not readable)", cal.name) };
        let w = kit.ui.fonts.measure(&name, c.cap.ty).width.ceil() + 2.0;
        if x + 20.0 + w > width {
            break;
        }
        let colour = calendar_colour(kit, i);
        plan.discs.push((x + 6.0, y + line_height(c.cap.ty) / 2.0, 5.0, colour));
        put(&mut plan.lines, x + 20.0, y, w, c.cap, name);
        x += 20.0 + w + 24.0;
    }
}

fn plan_of(kit: &mut Kit, p: &Page, width: f32, height: f32, strip: f32) -> Plan {
    let c = Ctx::new(kit);
    let grid_h = height - strip;
    let mut plan = if !p.live() {
        empty_plan(kit, p, &c, width, grid_h)
    } else {
        match p.view {
            View::Week => week_plan(kit, p, &c, width, grid_h),
            View::Day => day_plan(kit, p, &c, width, grid_h),
            View::Month => month_plan(kit, p, &c, width, grid_h),
        }
    };
    if p.live() {
        legend(kit, p, &c, &mut plan, grid_h + 10.0, width);
    }
    plan
}

/// The words a view says along the top, right: how many calendars and how fresh, or that one could not be read.
fn status_of(p: &Page, now: u64) -> String {
    if !p.live() {
        return String::new();
    }
    if p.stale() {
        return "A calendar could not be read \u{b7} showing its last events".into();
    }
    let n = p.calendars.len();
    let age = if p.synced > 0 && now >= p.synced { format!(" \u{b7} updated {}", super::widgets::ago(now - p.synced).to_lowercase()) } else { String::new() };
    format!("{n} calendar{}{age}", if n == 1 { "" } else { "s" })
}

/// What the layers below the focus were made from: a different one makes the body again.
#[derive(Clone, PartialEq, Eq)]
struct BodyKey {
    view: View,
    day: i64,
    rev: u32,
}

struct Body {
    key: BodyKey,
    origin: (f32, f32),
    _art: ImageLayer,
    _words: Words,
    targets: Vec<(i64, Option<usize>, Frame)>,
}

struct Sheet {
    item: usize,
    _scrim: ShapeLayer,
    _pane: GlassLayer,
    _tile: ShapeLayer,
    _dot: Option<ShapeLayer>,
    _icons: Vec<ImageLayer>,
    _words: Words,
    _close: Segmented,
}

pub struct CalendarSurface {
    z: i32,
    _scrim: ShapeLayer,
    title: Text,
    status: Text,
    status_room: f32,
    status_ty: ui::text::Type,
    views: Segmented,
    nav: Segmented,
    /// The body's frame on the screen.
    area: Frame,
    strip: f32,
    body: Option<Body>,
    focus: Option<(GlassLayer, Frame)>,
    sheet: Option<Sheet>,
}

impl CalendarSurface {
    pub fn new(kit: &mut Kit, home: &Home, z: i32) -> std::io::Result<Self> {
        let _ = home;
        let Rgba(r, g, b, a) = kit.tokens.extra(kit.mode).scrim_hide;
        let straight = |c: u8| (u16::from(c) * 255 / u16::from(a.max(1))).min(255) as u8;
        let scrim = kit.ui.scene.shape(1920, 1080, z - 1, plate::solid(Rgba(straight(r), straight(g), straight(b), 255), 0.0), Props::at(0.0, 0.0));
        let ink = kit.ui.look.ink();
        let ink2 = kit.ui.look.ink2();
        let title_style = style(kit, TypeRole::Title, Weight::SemiBold, ink, Align::Left);
        let status_style = style(kit, TypeRole::Caption, Weight::Regular, ink2, Align::Right);

        let view_labels = Label::words(&["Day".to_owned(), "Week".to_owned(), "Month".to_owned()]);
        let nav_labels = vec![Label::Icon("chevron-left".into()), Label::Word("Today".into()), Label::Icon("chevron-right".into())];
        let view_fit = segmented::fit(kit, &view_labels, TypeRole::Label, WIDTH);
        let nav_fit = segmented::fit(kit, &nav_labels, TypeRole::Label, WIDTH);
        let bar_h = view_fit.dims.height;
        // one row when the widest title, both controls and a short status fit side by side; else the title above the controls
        let widest = ["Wednesday 30 September", "30 Sep 2026 \u{2013} 31 Dec 2027"].iter().map(|t| kit.ui.fonts.measure(t, title_style.ty).width.ceil()).fold(0.0, f32::max);
        let one_row = widest + view_fit.tray + nav_fit.tray + 2.0 * GAP + 3.0 * 32.0 + 260.0 <= WIDTH;
        let title_h = line_height(title_style.ty);
        let row_h = if one_row { bar_h.max(title_h) } else { title_h };
        let title_w = if one_row { widest + 8.0 } else { WIDTH };
        let title = Text::new(kit, Frame::new(MARGIN, TOP + ((row_h - title_h) / 2.0).round(), title_w, title_h), z + 6, title_style, "")?;
        let (views_at, nav_at) = if one_row {
            let vx = MARGIN + title_w + 32.0;
            ((vx, TOP), (vx + view_fit.tray + 24.0, TOP))
        } else {
            let y = TOP + title_h + 12.0;
            ((MARGIN, y), (MARGIN + view_fit.tray + 24.0, y))
        };
        let status_x = nav_at.0 + nav_fit.tray + 32.0;
        let status_h = line_height(status_style.ty);
        let status_w = (MARGIN + WIDTH - status_x).max(0.0);
        let status_y = if one_row { TOP + ((bar_h - status_h) / 2.0).round() } else { nav_at.1 + ((bar_h - status_h) / 2.0).round() };
        let status = Text::new(kit, Frame::new(status_x, status_y, status_w.max(1.0), status_h), z + 6, status_style, "")?;
        let views = Segmented::new(kit, None, views_at, z + 10, segmented::Spec { labels: view_labels, ask: view_fit.ask(), role: TypeRole::Label, dimmed: false })?;
        let nav = Segmented::new(kit, None, nav_at, z + 16, segmented::Spec { labels: nav_labels, ask: nav_fit.ask(), role: TypeRole::Label, dimmed: false })?;
        let head_bottom = if one_row { TOP + bar_h } else { TOP + title_h + 12.0 + bar_h };
        let strip = line_height(kit.ty(TypeRole::Caption)) + 18.0;
        let top = (head_bottom + GAP).round();
        let area = Frame::new(MARGIN, top, WIDTH, 1080.0 - FOOT - top);
        Ok(Self { z, _scrim: scrim, title, status, status_room: status_w, status_ty: status_style.ty, views, nav, area, strip, body: None, focus: None, sheet: None })
    }

    /// The words of the body that are wider than their boxes.
    #[cfg(test)]
    pub fn cut_words(&self, kit: &mut Kit) -> Vec<String> {
        let mut cut = self.body.iter().flat_map(|b| b._words.cut(kit)).collect::<Vec<_>>();
        cut.extend(self.sheet.iter().flat_map(|s| s._words.cut(kit)));
        cut
    }

    /// The status in the room left of the right edge: whole, else its first part, else nothing (text never clips).
    fn fit_status(&self, kit: &mut Kit, full: String) -> String {
        let short = full.split(" \u{b7} ").next().unwrap_or_default().to_owned();
        [full, short].into_iter().find(|t| kit.ui.fonts.measure(t, self.status_ty).width.ceil() <= self.status_room).unwrap_or_default()
    }

    pub fn update(&mut self, kit: &mut Kit, home: &Home) -> std::io::Result<()> {
        let p = &home.cal;
        let title = p.title();
        if self.title.text() != title {
            self.title.set(kit, &title);
        }
        let status = self.fit_status(kit, status_of(p, home.now));
        if self.status.text() != status {
            self.status.set(kit, &status);
        }
        let head = match p.focus {
            Focus::Head(i) if p.sheet.is_none() => Some(i),
            _ => None,
        };
        let at_once = self.body.is_none();
        self.views.set(kit, segmented::State { chosen: Some(p.view.index()), cursor: head.filter(|i| *i < 3), hover: None }, at_once)?;
        self.nav.set(kit, segmented::State { chosen: None, cursor: head.and_then(|i| i.checked_sub(3)).filter(|_| head.is_some_and(|i| i < HEAD)), hover: None }, at_once)?;

        let key = BodyKey { view: p.view, day: p.day, rev: p.rev };
        if self.body.as_ref().is_none_or(|b| b.key != key) {
            self.body = Some(self.make_body(kit, p, key)?);
        }
        self.update_focus(kit, p)?;
        match (p.sheet, &self.sheet) {
            (Some(i), Some(s)) if s.item == i => {}
            (Some(i), _) => self.sheet = Some(self.make_sheet(kit, p, i)?),
            (None, Some(_)) => self.sheet = None,
            (None, None) => {}
        }
        Ok(())
    }

    fn make_body(&mut self, kit: &mut Kit, p: &Page, key: BodyKey) -> std::io::Result<Body> {
        let (w, h) = (self.area.w, self.area.h);
        let plan = plan_of(kit, p, w, h, self.strip);
        let z = self.z;
        let mut art = kit.ui.scene.image(w as u32, h as u32, z + 2, Props::at(self.area.x, self.area.y))?;
        art.clear();
        {
            let (aw, ah) = (art.width(), art.height());
            let mut canvas = Canvas { px: art.pixels_mut(), w: aw, h: ah };
            for (f, radius, colour) in &plan.rects {
                canvas.rounded(*f, *radius, *colour);
            }
            for (x, y, r, colour) in &plan.discs {
                canvas.disc(*x, *y, *r, *colour);
            }
        }
        art.damage(None);
        let mut words = Words::new(kit, Frame::new(0.0, 0.0, w, h), z + 4, plan.lines)?;
        words.set_props(Props::at(self.area.x, self.area.y));
        Ok(Body { key, origin: (self.area.x, self.area.y), _art: art, _words: words, targets: plan.targets })
    }

    /// The pane of lit glass goes to the event or the day the focus is on.
    fn update_focus(&mut self, kit: &mut Kit, p: &Page) -> std::io::Result<()> {
        let want = match (p.focus, p.sheet, &self.body) {
            (Focus::Body(n), None, Some(b)) => b.targets.iter().find(|t| t.0 == p.day && t.1 == n).map(|t| Frame::new(b.origin.0 + t.2.x, b.origin.1 + t.2.y, t.2.w, t.2.h)),
            _ => None,
        };
        match (want, &mut self.focus) {
            (None, f) => *f = None,
            (Some(f), Some((layer, was))) if (was.w, was.h) == (f.w, f.h) => {
                layer.set(Props::at(f.x, f.y));
                *was = f;
            }
            (Some(f), slot) => {
                let layer = kit.ui.scene.glass(f.w as u32, f.h as u32, self.z + 3, glass_of(kit, PaneKind::Control, f.h, true, false), Props::at(f.x, f.y));
                *slot = Some((layer, f));
            }
        }
        Ok(())
    }

    fn make_sheet(&mut self, kit: &mut Kit, p: &Page, item: usize) -> std::io::Result<Sheet> {
        let z = self.z + 30;
        let it = p.item(item);
        let (ink, ink2) = (kit.ui.look.ink(), kit.ui.look.ink2());
        let colour = calendar_colour(kit, p.calendar_of(&it.ev));
        let scale = kit.text_scale.clamp(1.0, 1.4);
        let sw = (820.0 * scale).round();
        let pad = 40.0;
        let inner = sw - 2.0 * pad;
        let tile = 64.0;
        let title_s = style(kit, TypeRole::Title, Weight::SemiBold, ink, Align::Left);
        let row_s = style(kit, TypeRole::Label, Weight::Regular, ink, Align::Left);
        let cap_s = style(kit, TypeRole::Caption, Weight::Regular, ink2, Align::Left);
        let title_lines: Vec<String> = {
            let mut l = wrap(&mut kit.ui.fonts, &it.ev.title, title_s.ty, inner - tile - 20.0);
            if l.len() > 2 {
                l.truncate(2);
                let last = l[1].clone();
                l[1] = ellipsise(&mut kit.ui.fonts, &format!("{last}\u{2026}"), title_s.ty, inner - tile - 20.0);
            }
            l
        };
        let calendar_name = p.calendars.get(p.calendar_of(&it.ev)).map(|c| c.name.clone()).unwrap_or_default();
        let note_all = wrap(&mut kit.ui.fonts, &it.ev.note, row_s.ty, inner - 44.0);
        let when = wrap(&mut kit.ui.fonts, &p.when(item), row_s.ty, inner - 44.0);
        let place = wrap(&mut kit.ui.fonts, &it.ev.place, row_s.ty, inner - 44.0);
        let foot = wrap(&mut kit.ui.fonts, "Read-only here. Change it in the calendar's own app.", cap_s.ty, inner - 44.0);
        let close_labels = vec![Label::Word("Close".into())];
        let close_fit = segmented::fit(kit, &close_labels, TypeRole::Label, 400.0);
        let lh = line_height(row_s.ty);
        let head_h = tile.max(title_lines.len() as f32 * line_height(title_s.ty));
        let fixed = pad + head_h + 24.0 + 3.0 * 14.0 + (when.len() + place.len().max(1) + 1) as f32 * lh + foot.len() as f32 * line_height(cap_s.ty) + 20.0 + close_fit.dims.height + pad;
        let room = 1080.0 - 2.0 * 54.0;
        let note_max = (((room - fixed - 14.0) / lh).floor().max(1.0)) as usize;
        let mut note = note_all;
        if note.len() > note_max {
            note.truncate(note_max);
            let last = note[note_max - 1].clone();
            note[note_max - 1] = ellipsise(&mut kit.ui.fonts, &format!("{last}\u{2026}"), row_s.ty, inner - 44.0);
        }
        let rows_h = (when.len() + if it.ev.place.is_empty() { 0 } else { place.len() } + 1) as f32 * lh + if note.is_empty() { 0.0 } else { note.len() as f32 * lh + 14.0 } + 3.0 * 14.0;
        let sh = pad + head_h + 24.0 + rows_h + 14.0 + foot.len() as f32 * line_height(cap_s.ty) + 20.0 + close_fit.dims.height + pad;
        let (sx, sy) = (((1920.0 - sw) / 2.0).round(), ((1080.0 - sh) / 2.0).round());

        let dim = kit.ui.look.scrim();
        let scrim = kit.ui.scene.shape(1920, 1080, z, plate::solid(dim, 0.0), Props::at(0.0, 0.0));
        let pane = kit.ui.scene.glass(sw as u32, sh as u32, z + 1, glass_of(kit, PaneKind::Sheet, sh, false, false), Props::at(sx, sy));
        let tile_at = (sx + pad, sy + pad);
        let tile_layer = kit.ui.scene.shape(tile as u32, tile as u32, z + 2, plate::solid(tint(colour, 0.30), (tile * 0.28).round()), Props::at(tile_at.0, tile_at.1));
        let mut icons = Vec::new();
        let glyph = |kit: &mut Kit, name: &str, side: u32, x: f32, y: f32, ink: Rgba, icons: &mut Vec<ImageLayer>| -> std::io::Result<()> {
            if let Some(l) = icon::layer(kit, name, side, ink, z + 3, Props::at(x.round(), y.round()))? {
                icons.push(l);
            }
            Ok(())
        };
        glyph(kit, "calendar", 32, tile_at.0 + (tile - 32.0) / 2.0, tile_at.1 + (tile - 32.0) / 2.0, colour, &mut icons)?;

        let mut lines: Vec<Line> = Vec::new();
        let tx = sx + pad + tile + 20.0;
        let ty0 = sy + pad + (head_h - title_lines.len() as f32 * line_height(title_s.ty)) / 2.0;
        for (k, l) in title_lines.iter().enumerate() {
            put(&mut lines, tx, ty0 + k as f32 * line_height(title_s.ty), inner - tile - 20.0, title_s, l.clone());
        }
        let mut y = sy + pad + head_h + 24.0;
        let rx = sx + pad + 44.0;
        let icon_y = |y: f32| y + (lh - 24.0) / 2.0;
        glyph(kit, "clock", 24, sx + pad, icon_y(y), ink2, &mut icons)?;
        for l in &when {
            put(&mut lines, rx, y, inner - 44.0, row_s, l.clone());
            y += lh;
        }
        y += 14.0;
        if !it.ev.place.is_empty() {
            glyph(kit, "pin", 24, sx + pad, icon_y(y), ink2, &mut icons)?;
            for l in &place {
                put(&mut lines, rx, y, inner - 44.0, row_s, l.clone());
                y += lh;
            }
            y += 14.0;
        }
        glyph(kit, "calendar", 24, sx + pad, icon_y(y), ink2, &mut icons)?;
        put(&mut lines, rx + 22.0, y, inner - 44.0 - 22.0, row_s, calendar_name);
        let dot = kit.ui.scene.shape(14, 14, z + 3, plate::solid(colour, 7.0), Props::at(rx, (y + (lh - 14.0) / 2.0).round()));
        y += lh + 14.0;
        if !note.is_empty() {
            glyph(kit, "file-text", 24, sx + pad, icon_y(y), ink2, &mut icons)?;
            for l in &note {
                put(&mut lines, rx, y, inner - 44.0, row_s, l.clone());
                y += lh;
            }
            y += 14.0;
        }
        glyph(kit, "lock", 20, sx + pad + 2.0, y + (line_height(cap_s.ty) - 20.0) / 2.0, kit.ui.look.ink3(), &mut icons)?;
        for l in &foot {
            put(&mut lines, rx, y, inner - 44.0, cap_s, l.clone());
            y += line_height(cap_s.ty);
        }
        y += 20.0;
        let mut words = Words::new(kit, Frame::new(0.0, 0.0, 1920.0, 1080.0), z + 4, lines)?;
        words.set_props(Props::at(0.0, 0.0));
        let mut close = Segmented::new(kit, None, (sx + sw - pad - close_fit.tray, y.round()), z + 8, segmented::Spec { labels: close_labels, ask: Ask::Equal(close_fit.tray), role: TypeRole::Label, dimmed: false })?;
        close.set(kit, segmented::State { chosen: None, cursor: Some(0), hover: None }, true)?;
        Ok(Sheet { item, _scrim: scrim, _pane: pane, _tile: tile_layer, _dot: Some(dot), _icons: icons, _words: words, _close: close })
    }
}
