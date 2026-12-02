//! Where the card's items are.
//!
//! The room the card gives them makes a grid of whole-pixel cells: a gutter between cells, the pixels that do not divide split at the two
//! ends, so every item has the same size and the same space around it. An item takes one cell (small), two side by side (wide) or four
//! (large); one that cannot be that big in this room is the next size down.
//!
//! The room row (the person's rooms, `kit::segmented`) takes its height at the top of the card when the card is tall enough for it and at
//! least one whole row of cards under it; otherwise the row is dropped and the card shows "All". The cards scroll under the row by whole
//! rows. A row of cards is as high as the cells are, or higher where the words or the read-outs of one of its items need it ([`Want`]).
//!
//! Pure: no fonts, no layers. The surface gives it the line heights it measured ([`Metrics`]) and draws what comes out.

use super::parts::{Look, Parts, optical};
use crate::kit::focus::Dir;
use ui::geometry::Frame;

/// The most cells in view at once: the layers and groups a cell costs are the scene's, and a card is no place for a wall of tiles.
pub const MAX_CELLS: usize = 12;
/// The most rows of cells.
pub const MAX_ROWS: usize = 4;
/// Strides built beyond the view on each side while the grid scrolls: the next row is made before it is wanted.
pub const PEEK: usize = 1;

/// The vertical padding of a room's pill inside its tray, and of the tray around the pills.
pub const ROOM_PILL_PAD: f32 = 10.0;
pub const ROOM_TRAY_PAD: f32 = 5.0;
/// What the raised, lifted pill needs above and below the tray so that nothing is cut: its lift and scale when focused, and its shadow.
pub const ROOM_CLEARANCE: f32 = 14.0;
/// The least a control answering the pointer is, along each axis: what the Magic Remote's pointer hits comfortably.
pub const HIT_MIN: f32 = 44.0;
/// The air between a card's words and the read-outs under them, and between those read-outs.
pub const STACK_GAP: f32 = 20.0;

/// What the owner may make an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Size {
    Small,
    Wide,
    Large,
}

impl Size {
    pub const ALL: [Size; 3] = [Size::Small, Size::Wide, Size::Large];

    pub fn id(self) -> &'static str {
        match self {
            Size::Small => "small",
            Size::Wide => "wide",
            Size::Large => "large",
        }
    }

    pub fn from_id(id: &str) -> Option<Size> {
        Size::ALL.into_iter().find(|s| s.id() == id)
    }

    /// The cells it takes: columns, rows.
    pub fn cells(self) -> (usize, usize) {
        match self {
            Size::Small => (1, 1),
            Size::Wide => (2, 1),
            Size::Large => (2, 2),
        }
    }

    /// The glyph of the size control.
    pub fn glyph(self) -> &'static str {
        match self {
            Size::Small => "square",
            Size::Wide => "rectangle-horizontal",
            Size::Large => "layout-grid",
        }
    }
}

/// What a card is of, for what a bigger one has to show: a bigger card shows more, never just more glass, so only the sizes with something
/// to add are offered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    Light,
    /// A switch or a plug.
    Plug,
    Fan,
    Thermostat,
    /// A sensor that reads a number.
    Number,
    Camera,
    Cover,
    Lock,
    Media,
    /// A binary sensor, a scene or a script, or a sensor that reads words.
    Plain,
}

impl Face {
    /// The sizes the person may give it, smallest first.
    pub fn offers(self) -> &'static [Size] {
        match self {
            Face::Plain => &[Size::Small],
            Face::Plug | Face::Fan => &[Size::Small, Size::Wide],
            _ => &Size::ALL,
        }
    }

    /// The size it has until the person chooses: wide for what has more to say.
    pub fn default_size(self) -> Size {
        match self {
            Face::Thermostat | Face::Camera | Face::Media => Size::Wide,
            _ => Size::Small,
        }
    }
}

/// How the contents of a cell are arranged: the glyph above the words, the glyph beside them, or one line (a card too low for more).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Stacked,
    Compact,
    Mini,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    /// One row of cells: the grid scrolls sideways.
    Horizontal,
    /// Several rows: it scrolls down.
    Vertical,
}

/// The numbers of the type and the spacing a cell is built from, at the person's text size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    pub gap: f32,
    pub pad_x: f32,
    pub pad_y: f32,
    /// The side of a glyph.
    pub glyph: f32,
    /// The height of one line of each role of type a cell uses.
    pub label: f32,
    pub caption: f32,
    pub title: f32,
    pub body: f32,
    pub display: f32,
    /// The narrowest a cell may be.
    pub min_w: f32,
    pub scale: f32,
}

impl Metrics {
    /// From what the kit measures: the lines of the roles at the person's text size, in the order label, caption, title, body, display.
    pub fn new(gap: f32, pad_x: f32, pad_y: f32, lines: [f32; 5], scale: f32) -> Self {
        let s = scale.max(1.0);
        // a cell needs room for a name like "Desk lamp" at the person's size
        Self { gap, pad_x, pad_y, glyph: (44.0 * s.min(1.5)).round(), label: lines[0], caption: lines[1], title: lines[2], body: lines[3], display: lines[4], min_w: (170.0 * s.min(2.0)).round(), scale: s }
    }

    /// The shipped type scale at `scale`: what the kit measures, for the model, which has no fonts, until the surface says.
    pub fn nominal(scale: f32) -> Self {
        let s = scale.clamp(1.0, 2.0);
        // the type is rounded up at the person's size and the line is 1.4 of it, rounded up (`Look::ty`, `line_height`)
        let line = |px: f32| ((px * s).ceil() * 1.4).ceil();
        Self::new(16.0, 16.0, 12.0, [line(26.0), line(24.0), line(40.0), line(28.0), line(92.0)], s)
    }

    /// The height of a cell with the glyph over the words, at the least.
    pub fn stacked_h(&self) -> f32 {
        2.0 * self.pad_y + self.glyph + 4.0 + self.label + self.caption
    }

    /// With the glyph beside the words: the least a cell is high, for a name on one line and the state under it.
    pub fn compact_h(&self) -> f32 {
        2.0 * self.pad_y + self.glyph.max(self.label + self.caption)
    }

    /// One line of words, the glyph beside it.
    pub fn mini_h(&self) -> f32 {
        (self.pad_y * 2.0 * 0.67).round() + self.glyph.max(self.label)
    }

    /// What the card's heading takes: the card's title at the first line, the gutter under it.
    pub fn heading_h(&self) -> f32 {
        self.label + self.gap
    }

    /// The recessed tray of the room row: a label, the pill's padding and the tray's.
    pub fn room_tray_h(&self) -> f32 {
        self.label + 2.0 * (ROOM_PILL_PAD + ROOM_TRAY_PAD)
    }

    /// What the room row takes at the top of the card: its tray and the clearance the raised pill needs above and below it. The cards start
    /// under it. The one number for the drawing to correct when `kit::segmented` measures otherwise.
    pub fn room_row_h(&self) -> f32 {
        self.room_tray_h() + 2.0 * ROOM_CLEARANCE
    }

    /// The thickness of a brightness bar.
    pub fn bar_h(&self) -> f32 {
        (self.glyph * 0.55).round()
    }

    /// The row of colour swatches: the swatch and the room the chosen one's rise needs.
    pub fn swatch_row_h(&self) -> f32 {
        (self.glyph * 0.9).round()
    }

    /// A row of segments (a fan's speeds, a thermostat's modes).
    pub fn seg_h(&self) -> f32 {
        (self.glyph * 1.2).round()
    }

    /// The least a chart is high.
    pub fn chart_min_h(&self) -> f32 {
        (self.glyph * 2.0).round()
    }

    /// The least a large cell is high for its words (the room, two lines of name, the state) and the tallest of its read-outs under them.
    pub fn large_h(&self) -> f32 {
        let words = 2.0 * self.caption + 2.0 * self.label;
        let under = (self.body + STACK_GAP + self.seg_h()).max(self.bar_h() + STACK_GAP + self.swatch_row_h()).max(self.chart_min_h());
        2.0 * self.pad_y + words + STACK_GAP + under
    }

    fn min_h(&self, style: Style) -> f32 {
        match style {
            Style::Stacked => self.stacked_h(),
            Style::Compact => self.compact_h(),
            Style::Mini => self.mini_h(),
        }
    }
}

/// The cells of a card: how many, how big, where they start, and how they scroll.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub cols: usize,
    /// The rows of the least height the view holds: rows taller than that make it hold fewer ([`Plan::rows_in_view`]).
    pub rows: usize,
    /// The size of one cell, whole pixels.
    pub cell: (f32, f32),
    pub gap: f32,
    /// Where the first cell is in the card's content box.
    pub origin: (f32, f32),
    /// The height the room row takes at the top, or none when the room is better spent on the cells (the card shows "All").
    pub heading: Option<f32>,
    pub style: Style,
    pub axis: Axis,
    /// The content box.
    pub content: (f32, f32),
    /// Always 0: the cards fade at the edges of the view instead of peeking.
    pub peek: f32,
    /// The least a large cell is high for its words and read-outs ([`Metrics::large_h`]): a smaller view offers no large cell.
    pub large_h: f32,
}

impl Grid {
    pub fn stride(&self) -> (f32, f32) {
        (self.cell.0 + self.gap, self.cell.1 + self.gap)
    }

    /// The box of the cells `col..col+w` by `row..row+h`, with the grid scrolled `off` strides.
    pub fn rect(&self, col: usize, row: usize, w: usize, h: usize, off: usize) -> Frame {
        let (sx, sy) = self.stride();
        Frame::new(self.origin.0 + col as f32 * sx, self.origin.1 + row as f32 * sy - off as f32 * sy, w as f32 * self.cell.0 + (w as f32 - 1.0) * self.gap, h as f32 * self.cell.1 + (h as f32 - 1.0) * self.gap)
    }

    /// The size of a cell of `size`, before the row it is in is made taller.
    pub fn cell_of(&self, size: Size) -> (f32, f32) {
        let (w, h) = size.cells();
        (w as f32 * self.cell.0 + (w as f32 - 1.0) * self.gap, h as f32 * self.cell.1 + (h as f32 - 1.0) * self.gap)
    }

    /// How many rows of the least height the view holds.
    pub fn visible(&self) -> usize {
        self.rows
    }

    /// The grid's own box, the cells at rest: the view the cards scroll in.
    pub fn bounds(&self) -> Frame {
        self.rect(0, 0, self.cols, self.rows, 0)
    }
}

/// The grid for a content box of `w` by `h`. The room row is dropped when it would leave less than one whole row of cells.
pub fn grid(w: f32, h: f32, rooms: bool, m: &Metrics) -> Grid {
    let (w, h) = (w.floor().max(1.0), h.floor().max(1.0));
    let room = (rooms && h - m.room_row_h() >= m.compact_h()).then(|| m.room_row_h());
    let top = room.unwrap_or(0.0);
    let avail = h - top;
    let style = if avail >= m.compact_h() { Style::Compact } else { Style::Mini };
    let (min_w, min_h) = least(style, m);
    let mut rows = (((avail + m.gap) / (min_h + m.gap)).floor() as usize).clamp(1, MAX_ROWS);
    let cell_h = |rows: usize| ((avail - (rows as f32 - 1.0) * m.gap) / rows as f32).floor();
    // a third as wide again as high: the glyph is beside the words
    let target = |rows: usize| (cell_h(rows) * 2.6).max(min_w);
    // a little wider than high, so that a name has room: a cell narrower than it is high leaves the words short of their cell
    let cols_for = |rows: usize| (((w + m.gap) / (target(rows) * 1.08 + m.gap)).round() as usize).max(1);
    let mut cols = cols_for(rows);
    // a column no wider than the least a cell needs is not a column
    while cols > 1 && ((w - (cols as f32 - 1.0) * m.gap) / cols as f32).floor() < min_w {
        cols -= 1;
    }
    while cols * rows > MAX_CELLS {
        if rows > 1 {
            rows -= 1;
            cols = cols_for(rows).min(MAX_CELLS / rows).max(1);
        } else {
            cols -= 1;
        }
    }
    let cell = (((w - (cols as f32 - 1.0) * m.gap) / cols as f32).floor(), cell_h(rows));
    let used = (cols as f32 * cell.0 + (cols as f32 - 1.0) * m.gap, rows as f32 * cell.1 + (rows as f32 - 1.0) * m.gap);
    let origin = (((w - used.0) / 2.0).floor(), top + ((avail - used.1) / 2.0).floor());
    Grid { cols, rows, cell, gap: m.gap, origin, heading: room, style, axis: Axis::Vertical, content: (w, h), peek: 0.0, large_h: m.large_h() }
}

/// The least a cell of `style` may be: wide enough and high enough for its words.
fn least(style: Style, m: &Metrics) -> (f32, f32) {
    let w = match style {
        Style::Stacked => m.min_w,
        Style::Compact | Style::Mini => (m.glyph + m.pad_x * 2.0 + m.min_w).round(),
    };
    (w, m.min_h(style))
}

/// One item in the grid: its place in the list, the size it has here and its first cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed {
    pub index: usize,
    pub size: Size,
    pub col: usize,
    pub row: usize,
}

impl Placed {
    fn span(&self) -> (usize, usize) {
        self.size.cells()
    }
}

/// What the grid is asked for one item: the size it wants and the height its cell needs at the size it gets ([`fit`]), which the words and
/// read-outs of the item decide (`parts::cell`). A need no greater than the cell is no need.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Want {
    pub size: Size,
    pub need: f32,
}

impl Want {
    pub fn of(size: Size) -> Self {
        Self { size, need: 0.0 }
    }
}

/// Every item placed, in the order of the list, each in the first place it fits.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub grid: Grid,
    pub placed: Vec<Placed>,
    /// Columns and rows the items fill.
    pub used: (usize, usize),
    /// The height of each row the items fill, and where each starts below the first.
    pub heights: Vec<f32>,
    pub tops: Vec<f32>,
}

/// The size an item of `want` has in `grid`: a large one needs two columns and room for two rows and its read-outs, a wide one two columns.
pub fn fit(want: Size, grid: &Grid) -> Size {
    match want {
        Size::Large if grid.rows >= 2 && grid.cols >= 2 && grid.bounds().h >= grid.large_h => Size::Large,
        Size::Large | Size::Wide if grid.cols >= 2 => Size::Wide,
        _ => Size::Small,
    }
}

/// The items placed in the order of the list, each in the first place that is free, scanning the rows across: a small one fills what a wide
/// one left, so no hole stays that a later item fits, and an item is placed before an earlier one only where the earlier one did not fit.
pub fn plan(grid: Grid, wanted: &[Size]) -> Plan {
    let wanted: Vec<Want> = wanted.iter().map(|s| Want::of(*s)).collect();
    plan_with(grid, &wanted)
}

/// [`plan`] where rows are made as high as the items in them need.
pub fn plan_with(grid: Grid, wanted: &[Want]) -> Plan {
    let mut placed = Vec::with_capacity(wanted.len());
    let mut used = (0usize, 0usize);
    let mut taken: Vec<Vec<bool>> = Vec::new();
    for (index, want) in wanted.iter().enumerate() {
        let size = fit(want.size, &grid);
        let (w, h) = size.cells();
        let mut row = 0;
        'find: loop {
            while taken.len() < row + h {
                taken.push(vec![false; grid.cols]);
            }
            for col in 0..=grid.cols - w {
                if (row..row + h).all(|r| (col..col + w).all(|c| !taken[r][c])) {
                    for line in taken.iter_mut().skip(row).take(h) {
                        for cell in line.iter_mut().skip(col).take(w) {
                            *cell = true;
                        }
                    }
                    placed.push(Placed { index, size, col, row });
                    used = (used.0.max(col + w), used.1.max(row + h));
                    break 'find;
                }
            }
            row += 1;
        }
    }
    let view = grid.bounds().h;
    let mut heights = vec![grid.cell.1; used.1];
    // one row of cells takes what its tallest item needs; a large cell takes what it needs from its two rows together
    for (p, w) in placed.iter().zip(wanted) {
        if p.size != Size::Large {
            heights[p.row] = heights[p.row].max(w.need.min(view).ceil());
        }
    }
    for (p, w) in placed.iter().zip(wanted) {
        if p.size == Size::Large {
            let have = heights[p.row] + grid.gap + heights[p.row + 1];
            let short = (w.need.min(view) - have).max(0.0);
            heights[p.row] += (short / 2.0).ceil();
            heights[p.row + 1] += (short / 2.0).ceil();
        }
    }
    let mut tops = Vec::with_capacity(heights.len());
    let mut y = 0.0;
    for h in &heights {
        tops.push(y);
        y += h + grid.gap;
    }
    Plan { grid, placed, used, heights, tops }
}

/// The plan for a content box of `w` by `h`, whether the room row is wanted, and the sizes the owner wants; `need` says what height the item
/// `index` needs as a cell of `size` and `w` by `h` (the words and read-outs know).
pub fn plan_for(w: f32, h: f32, rooms: bool, m: &Metrics, wanted: &[Size], need: &dyn Fn(usize, Size, (f32, f32)) -> f32) -> Plan {
    let grid = grid(w, h, rooms, m);
    let wants: Vec<Want> = wanted
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let size = fit(*s, &grid);
            Want { size, need: need(i, size, grid.cell_of(size)) }
        })
        .collect();
    plan_with(grid, &wants)
}

impl Plan {
    /// What the view shows of the next stride past the last whole one: nothing, the cards fade at the edge.
    pub fn peek(&self) -> f32 {
        0.0
    }

    /// The height of the view the rows scroll in.
    pub fn view_h(&self) -> f32 {
        self.grid.bounds().h
    }

    /// How many rows are whole in the view at `off`.
    pub fn rows_in_view(&self, off: usize) -> usize {
        let Some(top) = self.tops.get(off) else { return 0 };
        (off..self.heights.len()).take_while(|&r| self.tops[r] + self.heights[r] - top <= self.view_h() + 0.01).count()
    }

    /// The first stride of the view that shows the item `at` (an index into `placed`) whole and moves the view least from `off`.
    pub fn offset_for(&self, at: usize, off: usize) -> usize {
        let Some(p) = self.placed.get(at) else { return off.min(self.max_offset()) };
        let (_, h) = p.span();
        let last = p.row + h - 1;
        let mut off = off.min(p.row);
        while off < p.row && self.tops[last] + self.heights[last] - self.tops[off] > self.view_h() + 0.01 {
            off += 1;
        }
        off.min(self.max_offset())
    }

    /// The last first stride the view may have: the first from which every row after it is whole in the view.
    pub fn max_offset(&self) -> usize {
        let n = self.heights.len();
        if n == 0 {
            return 0;
        }
        (0..n).find(|&off| self.tops[n - 1] + self.heights[n - 1] - self.tops[off] <= self.view_h() + 0.01).unwrap_or(0)
    }

    /// The box of the item `at` in the content box, the view at `off`.
    pub fn rect(&self, at: usize, off: usize) -> Option<Frame> {
        let p = self.placed.get(at)?;
        let (w, h) = p.span();
        let top = self.tops.get(off).copied().unwrap_or(0.0);
        let height = self.tops[p.row + h - 1] + self.heights[p.row + h - 1] - self.tops[p.row];
        let g = &self.grid;
        Some(Frame::new(g.origin.0 + p.col as f32 * g.stride().0, g.origin.1 + self.tops[p.row] - top, w as f32 * g.cell.0 + (w as f32 - 1.0) * g.gap, height))
    }

    /// The items that are in view at `off`, and the stride on each side of it that peeks in.
    pub fn window(&self, off: usize) -> Vec<usize> {
        let (lo, hi) = (off.saturating_sub(PEEK), off + self.rows_in_view(off).max(1) + PEEK);
        (0..self.placed.len())
            .filter(|&i| {
                let p = &self.placed[i];
                let (_, h) = p.span();
                p.row < hi && p.row + h > lo
            })
            .collect()
    }

    /// The item in view at `off` that holds the point (`x`, `y`) of the content box.
    pub fn hit(&self, x: f32, y: f32, off: usize) -> Option<usize> {
        let view = self.grid.bounds();
        if !view.contains(x, y) {
            return None;
        }
        self.window(off).into_iter().find(|&i| self.rect(i, off).is_some_and(|r| r.contains(x, y)))
    }

    /// The item a D-pad key goes to from the item `from`: the nearest one that lies that way (strictly beyond it), by how far and then by how
    /// far off to the side. None when nothing does: the focus holds at the edge, it does not wrap.
    pub fn step(&self, from: usize, dir: Dir) -> Option<usize> {
        let a = self.placed.get(from)?;
        let (aw, ah) = a.span();
        // how far apart two spans of cells are across: none when they share a cell, else one more than the empty cells between them
        let apart = |lo1: usize, hi1: usize, lo2: usize, hi2: usize| -> usize {
            if lo2 >= hi1 {
                lo2 - hi1 + 1
            } else if lo1 >= hi2 {
                lo1 - hi2 + 1
            } else {
                0
            }
        };
        let mut best: Option<((usize, usize, usize), usize)> = None;
        for (i, b) in self.placed.iter().enumerate() {
            if i == from {
                continue;
            }
            let (bw, bh) = b.span();
            let beyond = match dir {
                Dir::Right => b.col >= a.col + aw,
                Dir::Left => b.col + bw <= a.col,
                Dir::Down => b.row >= a.row + ah,
                Dir::Up => b.row + bh <= a.row,
            };
            if !beyond {
                continue;
            }
            let (along, across) = match dir {
                Dir::Right => (b.col - (a.col + aw), apart(a.row, a.row + ah, b.row, b.row + bh)),
                Dir::Left => (a.col - (b.col + bw), apart(a.row, a.row + ah, b.row, b.row + bh)),
                Dir::Down => (b.row - (a.row + ah), apart(a.col, a.col + aw, b.col, b.col + bw)),
                Dir::Up => (a.row - (b.row + bh), apart(a.col, a.col + aw, b.col, b.col + bw)),
            };
            // a Left or Right never leaves the rows it is on, as the focus engine's end of a row holds
            if matches!(dir, Dir::Left | Dir::Right) && across > 0 {
                continue;
            }
            // the first in reading order among equals
            let key = (along, across, i);
            if best.is_none_or(|(k, _)| key < k) {
                best = Some((key, i));
            }
        }
        best.map(|(_, i)| i)
    }
}

/// The room an item is in, and the first line of a name too long for one line: where each stands in the cell, or none where there is no
/// room for it (or nothing to say).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Tags {
    pub area: Option<Frame>,
    /// A line over the name's own: a long name wraps onto two, this being the first.
    pub lead: Option<Frame>,
}

/// The space between a glyph (or a switch) and the room's name.
const AREA_GAP: f32 = 12.0;
/// The least a room's name may be given: less is no word.
const AREA_MIN_W: f32 = 48.0;

/// The room's line and the name's lead line of a cell `w` wide whose other parts are `p`. The room stands on the top row, right of the glyph and
/// level with it (before the switch, if there is one); a wide cell, whose glyph is beside its words, has it over the words when it has the room.
/// A name wraps upward, into the room between the glyph and the name, where the cell has it. The room's box is shorter than its line so that it
/// does not reach the name's lead line below, and the lead's box is shorter than its line for the same reason; the text is centred in each all
/// the same.
pub fn tags(look: Look, w: f32, p: &Parts, m: &Metrics, headline: bool, has_area: bool) -> Tags {
    match look {
        Look::Stacked | Look::Big => {
            let o = optical(p.glyph.w);
            let line = (m.caption * 0.7).floor();
            let centre = p.glyph.y + p.glyph.h / 2.0;
            let x0 = p.glyph.right() - o + AREA_GAP;
            let x1 = p.switch.map_or(w - m.pad_x, |s| s.x - AREA_GAP);
            let area = (has_area && x1 - x0 >= AREA_MIN_W).then(|| Frame::new(x0, (centre - line / 2.0).floor(), (x1 - x0).floor(), line)).filter(|a| a.bottom() <= p.main.y);
            // (at a large text size the line is taller than the glyph's row and would run into the name: it is left off)
            // a line's box has air over its letters: the lead's box is trimmed by it, and it may start where the glyph's drawing ends
            let air = (p.main.h * 0.15).round();
            let seen = p.glyph.bottom() - o;
            let lead = (!headline).then(|| Frame::new(p.main.x, p.main.y - p.main.h + air, p.main.w, p.main.h - 2.0 * air)).filter(|f| f.y >= seen && area.is_none_or(|a| f.y >= a.bottom()));
            Tags { area, lead }
        }
        Look::Compact => {
            let area = (has_area && p.main.w >= AREA_MIN_W).then(|| Frame::new(p.main.x, p.main.y - m.caption, p.main.w, m.caption)).filter(|a| a.y >= 4.0);
            Tags { area, lead: None }
        }
        Look::Mini => Tags::default(),
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::onhome::parts;

    fn mixed(n: usize) -> Vec<Size> {
        [Size::Small, Size::Wide, Size::Small, Size::Large, Size::Small, Size::Small, Size::Wide, Size::Small, Size::Large, Size::Small, Size::Wide, Size::Small].iter().copied().cycle().take(n).collect()
    }

    /// The content box of a card of `cols` columns and `rows` of the editor's sixteen: what the surface lays out in.
    fn content_of(cols: i64, rows: i64) -> (f32, f32) {
        let col = (1792.0 - 11.0 * 20.0) / 12.0;
        let row = 37.0;
        let w = cols as f32 * col + (cols - 1) as f32 * 20.0;
        let h = rows as f32 * row + (rows - 1) as f32 * 20.0;
        ((w - 64.0).floor(), (h - 56.0).floor())
    }

    #[test]
    fn a_grid_is_whole_pixels_with_equal_gutters_and_the_leftover_split_at_the_ends() {
        let m = Metrics::nominal(1.0);
        let g = grid(822.0, 209.0, false, &m);
        assert_eq!(g.cell.0, g.cell.0.floor());
        assert_eq!(g.cell.1, g.cell.1.floor());
        let used = g.cols as f32 * g.cell.0 + (g.cols as f32 - 1.0) * g.gap;
        assert!((g.origin.0 * 2.0 + used - 822.0).abs() <= 1.0, "{g:?}");
        assert_eq!((g.heading, g.style, g.axis), (None, Style::Compact, Axis::Vertical), "{g:?}");
    }

    /// A wide item is two cells and a large four; each is the next size down where it cannot be: one column holds no wide one, and a view too
    /// low for a large cell's read-outs holds none.
    #[test]
    fn each_size_is_the_next_size_down_where_it_cannot_be() {
        let m = Metrics::nominal(1.0);
        let tall = grid(822.0, 437.0, false, &m);
        assert_eq!((fit(Size::Large, &tall), fit(Size::Wide, &tall), fit(Size::Small, &tall)), (Size::Large, Size::Wide, Size::Small), "{tall:?}");
        let low = grid(822.0, 209.0, false, &m);
        assert_eq!((fit(Size::Large, &low), fit(Size::Wide, &low)), (Size::Wide, Size::Wide), "{low:?}");
        let one_col = Grid { cols: 1, ..tall };
        assert_eq!((fit(Size::Large, &one_col), fit(Size::Wide, &one_col)), (Size::Small, Size::Small));
        let p = plan(tall, &[Size::Large, Size::Small, Size::Small]);
        let r = p.rect(0, 0).unwrap();
        assert_eq!((r.w, r.h), (2.0 * tall.cell.0 + tall.gap, 2.0 * tall.cell.1 + tall.gap));
        let big = Metrics::nominal(2.0);
        let (w, h) = content_of(6, 9);
        let g = grid(w, h, true, &big);
        assert_eq!(fit(Size::Large, &g), Size::Small, "at 200% text a 6x9 card has one column and no room for a large cell: {g:?}");
    }

    /// Spec 2: at every card size from 6x9 down to 3x3, at both text sizes, the room row shows with at least one whole row of cards under it,
    /// or the card is too low for both and shows "All" with its cards.
    #[test]
    fn the_room_row_and_a_whole_row_of_cards_show_at_every_card_size_or_the_row_is_dropped() {
        let (mut shown, mut dropped) = (0, 0);
        for scale in [1.0f32, 2.0] {
            let m = Metrics::nominal(scale);
            for cols in 3..=6i64 {
                for rows in 3..=9i64 {
                    let (w, h) = content_of(cols, rows);
                    let g = grid(w, h, true, &m);
                    let tag = format!("scale {scale} card {cols}x{rows}: {g:?}");
                    let room_fits = h - m.room_row_h() >= m.compact_h();
                    assert_eq!(g.heading.is_some(), room_fits, "{tag}: the row shows exactly when a whole row of cards fits under it");
                    if let Some(row) = g.heading {
                        shown += 1;
                        assert_eq!(row, m.room_row_h(), "{tag}");
                        assert!(g.bounds().y >= row, "{tag}: the cards start under the row");
                    } else {
                        dropped += 1;
                    }
                    let b = g.bounds();
                    assert!(g.rows >= 1 && b.x >= 0.0 && b.right() <= w && b.bottom() <= h, "{tag}: {b:?} in {w}x{h}");
                    if h >= m.compact_h() {
                        assert!(g.cell.1 >= m.compact_h(), "{tag}: a whole row of cards");
                    }
                    let p = plan(g, &[Size::Small; 3]);
                    assert!(p.rows_in_view(0) >= 1, "{tag}: one whole row is in view");
                }
            }
        }
        assert!(shown > 0 && dropped > 0, "both outcomes are exercised: {shown} shown, {dropped} dropped");
    }

    /// The cards scroll by whole rows under the room row, a row a little taller where an item needs it: the view holds the rows that fit whole,
    /// scrolls only as far as an item needs and never past the last row.
    #[test]
    fn rows_scroll_whole_and_a_taller_row_takes_what_its_item_needs() {
        let m = Metrics::nominal(1.0);
        let (w, h) = content_of(6, 9);
        let g = grid(w, h, true, &m);
        assert_eq!(g.rows, 3, "{g:?}");
        let tall = g.cell.1 + 30.0;
        let want = |size: Size, need: f32| Want { size, need };
        let mut wanted = vec![want(Size::Small, 0.0); g.cols];
        wanted.extend(vec![want(Size::Small, tall); g.cols]);
        wanted.extend(vec![want(Size::Small, 0.0); 4 * g.cols]);
        let p = plan_with(g, &wanted);
        assert_eq!(p.heights[..3], [g.cell.1, tall, g.cell.1], "{:?}", p.heights);
        assert_eq!(p.tops[2], g.cell.1 + tall + 2.0 * g.gap);
        let view = p.view_h();
        for off in 0..=p.max_offset() {
            let n = p.rows_in_view(off);
            let end = p.tops[off + n - 1] + p.heights[off + n - 1] - p.tops[off];
            assert!(n >= 1 && end <= view, "{off}: {n} rows end at {end} in {view}");
        }
        let last = p.heights.len() - 1;
        assert_eq!(p.rows_in_view(p.max_offset()) + p.max_offset(), last + 1, "the last view ends with the last row");
        // a row far down needs the view moved the least that shows all of it; going back needs only as far as the row
        let at = p.placed.iter().position(|q| q.row == 5).unwrap();
        let off = p.offset_for(at, 0);
        let r = p.rect(at, off).unwrap();
        assert!(r.y >= p.grid.origin.1 && r.bottom() <= p.grid.origin.1 + view + 0.01, "{r:?}");
        assert_eq!(p.offset_for(0, off), 0);
        assert_eq!(p.rect(0, 0).unwrap().y, p.grid.origin.1);
        // the box of a row under the first, whatever the scroll
        let second = p.placed.iter().position(|q| q.row == 1).unwrap();
        assert_eq!(p.rect(second, 1).unwrap().y, p.grid.origin.1);
        // a point in an item finds it at a scroll, and not above the view
        let r = p.rect(at, off).unwrap();
        assert_eq!(p.hit(r.x + 3.0, r.y + 3.0, off), Some(at));
        assert_eq!(p.hit(r.x + 3.0, p.grid.origin.1 - 5.0, off), None);
    }

    /// A large item that needs more than its two rows make takes the rest from the two evenly.
    #[test]
    fn a_large_item_takes_the_height_it_needs_from_its_two_rows() {
        let m = Metrics::nominal(1.0);
        let (w, h) = content_of(6, 9);
        let g = grid(w, h, true, &m);
        let need = 2.0 * g.cell.1 + g.gap + 40.0;
        let p = plan_with(g, &[Want { size: Size::Large, need }, Want::of(Size::Small)]);
        assert_eq!(p.heights[0] + g.gap + p.heights[1], need);
        assert_eq!(p.rect(0, 0).unwrap().h, need);
    }

    /// The grid packs mixed sizes without holes while keeping the order as far as it can: while items follow, no cell is left empty above the
    /// last row; and an item stands before an earlier one only where the earlier one did not fit.
    #[test]
    fn mixed_sizes_pack_without_holes_and_keep_the_order_as_far_as_they_can() {
        let m = Metrics::nominal(1.0);
        for (cols, rows) in [(6i64, 9i64), (8, 9), (12, 16), (6, 12)] {
            let (w, h) = content_of(cols, rows);
            let g = grid(w, h, true, &m);
            for n in [4usize, 9, 17] {
                let mut wanted = mixed(n);
                wanted.extend([Size::Small; 24]);
                let p = plan(g, &wanted);
                let tag = format!("card {cols}x{rows} grid {}x{} with {n}", g.cols, g.rows);
                let mut taken = std::collections::HashSet::new();
                for pl in &p.placed {
                    let (cw, ch) = pl.size.cells();
                    for c in pl.col..pl.col + cw {
                        for r in pl.row..pl.row + ch {
                            taken.insert((c, r));
                        }
                    }
                }
                for r in 0..p.used.1 - 1 {
                    for c in 0..g.cols {
                        assert!(taken.contains(&(c, r)), "{tag}: a hole at {c},{r}");
                    }
                }
                for j in 0..p.placed.len() {
                    for i in 0..j {
                        let (a, b) = (p.placed[i], p.placed[j]);
                        if (b.row, b.col) < (a.row, a.col) {
                            // `a` at `b`'s place would meet an item before it, or the edge
                            let (aw, ah) = a.size.cells();
                            let before: Vec<_> = p.placed[..i].iter().collect();
                            let meets = b.col + aw > g.cols
                                || before.iter().any(|o| {
                                    let (ow, oh) = o.size.cells();
                                    b.col < o.col + ow && o.col < b.col + aw && b.row < o.row + oh && o.row < b.row + ah
                                });
                            assert!(meets, "{tag}: item {j} stands before item {i}, which fits there");
                        }
                    }
                }
            }
        }
    }

    /// Spec 4: the sizes a kind offers, and the one it has until the person chooses.
    #[test]
    fn a_kind_offers_only_the_sizes_it_has_more_to_show_at() {
        let sizes = |f: Face| f.offers().to_vec();
        assert_eq!(sizes(Face::Light), Size::ALL);
        assert_eq!(sizes(Face::Plug), [Size::Small, Size::Wide]);
        assert_eq!(sizes(Face::Fan), [Size::Small, Size::Wide]);
        assert_eq!(sizes(Face::Thermostat), Size::ALL);
        assert_eq!(sizes(Face::Number), Size::ALL);
        assert_eq!(sizes(Face::Camera), Size::ALL);
        assert_eq!(sizes(Face::Plain), [Size::Small]);
        let defaults: Vec<_> = [Face::Light, Face::Plug, Face::Fan, Face::Thermostat, Face::Number, Face::Camera, Face::Plain, Face::Cover, Face::Lock, Face::Media].map(Face::default_size).to_vec();
        use Size::{Small as S, Wide as W};
        assert_eq!(defaults, [S, S, S, W, S, W, S, S, S, W]);
        for f in [Face::Light, Face::Plug, Face::Fan, Face::Thermostat, Face::Number, Face::Camera, Face::Plain, Face::Cover, Face::Lock, Face::Media] {
            assert!(f.offers().contains(&f.default_size()), "{f:?}");
        }
    }

    /// Every card size the editor offers, at both text sizes, with a mixed list: every item is whole inside the box, none overlaps another,
    /// the gutters are equal, every item can be reached with the keys, and the scroll that shows the one in front shows all of it.
    #[test]
    fn every_card_size_places_a_mixed_list_whole_without_overlap_and_every_item_can_be_reached() {
        for scale in [1.0f32, 2.0] {
            let m = Metrics::nominal(scale);
            for cols in [3i64, 4, 6, 8] {
                for rows in [3i64, 4, 5, 7, 9, 12, 16] {
                    for rooms in [true, false] {
                        let (w, h) = content_of(cols, rows);
                        let g = grid(w, h, rooms, &m);
                        let tag = format!("scale {scale} card {cols}x{rows} rooms {rooms}: {g:?}");
                        assert!(g.cols * g.rows <= MAX_CELLS && g.cols >= 1 && g.rows >= 1, "{tag}");
                        let bounds = g.bounds();
                        assert!(bounds.x >= 0.0 && bounds.y >= g.heading.unwrap_or(0.0) && bounds.right() <= w && bounds.bottom() <= h, "{tag} bounds {bounds:?}");
                        assert!(g.cell.0 >= 1.0 && g.cell.1 >= 1.0, "{tag}");
                        for n in [0usize, 1, 3, 7, 12, 30] {
                            let wanted = mixed(n);
                            let p = plan(g, &wanted);
                            assert_eq!(p.placed.len(), n, "{tag}");
                            let mut taken = std::collections::HashSet::new();
                            for (i, pl) in p.placed.iter().enumerate() {
                                let (cw, ch) = pl.size.cells();
                                assert!(cw <= wanted[i].cells().0 && ch <= wanted[i].cells().1, "{tag}: never bigger than asked");
                                assert!(pl.col + cw <= g.cols, "{tag}: {pl:?}");
                                for c in pl.col..pl.col + cw {
                                    for r in pl.row..pl.row + ch {
                                        assert!(taken.insert((c, r)), "{tag}: cell {c},{r} twice");
                                    }
                                }
                                let off = p.offset_for(i, 0);
                                let r = p.rect(i, off).unwrap();
                                let view = g.bounds();
                                assert!(r.x >= view.x - 0.01 && r.y >= view.y - 0.01 && r.right() <= view.right() + 0.01 && r.bottom() <= view.bottom() + 0.01, "{tag}: item {i} {r:?} outside {view:?} at {off}");
                                assert_eq!(r.w, r.w.floor(), "{tag}");
                            }
                            let mut seen = vec![false; n];
                            let mut stack = if n > 0 { vec![0usize] } else { vec![] };
                            while let Some(i) = stack.pop() {
                                if std::mem::replace(&mut seen[i], true) {
                                    continue;
                                }
                                for d in Dir::ALL {
                                    if let Some(j) = p.step(i, d) {
                                        stack.push(j);
                                    }
                                }
                            }
                            assert!(seen.iter().all(|s| *s), "{tag}: with {n} items, unreachable {:?}", seen.iter().enumerate().filter(|(_, s)| !**s).map(|(i, _)| i).collect::<Vec<_>>());
                            for off in 0..=p.max_offset() {
                                assert!(p.window(off).len() <= 32, "{tag}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn keys_move_to_the_nearest_item_that_way_and_hold_at_the_edge() {
        let m = Metrics::nominal(1.0);
        let g = Grid { cols: 3, rows: 2, ..grid(822.0, 437.0, false, &m) };
        // a wide one first, then three small ones, then a large one
        let p = plan(g, &[Size::Wide, Size::Small, Size::Small, Size::Small, Size::Large]);
        let at = |i: usize| (p.placed[i].col, p.placed[i].row, p.placed[i].size);
        assert_eq!((at(0), at(1), at(2), at(3)), ((0, 0, Size::Wide), (2, 0, Size::Small), (0, 1, Size::Small), (1, 1, Size::Small)));
        assert_eq!(p.step(0, Dir::Right), Some(1));
        assert_eq!(p.step(1, Dir::Left), Some(0));
        assert_eq!(p.step(1, Dir::Right), None, "the end of the row holds");
        assert_eq!(p.step(0, Dir::Down), Some(2), "the nearest below, of the two under a wide one: the left");
        assert_eq!(p.step(3, Dir::Up), Some(0));
        assert_eq!(p.step(0, Dir::Up), None);
        assert_eq!(p.step(0, Dir::Left), None);
    }

    /// The room and a wrapped name's lead line stand inside the cell and clear of the glyph's drawing, the switch and the name's own lines at
    /// every text size; the room is level with the glyph and right of it, and a cell without the room for a part leaves it out.
    #[test]
    fn the_room_and_the_wrapped_name_stand_clear_of_every_other_part_of_the_cell() {
        let hit = |a: Frame, b: Frame| a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom();
        let mut wrapped = 0;
        for scale in [1.0f32, 1.5, 2.0] {
            let m = Metrics::nominal(scale);
            for (look, w, h) in [(Look::Stacked, 213.0, 163.0), (Look::Stacked, 170.0, 142.0), (Look::Stacked, 213.0, 200.0), (Look::Big, 404.0, 328.0), (Look::Compact, 404.0, 190.0), (Look::Compact, 404.0, 120.0), (Look::Mini, 300.0, 60.0)] {
                for switch in [None, Some((84.0, 48.0))] {
                    for headline in [false, true] {
                        let (w, h) = (w * scale.min(1.5), h * scale.min(1.5));
                        let (first, second) = parts::lines_of(look, headline, h, &m);
                        let s = parts::Sizes { main: first.height(&m), second: second.height(&m), switch, headline };
                        let p = parts::parts(look, w, h, &s, &m);
                        let t = tags(look, w, &p, &m, headline, true);
                        let tag = format!("{look:?} {w}x{h} scale {scale} switch {switch:?} headline {headline}: {p:?} {t:?}");
                        let cell = Frame::new(0.0, 0.0, w, h);
                        let o = optical(p.glyph.w);
                        let seen = Frame::new(p.glyph.x + o, p.glyph.y + o, p.glyph.w - 2.0 * o, p.glyph.h - 2.0 * o);
                        for f in [t.area, t.lead].into_iter().flatten() {
                            assert!(f.x >= 0.0 && f.y >= 0.0 && f.right() <= cell.right() && f.bottom() <= cell.bottom(), "{tag}: inside the cell");
                            assert!(!hit(f, seen) && !hit(f, p.main) && !hit(f, p.second) && p.switch.is_none_or(|sw| !hit(f, sw)), "{tag}");
                        }
                        if let (Some(a), Some(l)) = (t.area, t.lead) {
                            assert!(!hit(a, l), "{tag}");
                        }
                        if let Some(l) = t.lead {
                            wrapped += 1;
                            assert!(l.x == p.main.x && l.w == p.main.w && l.bottom() + (p.main.h * 0.15).round() == p.main.y && !headline, "{tag}: a line over the name's");
                        }
                        if let (Some(a), Look::Stacked | Look::Big) = (t.area, look) {
                            assert!(a.x >= seen.right() && (a.y + a.h / 2.0 - (seen.y + seen.h / 2.0)).abs() <= 1.0, "{tag}: right of the glyph, level with it");
                            assert!(a.right() <= p.switch.map_or(w - m.pad_x, |sw| sw.x) + 0.01, "{tag}");
                        }
                        assert_eq!(tags(look, w, &p, &m, headline, false).area, None, "{tag}: no area, no line for it");
                        if look == Look::Mini {
                            assert_eq!(t, Tags::default(), "{tag}");
                        }
                    }
                }
            }
        }
        assert!(wrapped > 0, "some cell has room for a name on two lines");
    }
}
