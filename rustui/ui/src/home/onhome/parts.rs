//! Where the parts of one item are inside its cell: the glyph, the switch, the lines of words. Pure, so that no two of them overlap at any
//! text size is a thing a test holds, not a thing a screenshot is looked at for.

use super::layout::{Face, HIT_MIN, Metrics, STACK_GAP, Size, Style};
use ui::geometry::Frame;

/// How the contents of a cell are arranged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// The glyph above the words.
    Stacked,
    /// The glyph beside the words (a wide cell, or a cell too low for the glyph to be above).
    Compact,
    /// One line, the glyph beside it.
    Mini,
    /// A large cell: a big glyph, the words large below.
    Big,
}

/// The look of an item that is `size` in a grid whose cells are of `style`.
pub fn look_of(size: Size, style: Style) -> Look {
    match (size, style) {
        (_, Style::Mini) => Look::Mini,
        (Size::Small, Style::Stacked) => Look::Stacked,
        (Size::Small, Style::Compact) => Look::Compact,
        (Size::Wide, _) => Look::Compact,
        (Size::Large, _) => Look::Big,
    }
}

/// The role of type of a line of words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Display,
    Title,
    Body,
    Label,
    Caption,
}

impl Line {
    /// The height of a line of this role.
    pub fn height(self, m: &Metrics) -> f32 {
        match self {
            Line::Display => m.display,
            Line::Title => m.title,
            Line::Body => m.body,
            Line::Label => m.label,
            Line::Caption => m.caption,
        }
    }
}

/// The roles of the two lines of an item in a cell `h` high: the reading of a sensor is as large as the cell holds (never larger than a
/// glyph and a line under it need), the name of a lamp is a label, and a large cell has larger type.
pub fn lines_of(look: Look, headline: bool, h: f32, m: &Metrics) -> (Line, Line) {
    let g = glyph_side(look, headline, m);
    let fits = |main: Line, second: Line| match look {
        Look::Stacked | Look::Big => h >= 2.0 * m.pad_y + g + 4.0 + main.height(m) + second.height(m),
        Look::Compact => h >= 2.0 * m.pad_y + main.height(m) + second.height(m),
        Look::Mini => false,
    };
    match look {
        Look::Big if headline && fits(Line::Display, Line::Body) => (Line::Display, Line::Body),
        Look::Big if headline && fits(Line::Title, Line::Body) => (Line::Title, Line::Body),
        Look::Big if fits(Line::Title, Line::Body) => (Line::Title, Line::Body),
        Look::Big => (Line::Label, Line::Caption),
        Look::Stacked | Look::Compact if headline && fits(Line::Title, Line::Caption) => (Line::Title, Line::Caption),
        Look::Mini => (Line::Label, Line::Caption),
        _ => (Line::Label, Line::Caption),
    }
}

/// What the parts are made of: the sizes the type and the switch have.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sizes {
    /// The line height of the first line (the name, or the reading of a sensor) and of the second.
    pub main: f32,
    pub second: f32,
    /// The switch at its full size, if the item has one.
    pub switch: Option<(f32, f32)>,
    /// Whether the first line is the reading and not the name.
    pub headline: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Parts {
    pub glyph: Frame,
    pub switch: Option<Frame>,
    pub main: Frame,
    pub second: Frame,
}

/// The side of the glyph in a look: smaller where the reading is the headline, larger in a large cell.
pub fn glyph_side(look: Look, headline: bool, m: &Metrics) -> f32 {
    let g = m.glyph;
    match look {
        Look::Big => (g * 1.5).round(),
        Look::Mini => (g * 0.8).round().max(24.0),
        _ if headline => (g * 0.75).round(),
        _ => g,
    }
}

/// How far a glyph's drawing stands in from the edge of its box: a line icon on a 24 grid keeps 3 units clear all round.
pub fn optical(g: f32) -> f32 {
    (g / 8.0).round()
}

/// The parts of a cell of `w` by `h`, on one grid: what is seen of the glyph, the left edge of the words and the right edge of a switch stand
/// the cell's inset (`pad_x`) from its sides, and the glyph and the switch share one centre line. The glyph's box is moved out by what its
/// drawing keeps clear ([`optical`]) so that it is the drawing that stands on the grid.
pub fn parts(look: Look, w: f32, h: f32, s: &Sizes, m: &Metrics) -> Parts {
    let (px, py) = (m.pad_x, m.pad_y);
    let g = glyph_side(look, s.headline, m);
    let o = optical(g);
    let gap = 14.0;
    // a switch smaller where the full one would meet the glyph: two thirds above the words (it is a mark in a corner, not a control to aim
    // at), three quarters where a cell is large, the full size only beside the words with room
    let switch_size = |room: f32, scale: f32| s.switch.map(|(sw, sh)| if scale >= 1.0 && sw <= room { (sw, sh) } else { ((sw * scale.min(0.75)).round(), (sh * scale.min(0.75)).round()) });
    match look {
        Look::Stacked | Look::Big => {
            let glyph = Frame::new(px - o, px - o, g, g);
            let sw = switch_size(w, if look == Look::Big { 0.75 } else { 2.0 / 3.0 });
            let centre = glyph.y + g / 2.0;
            let switch = sw.map(|(sw, sh)| Frame::new(w - px - sw, (centre - sh / 2.0).floor(), sw, sh));
            let second = Frame::new(px, h - py - s.second, w - 2.0 * px, s.second);
            let main = Frame::new(px, second.y - s.main, w - 2.0 * px, s.main);
            Parts { glyph, switch, main, second }
        }
        Look::Compact => {
            let glyph = Frame::new(px - o, ((h - g) / 2.0).floor(), g, g);
            let x = px + g - 2.0 * o + gap;
            let room = w - x - px;
            let sw = switch_size(room / 2.0, 1.0);
            let tw = room - sw.map_or(0.0, |(sw, _)| sw + gap);
            let block = s.main + s.second;
            let y = ((h - block) / 2.0).floor();
            let switch = sw.map(|(sw, sh)| Frame::new(w - px - sw, ((h - sh) / 2.0).floor(), sw, sh));
            Parts { glyph, switch, main: Frame::new(x, y, tw, s.main), second: Frame::new(x, y + s.main, tw, s.second) }
        }
        Look::Mini => {
            let glyph = Frame::new(px - o, ((h - g) / 2.0).floor(), g, g);
            let x = px + g - 2.0 * o + gap;
            let room = w - x - px;
            let sw = switch_size(room / 2.0, 1.0);
            let tw = room - sw.map_or(0.0, |(sw, _)| sw + gap);
            let switch = sw.map(|(sw, sh)| Frame::new(w - px - sw, ((h - sh) / 2.0).floor(), sw, sh));
            let main = Frame::new(x, ((h - s.main) / 2.0).floor(), tw, s.main);
            Parts { glyph, switch, main, second: Frame::new(x, main.bottom(), tw, 0.0) }
        }
    }
}

// ---- layout C: the glyph at the left, the words and the read-outs of a card beside or under it

/// The air between the glyph and its words.
pub const GAP: f32 = 14.0;

/// Where the block of words stands in a cell that is higher than it: the middle (a small card), the top (a large one, with read-outs under
/// the words), or the bottom (over a picture).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    Middle,
    Top,
    Bottom,
}

/// The words of a card: the room's name as a caption (none in a room view, or for a thing with no room), the name, the state.
#[derive(Clone, Copy, Debug)]
pub struct Words<'a> {
    pub caption: Option<&'a str>,
    pub name: &'a str,
    pub state: &'a str,
}

/// The width of a run of text in a role of type (semi-bold or not), in pixels: what the kit measures. The caption is measured in capitals.
pub type Measure<'a> = &'a dyn Fn(Line, bool, &str) -> f32;

/// The glyph and the words of a card, each where it stands in the cell; the cell is `height` high, which is more than it was where the words
/// needed a taller row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Header {
    pub glyph: Frame,
    /// None where the cell has no room for a caption, or there is none.
    pub caption: Option<Frame>,
    pub name: Frame,
    /// None where the cell is too low for it.
    pub state: Option<Frame>,
    /// The role of the name: the label, or the one step smaller the theme has where the cell was too narrow for it at its size.
    pub name_line: Line,
    pub caption_lines: u8,
    pub name_lines: u8,
    /// Some of the words end in an ellipsis: the fit failed in every other way.
    pub cut: bool,
    pub height: f32,
}

/// How many lines (at most `max`) a text takes in `room`, or none where a word is wider than the room or there would be more.
fn wrap(text: &str, room: f32, max: u8, width: &dyn Fn(&str) -> f32) -> Option<u8> {
    if text.is_empty() {
        return Some(0);
    }
    if width(text) <= room {
        return Some(1);
    }
    let (mut lines, mut line) = (1u8, String::new());
    for word in text.split_whitespace() {
        if width(word) > room {
            return None;
        }
        let joined = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
        if width(&joined) <= room {
            line = joined;
        } else {
            lines += 1;
            if lines > max {
                return None;
            }
            line = word.to_owned();
        }
    }
    Some(lines)
}

/// The glyph and the words of a card `w` by `h` (at most `h_max` where a taller row is allowed), the right `reserve` of it kept for read-outs.
///
/// Smart fit, in this order: the name and the caption wrap to two lines; the name takes the theme's next smaller step (never when the person
/// has made the text larger); the row is made taller, up to `h_max`; the caption, then the state, are left off where the cell has no room even
/// for them; and only when the words still do not fit do they end in an ellipsis ([`Header::cut`]). The glyph is centred on the cell in the
/// middle, else on the block of words.
#[allow(clippy::too_many_arguments)]
pub fn header(words: Words, w: f32, h: f32, h_max: f32, reserve: f32, anchor: Anchor, m: &Metrics, measure: Measure) -> Header {
    let (px, py) = (m.pad_x, m.pad_y);
    let g = m.glyph;
    let o = optical(g);
    let x = px + g - 2.0 * o + GAP;
    let tw = (w - x - px - reserve).max(1.0);
    // the middle of a cell may stand closer to the edges than the padding when the cell is low; a block with read-outs or a picture does not
    let pad = if anchor == Anchor::Middle { (py * 0.67).round() } else { py };
    let caption = words.caption.map(str::to_uppercase);
    let roles: &[Line] = if m.scale > 1.0 { &[Line::Label] } else { &[Line::Label, Line::Caption] };
    let smallest = roles[roles.len() - 1];
    let state_cut = measure(Line::Caption, false, words.state) > tw;
    let variants: &[(bool, bool)] = if caption.is_some() { &[(true, true), (false, true), (false, false)] } else { &[(false, true), (false, false)] };
    struct Pick {
        caption: bool,
        state: bool,
        role: Line,
        cl: u8,
        nl: u8,
        cut: bool,
    }
    let block = |p: &Pick| f32::from(p.cl) * m.caption + f32::from(p.nl) * p.role.height(m) + if p.state { m.caption } else { 0.0 };
    let pick = |c: bool, s: bool, role: Line| -> Option<Pick> {
        let cl = match (&caption, c) {
            (Some(t), true) => wrap(t, tw, 2, &|s| measure(Line::Caption, false, s))?,
            _ => 0,
        };
        let nl = wrap(words.name, tw, 2, &|s| measure(role, true, s))?;
        Some(Pick { caption: c && caption.is_some(), state: s && !words.state.is_empty(), role, cl, nl, cut: false })
    };
    let place = |p: Pick, height: f32| -> Header {
        let b = block(&p);
        let y0 = match anchor {
            Anchor::Middle => ((height - b) / 2.0).floor(),
            Anchor::Top => py,
            Anchor::Bottom => (height - py - b).floor(),
        }
        .max(0.0);
        let caption = p.caption.then(|| Frame::new(x, y0, tw, f32::from(p.cl) * m.caption));
        let name_y = y0 + f32::from(p.cl) * m.caption;
        let name = Frame::new(x, name_y, tw, f32::from(p.nl) * p.role.height(m));
        let state = p.state.then(|| Frame::new(x, name.bottom(), tw, m.caption));
        let gy = match anchor {
            Anchor::Middle => ((height - g) / 2.0).floor(),
            _ => (y0 + (b - g) / 2.0).floor(),
        };
        Header {
            glyph: Frame::new(px - o, gy.clamp(0.0, (height - g).max(0.0)), g, g),
            caption,
            name,
            state,
            name_line: p.role,
            caption_lines: p.cl,
            name_lines: p.nl,
            cut: p.cut || (p.state && state_cut),
            height,
        }
    };
    for &(c, s) in variants {
        for &role in roles {
            if let Some(p) = pick(c, s, role)
                && block(&p) + 2.0 * pad <= h
            {
                return place(p, h);
            }
        }
        if let Some(p) = pick(c, s, smallest)
            && block(&p) + 2.0 * pad <= h_max
        {
            let taller = (block(&p) + 2.0 * py).min(h_max).max(h);
            return place(p, taller);
        }
    }
    // nothing fits whole: the words that are too long end in an ellipsis, on as many lines as the cell has room for
    for &(c, s) in variants {
        let cl = match (&caption, c) {
            (Some(t), true) => wrap(t, tw, 2, &|s| measure(Line::Caption, false, s)).unwrap_or(1),
            _ => 0,
        };
        let fits = wrap(words.name, tw, 2, &|s| measure(smallest, true, s));
        for nl in [2u8, 1] {
            let p = Pick { caption: c && caption.is_some(), state: s && !words.state.is_empty(), role: smallest, cl, nl: fits.map_or(nl, |f| f.min(nl)), cut: fits.is_none() || fits.is_some_and(|f| f > nl) };
            let last = !c && !s && nl == 1;
            if block(&p) + 2.0 * pad <= h_max || last {
                let taller = (block(&p) + 2.0 * py).min(h_max).max(h);
                return place(p, taller);
            }
        }
    }
    unreachable!("the last variant at one line is always placed")
}

/// What a card shows beside its words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Readout {
    Brightness,
    Swatches,
    Speed,
    /// The switch graphic of a plug.
    Switch,
    /// The big target temperature.
    Target,
    /// The temperature and humidity now.
    Current,
    Modes,
    Trend,
    Chart,
    /// A camera's live picture: the whole card, the words over it.
    Picture,
}

impl Readout {
    /// Whether the pointer acts on it: a press that starts on it never toggles the card or opens its pop-up.
    pub fn live(self) -> bool {
        matches!(self, Readout::Brightness | Readout::Swatches | Readout::Speed | Readout::Switch | Readout::Modes)
    }
}

/// A read-out in the cell: what is drawn, and where the pointer acts on it (live ones; at least [`HIT_MIN`] each way, inside the cell).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub kind: Readout,
    pub shape: Frame,
    pub hit: Option<Frame>,
}

/// A card as it stands in its cell: the glyph and the words, the read-outs, and the height the cell takes.
#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub header: Header,
    pub spots: Vec<Spot>,
    pub height: f32,
}

/// The box that answers the pointer for a control drawn in `shape`: at least [`HIT_MIN`] each way about its centre, kept inside `bounds`.
fn hit_of(shape: Frame, bounds: Frame) -> Frame {
    let (w, h) = (shape.w.max(HIT_MIN).min(bounds.w), shape.h.max(HIT_MIN).min(bounds.h));
    let x = (shape.x + shape.w / 2.0 - w / 2.0).clamp(bounds.x, (bounds.right() - w).max(bounds.x));
    let y = (shape.y + shape.h / 2.0 - h / 2.0).clamp(bounds.y, (bounds.bottom() - h).max(bounds.y));
    Frame::new(x.floor(), y.floor(), w.ceil(), h.ceil())
}

fn spot(kind: Readout, shape: Frame, cell: Frame) -> Spot {
    Spot { kind, shape, hit: kind.live().then(|| hit_of(shape, cell)) }
}

/// The segment of a row of `n` equal ones in `shape` that the point at `x` is over (a swatch, a speed, a mode), the ends holding what lies
/// beyond them.
pub fn segment_at(shape: Frame, n: usize, x: f32) -> Option<usize> {
    (n > 0).then(|| (((x - shape.x) / shape.w.max(1.0) * n as f32).floor().max(0.0) as usize).min(n - 1))
}

/// How far along a bar in `shape` the point at `x` is, 0 to 1: a drag past either end holds the end.
pub fn level_at(shape: Frame, x: f32) -> f32 {
    ((x - shape.x) / shape.w.max(1.0)).clamp(0.0, 1.0)
}

/// The card of `face` at `size` in a cell `w` by `h` (a row may be made up to `h_max` high): the glyph, the words and the read-outs of the size.
///
/// Small: the glyph and the words. Wide: a read-out at the right, vertically centred, the words in the rest (a light's brightness bar, a
/// plug's switch, a fan's speed row, a thermostat's target, a sensor's trend; a camera's picture is the whole card, the words over its
/// bottom). Large: the words at the top and the read-outs under them (a light's bar and swatches, a thermostat's target, current reading and
/// modes, a sensor's chart); a camera's picture bigger. Cover, lock, media and plain things have only the glyph and the words.
///
/// The height is what the cell takes: the cell's own, or what the words and read-outs need. A large cell lower than [`Metrics::large_h`] is
/// never given (`layout::fit`); one lower than its words cannot be drawn whole.
#[allow(clippy::too_many_arguments)]
pub fn cell(face: Face, size: Size, words: Words, w: f32, h: f32, h_max: f32, m: &Metrics, measure: Measure) -> Cell {
    let (px, py) = (m.pad_x, m.pad_y);
    let finish = |header: Header, spots: Vec<Spot>, height: f32| Cell { header, spots, height };
    match (face, size) {
        (Face::Camera, Size::Wide | Size::Large) => {
            let header = header(words, w, h, h_max, 0.0, Anchor::Bottom, m, measure);
            let height = header.height;
            let shape = Frame::new(0.0, 0.0, w, height);
            finish(header, vec![spot(Readout::Picture, shape, shape)], height)
        }
        (Face::Light | Face::Plug | Face::Fan | Face::Thermostat | Face::Number, Size::Wide) => {
            let (zw, sh, kind) = match face {
                Face::Light => ((w * 0.34).round(), m.bar_h(), Readout::Brightness),
                Face::Plug => ((m.glyph * 1.9).round(), (m.glyph * 1.1).round(), Readout::Switch),
                Face::Fan => ((w * 0.40).round(), m.seg_h(), Readout::Speed),
                Face::Thermostat => ((m.title * 2.4).round(), m.title, Readout::Target),
                _ => ((w * 0.30).round(), m.seg_h(), Readout::Trend),
            };
            let header = header(words, w, h, h_max, zw + GAP, Anchor::Middle, m, measure);
            let height = header.height;
            let shape = Frame::new(w - px - zw, ((height - sh) / 2.0).floor(), zw, sh);
            finish(header, vec![spot(kind, shape, Frame::new(0.0, 0.0, w, height))], height)
        }
        (Face::Light | Face::Thermostat | Face::Number, Size::Large) => {
            let (below, reserve) = match face {
                Face::Light => (m.bar_h() + STACK_GAP + m.swatch_row_h(), 0.0),
                Face::Thermostat => (m.body + STACK_GAP + m.seg_h(), (m.title * 2.4).round() + GAP),
                _ => (m.chart_min_h(), 0.0),
            };
            let head = header(words, w, h - below - STACK_GAP, h_max - below - STACK_GAP, reserve, Anchor::Top, m, measure);
            let height = head.height + below + STACK_GAP;
            let cell = Frame::new(0.0, 0.0, w, height);
            let inner = w - 2.0 * px;
            let spots = match face {
                Face::Light => {
                    let swatches = Frame::new(px, height - py - m.swatch_row_h(), inner, m.swatch_row_h());
                    let bar = Frame::new(px, swatches.y - STACK_GAP - m.bar_h(), inner, m.bar_h());
                    vec![spot(Readout::Brightness, bar, cell), spot(Readout::Swatches, swatches, cell)]
                }
                Face::Thermostat => {
                    let modes = Frame::new(px, height - py - m.seg_h(), inner, m.seg_h());
                    let current = Frame::new(px, modes.y - STACK_GAP - m.body, inner, m.body);
                    let target = Frame::new(w - px - (reserve - GAP), py, reserve - GAP, m.title);
                    vec![spot(Readout::Target, target, cell), spot(Readout::Current, current, cell), spot(Readout::Modes, modes, cell)]
                }
                _ => {
                    let top = head.state.map_or(head.name.bottom(), |s| s.bottom()) + STACK_GAP;
                    vec![spot(Readout::Chart, Frame::new(px, top, inner, height - py - top), cell)]
                }
            };
            finish(head, spots, height)
        }
        _ => {
            let header = header(words, w, h, h_max, 0.0, Anchor::Middle, m, measure);
            let height = header.height;
            finish(header, Vec::new(), height)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overlaps(a: Frame, b: Frame) -> bool {
        a.w > 0.0 && a.h > 0.0 && b.w > 0.0 && b.h > 0.0 && a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
    }

    /// Every look of every kind of cell at both text sizes: the parts are inside the cell with the cell's own padding, none overlaps another
    /// and the words have a width to be in.
    #[test]
    fn no_part_of_an_item_overlaps_another_or_leaves_its_cell_at_any_text_size() {
        for scale in [1.0f32, 1.5, 2.0] {
            let m = Metrics::nominal(scale);
            for (look, w, h) in [(Look::Stacked, 154.0, 160.0), (Look::Stacked, 196.0, 188.0), (Look::Stacked, 150.0, m.stacked_h()), (Look::Compact, 254.0, m.compact_h()), (Look::Compact, 404.0, 160.0), (Look::Mini, 300.0, m.mini_h()), (Look::Big, 404.0, 328.0), (Look::Big, 320.0, 300.0)] {
                for switch in [None, Some((84.0, 48.0))] {
                    for headline in [false, true] {
                        let (w, h) = (w * scale.min(1.5), h.max(match look { Look::Stacked => m.stacked_h(), Look::Compact => m.compact_h(), Look::Mini => m.mini_h(), Look::Big => 0.0 }));
                        let (first, second) = lines_of(look, headline, h, &m);
                        let s = Sizes { main: first.height(&m), second: second.height(&m), switch, headline };
                        let p = parts(look, w, h, &s, &m);
                        let cell = Frame::new(0.0, 0.0, w, h);
                        let tag = format!("{look:?} {w}x{h} scale {scale} switch {switch:?} headline {headline}: {p:?}");
                        let inside = |f: Frame| f.x >= -0.01 && f.y >= -0.01 && f.right() <= cell.right() + 0.01 && f.bottom() <= cell.bottom() + 0.01;
                        assert!(inside(p.glyph) && inside(p.main) && inside(p.second) && p.switch.is_none_or(inside), "{tag}");
                        assert!(p.main.w >= 20.0, "{tag}: the words need a width");
                        assert!(!overlaps(p.glyph, p.main) && !overlaps(p.glyph, p.second) && !overlaps(p.main, p.second), "{tag}");
                        if let Some(sw) = p.switch {
                            assert!(!overlaps(sw, p.glyph) && !overlaps(sw, p.main) && !overlaps(sw, p.second), "{tag}");
                        }
                        for f in [p.glyph, p.main, p.second] {
                            if f.w > 0.0 {
                                assert!(f.x == f.x.floor() && f.y == f.y.floor(), "{tag}: whole pixels {f:?}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_cell_has_the_look_its_size_and_the_grid_give_it() {
        assert_eq!(look_of(Size::Small, Style::Stacked), Look::Stacked);
        assert_eq!(look_of(Size::Small, Style::Compact), Look::Compact);
        assert_eq!(look_of(Size::Wide, Style::Stacked), Look::Compact);
        assert_eq!(look_of(Size::Large, Style::Stacked), Look::Big);
        assert_eq!(look_of(Size::Large, Style::Mini), Look::Mini);
    }

    /// What is seen of the glyph, the left edge of the words and the right edge of a switch stand the same inset from the sides of a cell, the
    /// switch is centred on the glyph, and the switch is a mark smaller than the glyph's row is high.
    #[test]
    fn the_glyph_the_words_and_the_switch_stand_on_one_grid() {
        for scale in [1.0f32, 1.5, 2.0] {
            let m = Metrics::nominal(scale);
            for (look, w, h) in [(Look::Stacked, 162.0 * scale.min(1.5), m.stacked_h() + 20.0), (Look::Big, 340.0, 330.0)] {
                let (first, second) = lines_of(look, false, h, &m);
                let s = Sizes { main: first.height(&m), second: second.height(&m), switch: Some((95.0, 54.0)), headline: false };
                let p = parts(look, w, h, &s, &m);
                let o = optical(p.glyph.w);
                let tag = format!("{look:?} scale {scale}: {p:?}");
                assert_eq!(p.glyph.x + o, m.pad_x, "{tag}: the drawing of the glyph stands where the words start");
                assert_eq!(p.glyph.y + o, m.pad_x, "{tag}: and as far from the top as from the side");
                assert_eq!(p.main.x, m.pad_x, "{tag}");
                let sw = p.switch.expect("a switch");
                assert_eq!(sw.right(), w - m.pad_x, "{tag}: the switch ends the same inset from the other side");
                assert!((sw.y + sw.h / 2.0 - (p.glyph.y + p.glyph.h / 2.0)).abs() <= 0.5, "{tag}: one centre line");
                assert!(sw.h < p.glyph.h, "{tag}: a mark, not a control");
            }
        }
    }

    // ---- layout C

    use super::super::layout::{self, Grid};

    /// A stand-in for the kit's measure: an average advance in ems, wider for capitals and for semi-bold.
    fn fake<'a>(m: &'a Metrics) -> impl Fn(Line, bool, &str) -> f32 + 'a {
        move |line, bold, text| {
            let em = line.height(m) / 1.4;
            text.chars().map(|c| em * if c == ' ' { 0.3 } else if c.is_uppercase() { 0.68 } else { 0.54 } * if bold { 1.06 } else { 1.0 }).sum()
        }
    }

    /// What the owner's house calls things. A name too long for two lines at the narrowest cell ends in an ellipsis; these do not.
    const NAMES: [&str; 4] = ["Nitin's Office", "Dining Room", "Front Door Light", "Back Door Camera"];

    fn content_of(cols: i64, rows: i64) -> (f32, f32) {
        let col = (1792.0 - 11.0 * 20.0) / 12.0;
        let (w, h) = (cols as f32 * col + (cols - 1) as f32 * 20.0, rows as f32 * 37.0 + (rows - 1) as f32 * 20.0);
        ((w - 64.0).floor(), (h - 56.0).floor())
    }

    fn all_parts(h: &Header) -> Vec<Frame> {
        [Some(h.glyph), h.caption, Some(h.name), h.state].into_iter().flatten().collect()
    }

    /// The seen part of the glyph stands in from its box; the drawing is what must not meet the words.
    fn seen(g: Frame) -> Frame {
        let o = optical(g.w);
        Frame::new(g.x + o, g.y + o, g.w - 2.0 * o, g.h - 2.0 * o)
    }

    #[test]
    fn a_long_name_wraps_first_then_shrinks_a_step_then_makes_the_row_taller_and_ends_in_an_ellipsis_last() {
        let m = Metrics::nominal(1.0);
        let measure = fake(&m);
        let name = "Front Door Light";
        let narrow = 2.0 * m.pad_x + m.glyph + GAP + 190.0;
        let words = Words { caption: None, name, state: "On" };
        // on one line it fits at a wide cell: nothing is done to it
        let wide = header(words, 400.0, 100.0, 300.0, 0.0, Anchor::Middle, &m, &measure);
        assert_eq!((wide.name_lines, wide.name_line, wide.height, wide.cut), (1, Line::Label, 100.0, false));
        // too wide for one line: two, at the same size, in the same row
        let wrapped = header(words, narrow, 130.0, 300.0, 0.0, Anchor::Middle, &m, &measure);
        assert_eq!((wrapped.name_lines, wrapped.name_line, wrapped.height, wrapped.cut), (2, Line::Label, 130.0, false), "{wrapped:?}");
        // two lines at the label do not fit the row, at the next step they do: the text shrinks, the row stays
        let shrunk = header(words, narrow, 120.0, 300.0, 0.0, Anchor::Middle, &m, &measure);
        assert_eq!((shrunk.name_lines, shrunk.name_line, shrunk.height, shrunk.cut), (2, Line::Caption, 120.0, false), "{shrunk:?}");
        // not even then: the row is made taller, at the smaller text
        let taller = header(words, narrow, 100.0, 300.0, 0.0, Anchor::Middle, &m, &measure);
        assert!(taller.height > 100.0 && taller.height <= 300.0 && taller.name_line == Line::Caption && !taller.cut, "{taller:?}");
        // no taller row to be had: the caption and the state go before the name is cut, and a word that cannot be broken is cut last
        let capped = header(Words { caption: Some("Living Room"), ..words }, narrow, 100.0, 100.0, 0.0, Anchor::Middle, &m, &measure);
        assert!(capped.caption.is_none() && capped.height == 100.0 && !capped.cut, "the caption is left off where there is no room: {capped:?}");
        let cut = header(Words { name: "Supercalifragilisticexpialidocious", ..words }, narrow, 100.0, 100.0, 0.0, Anchor::Middle, &m, &measure);
        assert!(cut.cut && cut.name.w <= narrow, "{cut:?}");
    }

    #[test]
    fn text_the_person_made_larger_is_never_shrunk() {
        let m = Metrics::nominal(2.0);
        let measure = fake(&m);
        let narrow = 2.0 * m.pad_x + m.glyph + GAP + 360.0;
        for h in [150.0f32, 250.0, 320.0] {
            let p = header(Words { caption: Some("Living Room"), name: "Front Door Light", state: "On" }, narrow, h, 330.0, 0.0, Anchor::Middle, &m, &measure);
            assert_eq!(p.name_line, Line::Label, "{h}: {p:?}");
        }
    }

    /// Spec 4: the glyph, the room, the name (two lines) and the state at every card size, at 100% and 200% text, over real names: nothing
    /// overlaps, everything is inside the cell, no text is cut, and no row is made taller than the view holds.
    #[test]
    fn no_part_overlaps_another_and_no_text_is_cut_at_every_card_size() {
        let mut taller = 0;
        for scale in [1.0f32, 2.0] {
            let m = Metrics::nominal(scale);
            let measure = fake(&m);
            for cols in 3..=6i64 {
                for rows in 3..=9i64 {
                    let (w, h) = content_of(cols, rows);
                    let g: Grid = layout::grid(w, h, true, &m);
                    for size in [Size::Small, Size::Wide] {
                        let size = layout::fit(size, &g);
                        let (cw, ch) = g.cell_of(size);
                        for name in NAMES {
                            for caption in [Some("Living Room"), None] {
                                let words = Words { caption, name, state: "On \u{b7} 60%" };
                                let p = header(words, cw, ch, g.bounds().h, 0.0, Anchor::Middle, &m, &measure);
                                let tag = format!("scale {scale} card {cols}x{rows} {size:?} {name:?} {caption:?}: {p:?} in {cw}x{ch}");
                                // a card lower or narrower than layout C's least (200% text in a small card) is the editor's to refuse
                                let holds = g.style == Style::Compact && cw >= m.glyph + 2.0 * m.pad_x + m.min_w;
                                assert!(!p.cut || !holds, "{tag}");
                                assert!(p.height >= ch && p.height <= g.bounds().h.max(ch), "{tag}: height");
                                if p.height > ch {
                                    taller += 1;
                                }
                                let cell = Frame::new(0.0, 0.0, cw, p.height);
                                let parts = all_parts(&p);
                                for f in &parts {
                                    assert!(f.x >= 0.0 && f.y >= 0.0 && f.right() <= cell.right() + 0.01 && f.bottom() <= cell.bottom() + 0.01, "{tag}: {f:?} inside");
                                }
                                let (gl, rest) = (seen(p.glyph), &parts[1..]);
                                for (i, a) in rest.iter().enumerate() {
                                    assert!(a.x >= gl.right(), "{tag}: the words start clear of the glyph");
                                    for b in &rest[i + 1..] {
                                        assert!(a.bottom() <= b.y + 0.01 || b.bottom() <= a.y + 0.01, "{tag}: {a:?} meets {b:?}");
                                    }
                                }
                                assert_eq!(p.name.h, f32::from(p.name_lines) * p.name_line.height(&m), "{tag}");
                                if scale > 1.0 {
                                    assert_eq!(p.name_line, Line::Label, "{tag}: never shrunk");
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(taller > 0, "some row is made taller for its words");
    }

    #[test]
    fn a_camera_has_its_words_over_the_bottom_of_a_picture_that_is_the_whole_card() {
        let m = Metrics::nominal(1.0);
        let measure = fake(&m);
        let words = Words { caption: Some("Outside"), name: "Back Door Camera", state: "Live" };
        let c = cell(Face::Camera, Size::Wide, words, 508.0, 140.0, 300.0, &m, &measure);
        let pic = c.spots[0];
        assert_eq!((pic.kind, pic.hit), (Readout::Picture, None));
        assert_eq!(pic.shape, Frame::new(0.0, 0.0, 508.0, c.height));
        let h = c.header;
        assert!(h.state.unwrap().bottom() <= c.height - m.pad_y + 0.01, "the words stand above the bottom padding");
        assert_eq!(h.state.unwrap().bottom(), c.height - m.pad_y, "and stand at the bottom of the card: {h:?}");
    }

    /// Every read-out of every kind at the sizes it is offered, at both text sizes and every card size: inside the cell, clear of the glyph
    /// and the words, its pointer area at least the pointer's size (the cell's, where that is less), covering it, and no two pointer areas meet.
    #[test]
    fn read_outs_stand_clear_of_the_words_and_answer_the_pointer_where_they_are_live() {
        let expect = |face: Face, size: Size| -> Vec<Readout> {
            use Readout::*;
            match (face, size) {
                (Face::Camera, Size::Wide | Size::Large) => vec![Picture],
                (Face::Light, Size::Wide) => vec![Brightness],
                (Face::Light, Size::Large) => vec![Brightness, Swatches],
                (Face::Plug, Size::Wide) => vec![Switch],
                (Face::Fan, Size::Wide) => vec![Speed],
                (Face::Thermostat, Size::Wide) => vec![Target],
                (Face::Thermostat, Size::Large) => vec![Target, Current, Modes],
                (Face::Number, Size::Wide) => vec![Trend],
                (Face::Number, Size::Large) => vec![Chart],
                _ => vec![],
            }
        };
        let faces = [Face::Light, Face::Plug, Face::Fan, Face::Thermostat, Face::Number, Face::Camera, Face::Cover, Face::Lock, Face::Media, Face::Plain];
        let mut live = 0;
        for scale in [1.0f32, 2.0] {
            let m = Metrics::nominal(scale);
            let measure = fake(&m);
            for cols in 3..=6i64 {
                for rows in 3..=9i64 {
                    let (w, h) = content_of(cols, rows);
                    let g = layout::grid(w, h, true, &m);
                    for face in faces {
                        for &offered in face.offers() {
                            let size = layout::fit(offered, &g);
                            if size != offered {
                                continue;
                            }
                            let (cw, ch) = g.cell_of(size);
                            let words = Words { caption: Some("Living Room"), name: "Front Door Light", state: "On \u{b7} 60%" };
                            let c = cell(face, size, words, cw, ch, g.bounds().h, &m, &measure);
                            let tag = format!("scale {scale} card {cols}x{rows} {face:?} {size:?}: {c:?} in {cw}x{ch}");
                            assert_eq!(c.spots.iter().map(|s| s.kind).collect::<Vec<_>>(), expect(face, size), "{tag}");
                            assert!(c.height >= ch && c.height <= g.bounds().h.max(ch) + 0.01, "{tag}: height");
                            let cellbox = Frame::new(0.0, 0.0, cw, c.height);
                            let inside = |f: Frame| f.x >= -0.01 && f.y >= -0.01 && f.right() <= cellbox.right() + 0.01 && f.bottom() <= cellbox.bottom() + 0.01;
                            let words_at = [seen(c.header.glyph)].into_iter().chain(all_parts(&c.header).into_iter().skip(1)).collect::<Vec<_>>();
                            for s in &c.spots {
                                assert!(inside(s.shape) && s.shape.w > 0.0 && s.shape.h > 0.0, "{tag}: {s:?}");
                                if s.kind != Readout::Picture {
                                    assert!(words_at.iter().all(|f| !overlaps(*f, s.shape)), "{tag}: {s:?} meets the words");
                                }
                                match s.hit {
                                    Some(hit) => {
                                        live += 1;
                                        assert!(s.kind.live() && inside(hit), "{tag}: {s:?}");
                                        assert!(hit.x <= s.shape.x + 0.01 && hit.y <= s.shape.y + 0.01 && hit.right() >= s.shape.right() - 0.01 && hit.bottom() >= s.shape.bottom() - 0.01, "{tag}: the area covers the control: {s:?}");
                                        assert!(hit.h >= HIT_MIN.min(c.height) - 0.01 && hit.w >= HIT_MIN.min(cw) - 0.01, "{tag}: {s:?}");
                                    }
                                    None => assert!(!s.kind.live(), "{tag}: {s:?}"),
                                }
                            }
                            let hits: Vec<Frame> = c.spots.iter().filter_map(|s| s.hit).collect();
                            for (i, a) in hits.iter().enumerate() {
                                for b in &hits[i + 1..] {
                                    assert!(!overlaps(*a, *b), "{tag}: two pointer areas meet");
                                }
                            }
                            if size == Size::Large && matches!(face, Face::Light | Face::Thermostat | Face::Number) {
                                assert!(c.height <= g.bounds().h, "{tag}: a large card fits the view it was offered in");
                            }
                        }
                    }
                }
            }
        }
        assert!(live > 0);
    }

    #[test]
    fn a_point_along_a_bar_or_a_row_is_a_level_or_a_segment_and_the_ends_hold() {
        let bar = Frame::new(100.0, 20.0, 400.0, 24.0);
        assert_eq!((level_at(bar, 100.0), level_at(bar, 300.0), level_at(bar, 500.0)), (0.0, 0.5, 1.0));
        assert_eq!((level_at(bar, -50.0), level_at(bar, 900.0)), (0.0, 1.0), "a drag past an end holds it");
        let row = Frame::new(0.0, 0.0, 300.0, 40.0);
        assert_eq!([0.0, 99.9, 100.0, 250.0, 299.9, 400.0, -30.0].map(|x| segment_at(row, 3, x)), [Some(0), Some(0), Some(1), Some(2), Some(2), Some(2), Some(0)]);
        assert_eq!(segment_at(row, 0, 10.0), None);
    }
}
