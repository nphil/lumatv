//! The pop-up of Home: one scaffold for every sheet that opens over the page (a smart-home card's, and the dock tile's). A header (an icon tile,
//! a name, a line, and at the right the power switch of a thing that has one), rows of controls under it, and a footer of icon buttons with the
//! size choice, behind a hairline.
//!
//! This module is pure and knows nothing of what the rows are for: a [`Spec`] says what the pop-up shows (rows with ids), [`State`] is where the
//! focus is, and what a key or the pointer does comes back as an [`Ask`] naming a row by its id, for the owner of the spec to turn into a
//! control. Up and Down go between rows, Left and Right within one; it opens on the first control that is not the header's switch. Only the row
//! in front is raised; the pointer's hover is a cue only. [`layout`] is the geometry for a type of these measures, so that what the pointer hits
//! and what is drawn ([`super::popup_surface`]) are the same frames.

use super::onhome::chart::Axis;
use super::onhome::layout::Metrics;
use crate::kit::segmented::Label;
use ui::geometry::Frame;

pub const SCREEN: (f32, f32) = (1920.0, 1080.0);
/// The room above and below the pane at the least.
const MARGIN: f32 = 54.0;
/// The most entries of a list that show at once.
pub const LIST_WINDOW: usize = 6;
/// The least a chart's plot is high: as tall as it is at the normal text size, so that a large one scrolls instead of squeezing it.
const CHART_MIN: f32 = 230.0;
/// The room between a picture's edge and the card drawn in it, as a card's own content has from its glass.
pub const THUMB_INSET: f32 = 8.0;

/// The height of the fade at an edge of a scrolling body that has more beyond it: a line of small type.
fn band_of(m: &Metrics) -> f32 {
    (m.caption * 1.2).round()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    pub head: Head,
    pub rows: Vec<Row>,
    /// What was refused, in words, for a moment: it stands in the header's line.
    pub notice: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Head {
    /// A Lucide name for the icon tile.
    pub glyph: String,
    /// The colour a lit lamp is: the tile is tinted with it.
    pub tint: Option<[u8; 3]>,
    pub name: String,
    pub line: String,
    /// The file of a picture that is the icon (an app's), drawn in the tile in place of the glyph.
    pub picture: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Swatch {
    Colour([u8; 3]),
    /// The last one: it opens the whole wheel.
    Wheel,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Btn {
    pub label: String,
    pub glyph: &'static str,
    /// Shown filled: the state a button stands for is on (a pinned card).
    pub on: bool,
}

/// A choice among a few glyphs or words that sits at the right of a bar.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub id: String,
    /// The caption over the tray.
    pub title: String,
    pub labels: Vec<Label>,
    pub chosen: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chart {
    pub from: f64,
    pub to: f64,
    pub points: Vec<(f64, f64)>,
    pub axis: Axis,
    /// What each tick of the axis says.
    pub y_labels: Vec<String>,
    pub x_labels: Vec<(f64, String)>,
    /// The lowest and the highest reading, marked.
    pub marks: Vec<(f64, f64)>,
    /// The reading the cursor is on (an index into `points`).
    pub cursor: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Timeline {
    pub from: f64,
    pub to: f64,
    pub bands: Vec<(f64, f64, String)>,
    pub x_labels: Vec<(f64, String)>,
    /// What the two states are called.
    pub legend: (String, String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    /// The switch in the header.
    Power { id: String, on: bool },
    /// A tall pill filled to `share` (nothing before the first reading), with its value inside; `stops` make a gradient of the track (the
    /// wheel's saturation and warmth).
    Slider { id: String, title: String, text: String, share: Option<f32>, tint: Option<[u8; 3]>, stops: Option<Vec<[u8; 3]>> },
    /// Round swatches and, at the right, the name of the chosen one.
    Swatches { id: String, title: String, items: Vec<Swatch>, chosen: Option<usize>, name: String },
    /// The glass slider: `on_move` picks as the cursor moves, else OK picks.
    Segments { id: String, title: String, labels: Vec<Label>, chosen: Option<usize>, on_move: bool },
    /// Small pictures to pick from, `cols` to a line, each with its name under it; the surface lays a live picture over each of the frames
    /// (`RowAt::extra`). The cursor stands on one (focus is the lit glass), and OK or a click picks it. `like` is the px of the card each picture is of, which
    /// gives the pictures its proportions; with none they are a little wider than tall.
    Thumbs { id: String, title: String, labels: Vec<String>, chosen: Option<usize>, cols: usize, like: Option<(f32, f32)> },
    /// A big number between a minus and a plus, a caption over it (a range has two) and a line under the number.
    Stepper { id: String, title: String, text: String, under: String, ends: (bool, bool) },
    /// The ring of hues, `hue` 0 to 1 clockwise from the top.
    Ring { id: String, hue: f32, tint: [u8; 3] },
    Action { id: String, label: String, danger: bool },
    /// Icon buttons in a row with a choice at the right; `rule` is a hairline above.
    Bar { id: String, buttons: Vec<Btn>, choice: Option<Choice>, rule: bool },
    /// A big reading and a small word at the far side.
    Reading { big: String, small: String },
    Facts(Vec<(String, String)>),
    Note(String),
    Chart(Chart),
    Timeline(Timeline),
    /// The camera's picture, drawn by the card's own source.
    Preview,
    /// Entries (a name and a room), one in front; OK picks it.
    List { id: String, items: Vec<(String, String)> },
}

impl Row {
    pub fn id(&self) -> Option<&str> {
        match self {
            Row::Power { id, .. } | Row::Slider { id, .. } | Row::Swatches { id, .. } | Row::Segments { id, .. } | Row::Thumbs { id, .. } | Row::Stepper { id, .. } | Row::Ring { id, .. } | Row::Action { id, .. } | Row::Bar { id, .. } | Row::List { id, .. } => Some(id),
            Row::Chart(_) => Some("chart"),
            _ => None,
        }
    }

    pub fn focusable(&self) -> bool {
        self.id().is_some()
    }

    /// How many places a Left or Right can stand on in the row.
    fn cells(&self) -> usize {
        match self {
            Row::Swatches { items, .. } => items.len(),
            Row::Segments { labels, .. } => labels.len(),
            Row::Thumbs { labels, .. } => labels.len(),
            Row::Bar { buttons, choice, .. } => buttons.len() + choice.as_ref().map_or(0, |c| c.labels.len()),
            Row::List { items, .. } => items.len(),
            _ => 1,
        }
    }

    /// Where the cursor stands as the row is entered.
    fn start(&self) -> usize {
        match self {
            Row::Swatches { chosen, .. } | Row::Segments { chosen, .. } | Row::Thumbs { chosen, .. } => chosen.unwrap_or(0),
            _ => 0,
        }
    }

    /// What the row's shape is, without its values: the surface is made again when it changes.
    pub fn shape(&self) -> String {
        match self {
            Row::Power { id, .. } | Row::Slider { id, .. } | Row::Ring { id, .. } | Row::Stepper { id, .. } | Row::Action { id, .. } => format!("{}:{id}", self.tag()),
            Row::Swatches { id, items, .. } => format!("sw:{id}:{}", items.len()),
            Row::Segments { id, labels, .. } => format!("seg:{id}:{labels:?}"),
            Row::Thumbs { id, labels, cols, like, .. } => format!("thumbs:{id}:{labels:?}:{cols}:{like:?}"),
            Row::Bar { id, buttons, choice, rule } => format!("bar:{id}:{}:{:?}:{rule}", buttons.iter().map(|b| format!("{}{}", b.label, b.glyph)).collect::<Vec<_>>().join(","), choice.as_ref().map(|c| (&c.id, &c.labels))),
            Row::Reading { .. } => "reading".into(),
            Row::Facts(f) => format!("facts:{}", f.len()),
            Row::Note(_) => "note".into(),
            Row::Chart(c) => format!("chart:{}:{}:{}:{}:{}", c.points.len(), c.from, c.to, c.y_labels.len(), c.x_labels.len()),
            Row::Timeline(t) => format!("timeline:{}:{}:{}", t.bands.len(), t.from, t.x_labels.len()),
            Row::Preview => "preview".into(),
            Row::List { id, items } => format!("list:{id}:{items:?}"),
        }
    }

    fn tag(&self) -> &'static str {
        match self {
            Row::Power { .. } => "power",
            Row::Slider { .. } => "slider",
            Row::Ring { .. } => "ring",
            Row::Stepper { .. } => "step",
            _ => "action",
        }
    }

    /// A row that is drawn whole or not at all where a scrolling body cuts it: it has layers of its own, not only shapes and words.
    fn atomic(&self) -> bool {
        matches!(self, Row::Segments { .. } | Row::Thumbs { .. } | Row::Chart(_) | Row::Timeline(_) | Row::Preview | Row::Ring { .. } | Row::Bar { .. } | Row::List { .. })
    }
}

impl Spec {
    /// The structure of the whole: a change of it is a new surface, a change of values only is not.
    pub fn shape(&self) -> String {
        format!("{}|{}|{}", self.head.glyph, self.head.name, self.rows.iter().map(Row::shape).collect::<Vec<_>>().join(";"))
    }

    fn index_of(&self, id: &str) -> Option<usize> {
        self.rows.iter().position(|r| r.id() == Some(id))
    }

    /// The row a pop-up opens on: the first control but the header's switch, else the switch.
    fn main(&self) -> Option<usize> {
        self.rows.iter().position(|r| r.focusable() && !matches!(r, Row::Power { .. })).or_else(|| self.rows.iter().position(Row::focusable))
    }
}

/// What a key or the pointer asks of the owner of the spec.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Close,
    /// Left or Right (`dir` is -1 or 1) on a slider, a stepper, the ring or the chart; the pointer's plus and minus.
    Step { id: String, dir: i32 },
    /// A cell chosen: a button, a swatch, a segment, an entry, an action, the switch.
    Pick { id: String, index: usize },
    /// The pointer is on a track, the ring or the chart at `t` (0 to 1) of the way along it; held, it follows the pointer.
    Along { id: String, t: f32 },
}

/// What the pointer holds while its button is down.
#[derive(Clone, Debug, PartialEq)]
enum Held {
    Track { row: usize },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// The row in front, by id (the rows change under it).
    pub focus: Option<String>,
    /// Where Left and Right stand in a row of cells.
    pub cursor: usize,
    /// The first entry of a list that shows.
    pub window: usize,
    /// The first row of the body that shows when the body scrolls.
    pub top: usize,
    held: Option<Held>,
    /// The row and the cell the pointer is over.
    pub hover: Option<(usize, Option<usize>)>,
}

impl State {
    pub fn new(spec: &Spec) -> Self {
        let mut s = State::default();
        s.focus_row(spec, spec.main());
        s
    }

    /// The index of the row in front.
    pub fn at(&self, spec: &Spec) -> Option<usize> {
        self.focus.as_deref().and_then(|id| spec.index_of(id)).or_else(|| spec.main())
    }

    fn focus_row(&mut self, spec: &Spec, row: Option<usize>) {
        self.focus = row.and_then(|i| spec.rows[i].id().map(str::to_owned));
        self.cursor = row.map_or(0, |i| spec.rows[i].start());
        self.window = 0;
    }

    /// The rows have changed under the cursor: it stays on the row it was on, inside it.
    pub fn fit(&mut self, spec: &Spec) {
        match self.at(spec) {
            Some(i) => {
                self.focus = spec.rows[i].id().map(str::to_owned);
                self.cursor = self.cursor.min(spec.rows[i].cells().saturating_sub(1));
                self.window = self.window.min(spec.rows[i].cells().saturating_sub(LIST_WINDOW));
            }
            None => self.focus_row(spec, spec.main()),
        }
    }

    /// Scrolls the body, when it does, by whole rows so that the row in front is whole in the view. `top` is what the layout makes of it.
    pub fn reveal(&mut self, m: &Metrics, spec: &Spec) {
        let Some(i) = self.at(spec) else { return };
        let mut lay = layout(m, spec, self.top);
        self.top = lay.top;
        if !lay.rows[i].scrolls || lay.rows[i].vis == Vis::Whole {
            return;
        }
        if i < self.top {
            // the lines of a reading or a note over a control come back with it
            let mut j = i;
            while j > 0 && !spec.rows[j - 1].focusable() && !matches!(spec.rows[j - 1], Row::Power { .. }) {
                j -= 1;
            }
            self.top = layout(m, spec, j).top;
            if layout(m, spec, self.top).rows[i].vis != Vis::Whole {
                self.top = layout(m, spec, i).top;
            }
            return;
        }
        let mut t = self.top;
        while lay.rows[i].vis != Vis::Whole && t < i {
            t += 1;
            lay = layout(m, spec, t);
        }
        self.top = lay.top;
    }

    fn neighbour(spec: &Spec, from: usize, dir: i32) -> Option<usize> {
        if dir < 0 { (0..from).rev().find(|&i| spec.rows[i].focusable()) } else { (from + 1..spec.rows.len()).find(|&i| spec.rows[i].focusable()) }
    }

    pub fn key(&mut self, spec: &Spec, name: &str) -> Option<Ask> {
        if name == "back" {
            return Some(Ask::Close);
        }
        let i = self.at(spec)?;
        let row = &spec.rows[i];
        let id = row.id()?.to_owned();
        match name {
            "up" | "down" => {
                let dir = if name == "up" { -1 } else { 1 };
                if let Row::List { items, .. } = row {
                    let to = self.cursor as i32 + dir;
                    if (0..items.len() as i32).contains(&to) {
                        self.cursor = to as usize;
                        self.window = self.window.min(self.cursor).max((self.cursor + 1).saturating_sub(LIST_WINDOW));
                        return None;
                    }
                }
                if let Row::Thumbs { labels, cols, .. } = row {
                    let to = self.cursor as i32 + dir * *cols as i32;
                    if (0..labels.len() as i32).contains(&to) {
                        self.cursor = to as usize;
                        return None;
                    }
                }
                if let Some(to) = Self::neighbour(spec, i, dir) {
                    self.focus_row(spec, Some(to));
                }
                None
            }
            "left" | "right" => {
                let dir = if name == "left" { -1 } else { 1 };
                match row {
                    Row::Power { .. } => Some(Ask::Pick { id, index: 0 }),
                    Row::Slider { .. } | Row::Stepper { .. } | Row::Ring { .. } | Row::Chart(_) => Some(Ask::Step { id, dir }),
                    Row::Swatches { .. } | Row::Segments { .. } | Row::Thumbs { .. } | Row::Bar { .. } => {
                        let to = (self.cursor as i32 + dir).clamp(0, row.cells() as i32 - 1) as usize;
                        if to == self.cursor {
                            return None;
                        }
                        self.cursor = to;
                        let picks = match row {
                            Row::Swatches { items, .. } => items.get(to) != Some(&Swatch::Wheel),
                            Row::Segments { on_move, .. } => *on_move,
                            _ => false,
                        };
                        picks.then_some(Ask::Pick { id, index: to })
                    }
                    _ => None,
                }
            }
            "ok" => match row {
                Row::Slider { .. } | Row::Ring { .. } | Row::Chart(_) => None,
                Row::Stepper { .. } | Row::Power { .. } | Row::Action { .. } => Some(Ask::Pick { id, index: 0 }),
                _ => self.pick_cell(row, self.cursor),
            },
            _ => None,
        }
    }

    /// The ask of cell `n` of a row of cells: a bar's cells run through its buttons and on into its choice.
    fn pick_cell(&self, row: &Row, n: usize) -> Option<Ask> {
        match row {
            Row::Bar { id, buttons, choice, .. } => match choice {
                Some(c) if n >= buttons.len() => Some(Ask::Pick { id: c.id.clone(), index: n - buttons.len() }),
                _ => Some(Ask::Pick { id: id.clone(), index: n }),
            },
            _ => Some(Ask::Pick { id: row.id()?.to_owned(), index: n }),
        }
    }

    /// A press at (`x`, `y`): a click outside puts the pop-up away, a control is in front and does its one thing.
    pub fn press(&mut self, spec: &Spec, lay: &Layout, x: f32, y: f32) -> Option<Ask> {
        if !lay.pane.contains(x, y) {
            return Some(Ask::Close);
        }
        let (i, part) = lay.hit(spec, x, y)?;
        let row = &spec.rows[i];
        if self.at(spec) != Some(i) {
            self.focus_row(spec, Some(i));
        }
        let id = row.id()?.to_owned();
        match row {
            Row::Slider { .. } | Row::Ring { .. } | Row::Chart(_) => {
                self.held = Some(Held::Track { row: i });
                Some(Ask::Along { id, t: lay.along(spec, i, x, y) })
            }
            Row::Stepper { .. } => match part {
                Some(0) => Some(Ask::Step { id, dir: -1 }),
                Some(1) => Some(Ask::Step { id, dir: 1 }),
                _ => None,
            },
            Row::Power { .. } | Row::Action { .. } => Some(Ask::Pick { id, index: 0 }),
            _ => {
                let n = part?;
                self.cursor = n;
                if let Row::List { .. } = row {
                    self.cursor = (self.window + n).min(row.cells() - 1);
                    return self.pick_cell(row, self.cursor);
                }
                self.pick_cell(row, n)
            }
        }
    }

    /// The pointer moves with its button down: a held track follows it wherever it goes.
    pub fn drag(&mut self, spec: &Spec, lay: &Layout, x: f32, y: f32) -> Option<Ask> {
        let Some(Held::Track { row }) = &self.held else { return None };
        let id = spec.rows.get(*row)?.id()?.to_owned();
        Some(Ask::Along { id, t: lay.along(spec, *row, x, y) })
    }

    /// The button is up. Whether something was held.
    pub fn release(&mut self) -> bool {
        self.held.take().is_some()
    }

    pub fn holding(&self) -> bool {
        self.held.is_some()
    }

    /// The pointer is over (`x`, `y`): the row and the cell under it. Whether that is another than before.
    pub fn hover(&mut self, spec: &Spec, lay: &Layout, x: f32, y: f32) -> bool {
        let now = lay.hit(spec, x, y);
        let changed = now != self.hover;
        self.hover = now;
        changed
    }
}

// ---- where it is

/// A row's frames. What `parts` and `extra` are depends on the row:
/// power: the switch; slider: the track (`extra`: the caption, the value); thumbs: the cells with the name under each (`extra`: the caption, then each
/// picture, then each name); swatches: the discs (`extra`: the name, the caption); segments:
/// the cells of the tray (`extra`: the caption); stepper: minus and plus (`extra`: the caption, the number, the line under it, the band); ring: its square; action: the pill; bar: the buttons then the choice's cells (`extra`: the choice's caption); reading: nothing (`extra`: the big, the small); facts: one cell each; note: nothing; chart: the plot (`extra`: the scale's gutter,
/// the time row); timeline: the bar (`extra`: the legend, the time row); preview: the picture; list: the entries that show.
#[derive(Clone, Debug, PartialEq)]
pub struct RowAt {
    pub frame: Frame,
    pub parts: Vec<Frame>,
    pub extra: Vec<Frame>,
    pub vis: Vis,
    /// Whether the row is one of a body that scrolls (the header and the footer are not).
    pub scrolls: bool,
}
/// How much of a row shows when the body scrolls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vis {
    Whole,
    /// Cut by the edge of the body or in the band that fades there: only what is made of plain shapes and words is drawn.
    Fading,
    Hidden,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub pane: Frame,
    pub icon: Frame,
    pub name: Frame,
    pub line: Frame,
    pub rows: Vec<RowAt>,
    pub scale: f32,
    /// The part of the pane the body's rows scroll in, when they do.
    pub view: Option<Frame>,
    /// The first row of the body that shows (the first of the body when it does not scroll).
    pub top: usize,
    /// The height of the band that fades at the top and at the foot of the view: nothing where there is no more beyond that edge.
    pub bands: (f32, f32),
}

/// The height of a tray of the glass slider, as the kit makes it (its least is the pointer's target).
pub fn tray_h(m: &Metrics) -> f32 {
    (m.label + 24.0).max(64.0).ceil()
}

fn centred(f: Frame, w: f32, h: f32) -> Frame {
    Frame::new((f.x + (f.w - w) / 2.0).round(), (f.y + (f.h - h) / 2.0).round(), w, h)
}

/// The least and the most the one row that gives way (the chart, the ring, the picture) is high.
fn flex_range(row: &Row, u: f32) -> (f32, f32) {
    match row {
        Row::Ring { .. } => ((150.0 * u).round(), (330.0 * u).round()),
        Row::Chart(_) => (CHART_MIN, (230.0 * u).round().max(CHART_MIN)),
        _ => ((120.0 * u).round(), (340.0 * u).round()),
    }
}

/// The width a button needs: its glyph, its word and air; a word is taken as wide as the widest letters make it, so that none is cut.
fn button_w(m: &Metrics, b: &Btn, u: f32) -> f32 {
    let px = m.caption / 1.4;
    ((b.label.chars().count() as f32 * px * 0.6).ceil() + (24.0 * u).round()).max((72.0 * u).round())
}

/// The line of the big number (a reading, a set point): the title's type, and at a large setting the body's, which is as big as the room is.
pub fn big(m: &Metrics) -> f32 {
    if m.scale <= 1.25 { m.title } else { m.body }
}

/// A set point's band: the number, a line under it when there is one, the room round them.
fn stepper_h(m: &Metrics, under: &str) -> f32 {
    big(m) + if under.is_empty() { 0.0 } else { m.caption + 4.0 } + 24.0
}

/// A choice's caption: the big sizes leave it out, as its glyphs say what they are and the line it takes is the chart's.
pub fn shown<'a>(m: &Metrics, title: &'a str) -> &'a str {
    if m.scale > 1.5 { "" } else { title }
}

/// The pane for a spec: at a large text setting a tall one is laid out again with less air, and one that still does not fit the screen keeps
/// its header and footer and scrolls its body by whole rows from row `top`.
pub fn layout(m: &Metrics, spec: &Spec, top: usize) -> Layout {
    for tight in [false, true] {
        let l = lay_out(m, spec, tight, None);
        if l.pane.h <= SCREEN.1 - 2.0 * MARGIN {
            return l;
        }
    }
    lay_out(m, spec, true, Some(top))
}

/// The footer: a last row of buttons behind a hairline stays where it is while the rows over it scroll.
pub fn footer_of(spec: &Spec) -> Option<usize> {
    spec.rows.len().checked_sub(1).filter(|&i| i > 0 && matches!(spec.rows[i], Row::Bar { rule: true, .. }))
}

fn lay_out(m: &Metrics, spec: &Spec, tight: bool, scroll: Option<usize>) -> Layout {
    let u = m.scale.clamp(1.0, 2.0);
    let width = (640.0 * u).round().min(1500.0);
    // the text grows with the setting, the room round it and the controls' own size only by a third of it, so that a large type still fits the screen
    let u = 1.0 + (u - 1.0) * 0.35;
    let (pad, gap) = if tight { ((18.0 * u).round(), (8.0 * u).round()) } else { ((28.0 * u).round(), (14.0 * u).round()) };
    let inner = width - 2.0 * pad;
    let icon = (64.0 * u).round();
    let head_h = icon.max(m.label + m.caption + 4.0);
    let action_h = (56.0 * u).round().max(m.label + 20.0);
    let tray = tray_h(m);
    let slider_h = (56.0 * u).round().max(m.label + 16.0);
    let entry_h = (52.0 * u).round().max(m.label + 16.0);
    let facts_h = m.caption + m.label + 6.0;
    // a bar whose buttons and choice do not share a line puts the choice on the next
    let bar_lines = |buttons: &[Btn], choice: &Option<Choice>| -> usize {
        let b: f32 = buttons.iter().map(|b| button_w(m, b, u)).sum::<f32>() + gap * buttons.len().saturating_sub(1) as f32;
        let c = choice.as_ref().map_or(0.0, |c| c.labels.len() as f32 * tray + gap);
        if c > 0.0 && b + c > inner { 2 } else { 1 }
    };
    let cap = |t: &str| if t.is_empty() { 0.0 } else { (m.caption + 6.0).ceil() };
    // a button is its glyph over its word
    let btn_h = ((14.0 * u).round() * 2.0 + (28.0 * u).round() + m.caption + 4.0).ceil();
    // a picture to pick is as wide as its share of the line leaves and about three fifths as tall as it is wide, and its name is under it
    let thumb_w = |cols: usize| ((inner - gap * cols.saturating_sub(1) as f32) / cols.max(1) as f32).floor();
    let thumb_h = |cols: usize, like: Option<(f32, f32)>| match like {
        Some((w, h)) => ((thumb_w(cols) - 2.0 * THUMB_INSET) * (h / w).clamp(0.3, 1.2) + 2.0 * THUMB_INSET).round(),
        None => (thumb_w(cols) * 0.62).round(),
    };
    let thumb_cell_h = |cols: usize, like: Option<(f32, f32)>| thumb_h(cols, like) + 4.0 + m.caption;
    let fixed_h = |row: &Row| -> f32 {
        match row {
            Row::Power { .. } => 0.0,
            Row::Slider { title, .. } => cap(title) + slider_h,
            Row::Swatches { title, .. } => cap(title) + (52.0 * u).round().max(m.label + 12.0),
            Row::Segments { title, .. } => cap(title) + tray,
            Row::Thumbs { title, labels, cols, like, .. } => {
                let lines = labels.len().div_ceil((*cols).max(1));
                cap(title) + lines as f32 * thumb_cell_h(*cols, *like) + lines.saturating_sub(1) as f32 * gap
            }
            Row::Stepper { title, under, .. } => cap(title) + stepper_h(m, under),
            Row::Action { .. } => action_h,
            Row::Bar { buttons, choice, rule, .. } => {
                let lines = bar_lines(buttons, choice);
                let line_h = btn_h.max(tray + choice.as_ref().map_or(0.0, |c| cap(shown(m, &c.title))));
                lines as f32 * line_h + (lines - 1) as f32 * gap + if *rule { gap } else { 0.0 }
            }
            Row::Reading { .. } => big(m) + 4.0,
            Row::Facts(_) => facts_h,
            Row::Note(_) => m.label + 4.0,
            Row::Chart(_) => m.caption + 8.0,
            Row::Timeline(_) => (48.0 * u).round().max(m.label + 16.0) + gap + 2.0 * (m.caption + 4.0),
            Row::List { items, .. } => items.len().min(LIST_WINDOW) as f32 * (entry_h + 6.0),
            Row::Ring { .. } | Row::Preview => 0.0,
        }
    };
    let is_flex = |r: &Row| matches!(r, Row::Ring { .. } | Row::Chart(_) | Row::Preview);
    let safe = SCREEN.1 - 2.0 * MARGIN;
    let foot = footer_of(spec);
    let body_ix: Vec<usize> = (0..spec.rows.len()).filter(|&i| !matches!(spec.rows[i], Row::Power { .. }) && Some(i) != foot).collect();
    let gaps = gap * spec.rows.iter().filter(|r| !matches!(r, Row::Power { .. })).count() as f32;
    let fixed: f32 = spec.rows.iter().map(fixed_h).sum();
    let flexing = spec.rows.iter().find(|r| is_flex(r));
    let foot_h = foot.map_or(0.0, |i| fixed_h(&spec.rows[i]));
    // with a scroll the room is what lies between the header and the footer, less the band that fades under the rows that follow
    let room = if scroll.is_some() {
        let body_fixed: f32 = body_ix.iter().map(|&i| fixed_h(&spec.rows[i])).sum();
        safe - 2.0 * pad - head_h - foot_h - gap * (1 + usize::from(foot.is_some())) as f32 - band_of(m) - body_fixed - gap * body_ix.len().saturating_sub(1) as f32
    } else {
        safe - 2.0 * pad - head_h - gap - fixed - gaps
    };
    let flex = flexing.map_or(0.0, |r| {
        let (lo, hi) = flex_range(r, if tight { u * 0.6 } else { u });
        room.clamp(lo, hi)
    });
    let height_of = |r: &Row| fixed_h(r) + if is_flex(r) { flex } else { 0.0 };
    let body: f32 = spec.rows.iter().map(height_of).sum::<f32>() + gaps;
    let height = if scroll.is_some() { safe } else { (2.0 * pad + head_h + gap + body).ceil() };
    let pane = Frame::new(((SCREEN.0 - width) / 2.0).round(), if scroll.is_some() { MARGIN } else { (((SCREEN.1 - height) / 2.0).round()).max(MARGIN.min((SCREEN.1 - height).max(0.0))) }, width, height);
    let (x0, mut y) = (pane.x + pad, pane.y + pad);
    let head = Frame::new(x0, y, inner, head_h);
    let icon_f = Frame::new(x0, y + ((head_h - icon) / 2.0).round(), icon, icon);
    let switch_w = (80.0 * u).round();
    let text_w = inner - icon - gap - if spec.rows.iter().any(|r| matches!(r, Row::Power { .. })) { switch_w + gap } else { 0.0 };
    let text_h = m.label + m.caption + 4.0;
    let ty = head.y + ((head_h - text_h) / 2.0).round();
    let name = Frame::new(x0 + icon + gap, ty, text_w, m.label);
    let line = Frame::new(x0 + icon + gap, ty + m.label + 4.0, text_w, m.caption);
    y += head_h + gap;
    let mut cursor = y;
    // a band of this height fades at an edge of the body that has more beyond it
    let band = band_of(m);
    let (mut view, mut top_shown, mut bands, mut starts) = (None, 0, (0.0, 0.0), Vec::new());
    if let Some(want) = scroll {
        let view_y = y;
        let view_bottom = pane.bottom() - pad - if foot.is_some() { foot_h + gap } else { 0.0 };
        let view_h = view_bottom - view_y;
        let (mut at_c, mut acc) = (Vec::new(), 0.0);
        for &i in &body_ix {
            at_c.push(acc);
            acc += height_of(&spec.rows[i]) + gap;
        }
        let total = (acc - gap).max(0.0);
        let c = |k: usize| at_c.get(k).copied().unwrap_or(0.0);
        let n = body_ix.len();
        // the first row that can be at the top: the last that leaves nothing blank under the rows
        let last = (0..n).find(|&k| total - c(k) + if k > 0 { band } else { 0.0 } <= view_h).unwrap_or(n.saturating_sub(1));
        let k = body_ix.iter().position(|&i| i >= want).unwrap_or(n.saturating_sub(1)).min(last);
        let ft = if k > 0 { band } else { 0.0 };
        let fb = if ft + total - c(k) > view_h + 0.5 { band } else { 0.0 };
        starts = vec![0.0; spec.rows.len()];
        for (j, &i) in body_ix.iter().enumerate() {
            starts[i] = view_y + ft + c(j) - c(k);
        }
        if let Some(i) = foot {
            starts[i] = pane.bottom() - pad - foot_h;
        }
        view = Some(Frame::new(x0, view_y, inner, view_h));
        top_shown = body_ix.get(k).copied().unwrap_or(0);
        bands = (ft, fb);
    }
    let zone = (view.map_or(0.0, |v| v.y) + bands.0, view.map_or(0.0, |v| v.bottom()) - bands.1);
    let mut rows = Vec::new();
    for (idx, row) in spec.rows.iter().enumerate() {
        let h = height_of(row);
        let y = if scroll.is_some() { starts[idx] } else { cursor };
        let f = Frame::new(x0, y, inner, h);
        let mut at = RowAt { frame: f, parts: Vec::new(), extra: Vec::new(), vis: Vis::Whole, scrolls: false };
        match row {
            Row::Power { .. } => {
                at.frame = Frame::new(x0 + inner - switch_w, head.y + ((head_h - (44.0 * u).round()) / 2.0).round(), switch_w, (44.0 * u).round());
                at.parts.push(at.frame);
            }
            Row::Slider { title, .. } => {
                let ct = cap(title);
                at.extra.push(Frame::new(x0, y, inner, m.caption));
                let track = Frame::new(x0, y + ct, inner, slider_h);
                at.parts.push(track);
                // the value is inside the track's far end
                at.extra.push(Frame::new(track.x + gap, track.y + ((slider_h - m.label) / 2.0).round(), inner - 2.0 * gap, m.label));
            }
            Row::Swatches { items, title, .. } => {
                let ct = cap(title);
                let hh = h - ct;
                let d = ((hh - 4.0).min((44.0 * u).round())).floor().max(24.0);
                let n = items.len().max(1) as f32;
                let d = d.min(((inner - gap * (n - 1.0)) / n).floor());
                let step = if n > 1.0 { ((inner - d) / (n - 1.0)).min(d + gap) } else { 0.0 };
                for k in 0..items.len() {
                    at.parts.push(Frame::new(x0 + (k as f32 * step).round(), y + ct + ((hh - d) / 2.0).round(), d, d));
                }
                // the chosen one's name is at the far end of the caption's line
                at.extra.push(Frame::new(x0 + inner / 2.0, y, inner / 2.0, m.caption));
                at.extra.push(Frame::new(x0, y, inner / 2.0, m.caption));
            }
            Row::Segments { labels, title, .. } => {
                let ct = cap(title);
                at.extra.push(Frame::new(x0, y, inner, m.caption));
                let cell = inner / labels.len().max(1) as f32;
                for k in 0..labels.len() {
                    at.parts.push(Frame::new(x0 + k as f32 * cell, y + ct, cell, tray));
                }
            }
            Row::Thumbs { title, labels, cols, like, .. } => {
                let ct = cap(title);
                let (tw, th, cols, cell_h) = (thumb_w(*cols), thumb_h(*cols, *like), (*cols).max(1), thumb_cell_h(*cols, *like));
                at.extra.push(Frame::new(x0, y, inner, m.caption));
                // a last line that is short is centred, not left with a hole beside it
                let short = labels.len() % cols;
                let lead = |k: usize| if short > 0 && k >= labels.len() - short { (cols - short) as f32 * (tw + gap) / 2.0 } else { 0.0 };
                let cells: Vec<Frame> = (0..labels.len()).map(|k| Frame::new(x0 + lead(k) + (k % cols) as f32 * (tw + gap), y + ct + (k / cols) as f32 * (cell_h + gap), tw, cell_h)).collect();
                at.extra.extend(cells.iter().map(|c| Frame::new(c.x, c.y, tw, th)));
                at.extra.extend(cells.iter().map(|c| Frame::new(c.x, c.y + th + 4.0, tw, m.caption)));
                at.parts = cells;
            }
            Row::Stepper { title, under, .. } => {
                let ct = cap(title);
                at.extra.push(Frame::new(x0, y, inner, m.caption));
                let band = Frame::new(x0, y + ct, inner, h - ct);
                let b = (48.0 * u).round().max(big(m) * 0.9).floor();
                let cy = (band.y + (band.h - b) / 2.0).round();
                at.parts.push(Frame::new(band.x + gap, cy, b, b));
                at.parts.push(Frame::new(band.right() - gap - b, cy, b, b));
                let (nx, nw) = (at.parts[0].right() + gap, at.parts[1].x - gap - (at.parts[0].right() + gap));
                let under_h = if under.is_empty() { 0.0 } else { m.caption + 4.0 };
                let ny = band.y + ((band.h - big(m) - under_h) / 2.0).round();
                at.extra.push(Frame::new(nx, ny, nw, big(m)));
                at.extra.push(Frame::new(nx, ny + big(m) + 4.0, nw, m.caption));
                at.extra.push(band);
            }
            Row::Ring { .. } => {
                let side = h.min(inner);
                at.parts.push(centred(f, side, side));
            }
            Row::Action { .. } => at.parts.push(f),
            Row::Bar { buttons, choice, rule, .. } => {
                let top = y + if *rule { gap } else { 0.0 };
                let lines = bar_lines(buttons, choice);
                let line_h = btn_h.max(tray + choice.as_ref().map_or(0.0, |c| cap(shown(m, &c.title))));
                let mut x = x0;
                for b in buttons {
                    let w = button_w(m, b, u);
                    at.parts.push(Frame::new(x, top + ((line_h - btn_h) / 2.0).round(), w, btn_h));
                    x += w + gap;
                }
                if let Some(c) = choice {
                    let ct = cap(shown(m, &c.title));
                    let cell = tray.max((52.0 * u).round());
                    let w = cell * c.labels.len() as f32;
                    let cy = top + if lines == 2 { line_h + gap } else { 0.0 };
                    let tx = if lines == 2 { x0 } else { x0 + inner - w };
                    at.extra.push(Frame::new(tx, cy, w, m.caption));
                    for k in 0..c.labels.len() {
                        at.parts.push(Frame::new(tx + k as f32 * cell, cy + ct, cell, tray));
                    }
                }
            }
            Row::Reading { .. } => {
                let small_w = (inner * 0.30).round();
                at.extra.push(Frame::new(x0, y, inner - small_w - gap, big(m)));
                at.extra.push(Frame::new(x0 + inner - small_w, y + big(m) - m.caption - 6.0, small_w, m.caption));
            }
            Row::Facts(cells) => {
                let cell = inner / cells.len().max(1) as f32;
                for k in 0..cells.len() {
                    at.parts.push(Frame::new(x0 + k as f32 * cell, y, cell - gap, facts_h));
                }
            }
            Row::Note(_) => {}
            Row::Chart(_) => {
                let gutter = (m.caption * 3.0).round();
                let plot = Frame::new(x0 + gutter, y, inner - gutter, flex);
                at.parts.push(plot);
                at.extra.push(Frame::new(x0, y, gutter - 8.0, flex));
                at.extra.push(Frame::new(plot.x, y + flex + 4.0, plot.w, m.caption));
            }
            Row::Timeline(_) => {
                let bar_h = (48.0 * u).round().max(m.label + 16.0);
                at.parts.push(Frame::new(x0, y, inner, bar_h));
                at.extra.push(Frame::new(x0, y + bar_h + 6.0, inner, m.caption));
                at.extra.push(Frame::new(x0, y + bar_h + 10.0 + m.caption, inner, m.caption));
            }
            Row::Preview => {
                let w = inner.min((h * 16.0 / 9.0).floor());
                at.parts.push(centred(f, w, (w * 9.0 / 16.0).round()));
            }
            Row::List { items, .. } => {
                for k in 0..items.len().min(LIST_WINDOW) {
                    at.parts.push(Frame::new(x0, y + k as f32 * (entry_h + 6.0), inner, entry_h));
                }
            }
        }
        if let (Some(v), true) = (view, scroll.is_some() && Some(idx) != foot && !matches!(row, Row::Power { .. })) {
            at.scrolls = true;
            let (a, b) = (at.frame.y, at.frame.bottom());
            at.vis = if b <= v.y || a >= v.bottom() {
                Vis::Hidden
            } else if a >= zone.0 - 0.5 && b <= zone.1 + 0.5 {
                Vis::Whole
            } else if row.atomic() {
                Vis::Hidden
            } else {
                Vis::Fading
            };
        }
        if !matches!(row, Row::Power { .. }) {
            cursor += h + gap;
        }
        rows.push(at);
    }
    Layout { pane, icon: icon_f, name, line, rows, scale: u, view, top: top_shown, bands }
}

impl Layout {
    /// The row under (`x`, `y`) and the cell of it, when it has cells.
    pub fn hit(&self, spec: &Spec, x: f32, y: f32) -> Option<(usize, Option<usize>)> {
        for (i, (row, at)) in spec.rows.iter().zip(&self.rows).enumerate() {
            if !row.focusable() || at.vis == Vis::Hidden || (at.scrolls && !self.view.is_some_and(|v| v.contains(x, y))) {
                continue;
            }
            let cell = at.parts.iter().position(|p| p.contains(x, y));
            match row {
                Row::Ring { .. } => {
                    let r = at.parts[0];
                    let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
                    let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt();
                    let outer = r.w / 2.0;
                    if d >= outer * 0.62 - 6.0 && d <= outer + 8.0 {
                        return Some((i, None));
                    }
                }
                // a track and the room round it, whose whole band takes the thumb
                Row::Slider { .. } | Row::Chart(_) => {
                    let t = at.parts[0];
                    if Frame::new(t.x - 12.0, t.y - 4.0, t.w + 24.0, t.h + 8.0).contains(x, y) {
                        return Some((i, None));
                    }
                }
                Row::Power { .. } | Row::Action { .. } => {
                    if at.frame.contains(x, y) {
                        return Some((i, None));
                    }
                }
                _ => {
                    if cell.is_some() {
                        return Some((i, cell));
                    }
                }
            }
        }
        None
    }

    /// How far along its row's track (or round its ring) the point is, 0 to 1: held, a point beyond the ends is the end.
    pub fn along(&self, spec: &Spec, row: usize, x: f32, y: f32) -> f32 {
        let Some(at) = self.rows.get(row) else { return 0.0 };
        match spec.rows.get(row) {
            Some(Row::Ring { .. }) => {
                let r = at.parts[0];
                let (dx, dy) = (x - (r.x + r.w / 2.0), y - (r.y + r.h / 2.0));
                dx.atan2(-dy).to_degrees().rem_euclid(360.0) / 360.0
            }
            _ => {
                let t = at.parts[0];
                ((x - t.x) / t.w.max(1.0)).clamp(0.0, 1.0)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn act(id: &str) -> Row {
        Row::Action { id: id.into(), label: id.into(), danger: false }
    }

    fn head() -> Head {
        Head { glyph: "lightbulb".into(), tint: None, name: "Lamp".into(), line: "Kitchen".into(), picture: None }
    }

    fn slider(id: &str) -> Row {
        Row::Slider { id: id.into(), title: "Brightness".into(), text: "50%".into(), share: Some(0.5), tint: None, stops: None }
    }

    fn lamp() -> Spec {
        Spec {
            head: head(),
            rows: vec![
                Row::Power { id: "power".into(), on: true },
                slider("brightness"),
                Row::Swatches { id: "colour".into(), title: "Colour".into(), items: vec![Swatch::Colour([255, 0, 0]), Swatch::Colour([0, 0, 255]), Swatch::Wheel], chosen: Some(1), name: "Blue".into() },
                Row::Bar { id: "foot".into(), buttons: vec![Btn { label: "Pin".into(), glyph: "pin", on: false }, Btn { label: "Hide".into(), glyph: "eye-off", on: false }], choice: Some(Choice { id: "size".into(), title: "Card size".into(), labels: vec![Label::Icon("square".into()), Label::Icon("rectangle-horizontal".into())], chosen: Some(0) }), rule: true },
            ],
            notice: None,
        }
    }

    #[test]
    fn it_opens_on_the_first_control_but_the_switch_and_only_a_switch_alone_has_the_switch() {
        let s = lamp();
        assert_eq!(State::new(&s).focus.as_deref(), Some("brightness"));
        let only = Spec { head: head(), rows: vec![Row::Power { id: "power".into(), on: false }], notice: None };
        assert_eq!(State::new(&only).focus.as_deref(), Some("power"));
    }

    #[test]
    fn up_and_down_go_between_rows_and_left_and_right_stay_in_one() {
        let s = lamp();
        let mut st = State::new(&s);
        assert_eq!(st.key(&s, "right"), Some(Ask::Step { id: "brightness".into(), dir: 1 }));
        assert_eq!(st.key(&s, "up"), None);
        assert_eq!(st.focus.as_deref(), Some("power"), "the switch is a row too");
        assert_eq!(st.key(&s, "down"), None);
        st.key(&s, "down");
        // the swatches open on the chosen one; a swatch is applied as the cursor reaches it, the wheel only on OK
        assert_eq!((st.focus.as_deref(), st.cursor), (Some("colour"), 1));
        assert_eq!(st.key(&s, "left"), Some(Ask::Pick { id: "colour".into(), index: 0 }));
        st.key(&s, "right");
        assert_eq!(st.key(&s, "right"), None, "the wheel is not picked in passing");
        assert_eq!(st.key(&s, "ok"), Some(Ask::Pick { id: "colour".into(), index: 2 }));
        assert_eq!(st.key(&s, "right"), None, "no row beyond the last cell");
        assert_eq!(st.key(&s, "back"), Some(Ask::Close));
    }

    #[test]
    fn a_bars_cells_run_through_its_buttons_into_its_choice() {
        let s = lamp();
        let mut st = State::new(&s);
        st.key(&s, "down");
        st.key(&s, "down");
        assert_eq!(st.focus.as_deref(), Some("foot"));
        assert_eq!(st.key(&s, "ok"), Some(Ask::Pick { id: "foot".into(), index: 0 }));
        st.key(&s, "right");
        st.key(&s, "right");
        assert_eq!(st.key(&s, "ok"), Some(Ask::Pick { id: "size".into(), index: 0 }), "the third cell is the choice's first");
        assert_eq!(st.key(&s, "right"), None, "the choice only picks on OK");
        assert_eq!(st.key(&s, "ok"), Some(Ask::Pick { id: "size".into(), index: 1 }));
    }

    #[test]
    fn a_list_keeps_up_and_down_until_its_ends_and_its_window_follows_the_cursor() {
        let items: Vec<(String, String)> = (0..9).map(|i| (format!("Thing {i}"), "Hall".into())).collect();
        let s = Spec { head: head(), rows: vec![Row::List { id: "hidden".into(), items }, act("after")], notice: None };
        let mut st = State::new(&s);
        for _ in 0..8 {
            assert_eq!(st.key(&s, "down"), None);
        }
        assert_eq!((st.focus.as_deref(), st.cursor, st.window), (Some("hidden"), 8, 3));
        assert_eq!(st.key(&s, "ok"), Some(Ask::Pick { id: "hidden".into(), index: 8 }));
        st.key(&s, "down");
        assert_eq!(st.focus.as_deref(), Some("after"));
    }

    #[test]
    fn the_pop_up_fits_the_screen_at_both_text_sizes_and_the_pointer_finds_what_is_drawn() {
        for scale in [1.0, 2.0] {
            let m = Metrics::nominal(scale);
            let chart = Row::Chart(Chart { from: 0.0, to: 1.0, points: vec![(0.0, 1.0)], axis: Axis { lo: 0.0, hi: 2.0, ticks: vec![0.0, 1.0, 2.0] }, y_labels: vec![], x_labels: vec![], marks: vec![], cursor: None });
            let mut rows = vec![Row::Reading { big: "21".into(), small: "Now".into() }, Row::Facts(vec![("Low".into(), "1".into()); 3]), chart];
            rows.push(Row::Segments { id: "range".into(), title: String::new(), labels: Label::words(&["1h".into(), "6h".into(), "24h".into(), "7d".into(), "30d".into()]), chosen: Some(2), on_move: true });
            rows.push(lamp().rows.pop().unwrap());
            let s = Spec { head: head(), rows, notice: None };
            let l = layout(&m, &s, 0);
            assert!(l.pane.x > 0.0 && l.pane.right() < 1920.0 && l.pane.y >= 0.0 && l.pane.bottom() <= 1080.0, "{scale}: {:?}", l.pane);
            assert!(l.rows.iter().all(|r| r.vis == Vis::Hidden || (r.frame.y >= l.pane.y && r.frame.bottom() <= l.pane.bottom() && r.frame.right() <= l.pane.right())), "{scale}: a row leaves the pane");
            let foot = l.rows.last().unwrap();
            assert!(foot.parts.iter().all(|p| p.right() <= l.pane.right() && p.bottom() <= l.pane.bottom()), "{scale}: the footer fits");
            let mut st = State::new(&s);
            let (row, id, cell) = if l.rows[3].vis == Vis::Whole { (3, "range", 3) } else { (4, "foot", 0) };
            let at = l.rows[row].parts[cell];
            assert_eq!(st.press(&s, &l, at.x + 2.0, at.y + 2.0), Some(Ask::Pick { id: id.into(), index: cell }), "{scale}");
            assert_eq!(st.press(&s, &l, 2.0, 2.0), Some(Ask::Close), "{scale}: a click outside");
        }
    }

    fn sensor(extra: usize) -> Spec {
        let chart = Row::Chart(Chart { from: 0.0, to: 1.0, points: vec![(0.0, 1.0)], axis: Axis { lo: 0.0, hi: 2.0, ticks: vec![0.0, 1.0, 2.0] }, y_labels: vec![], x_labels: vec![], marks: vec![], cursor: None });
        let mut rows = vec![Row::Reading { big: "21".into(), small: "Now".into() }, Row::Facts(vec![("Low".into(), "1".into()); 3]), chart];
        rows.push(Row::Segments { id: "range".into(), title: String::new(), labels: Label::words(&["1h".into(), "6h".into(), "24h".into()]), chosen: Some(1), on_move: true });
        rows.extend((0..extra).map(|i| act(&format!("more{i}"))));
        rows.push(lamp().rows.pop().unwrap());
        Spec { head: head(), rows, notice: None }
    }

    #[test]
    fn the_colour_wheel_at_a_large_text_size_shows_its_ring_and_scrolls_to_the_swatches() {
        let mut l = lamp();
        let foot = l.rows.pop().unwrap();
        let sw = l.rows.pop().unwrap();
        let effect = Row::Segments { id: "effect".into(), title: "Effect".into(), labels: Label::words(&["a".into(), "b".into(), "c".into()]), chosen: None, on_move: false };
        l.rows = vec![Row::Ring { id: "hue".into(), hue: 0.5, tint: [1, 2, 3] }, slider("sat"), slider("brightness"), slider("temperature"), sw, effect, foot];
        let m = Metrics::nominal(2.0);
        let top = layout(&m, &l, 0);
        assert!(top.view.is_some() && top.rows[0].vis == Vis::Whole, "the ring is whole at the first control");
        let mut st = State::new(&l);
        for _ in 0..4 {
            st.key(&l, "down");
        }
        st.reveal(&m, &l);
        let at = layout(&m, &l, st.top);
        assert_eq!(at.rows[4].vis, Vis::Whole, "the swatches the cursor is on are whole");
    }

    #[test]
    fn a_chart_is_never_squeezed_below_its_height_at_the_normal_text_size() {
        let plot = |scale: f32| layout(&Metrics::nominal(scale), &sensor(0), 0).rows[2].parts[0].h;
        assert!(plot(2.0) >= plot(1.0), "{} against {}", plot(2.0), plot(1.0));
    }

    #[test]
    fn a_body_that_does_not_fit_scrolls_by_rows_between_a_header_and_a_footer_that_stay_put() {
        let m = Metrics::nominal(2.0);
        let s = sensor(6);
        let foot = footer_of(&s).expect("a footer");
        let l0 = layout(&m, &s, 0);
        assert!(l0.view.is_some() && l0.pane.y >= MARGIN && l0.pane.bottom() <= SCREEN.1 - MARGIN, "{:?}", l0.pane);
        assert!(l0.bands.0 == 0.0 && l0.bands.1 > 0.0, "more below the first rows, nothing above: {:?}", l0.bands);
        let last = foot - 1;
        assert_eq!(l0.rows[last].vis, Vis::Hidden);
        let at = l0.rows[last].parts[0];
        assert_ne!(l0.hit(&s, at.x + 2.0, at.y + 2.0).map(|h| h.0), Some(last), "a row that is out of view takes no press");
        let mut st = State::new(&s);
        for _ in 0..14 {
            st.key(&s, "down");
            st.reveal(&m, &s);
            let l = layout(&m, &s, st.top);
            assert_eq!((l.name, l.rows[foot].frame), (l0.name, l0.rows[foot].frame), "the header and the footer stay put");
            let i = st.at(&s).unwrap();
            assert_eq!(l.rows[i].vis, Vis::Whole, "the row in front is whole in view");
            assert!(l.rows[foot].parts.iter().all(|p| p.bottom() <= l.pane.bottom()), "the footer is whole");
        }
        assert!(st.top > 0 && layout(&m, &s, st.top).bands.0 > 0.0, "scrolled: more above");
        for _ in 0..14 {
            st.key(&s, "up");
            st.reveal(&m, &s);
            assert_eq!(layout(&m, &s, st.top).rows[st.at(&s).unwrap()].vis, Vis::Whole);
        }
        assert!(st.top <= 2, "back at the first control the body scrolls no further than its row");
    }

    #[test]
    fn a_track_is_held_and_follows_the_pointer_beyond_its_ends() {
        let s = lamp();
        let l = layout(&Metrics::nominal(1.0), &s, 0);
        let t = l.rows[1].parts[0];
        let mut st = State::new(&s);
        assert_eq!(st.press(&s, &l, t.x + t.w / 2.0, t.y + 5.0), Some(Ask::Along { id: "brightness".into(), t: 0.5 }));
        assert_eq!(st.drag(&s, &l, t.right() + 300.0, 5.0), Some(Ask::Along { id: "brightness".into(), t: 1.0 }));
        assert!(st.release() && st.drag(&s, &l, 0.0, 0.0).is_none(), "released, it follows nothing");
    }

    #[test]
    fn the_cursor_stays_on_its_row_when_the_rows_change_and_goes_back_to_the_main_one_when_it_is_gone() {
        let mut s = lamp();
        let mut st = State::new(&s);
        st.key(&s, "down");
        st.key(&s, "down");
        s.rows.remove(1);
        st.fit(&s);
        assert_eq!(st.focus.as_deref(), Some("foot"));
        s.rows.remove(2);
        st.fit(&s);
        assert_eq!(st.at(&s), Some(1), "the first control is the main one again");
    }
}
