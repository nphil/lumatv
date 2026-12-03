//! The Home grid, as one model (the port of `LayoutGrid.js`, which stays the QML's until Home's kind flips): where each card is drawn,
//! what Settings' Home widgets page changes and what the layout editor moves. The stage is 1920x1080, the safe area and the status bar
//! above the grid, `cols` columns `gutter` apart and rows that are a count or a list of pixel heights; a card is whole cells and never
//! overlaps another; a change that would overlap is refused; a new card takes the first free place at the first size of a ladder that
//! fits; the TV's pixel rows become [`UNIFORM_ROWS`] equal rows when a layout is edited. A layout is the merged document Home holds (the
//! shipped `layout.json` under the owner's), kept as JSON so the owner's file round-trips key for key; nothing here changes one in place.

use serde_json::{Map, Value, json};

pub const STAGE_W: i32 = 1920;
pub const STAGE_H: i32 = 1080;
/// The editor's grid: 37 px rows 20 px apart on the TV's 892 px of card area.
pub const UNIFORM_ROWS: i64 = 16;

/// What a person can put on Home: the name and the glyph the add list shows, the smallest card worth drawing (columns, rows), the ladder
/// of sizes a new card tries (largest first) and the id a first card of the type gets.
pub struct Type {
    pub id: &'static str,
    pub title: &'static str,
    pub icon: &'static str,
    pub min: (i64, i64),
    pub want: &'static [(i64, i64)],
    pub first_id: &'static str,
    pub fixed: bool,
    pub default_title: Option<&'static str>,
}

pub const TYPES: &[Type] = &[
    Type { id: "clock", title: "Clock", icon: "clock", min: (2, 3), want: &[(4, 4), (3, 4), (3, 3), (2, 3)], first_id: "clock", fixed: false, default_title: None },
    Type { id: "calendar", title: "Calendar", icon: "calendar", min: (2, 3), want: &[(4, 4), (3, 4), (3, 3), (2, 3)], first_id: "calendar", fixed: false, default_title: None },
    Type { id: "weather", title: "Weather", icon: "sun", min: (2, 3), want: &[(4, 6), (3, 6), (3, 4), (2, 4), (2, 3)], first_id: "weather", fixed: false, default_title: None },
    Type { id: "news", title: "News", icon: "file-text", min: (3, 4), want: &[(5, 7), (4, 6), (4, 5), (3, 5), (3, 4)], first_id: "news", fixed: false, default_title: None },
    Type { id: "onhome", title: "Smart home", icon: "house-wifi", min: (3, 3), want: &[(6, 9), (6, 7), (6, 5), (4, 9), (4, 5), (4, 4), (3, 4), (3, 3)], first_id: "onhome", fixed: false, default_title: Some("Smart home") },
    Type { id: "dock", title: "Apps", icon: "layout-grid", min: (3, 3), want: &[(12, 4), (6, 4), (6, 3), (4, 3), (3, 3)], first_id: "dock", fixed: true, default_title: None },
];
/// The types the add list offers, in its order. The dock is moved and resized, never added or removed.
pub const ADDABLE: &[&str] = &["clock", "calendar", "weather", "news", "onhome"];
/// The widths Settings offers, in columns of the twelve.
pub const SIZES: &[(&str, &str, i64)] = &[("small", "Small", 4), ("half", "Half", 6), ("wide", "Wide", 8)];

/// The shipped layout (`payload/theme/layout.json`), the base every owner's file is merged over.
pub fn shipped() -> Value {
    serde_json::from_str(include_str!("../../../../payload/theme/layout.json")).expect("the shipped layout is JSON")
}

pub fn type_of(name: &str) -> Option<&'static Type> {
    TYPES.iter().find(|t| t.id == name)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn centre(&self) -> (f32, f32) {
        (self.x as f32 + self.w as f32 / 2.0, self.y as f32 + self.h as f32 / 2.0)
    }
}

/// One card's numbers, read out of its JSON object.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: String,
    pub kind: String,
    pub col: i64,
    pub row: i64,
    pub span: i64,
    pub rows: i64,
    pub hidden: bool,
    pub title: Option<String>,
}

/// Why a change was turned down; `Edge` is a press that goes nowhere.
#[derive(Clone, Debug, PartialEq)]
pub enum Refusal {
    Edge,
    Overlap(Entry),
    Small(Entry),
    Full,
    Missing,
    Unknown,
    Fixed,
}

pub type Changed = Result<(Value, Entry), Refusal>;

fn num(v: Option<&Value>, d: i64) -> i64 {
    v.and_then(Value::as_f64).filter(|f| f.is_finite()).map_or(d, |f| f.round() as i64)
}

fn clamp(v: i64, a: i64, b: i64) -> i64 {
    v.max(a).min(b)
}

pub fn entry_of(v: &Value) -> Option<Entry> {
    let o = v.as_object()?;
    let kind = o.get("type")?.as_str()?.to_owned();
    Some(Entry {
        id: o.get("id").and_then(Value::as_str).unwrap_or("").to_owned(),
        kind,
        col: num(o.get("col"), 0),
        row: num(o.get("row"), 0),
        span: num(o.get("span"), 1),
        rows: num(o.get("rows"), 1),
        hidden: o.get("hidden").and_then(Value::as_bool) == Some(true),
        title: o.get("title").and_then(Value::as_str).map(str::to_owned),
    })
}

impl Entry {
    pub fn kind_of(&self) -> Option<&'static Type> {
        type_of(&self.kind)
    }
    /// The name a card goes by: its own title, else its type's.
    pub fn title(&self) -> String {
        self.title.clone().unwrap_or_else(|| self.kind_of().map_or(self.kind.clone(), |t| t.title.to_owned()))
    }
    pub fn is_dock(&self) -> bool {
        self.kind == "dock"
    }
    pub(super) fn min(&self) -> (i64, i64) {
        self.kind_of().map_or((1, 1), |t| t.min)
    }
    fn with(&self, col: i64, row: i64, span: i64, rows: i64) -> Entry {
        Entry { col, row, span, rows, ..self.clone() }
    }
    fn overlaps(&self, o: &Entry) -> bool {
        self.col < o.col + o.span && o.col < self.col + self.span && self.row < o.row + o.rows && o.row < self.row + self.rows
    }
}

/// A widget's cells: the first column and row, how many columns and rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub col: i64,
    pub row: i64,
    pub span: i64,
    pub rows: i64,
}

impl Entry {
    pub fn place(&self) -> Place {
        Place { col: self.col, row: self.row, span: self.span, rows: self.rows }
    }
}

/// The side of a widget an arrow resizes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Up,
    Down,
}

impl Side {
    /// `p` with this side moved a cell out (`grow`) or in.
    pub fn moved(self, p: Place, grow: bool) -> Place {
        let d = if grow { 1 } else { -1 };
        match self {
            Side::Right => Place { span: p.span + d, ..p },
            Side::Left => Place { col: p.col - d, span: p.span + d, ..p },
            Side::Down => Place { rows: p.rows + d, ..p },
            Side::Up => Place { row: p.row - d, rows: p.rows + d, ..p },
        }
    }
}

/// The cards as JSON objects.
pub fn widgets(layout: &Value) -> &[Value] {
    layout.get("widgets").and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

/// The cards as entries; objects with no type are not cards.
pub fn entries(layout: &Value) -> Vec<Entry> {
    widgets(layout).iter().filter_map(entry_of).collect()
}

pub fn index_of(layout: &Value, id: &str) -> Option<usize> {
    widgets(layout).iter().position(|w| w.get("id").and_then(Value::as_str) == Some(id))
}

pub fn find(layout: &Value, id: &str) -> Option<Entry> {
    index_of(layout, id).and_then(|i| entry_of(&widgets(layout)[i]))
}

/// The id of the dock, if the layout has one.
pub fn dock_id(layout: &Value) -> Option<String> {
    entries(layout).into_iter().find(Entry::is_dock).map(|e| e.id)
}

/// Whether a card of this type is there but hidden (adding one brings it back).
pub fn hidden_of(layout: &Value, kind: &str) -> bool {
    entries(layout).iter().any(|e| e.kind == kind && e.hidden)
}

pub fn grid(layout: &Value) -> (i64, i64) {
    let g = layout.get("grid");
    (num(g.and_then(|g| g.get("cols")), 12).max(1), num(g.and_then(|g| g.get("gutter")), 20))
}

fn safe(layout: &Value) -> (i64, i64) {
    let s = layout.get("safe");
    (num(s.and_then(|s| s.get("x")), 64), num(s.and_then(|s| s.get("y")), 54))
}

// ---- geometry
pub fn area(layout: &Value) -> Rect {
    let (sx, sy) = safe(layout);
    let sb = layout.get("statusBar");
    let y = sy + num(sb.and_then(|s| s.get("height")), 60) + num(sb.and_then(|s| s.get("gap")), 20);
    Rect { x: sx as i32, y: y as i32, w: (STAGE_W as i64 - 2 * sx) as i32, h: (STAGE_H as i64 - sy - y) as i32 }
}

pub fn pixel_rows(layout: &Value) -> Option<Vec<f64>> {
    layout.pointer("/grid/rows").and_then(Value::as_array).map(|a| a.iter().map(|v| v.as_f64().unwrap_or(0.0)).collect())
}

pub fn row_count(layout: &Value) -> i64 {
    match layout.pointer("/grid/rows") {
        Some(Value::Array(a)) => a.len() as i64,
        other => num(other, 8).max(1),
    }
}

pub fn row_heights(layout: &Value) -> Vec<f64> {
    if let Some(p) = pixel_rows(layout) {
        return p;
    }
    let a = area(layout);
    let n = row_count(layout);
    let (_, gutter) = grid(layout);
    let h = (a.h as f64 - ((n - 1) * gutter) as f64) / n as f64;
    vec![h; n as usize]
}

/// One cell's size (the uniform cell: with pixel rows the height is the mean).
pub fn cell_size(layout: &Value) -> (f64, f64) {
    cell_size_in(layout, area(layout))
}

pub(super) fn cell_size_in(layout: &Value, a: Rect) -> (f64, f64) {
    let (cols, gutter) = grid(layout);
    let n = row_count(layout);
    ((a.w as f64 - ((cols - 1) * gutter) as f64) / cols as f64, (a.h as f64 - ((n - 1) * gutter) as f64) / n as f64)
}

/// Where a card is drawn, whole pixels.
pub fn rect_of(layout: &Value, e: &Entry) -> Rect {
    let a = area(layout);
    let (cols, gutter) = grid(layout);
    let rows = row_heights(layout);
    let cw = (a.w as f64 - ((cols - 1) * gutter) as f64) / cols as f64;
    let mut y = a.y as f64;
    let mut h = 0.0;
    let first = (e.row.max(0) as usize).min(rows.len());
    let last = ((e.row + e.rows).max(0) as usize).min(rows.len());
    for row in &rows[..first] {
        y += row + gutter as f64;
    }
    for (k, row) in rows.iter().enumerate().take(last).skip(first) {
        h += row + if k as i64 > e.row { gutter as f64 } else { 0.0 };
    }
    Rect {
        x: (a.x as f64 + e.col as f64 * (cw + gutter as f64)).round() as i32,
        y: y.round() as i32,
        w: (e.span as f64 * cw + ((e.span - 1) * gutter) as f64).round() as i32,
        h: h.round() as i32,
    }
}

/// The editor always uses equal rows and reserves screen space for the tools.
pub fn uniform_rect(layout: &Value, a: Rect, e: &Entry) -> Rect {
    let (cw, ch) = cell_size_in(layout, a);
    let gap = grid(layout).1 as f64;
    Rect {
        x: (a.x as f64 + e.col as f64 * (cw + gap)).round() as i32,
        y: (a.y as f64 + e.row as f64 * (ch + gap)).round() as i32,
        w: (e.span as f64 * (cw + gap) - gap).round() as i32,
        h: (e.rows as f64 * (ch + gap) - gap).round() as i32,
    }
}

/// The layout as it is drawn under a status bar `h` tall (the text size grew it): the bar's height is `h`, and pixel rows shrink in
/// proportion so the grid still ends at the safe edge. The owner's file is never this.
pub fn with_status_height(layout: &Value, h: f32) -> Value {
    let mut out = layout.clone();
    let was = layout.pointer("/statusBar/height").and_then(Value::as_f64).unwrap_or(60.0);
    if (h as f64 - was).abs() < 0.5 {
        return out;
    }
    out["statusBar"]["height"] = json!(h);
    if let Some(rows) = pixel_rows(layout) {
        let sum: f64 = rows.iter().sum();
        let target = (sum - (h as f64 - was)).max(rows.len() as f64);
        let mut scaled: Vec<f64> = rows.iter().map(|r| (r * target / sum.max(1.0)).floor()).collect();
        let short = target - scaled.iter().sum::<f64>();
        if let Some(last) = scaled.last_mut() {
            *last += short;
        }
        out["grid"]["rows"] = Value::Array(scaled.iter().map(|r| json!(r)).collect());
    }
    out
}

// ---- entries
fn with_widgets(layout: &Value, list: Vec<Value>) -> Value {
    let mut l = layout.clone();
    l["widgets"] = Value::Array(list);
    l
}

fn to_json(e: &Entry, base: &Value) -> Value {
    let mut o = base.as_object().cloned().unwrap_or_default();
    o.insert("id".into(), json!(e.id));
    o.insert("type".into(), json!(e.kind));
    o.insert("col".into(), json!(e.col));
    o.insert("row".into(), json!(e.row));
    o.insert("span".into(), json!(e.span));
    o.insert("rows".into(), json!(e.rows));
    if e.hidden {
        o.insert("hidden".into(), json!(true));
    } else {
        o.remove("hidden");
    }
    match &e.title {
        Some(t) => {
            o.insert("title".into(), json!(t));
        }
        None => {
            o.remove("title");
        }
    }
    Value::Object(o)
}

fn replace_at(layout: &Value, i: usize, e: &Entry) -> Value {
    let mut w = widgets(layout).to_vec();
    w[i] = to_json(e, &w[i]);
    with_widgets(layout, w)
}

/// An entry the grid can hold: inside the grid, no smaller than a cell.
fn tidy(layout: &Value, e: &Entry) -> Entry {
    let (cols, _) = grid(layout);
    let n = row_count(layout);
    let span = clamp(e.span, 1, cols);
    let rows = clamp(e.rows, 1, n);
    Entry { span, rows, col: clamp(e.col, 0, cols - span), row: clamp(e.row, 0, n - rows), ..e.clone() }
}

pub(super) fn fits(layout: &Value, e: &Entry) -> bool {
    let (cols, _) = grid(layout);
    e.span >= 1 && e.rows >= 1 && e.col >= 0 && e.row >= 0 && e.col + e.span <= cols && e.row + e.rows <= row_count(layout)
}

/// Another card (a hidden one takes no room) whose cells meet `e`'s; cards are told apart by id.
pub fn blocker(layout: &Value, e: &Entry) -> Option<Entry> {
    widgets(layout).iter().filter_map(entry_of).find(|o| o.id != e.id && !o.hidden && e.overlaps(o))
}

pub fn overlaps(layout: &Value, e: &Entry) -> bool {
    blocker(layout, e).is_some()
}

/// A layout with every entry made to fit: objects with no type are dropped, ids made unique, each cut to the grid.
pub fn tidy_layout(layout: &Value) -> Value {
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for w in widgets(layout) {
        let Some(e) = entry_of(w) else { continue };
        let mut o = tidy(layout, &e);
        let base = if o.id.is_empty() { o.kind.clone() } else { o.id.clone() };
        let mut id = base.clone();
        let mut n = 2;
        while seen.contains(&id) {
            id = format!("{base}-{n}");
            n += 1;
        }
        seen.push(id.clone());
        o.id = id;
        out.push(to_json(&o, w));
    }
    with_widgets(layout, out)
}

/// The TV's pixel rows to [`UNIFORM_ROWS`] equal ones, each card keeping the rows nearest the pixels it covered. A layout whose rows are a
/// count comes back as it was.
pub fn to_uniform(layout: &Value) -> Value {
    let Some(pix) = pixel_rows(layout) else { return layout.clone() };
    let (_, gutter) = grid(layout);
    let g = gutter as f64;
    let n = UNIFORM_ROWS;
    let c = (area(layout).h as f64 - ((n - 1) * gutter) as f64) / n as f64;
    let at = |r: usize| pix.get(r).copied().unwrap_or(0.0);
    let list = widgets(layout)
        .iter()
        .map(|w| {
            let Some(e) = entry_of(w) else { return w.clone() };
            let mut y0 = 0.0;
            for r in 0..e.row.max(0) as usize {
                y0 += at(r) + g;
            }
            let mut h = 0.0;
            for k in (e.row.max(0) as usize)..(e.row + e.rows).max(0) as usize {
                h += at(k) + if k as i64 > e.row { g } else { 0.0 };
            }
            let row = (y0 / (c + g)).round() as i64;
            let rows = (((h + g) / (c + g)).round() as i64).max(1);
            to_json(&Entry { row, rows, ..e }, w)
        })
        .collect();
    let mut out = with_widgets(layout, list);
    out["grid"]["rows"] = json!(n);
    tidy_layout(&out)
}

/// Whether a card lies above (`dy` < 0) or below one with columns in common.
pub fn has_beside(layout: &Value, id: &str, dy: i64) -> bool {
    let Some(e) = find(layout, id) else { return false };
    entries(layout).iter().any(|o| {
        o.id != id && !o.hidden && o.col < e.col + e.span && e.col < o.col + o.span && if dy < 0 { o.row + o.rows <= e.row } else { o.row >= e.row + e.rows }
    })
}

// ---- changing one card
/// A move or a resize to the numbers `next` gives (`None` keeps the card's own).
pub fn change(layout: &Value, id: &str, col: Option<i64>, row: Option<i64>, span: Option<i64>, rows: Option<i64>) -> Changed {
    let i = index_of(layout, id).ok_or(Refusal::Missing)?;
    let e = entry_of(&widgets(layout)[i]).ok_or(Refusal::Missing)?;
    let o = e.with(col.unwrap_or(e.col), row.unwrap_or(e.row), span.unwrap_or(e.span), rows.unwrap_or(e.rows));
    if o.col == e.col && o.row == e.row && o.span == e.span && o.rows == e.rows {
        return Err(Refusal::Edge);
    }
    let m = e.min();
    if (o.span < e.span && o.span < m.0) || (o.rows < e.rows && o.rows < m.1) {
        return Err(Refusal::Small(e));
    }
    if !fits(layout, &o) {
        return Err(Refusal::Edge);
    }
    if let Some(b) = blocker(layout, &o) {
        return Err(Refusal::Overlap(b));
    }
    Ok((replace_at(layout, i, &o), o))
}

/// The nearest in-bounds origin for a card's whole footprint, independent of occupancy.
pub(super) fn clamp_move(e: &Entry, (cols, rows): (i64, i64), col: i64, row: i64) -> (i64, i64) {
    (clamp(col, 0, cols - e.span), clamp(row, 0, rows - e.rows))
}

/// Puts a widget at `to`. A move (the size kept) always finds room for what it lands on ([`relocate`]); for a change of size what was in the way
/// moves aside the way the change pushes ([`push_for`]), and what that moves into another moves that on, so one change can glide several widgets. Nothing changes when a widget would have to leave the grid (`Full`), when `to` is outside the grid or
/// where the widget is now (`Edge`), or when it is below the type's smallest and smaller than now (`Small`). A hidden widget takes no room.
pub fn place(layout: &Value, id: &str, to: Place) -> Result<Value, Refusal> {
    let before = entries(layout);
    let at = before.iter().position(|o| o.id == id).ok_or(Refusal::Missing)?;
    let e = &before[at];
    let mover = e.with(to.col, to.row, to.span, to.rows);
    if mover.place() == e.place() {
        return Err(Refusal::Edge);
    }
    let m = e.min();
    if to.span < 1 || to.rows < 1 || (to.span < e.span && to.span < m.0) || (to.rows < e.rows && to.rows < m.1) {
        return Err(Refusal::Small(e.clone()));
    }
    if !fits(layout, &mover) {
        return Err(Refusal::Edge);
    }
    if (to.span, to.rows) == (e.span, e.rows) {
        return relocate(layout, &before, at, mover, true);
    }
    let push = push_for(e.place(), to);
    let mut now = before.clone();
    now[at] = mover.clone();
    let mut queue = vec![at];
    while let Some(p) = queue.pop() {
        let pusher = now[p].clone();
        for (k, n) in now.iter_mut().enumerate() {
            if k == at || k == p || n.hidden || !n.overlaps(&pusher) {
                continue;
            }
            match push {
                (1, 0) => n.col = pusher.col + pusher.span,
                (-1, 0) => n.col = pusher.col - n.span,
                (0, 1) => n.row = pusher.row + pusher.rows,
                _ => n.row = pusher.row - n.rows,
            }
            // a push that runs out of grid is not the end: what is in the way goes to free cells instead
            if !fits(layout, n) {
                return relocate(layout, &before, at, mover, false);
            }
            queue.push(k);
        }
    }
    let mut list = widgets(layout).to_vec();
    for (was, is) in before.iter().zip(&now) {
        if was.place() != is.place() {
            let i = index_of(layout, &is.id).ok_or(Refusal::Missing)?;
            list[i] = to_json(is, &list[i]);
        }
    }
    Ok(with_widgets(layout, list))
}

/// A widget moved onto others, as on a phone's home screen: a lone widget of its own size swaps places with it (`swap`, a move), otherwise what it lands on goes to
/// the first free cells that hold it, in reading order and at its own size. `Full` when some widget finds none.
fn relocate(layout: &Value, before: &[Entry], at: usize, mover: Entry, swap: bool) -> Result<Value, Refusal> {
    let mut now = before.to_vec();
    let old = now[at].clone();
    now[at] = mover.clone();
    let mut displaced: Vec<usize> = (0..now.len()).filter(|&k| k != at && !now[k].hidden && now[k].overlaps(&mover)).collect();
    if let [k] = displaced[..]
        && swap
        && (now[k].span, now[k].rows) == (old.span, old.rows)
        && !now[k].with(old.col, old.row, old.span, old.rows).overlaps(&mover)
    {
        now[k] = now[k].with(old.col, old.row, old.span, old.rows);
        displaced.clear();
    }
    displaced.sort_by_key(|&k| (before[k].row, before[k].col));
    let (cols, _) = grid(layout);
    let rows = row_count(layout);
    for &k in &displaced {
        let (span, tall) = (now[k].span, now[k].rows);
        let spot = (0..=rows - tall).flat_map(|row| (0..=cols - span).map(move |col| (col, row))).find(|&(col, row)| {
            let o = now[k].with(col, row, span, tall);
            !now.iter().enumerate().any(|(j, other)| j != k && !other.hidden && !(displaced.contains(&j) && other.overlaps(&mover)) && other.overlaps(&o))
        });
        let Some((col, row)) = spot else { return Err(Refusal::Full) };
        now[k] = now[k].with(col, row, now[k].span, now[k].rows);
    }
    let mut list = widgets(layout).to_vec();
    for (was, is) in before.iter().zip(&now) {
        if was.place() != is.place() {
            let i = index_of(layout, &is.id).ok_or(Refusal::Missing)?;
            list[i] = to_json(is, &list[i]);
        }
    }
    Ok(with_widgets(layout, list))
}

/// The way a change from `from` to `to` pushes what is in its way: the side that grew most (right, left, bottom, top when equal), or for a move the
/// way it went.
pub fn push_for(from: Place, to: Place) -> (i64, i64) {
    let grew = [
        (to.col + to.span - (from.col + from.span), (1, 0)),
        (from.col - to.col, (-1, 0)),
        (to.row + to.rows - (from.row + from.rows), (0, 1)),
        (from.row - to.row, (0, -1)),
    ];
    grew.iter().filter(|g| g.0 > 0).fold(None, |best: Option<&(i64, (i64, i64))>, g| if best.is_none_or(|b| g.0 > b.0) { Some(g) } else { best }).map_or((1, 0), |g| g.1)
}

/// The widget moved `dx` columns and `dy` rows.
pub fn shift(layout: &Value, id: &str, dx: i64, dy: i64) -> Result<Value, Refusal> {
    let e = find(layout, id).ok_or(Refusal::Missing)?;
    place(layout, id, Place { col: e.col + dx, row: e.row + dy, ..e.place() })
}

/// One side of a widget moved a cell out (`grow`) or in.
pub fn resize_side(layout: &Value, id: &str, side: Side, grow: bool) -> Result<Value, Refusal> {
    let e = find(layout, id).ok_or(Refusal::Missing)?;
    place(layout, id, side.moved(e.place(), grow))
}

/// The first cell that no widget covers, left to right then top to bottom: where a new widget goes.
pub fn free_spot(layout: &Value) -> Option<(i64, i64)> {
    let (cols, _) = grid(layout);
    let taken: Vec<Entry> = entries(layout).into_iter().filter(|e| !e.hidden).collect();
    (0..row_count(layout)).flat_map(|row| (0..cols).map(move |col| (col, row))).find(|&(col, row)| !taken.iter().any(|e| e.col <= col && col < e.col + e.span && e.row <= row && row < e.row + e.rows))
}

/// The biggest box of free cells with its top left at `spot`, no bigger than `cap` (columns, rows).
pub fn free_box(layout: &Value, spot: (i64, i64), cap: (i64, i64)) -> Place {
    let probe = Entry { id: String::new(), kind: String::new(), col: spot.0, row: spot.1, span: 1, rows: 1, hidden: false, title: None };
    let free = |span: i64, rows: i64| {
        let o = Entry { span, rows, ..probe.clone() };
        fits(layout, &o) && !overlaps(layout, &o)
    };
    let mut span = 1;
    while span < cap.0 && free(span + 1, 1) {
        span += 1;
    }
    let mut rows = 1;
    while rows < cap.1 && free(span, rows + 1) {
        rows += 1;
    }
    Place { col: spot.0, row: spot.1, span, rows }
}

// ---- finding room
fn first_free(layout: &Value, e: &Entry, sizes: &[(i64, i64)], exact: bool) -> Result<Entry, Refusal> {
    let n = row_count(layout);
    let (cols, _) = grid(layout);
    let occupied = entries(layout);
    let mut o = e.clone();
    for &(s, r) in sizes {
        (o.span, o.rows) = if exact { (s, r) } else { (s.min(cols), r.min(n)) };
        for row in 0..=n - o.rows {
            for col in 0..=cols - o.span {
                (o.col, o.row) = (col, row);
                if !occupied.iter().any(|other| !other.hidden && other.id != o.id && o.overlaps(other)) {
                    return Ok(o);
                }
            }
        }
    }
    Err(Refusal::Full)
}

fn fallbacks(e: &Entry) -> Vec<(i64, i64)> {
    let half = |v: i64| (v + 1) / 2;
    let mut s = vec![(e.span, e.rows)];
    if e.span > 2 {
        s.push((half(e.span), e.rows));
    }
    if e.rows > 2 {
        s.push((e.span, half(e.rows)));
        s.push((half(e.span), half(e.rows)));
    }
    s
}

fn at_least(sizes: &[(i64, i64)], min: (i64, i64)) -> Vec<(i64, i64)> {
    sizes.iter().copied().filter(|s| s.0 >= min.0 && s.1 >= min.1).collect()
}

/// An id for a new card of a type: the type's own while it is free, then `clock-2`, `clock-3`.
pub fn new_id(layout: &Value, kind: &str) -> String {
    let base = type_of(kind).map_or(kind, |t| t.first_id);
    let mut id = base.to_owned();
    let mut n = 2;
    while index_of(layout, &id).is_some() {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

/// Adds a card of `kind` in the first free place of its ladder; a hidden card of that type comes back instead. The new layout and the id.
pub fn add(layout: &Value, kind: &str) -> Result<(Value, String), Refusal> {
    let t = type_of(kind).ok_or(Refusal::Unknown)?;
    if t.fixed {
        return Err(Refusal::Fixed);
    }
    if let Some(h) = entries(layout).into_iter().find(|e| e.kind == kind && e.hidden) {
        return show(layout, &h.id);
    }
    let e = Entry { id: new_id(layout, kind), kind: kind.to_owned(), col: 0, row: 0, span: 1, rows: 1, hidden: false, title: t.default_title.map(str::to_owned) };
    let placed = first_free(layout, &e, &at_least(t.want, t.min), false)?;
    let mut w = widgets(layout).to_vec();
    w.push(to_json(&placed, &Value::Null));
    Ok((with_widgets(layout, w), placed.id))
}

/// Adds a card of `kind` with its top left at `spot`, at the biggest size of the type's ladder that is free there and that `holds` says the card can
/// draw its content in. A hidden card of the type comes back instead, with the settings it had. The new layout and the id.
pub fn add_at(layout: &Value, kind: &str, spot: (i64, i64), holds: &dyn Fn(&Entry) -> bool) -> Result<(Value, String), Refusal> {
    let t = type_of(kind).ok_or(Refusal::Unknown)?;
    if t.fixed {
        return Err(Refusal::Fixed);
    }
    let hidden = widgets(layout).iter().enumerate().find_map(|(i, w)| entry_of(w).filter(|e| e.kind == kind && e.hidden).map(|e| (i, e)));
    let base = match &hidden {
        Some((_, e)) => Entry { hidden: false, ..e.clone() },
        None => Entry { id: new_id(layout, kind), kind: kind.to_owned(), col: 0, row: 0, span: 1, rows: 1, hidden: false, title: t.default_title.map(str::to_owned) },
    };
    for &(span, rows) in &at_least(t.want, t.min) {
        let o = base.with(spot.0, spot.1, span, rows);
        if !fits(layout, &o) || overlaps(layout, &o) || !holds(&o) {
            continue;
        }
        let mut list = widgets(layout).to_vec();
        match hidden {
            Some((i, _)) => list[i] = to_json(&o, &list[i]),
            None => list.push(to_json(&o, &Value::Null)),
        }
        return Ok((with_widgets(layout, list), o.id));
    }
    Err(Refusal::Full)
}

pub fn remove(layout: &Value, id: &str) -> Result<Value, Refusal> {
    let e = find(layout, id).ok_or(Refusal::Missing)?;
    if e.is_dock() {
        return Err(Refusal::Fixed);
    }
    Ok(with_widgets(layout, widgets(layout).iter().filter(|w| w.get("id").and_then(Value::as_str) != Some(id)).cloned().collect()))
}

/// Hiding keeps the card where it was; the room it took is free.
pub fn hide(layout: &Value, id: &str) -> Result<Value, Refusal> {
    let i = index_of(layout, id).ok_or(Refusal::Missing)?;
    let e = entry_of(&widgets(layout)[i]).ok_or(Refusal::Missing)?;
    if e.is_dock() {
        return Err(Refusal::Fixed);
    }
    Ok(replace_at(layout, i, &Entry { hidden: true, ..e }))
}

/// Showing puts a hidden card back where it was, or, if something has taken the place, in the first free one at its size, then smaller.
pub fn show(layout: &Value, id: &str) -> Result<(Value, String), Refusal> {
    let i = index_of(layout, id).ok_or(Refusal::Missing)?;
    let e = entry_of(&widgets(layout)[i]).ok_or(Refusal::Missing)?;
    let o = tidy(layout, &Entry { hidden: false, ..e });
    if !overlaps(layout, &o) {
        return Ok((replace_at(layout, i, &o), id.to_owned()));
    }
    let placed = first_free(layout, &o, &at_least(&fallbacks(&o), o.min()), false)?;
    Ok((replace_at(layout, i, &placed), id.to_owned()))
}

// ---- sizes and order
/// Which of the three widths a card has, or `custom`.
pub fn size_of(e: &Entry) -> &'static str {
    SIZES.iter().find(|s| s.2 == e.span).map_or("custom", |s| s.0)
}

/// The card made `span` columns wide: it grows to the right; one at the right edge grows to the left.
pub fn set_span(layout: &Value, id: &str, span: i64) -> Changed {
    let e = find(layout, id).ok_or(Refusal::Missing)?;
    let (cols, _) = grid(layout);
    if span > cols {
        return Err(Refusal::Edge);
    }
    let col = if e.col + e.span >= cols { cols - span } else { e.col.min(cols - span) };
    if span == e.span && col == e.col {
        return Err(Refusal::Edge);
    }
    change(layout, id, Some(col.max(0)), None, Some(span), None)
}

/// The ids of the cards on Home in reading order: top to bottom, then left to right; neither the dock nor a hidden card.
pub fn order(layout: &Value) -> Vec<String> {
    let mut list: Vec<Entry> = entries(layout).into_iter().filter(|e| !e.is_dock() && !e.hidden).collect();
    list.sort_by_key(|e| (e.row, e.col));
    list.into_iter().map(|e| e.id).collect()
}

/// Two cards trade places; a card may not end up smaller than its type's smallest.
pub fn swap(layout: &Value, a_id: &str, b_id: &str) -> Result<Value, Refusal> {
    let (ia, ib) = (index_of(layout, a_id).ok_or(Refusal::Missing)?, index_of(layout, b_id).ok_or(Refusal::Missing)?);
    if ia == ib {
        return Err(Refusal::Missing);
    }
    let (a, b) = (entry_of(&widgets(layout)[ia]).ok_or(Refusal::Missing)?, entry_of(&widgets(layout)[ib]).ok_or(Refusal::Missing)?);
    let na = a.with(b.col, b.row, b.span, b.rows);
    let nb = b.with(a.col, a.row, a.span, a.rows);
    let (ma, mb) = (a.min(), b.min());
    if na.span < ma.0 || na.rows < ma.1 {
        return Err(Refusal::Small(a));
    }
    if nb.span < mb.0 || nb.rows < mb.1 {
        return Err(Refusal::Small(b));
    }
    Ok(replace_at(&replace_at(layout, ia, &na), ib, &nb))
}

/// A card one place earlier (-1) or later (+1) in reading order.
pub fn nudge(layout: &Value, id: &str, d: i64) -> Result<Value, Refusal> {
    let o = order(layout);
    let i = o.iter().position(|x| x == id).ok_or(Refusal::Edge)? as i64;
    if i + d < 0 || i + d >= o.len() as i64 {
        return Err(Refusal::Edge);
    }
    swap(layout, id, &o[(i + d) as usize])
}

// ---- the owner's file
const RETIRED: &[&str] = &["version"];

/// Only what differs from the shipped layout (objects key by key, lists and numbers whole); `{}` for the shipped layout.
fn minimize(user: &Map<String, Value>, shipped: Option<&Map<String, Value>>, top: bool) -> Option<Map<String, Value>> {
    let mut out = Map::new();
    for (k, v) in user {
        if top && RETIRED.contains(&k.as_str()) {
            continue;
        }
        let s = shipped.and_then(|s| s.get(k));
        match (v.as_object(), s.and_then(Value::as_object)) {
            (Some(vo), Some(so)) => {
                if let Some(sub) = minimize(vo, Some(so), false) {
                    out.insert(k.clone(), Value::Object(sub));
                }
            }
            _ => {
                if s != Some(v) {
                    out.insert(k.clone(), v.clone());
                }
            }
        }
    }
    if out.is_empty() && !top { None } else { Some(out) }
}

/// What `layout.json` holds for a layout.
pub fn for_file(layout: &Value, shipped: &Value) -> Value {
    let mut o = layout.as_object().cloned().unwrap_or_default();
    o.insert(
        "widgets".into(),
        Value::Array(
            widgets(layout)
                .iter()
                .map(|w| {
                    let mut c = w.as_object().cloned().unwrap_or_default();
                    c.remove("_dock");
                    Value::Object(c)
                })
                .collect(),
        ),
    );
    Value::Object(minimize(&o, shipped.as_object(), true).unwrap_or_default())
}

/// A card's place in two words for a list: "left, top", "full width, bottom".
pub fn place_words(layout: &Value, e: &Entry) -> String {
    let third = |v: f64, n: f64| if v < n / 3.0 { 0 } else if v < 2.0 * n / 3.0 { 1 } else { 2 };
    let (cols, _) = grid(layout);
    let n = row_count(layout);
    let h = if e.span >= cols { "full width" } else { ["left", "centre", "right"][third(e.col as f64 + e.span as f64 / 2.0, cols as f64)] };
    let v = if e.rows >= n { "full height" } else { ["top", "middle", "bottom"][third(e.row as f64 + e.rows as f64 / 2.0, n as f64)] };
    format!("{h}, {v}")
}

// ---- the pointer
/// Where a card lands when dragged `dx`, `dy` pixels: whole cells, on the grid.
pub fn snap_move(layout: &Value, area: Rect, id: &str, dx: f32, dy: f32) -> Option<(i64, i64)> {
    let e = find(layout, id)?;
    let (cw, ch) = cell_size_in(layout, area);
    let (cols, gutter) = grid(layout);
    Some(clamp_move(
        &e,
        (cols, row_count(layout)),
        (e.col as f64 + dx as f64 / (cw + gutter as f64)).round() as i64,
        (e.row as f64 + dy as f64 / (ch + gutter as f64)).round() as i64,
    ))
}

/// The size a card takes when its corner `corner` (-1 or 1 on each axis: left or right, top or bottom) is dragged by `dx`, `dy` pixels: whole cells,
/// the opposite corner staying where it is, and never below the type's smallest (a card already below it may only grow). `e` is the card as the drag
/// began.
pub fn snap_corner(layout: &Value, area: Rect, e: &Entry, corner: (i64, i64), dx: f32, dy: f32) -> Place {
    let (cw, ch) = cell_size_in(layout, area);
    let (cols, gutter) = grid(layout);
    let m = e.min();
    let axis = |lo: i64, len: i64, edge: i64, total: i64, least: i64, shift: f64, stride: f64| -> (i64, i64) {
        let least = least.min(len);
        let moved = (shift / stride).round() as i64;
        if edge > 0 {
            (lo, clamp(len + moved, least, total - lo))
        } else {
            let lo2 = clamp(lo + moved, 0, lo + len - least);
            (lo2, len + lo - lo2)
        }
    };
    let (col, span) = axis(e.col, e.span, corner.0, cols, m.0, dx as f64, cw + gutter as f64);
    let (row, rows) = axis(e.row, e.rows, corner.1, row_count(layout), m.1, dy as f64, ch + gutter as f64);
    Place { col, row, span, rows }
}

/// The nearest card in a direction from `from` (the dock counts): the centres' offset along the axis plus twice the offset across it.
pub fn neighbour(layout: &Value, from: &str, dx: i64, dy: i64) -> Option<String> {
    let f = find(layout, from)?;
    nearest(layout, rect_of(layout, &f).centre(), from, dx, dy, None)
}

/// The nearest card in a direction from the point `at`, skipping the card `skip`; `extra` is one more thing a direction may reach, by name and centre
/// (the editor's "+" tile, which is no card).
pub fn nearest(layout: &Value, at: (f32, f32), skip: &str, dx: i64, dy: i64, extra: Option<(&str, (f32, f32))>) -> Option<String> {
    let mut best: Option<(f32, String)> = None;
    let cards = entries(layout).into_iter().filter(|e| e.id != skip && !e.hidden).map(|e| (rect_of(layout, &e).centre(), e.id));
    for ((cx, cy), id) in cards.chain(extra.map(|(id, c)| (c, id.to_owned()))) {
        let (ddx, ddy) = (cx - at.0, cy - at.1);
        if (dx != 0 && ddx * dx as f32 <= 0.0) || (dy != 0 && ddy * dy as f32 <= 0.0) {
            continue;
        }
        let (primary, secondary) = if dx != 0 { (ddx.abs(), ddy.abs()) } else { (ddy.abs(), ddx.abs()) };
        let score = primary + secondary * 2.0;
        if best.as_ref().is_none_or(|b| score < b.0) {
            best = Some((score, id));
        }
    }
    best.map(|b| b.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rects(l: &Value) -> Vec<(String, Rect)> {
        entries(l).iter().map(|e| (e.id.clone(), rect_of(l, e))).collect()
    }

    #[test]
    fn homes_own_cards_sit_where_lumahome_has_always_drawn_them() {
        let r = rects(&shipped());
        let at = |id: &str| r.iter().find(|x| x.0 == id).unwrap().1;
        assert_eq!(at("clock"), Rect { x: 64, y: 134, w: 584, h: 222 });
        assert_eq!(at("home"), Rect { x: 64, y: 376, w: 584, h: 238 });
        assert_eq!(at("news"), Rect { x: 64 + 4 * 151, y: 134, w: 735, h: 480 });
        assert_eq!(at("weather"), Rect { x: 1423, y: 134, w: 433, h: 480 });
        assert_eq!(at("dock"), Rect { x: 64, y: 634, w: 1792, h: 392 });
    }

    #[test]
    fn the_pixel_rows_become_sixteen_equal_rows() {
        let u = to_uniform(&shipped());
        assert_eq!(u["grid"]["rows"], json!(16));
        let got: Vec<(String, i64, i64)> = entries(&u).iter().map(|e| (e.id.clone(), e.row, e.rows)).collect();
        let want = [("clock", 0, 4), ("home", 4, 5), ("news", 0, 9), ("weather", 0, 9), ("dock", 9, 7)];
        assert_eq!(got, want.iter().map(|w| (w.0.to_owned(), w.1, w.2)).collect::<Vec<_>>());
        assert_eq!(to_uniform(&u), u);
    }

    #[test]
    fn a_card_moves_a_cell_and_is_refused_where_it_would_overlap_or_leave_the_grid() {
        let u = to_uniform(&shipped());
        let free = hide(&u, "news").unwrap();
        let (_, e) = change(&free, "clock", Some(1), None, None, None).unwrap();
        assert_eq!(e.col, 1);
        let blocked = change(&u, "clock", Some(1), None, None, None);
        assert!(matches!(blocked, Err(Refusal::Overlap(b)) if b.id == "news"));
        assert_eq!(change(&u, "clock", Some(-1), None, None, None), Err(Refusal::Edge));
        assert_eq!(change(&u, "clock", None, Some(-1), None, None), Err(Refusal::Edge));
        assert_eq!(change(&u, "nope", Some(1), None, None, None), Err(Refusal::Missing));
        let tiny = place(&free, "clock", Place { col: 0, row: 0, span: 2, rows: 3 }).unwrap();
        assert!(matches!(resize_side(&tiny, "clock", Side::Right, false), Err(Refusal::Small(_))));
        assert!(matches!(resize_side(&tiny, "clock", Side::Down, false), Err(Refusal::Small(_))));
    }

    #[test]
    fn a_new_card_takes_the_first_free_place_and_a_hidden_one_comes_back() {
        let u = to_uniform(&shipped());
        assert_eq!(add(&u, "clock").unwrap_err(), Refusal::Full);
        let free = remove(&u, "news").unwrap();
        let (l, id) = add(&free, "news").unwrap();
        let e = find(&l, &id).unwrap();
        assert_eq!((id.as_str(), e.col, e.row, e.span, e.rows), ("news", 4, 0, 5, 7));
        let hidden = hide(&u, "news").unwrap();
        let (back, id2) = add(&hidden, "news").unwrap();
        assert_eq!(id2, "news");
        assert!(!find(&back, "news").unwrap().hidden);
        assert_eq!(remove(&u, "dock"), Err(Refusal::Fixed));
        assert_eq!(hide(&u, "dock"), Err(Refusal::Fixed));
        assert_eq!(add(&u, "dock"), Err(Refusal::Fixed));
        assert_eq!(new_id(&u, "clock"), "clock-2");
    }

    #[test]
    fn sizes_order_and_the_file() {
        let u = to_uniform(&shipped());
        assert_eq!(size_of(&find(&u, "clock").unwrap()), "small");
        let hidden = hide(&u, "news").unwrap();
        let (wide, e) = set_span(&hidden, "weather", 8).unwrap();
        assert_eq!((e.col, e.span), (4, 8));
        assert_eq!(order(&wide), vec!["clock", "weather", "home"]);
        assert_eq!(for_file(&shipped(), &shipped()), json!({}));
        let file = for_file(&wide, &shipped());
        assert_eq!(file.as_object().unwrap().keys().cloned().collect::<Vec<_>>(), vec!["grid", "widgets"]);
        assert_eq!(file["grid"], json!({"rows": 16}));
        let mut merged = shipped();
        lumatv_tokens::merge(&mut merged, &file);
        assert_eq!(rects(&merged), rects(&wide));
        assert_eq!(place_words(&u, &find(&u, "clock").unwrap()), "left, top");
        assert_eq!(place_words(&u, &find(&u, "dock").unwrap()), "full width, bottom");
    }

    #[test]
    fn a_move_onto_others_swaps_a_same_sized_one_and_otherwise_sends_them_to_the_first_free_cells() {
        let full = shipped();
        let at = |l: &Value, id: &str| find(l, id).map(|e| e.place()).unwrap();
        let (clock, home) = (at(&full, "clock"), at(&full, "home"));
        let swapped = place(&full, "clock", home).unwrap();
        assert_eq!((at(&swapped, "clock"), at(&swapped, "home")), (home, clock), "the clock and the Smart home card trade places on a full grid");
        let free = hide(&full, "news").unwrap();
        let moved = place(&free, "weather", Place { col: 0, row: 0, span: 3, rows: 2 }).unwrap();
        assert_eq!(at(&moved, "clock"), Place { col: 3, row: 0, span: 4, rows: 1 }, "the first of them goes to the first free cells, at its own size");
        assert_eq!(at(&moved, "home"), Place { col: 7, row: 0, span: 4, rows: 1 });
        let over = place(&full, "weather", Place { col: 4, row: 0, span: 3, rows: 2 }).unwrap();
        assert_eq!((at(&over, "weather"), at(&over, "news")), (Place { col: 4, row: 0, span: 3, rows: 2 }, Place { col: 7, row: 0, span: 5, rows: 2 }), "News goes where the weather left room");
        assert_eq!(place(&over, "clock", Place { col: 4, row: 0, span: 4, rows: 1 }), Err(Refusal::Full), "no free cells hold the weather's three columns and two rows");
    }

    #[test]
    fn up_leaves_the_grid_from_a_card_with_nothing_over_it() {
        let u = to_uniform(&shipped());
        assert!(!has_beside(&u, "clock", -1));
        assert!(has_beside(&u, "home", -1));
        assert!(has_beside(&u, "clock", 1));
        assert_eq!(dock_id(&u).as_deref(), Some("dock"));
        assert!(!hidden_of(&u, "news"));
        assert!(hidden_of(&hide(&u, "news").unwrap(), "news"));
        assert_eq!(neighbour(&u, "clock", 1, 0).as_deref(), Some("news"));
        assert_eq!(neighbour(&u, "clock", 0, 1).as_deref(), Some("home"));
        assert_eq!(neighbour(&u, "home", 0, 1).as_deref(), Some("dock"));
    }

    #[test]
    fn a_drag_lands_on_whole_cells() {
        let u = to_uniform(&shipped());
        let (cw, ch) = cell_size(&u);
        assert_eq!(snap_move(&u, area(&u), "clock", (cw + 20.0) as f32 * 2.0, 0.0), Some((2, 0)));
        let clock = find(&u, "clock").unwrap().place();
        let grown = snap_corner(&u, area(&u), &find(&u, "clock").unwrap(), (1, 1), (cw + 20.0) as f32, (ch + 20.0) as f32);
        assert_eq!((grown.span, grown.rows), (5, 5));
        assert_eq!(push_for(clock, grown), (1, 0));
        let weather = find(&u, "weather").unwrap().place();
        let left = snap_corner(&u, area(&u), &find(&u, "weather").unwrap(), (-1, 1), -(cw + 20.0) as f32, 0.0);
        assert_eq!((left.col, left.span, left.rows), (8, 4, weather.rows));
        assert_eq!(push_for(weather, left), (-1, 0));
        let least = snap_corner(&u, area(&u), &find(&u, "clock").unwrap(), (1, 1), -5000.0, -5000.0);
        assert_eq!((least.span, least.rows), (2, 3));
    }

    fn at(l: &Value, id: &str) -> (i64, i64, i64, i64) {
        let p = find(l, id).unwrap().place();
        (p.col, p.row, p.span, p.rows)
    }

    #[test]
    fn a_widget_pushes_those_in_its_way_aside_and_the_chain_stops_at_the_grid_edge() {
        let l = json!({"grid": {"cols": 12, "rows": 16}, "widgets": [
            {"id": "a", "type": "clock", "col": 0, "row": 0, "span": 3, "rows": 4},
            {"id": "b", "type": "weather", "col": 3, "row": 0, "span": 4, "rows": 4},
            {"id": "c", "type": "news", "col": 8, "row": 0, "span": 4, "rows": 4},
            {"id": "d", "type": "news", "col": 3, "row": 4, "span": 4, "rows": 4}]});
        let one = shift(&l, "a", 1, 0).unwrap();
        assert_eq!((at(&one, "a"), at(&one, "b"), at(&one, "c")), ((1, 0, 3, 4), (4, 0, 4, 4), (8, 0, 4, 4)));
        let two = shift(&one, "a", 1, 0).unwrap();
        let all = entries(&two);
        assert!(all.iter().enumerate().all(|(i, x)| all[i + 1..].iter().all(|y| !x.overlaps(y))), "what a move lands on finds room somewhere else: {all:?}");
        let down = shift(&l, "b", 0, 1).unwrap();
        assert_eq!((at(&down, "b"), at(&down, "d")), ((3, 1, 4, 4), (7, 4, 4, 4)));
        assert_eq!(shift(&l, "a", -1, 0), Err(Refusal::Edge));
        assert_eq!(shift(&l, "nope", 1, 0), Err(Refusal::Missing));
        let hidden = hide(&l, "b").unwrap();
        assert_eq!(at(&shift(&hidden, "a", 1, 0).unwrap(), "b"), (3, 0, 4, 4), "a hidden widget takes no room and is not pushed");
    }

    #[test]
    fn a_widget_grows_or_shrinks_on_one_side_and_never_below_its_smallest() {
        let l = json!({"grid": {"cols": 12, "rows": 16}, "widgets": [
            {"id": "a", "type": "clock", "col": 2, "row": 0, "span": 4, "rows": 4},
            {"id": "b", "type": "weather", "col": 6, "row": 0, "span": 4, "rows": 4}]});
        let grown = resize_side(&l, "a", Side::Right, true).unwrap();
        assert_eq!((at(&grown, "a"), at(&grown, "b")), ((2, 0, 5, 4), (7, 0, 4, 4)));
        assert_eq!(at(&resize_side(&l, "a", Side::Left, true).unwrap(), "a"), (1, 0, 5, 4));
        assert_eq!(at(&resize_side(&l, "a", Side::Left, false).unwrap(), "a"), (3, 0, 3, 4));
        assert_eq!(at(&resize_side(&l, "a", Side::Down, true).unwrap(), "a"), (2, 0, 4, 5));
        let small = resize_side(&resize_side(&l, "a", Side::Right, false).unwrap(), "a", Side::Right, false).unwrap();
        assert_eq!(at(&small, "a").2, 2);
        assert!(matches!(resize_side(&small, "a", Side::Right, false), Err(Refusal::Small(_))));
    }

    #[test]
    fn the_free_spot_is_the_first_empty_cell_in_reading_order_and_a_new_card_takes_the_biggest_size_that_fits_there() {
        let l = json!({"grid": {"cols": 12, "rows": 16}, "widgets": [
            {"id": "a", "type": "clock", "col": 0, "row": 0, "span": 4, "rows": 4},
            {"id": "w", "type": "weather", "col": 5, "row": 0, "span": 3, "rows": 6}]});
        assert_eq!(free_spot(&l), Some((4, 0)));
        assert_eq!(add_at(&l, "news", (4, 0), &|_| true), Err(Refusal::Full), "a one-column gap holds no news card");
        let open = remove(&l, "w").unwrap();
        let (one, id) = add_at(&open, "news", (4, 0), &|_| true).unwrap();
        assert_eq!(at(&one, &id), (4, 0, 5, 7));
        let (narrow, id) = add_at(&open, "news", (4, 0), &|e| e.span <= 4).unwrap();
        assert_eq!(at(&narrow, &id), (4, 0, 4, 6), "the ladder skips the sizes the card cannot draw in");
        assert_eq!(free_box(&open, (4, 0), (3, 4)), Place { col: 4, row: 0, span: 3, rows: 4 });
        assert_eq!(free_box(&l, (4, 0), (3, 4)), Place { col: 4, row: 0, span: 1, rows: 4 });
        let full = json!({"grid": {"cols": 12, "rows": 16}, "widgets": [{"id": "d", "type": "dock", "col": 0, "row": 0, "span": 12, "rows": 16}]});
        assert_eq!(free_spot(&full), None);
    }

    #[test]
    fn a_hand_edited_layout_is_cut_to_the_grid_not_refused() {
        let mut l = shipped();
        l["widgets"] = json!([{"id": "a", "type": "clock", "col": 20, "row": 0, "span": 30, "rows": 1}, {"id": "a", "type": "news", "col": 0, "row": 0, "span": 1, "rows": 1}, {"nope": 1}]);
        let t = tidy_layout(&l);
        let e = entries(&t);
        assert_eq!(e.len(), 2);
        assert_eq!((e[0].col, e[0].span), (0, 12));
        assert_eq!(e[1].id, "a-2");
    }

    #[test]
    fn every_addable_type_has_a_ladder_no_smaller_than_its_smallest() {
        for name in ADDABLE {
            let t = type_of(name).unwrap();
            assert!(t.want.iter().all(|s| s.0 >= t.min.0 && s.1 >= t.min.1), "{name}");
            assert!(!t.title.is_empty() && !t.icon.is_empty() && !t.first_id.is_empty());
        }
    }
}
