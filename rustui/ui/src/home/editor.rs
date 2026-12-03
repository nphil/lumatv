//! Home editing as a small state machine. There is no `Editor` while Home is not being edited. While it is, Home looks as it always does and the
//! editor is in one of four states: on (a widget, the dock or the status bar chosen), moving or resizing the chosen widget, or a pop-up open on it.
//! Every finished step is kept at once ([`EditorOut::Keep`]); Back inside a move or a resize undoes that step, "Undo changes" goes back to how Home
//! was on entry, and Back with nothing open leaves. The grid rules (what a move pushes aside, what a size may be) are `grid`'s.

use super::dashboard_sizes;
use super::grid::{self, Entry, Place, Rect, Refusal, Side};
use super::onhome::layout::Metrics;
use crate::kit::focus::Dir;
use serde_json::{Value, json};

/// How long the widgets wiggle when editing starts.
pub const WIGGLE_MS: u64 = 1_000;
/// Editing ends by itself, kept, after this long with no key or click.
pub const IDLE_LEAVE_MS: u64 = 180_000;
/// A key after this long without one shows the cue (the pencil and "Editing Home") for [`CUE_MS`].
pub const CUE_AFTER_MS: u64 = 5_000;
pub const CUE_MS: u64 = 2_500;
/// How long the bump of a refused step lasts.
pub const BUMP_MS: u64 = 220;
/// How often the wiggle of editing's start turns: the surface aims the spring at the other side each time, so the compositor does the moving and a
/// step is the only frame this costs.
pub const WIGGLE_STEP_MS: u64 = 90;
/// The size of a corner handle, centred on the corner.
pub const HANDLE: f32 = 44.0;
/// The corners, as (-1 left or 1 right, -1 top or 1 bottom).
pub const CORNERS: [(i64, i64); 4] = [(-1, -1), (1, -1), (-1, 1), (1, 1)];
const DRAG_PX: f32 = 10.0;

/// What the pop-up and the keys act on: a widget (the dock is one), the status bar or the "+" tile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Widget(String),
    StatusBar,
    /// The "+" tile at the first free spot.
    Plus,
}

/// What the "+" tile is called to the grid's neighbour search.
const PLUS: &str = "+";

/// The pop-ups editing opens; what is in them is `edit_menus`'s.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Popup {
    /// The chosen element's: Move, Resize, Remove and its own options.
    Element,
    /// "+": Add widget, New dashboard, Undo changes.
    Plus,
    Add,
    NewDashboard,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    On,
    Moving,
    Resizing,
    Popup(Popup),
}

#[derive(Clone, Debug, PartialEq)]
pub enum EditorOut {
    /// Home shows this layout now; nothing is written.
    Preview(Value),
    /// A step is finished: Home shows this layout and it is saved.
    Keep(Value),
    /// Editing is over.
    Leave,
}

/// A refused step, shown as a small nudge the way it was pressed until `until`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bump {
    pub dir: (i64, i64),
    pub until: u64,
}

/// The layout a move or a resize began from, and the cells it is aiming at: every aim is placed from the start again, so what was pushed aside comes
/// back when the widget moves back.
struct Step {
    base: Value,
    goal: Place,
}

#[derive(Clone, Copy)]
enum Grab {
    /// Pressed on the chosen widget and not moved yet: a click, or the start of a drag.
    Press,
    Move,
    Corner((i64, i64)),
}

struct Drag {
    x: f32,
    y: f32,
    grab: Grab,
    on: bool,
    /// Where the pointer is, and where it took hold of the widget, measured from the widget's centre.
    at: (f32, f32),
    hold: (f32, f32),
}

pub struct Editor {
    /// Home on entry, as the editor holds it: what "Undo changes" returns to.
    entry: Value,
    /// What Home goes back to when editing ends: the last kept layout, the file's own until a step is kept.
    kept: Value,
    pub work: Value,
    target: Target,
    state: State,
    step: Option<Step>,
    drag: Option<Drag>,
    bump: Option<Bump>,
    wiggle_until: u64,
    cue_until: u64,
    last_key: u64,
    /// The time of the last tick and the wiggle step it was in.
    seen: u64,
    stepped: u64,
    scale: f32,
    metrics: Metrics,
    area: Rect,
}

fn delta(dir: Dir) -> (i64, i64) {
    match dir {
        Dir::Left => (-1, 0),
        Dir::Right => (1, 0),
        Dir::Up => (0, -1),
        Dir::Down => (0, 1),
    }
}

impl Editor {
    /// Editing `layout` with `id` chosen (the first widget when it is not on Home).
    pub fn new(layout: &Value, id: &str, now: u64, scale: f32) -> Self {
        let work = grid::tidy_layout(&grid::to_uniform(layout));
        let target = if grid::find(&work, id).is_some_and(|e| !e.hidden) {
            Target::Widget(id.to_owned())
        } else {
            Self::first(&work)
        };
        let scale = scale.max(1.0);
        let mut ed = Self {
            entry: work.clone(),
            kept: layout.clone(),
            work,
            target,
            state: State::On,
            step: None,
            drag: None,
            bump: None,
            wiggle_until: now + WIGGLE_MS,
            cue_until: 0,
            last_key: now,
            seen: now,
            stepped: now / WIGGLE_STEP_MS,
            scale,
            metrics: Metrics::nominal(scale),
            area: Rect { x: 0, y: 0, w: 0, h: 0 },
        };
        ed.area = ed.measure();
        ed
    }

    /// The layout Home returns to when editing ends, until a step is kept (it is the layout the editor was opened on when that is not Home's own).
    pub fn resting(mut self, layout: Value) -> Self {
        self.kept = layout;
        self
    }

    fn first(layout: &Value) -> Target {
        grid::order(layout).into_iter().next().or_else(|| grid::dock_id(layout)).map_or(Target::StatusBar, Target::Widget)
    }

    /// The grid's area as Home draws it: under a status bar the text size has made taller.
    fn measure(&self) -> Rect {
        let height = self.work.pointer("/statusBar/height").and_then(Value::as_f64).unwrap_or(60.0) as f32;
        grid::area(&grid::with_status_height(&self.work, (height * self.scale / 2.0).round() * 2.0))
    }

    /// The person's text size changed.
    pub fn set_scale(&mut self, scale: f32) {
        self.scale = scale.max(1.0);
        self.metrics = Metrics::nominal(self.scale);
        self.area = self.measure();
    }

    // ---- what the surface and the pop-ups read
    /// The layout on Home now (a step in flight is part of it).
    pub fn layout(&self) -> &Value {
        &self.work
    }

    /// The last kept layout, or the one Home came from while nothing is kept: what Home shows once editing ends.
    pub fn kept(&self) -> &Value {
        &self.kept
    }

    pub fn state(&self) -> State {
        self.state
    }

    pub fn popup(&self) -> Option<Popup> {
        match self.state {
            State::Popup(p) => Some(p),
            _ => None,
        }
    }

    pub fn target(&self) -> &Target {
        &self.target
    }

    /// The chosen widget, when a widget is chosen.
    pub fn entry(&self) -> Option<Entry> {
        match &self.target {
            Target::Widget(id) => grid::find(&self.work, id),
            Target::StatusBar | Target::Plus => None,
        }
    }

    pub fn is_dock(&self) -> bool {
        self.entry().is_some_and(|e| e.is_dock())
    }

    /// Whether anything differs from how Home was on entry (what "Undo changes" is for).
    pub fn dirty(&self) -> bool {
        self.work != self.entry
    }

    pub fn rect(&self, e: &Entry) -> Rect {
        grid::uniform_rect(&self.work, self.area, e)
    }

    /// The status bar's strip, above the grid.
    pub fn bar_rect(&self) -> Rect {
        Rect { x: 0, y: 0, w: grid::STAGE_W, h: self.area.y }
    }

    pub fn target_rect(&self) -> Option<Rect> {
        match &self.target {
            Target::Widget(_) => self.entry().map(|e| self.rect(&e)),
            Target::StatusBar => Some(self.bar_rect()),
            Target::Plus => self.plus_rect(),
        }
    }

    /// The "+" tile's box.
    pub fn plus_rect(&self) -> Option<Rect> {
        let p = self.plus_place()?;
        Some(self.rect(&Entry { id: String::new(), kind: String::new(), col: p.col, row: p.row, span: p.span, rows: p.rows, hidden: false, title: None }))
    }

    /// The handle of a corner of the chosen widget; only while resizing.
    pub fn handle(&self, corner: (i64, i64)) -> Option<Rect> {
        if self.state != State::Resizing {
            return None;
        }
        let r = self.rect(&self.entry()?);
        let (x, y) = ((r.x + if corner.0 > 0 { r.w } else { 0 }) as f32, (r.y + if corner.1 > 0 { r.h } else { 0 }) as f32);
        Some(Rect { x: (x - HANDLE / 2.0) as i32, y: (y - HANDLE / 2.0) as i32, w: HANDLE as i32, h: HANDLE as i32 })
    }

    /// The widget being dragged or aimed at, in the cells it is aimed at (the layout shows it there already).
    pub fn goal(&self) -> Option<Place> {
        self.step.as_ref().map(|s| s.goal)
    }

    /// The chosen widget and where its centre is while the pointer carries it: under the pointer, where it took hold.
    pub fn carried(&self) -> Option<(&str, (f32, f32))> {
        let d = self.drag.as_ref().filter(|d| d.on && matches!(d.grab, Grab::Move))?;
        let Target::Widget(id) = &self.target else { return None };
        Some((id, (d.at.0 - d.hold.0, d.at.1 - d.hold.1)))
    }

    pub fn bump(&self) -> Option<Bump> {
        self.bump
    }

    /// The widgets wiggle: editing has just begun.
    pub fn wiggling(&self) -> bool {
        self.wiggle_until > 0
    }

    /// The pencil and the "Editing Home" label are showing.
    pub fn cue(&self) -> bool {
        self.cue_until > 0
    }

    /// The cells of the "+" tile: the first free spot in reading order, big on an empty Home (nothing but the dock), a small box otherwise. None when
    /// the grid is full.
    pub fn plus_place(&self) -> Option<Place> {
        let spot = grid::free_spot(&self.work)?;
        let empty = grid::entries(&self.work).iter().all(|e| e.is_dock() || e.hidden);
        Some(grid::free_box(&self.work, spot, if empty { (6, 9) } else { (3, 4) }))
    }

    pub fn state_json(&self) -> Value {
        let (state, popup) = match self.state {
            State::On => ("on", None),
            State::Moving => ("moving", None),
            State::Resizing => ("resizing", None),
            State::Popup(p) => ("popup", Some(format!("{p:?}").to_lowercase())),
        };
        let sel = match &self.target {
            Target::Widget(id) => id.as_str(),
            Target::StatusBar => "statusBar",
            Target::Plus => "plus",
        };
        json!({"state": state, "popup": popup, "sel": sel, "dirty": self.dirty(), "goal": self.goal().map(|g| json!([g.col, g.row, g.span, g.rows]))})
    }

    // ---- time
    /// The next time anything here changes by itself.
    pub fn due_at(&self) -> Option<u64> {
        let step = self.step_ms().map(|s| (self.seen / s + 1) * s);
        [Some(self.last_key + IDLE_LEAVE_MS), self.bump.map(|b| b.until), Some(self.cue_until).filter(|&t| t > 0), Some(self.wiggle_until).filter(|&t| t > 0), step].into_iter().flatten().min()
    }

    /// The length of a wiggle step: only while the wiggle of editing's start lasts.
    pub fn step_ms(&self) -> Option<u64> {
        (self.wiggle_until > 0).then_some(WIGGLE_STEP_MS)
    }

    /// Time passed: whether to draw again, and the end of editing after [`IDLE_LEAVE_MS`] with no key (a step in flight is undone first).
    pub fn tick(&mut self, now: u64) -> (bool, Vec<EditorOut>) {
        let mut outs = Vec::new();
        if now >= self.last_key + IDLE_LEAVE_MS {
            self.undo_step(&mut outs);
            outs.push(EditorOut::Leave);
            return (true, outs);
        }
        self.seen = now;
        let mut redraw = false;
        if let Some(s) = self.step_ms()
            && now / s != self.stepped
        {
            self.stepped = now / s;
            redraw = true;
        }
        if self.bump.is_some_and(|b| now >= b.until) {
            self.bump = None;
            redraw = true;
        }
        for t in [&mut self.cue_until, &mut self.wiggle_until] {
            if *t > 0 && now >= *t {
                *t = 0;
                redraw = true;
            }
        }
        (redraw, outs)
    }

    fn touch(&mut self, now: u64) {
        if now >= self.last_key + CUE_AFTER_MS {
            self.cue_until = now + CUE_MS;
        }
        self.last_key = now;
    }

    // ---- the steps
    fn refused(&mut self, dir: (i64, i64), now: u64) {
        self.bump = Some(Bump { dir, until: now + BUMP_MS });
    }

    /// Aims the step at `goal`, placed from where it began; false (and a bump when `bump` is the way it was pressed) when the grid refuses.
    fn aim(&mut self, goal: Place, bump: Option<(i64, i64)>, now: u64, outs: &mut Vec<EditorOut>) -> bool {
        let (Some(step), Target::Widget(id)) = (&self.step, &self.target) else { return false };
        if goal == step.goal {
            return false;
        }
        let Some(start) = grid::find(&step.base, id) else { return false };
        let placed = if goal == start.place() { Ok(step.base.clone()) } else { grid::place(&step.base, id, goal) };
        // a size the content cannot be drawn in is refused, unless the widget is already too small for it
        let holds = |layout: &Value, e: &Entry| grid::find(layout, &e.id).is_none_or(|n| dashboard_sizes::holds(&n.kind, self.rect(&n), &self.metrics));
        match placed {
            Ok(next) if holds(&next, &start) || !holds(&step.base, &start) => {
                self.work = next;
                if let Some(step) = &mut self.step {
                    step.goal = goal;
                }
                outs.push(EditorOut::Preview(self.work.clone()));
                true
            }
            Ok(_) | Err(Refusal::Small(_) | Refusal::Full | Refusal::Overlap(_) | Refusal::Edge) => {
                if let Some(dir) = bump {
                    self.refused(dir, now);
                }
                false
            }
            Err(_) => false,
        }
    }

    fn begin(&mut self, state: State) -> bool {
        let Some(e) = self.entry() else { return false };
        self.step = Some(Step { base: self.work.clone(), goal: e.place() });
        self.state = state;
        true
    }

    /// Finishes the step: kept at once.
    fn keep(&mut self, outs: &mut Vec<EditorOut>) {
        self.step = None;
        self.drag = None;
        self.state = State::On;
        if self.work != self.kept {
            self.kept = self.work.clone();
            outs.push(EditorOut::Keep(self.work.clone()));
        }
    }

    /// Back inside a move or a resize: the step is undone.
    fn undo_step(&mut self, outs: &mut Vec<EditorOut>) {
        self.drag = None;
        if let Some(step) = self.step.take()
            && self.work != step.base
        {
            self.work = step.base;
            outs.push(EditorOut::Preview(self.work.clone()));
        }
        if matches!(self.state, State::Moving | State::Resizing) {
            self.state = State::On;
        }
    }

    /// An arrow while resizing: Right (Down) grows the right (bottom) side and Left (Up) shrinks it. A side that cannot do that moves the other way: at
    /// the grid's right (bottom) edge Left (Up) grows the left (top) side and Right (Down) shrinks it, and a widget already at its smallest has no side
    /// to shrink, so Left (Up) grows its left (top) side; without this the left and top sides could never be reached.
    fn resized(&self, p: Place, dir: Dir) -> Place {
        let cols = grid::grid(&self.work).0;
        let rows = grid::row_count(&self.work);
        let least = self.entry().map_or((1, 1), |e| e.min());
        let (side, grow) = match dir {
            Dir::Right | Dir::Left if p.col + p.span >= cols => (Side::Left, dir == Dir::Left),
            Dir::Right => (Side::Right, true),
            Dir::Left if p.span <= least.0 => (Side::Left, true),
            Dir::Left => (Side::Right, false),
            Dir::Down | Dir::Up if p.row + p.rows >= rows => (Side::Up, dir == Dir::Up),
            Dir::Down => (Side::Down, true),
            Dir::Up if p.rows <= least.1 => (Side::Up, true),
            Dir::Up => (Side::Down, false),
        };
        side.moved(p, grow)
    }

    /// The target after an arrow: the nearest widget (or the "+" tile) that way; Up from the top row reaches the status bar and Down returns to the
    /// first widget.
    fn walk(&mut self, dir: Dir) {
        let (dx, dy) = delta(dir);
        let plus = self.plus_rect().map(|r| (r.x as f32 + r.w as f32 / 2.0, r.y as f32 + r.h as f32 / 2.0));
        let reach = |n: Option<String>| match n.as_deref() {
            Some(PLUS) => Some(Target::Plus),
            Some(id) => Some(Target::Widget(id.to_owned())),
            None => None,
        };
        let next = match &self.target {
            Target::Widget(id) if dir == Dir::Up && !grid::has_beside(&self.work, id, -1) => Some(Target::StatusBar),
            Target::Widget(id) => {
                let at = grid::find(&self.work, id).map(|e| self.rect(&e)).map(|r| (r.x as f32 + r.w as f32 / 2.0, r.y as f32 + r.h as f32 / 2.0));
                reach(at.and_then(|at| grid::nearest(&self.work, at, id, dx, dy, plus.map(|c| (PLUS, c)))))
            }
            Target::Plus => match plus.and_then(|at| grid::nearest(&self.work, at, "", dx, dy, None)) {
                None if dir == Dir::Up => Some(Target::StatusBar),
                n => reach(n),
            },
            Target::StatusBar if dir == Dir::Down => Some(Self::first(&self.work)),
            Target::StatusBar => None,
        };
        if let Some(t) = next {
            self.target = t;
        }
    }

    // ---- the keys
    pub fn key(&mut self, name: &str, dir: Option<Dir>, now: u64) -> Vec<EditorOut> {
        let mut outs = Vec::new();
        self.touch(now);
        match (self.state, name, dir) {
            (State::Popup(_), ..) => {}
            (State::On, "back", _) => outs.push(EditorOut::Leave),
            (State::On, "ok", _) => self.open(if self.target == Target::Plus { Popup::Plus } else { Popup::Element }),
            (State::On, "menu", _) => self.open(Popup::Plus),
            (State::On, _, Some(d)) => self.walk(d),
            (_, "ok", _) => self.keep(&mut outs),
            (_, "back", _) => self.undo_step(&mut outs),
            (State::Moving, _, Some(d)) => {
                if let Some(goal) = self.goal() {
                    let (dx, dy) = delta(d);
                    self.aim(Place { col: goal.col + dx, row: goal.row + dy, ..goal }, Some((dx, dy)), now, &mut outs);
                }
            }
            (State::Resizing, _, Some(d)) => {
                if let Some(goal) = self.goal() {
                    self.aim(self.resized(goal, d), Some(delta(d)), now, &mut outs);
                }
            }
            _ => {}
        }
        outs
    }

    // ---- what the pop-ups ask for
    pub fn open(&mut self, popup: Popup) {
        if self.state == State::On || matches!(self.state, State::Popup(_)) {
            self.state = State::Popup(popup);
        }
    }

    /// The pop-up is put away with nothing chosen from it.
    pub fn close_popup(&mut self) {
        if matches!(self.state, State::Popup(_)) {
            self.state = State::On;
        }
    }

    /// Move on the chosen widget (the dock is one; the status bar is not).
    pub fn begin_move(&mut self) -> bool {
        self.begin(State::Moving)
    }

    pub fn begin_resize(&mut self) -> bool {
        self.begin(State::Resizing)
    }

    /// A key or a click in a pop-up counts as activity: the idle leave and the cue wait.
    pub fn poke(&mut self, now: u64) {
        self.touch(now);
    }

    /// A setting of the chosen widget (`settings.<key>`: the clock's style), kept at once. The pop-up stays open.
    pub fn set_option(&mut self, key: &str, value: Value, now: u64) -> Vec<EditorOut> {
        self.touch(now);
        let mut outs = Vec::new();
        let Target::Widget(id) = &self.target else { return outs };
        let Some(i) = grid::index_of(&self.work, id) else { return outs };
        if let Some(w) = self.work.get_mut("widgets").and_then(Value::as_array_mut).and_then(|a| a.get_mut(i)) {
            w["settings"][key] = value;
        }
        if self.work != self.kept {
            self.kept = self.work.clone();
            outs.push(EditorOut::Keep(self.work.clone()));
        }
        outs
    }

    /// Remove on the chosen widget; the dock stays. The chosen one becomes the next widget in reading order.
    pub fn remove(&mut self, now: u64) -> Vec<EditorOut> {
        let mut outs = Vec::new();
        self.state = State::On;
        let Target::Widget(id) = self.target.clone() else { return outs };
        let order = grid::order(&self.work);
        match grid::remove(&self.work, &id) {
            Ok(next) => {
                let at = order.iter().position(|o| *o == id).unwrap_or(0);
                let rest: Vec<&String> = order.iter().filter(|o| **o != id).collect();
                self.target = rest.get(at.min(rest.len().saturating_sub(1))).map_or_else(|| Self::first(&next), |o| Target::Widget((*o).clone()));
                self.work = next;
                self.keep(&mut outs);
            }
            Err(_) => self.refused((0, 0), now),
        }
        outs
    }

    /// Add widget: a card of `kind` at the "+" spot, at the largest size of its ladder that fits there and that it can be drawn in.
    pub fn add(&mut self, kind: &str, now: u64) -> Vec<EditorOut> {
        let mut outs = Vec::new();
        self.state = State::On;
        let Some(spot) = grid::free_spot(&self.work) else {
            self.refused((0, 0), now);
            return outs;
        };
        let holds = |e: &Entry| dashboard_sizes::holds(&e.kind, self.rect(e), &self.metrics);
        match grid::add_at(&self.work, kind, spot, &holds) {
            Ok((next, id)) => {
                self.work = next;
                self.target = Target::Widget(id);
                self.keep(&mut outs);
            }
            Err(_) => self.refused((0, 0), now),
        }
        outs
    }

    /// "Undo changes": Home is as it was on entry.
    pub fn undo_changes(&mut self) -> Vec<EditorOut> {
        let mut outs = Vec::new();
        self.step = None;
        self.drag = None;
        self.state = State::On;
        self.work = self.entry.clone();
        if let Target::Widget(id) = &self.target
            && grid::find(&self.work, id).is_none()
        {
            self.target = Self::first(&self.work);
        }
        if self.work != self.kept {
            self.kept = self.work.clone();
            outs.push(EditorOut::Keep(self.work.clone()));
        }
        outs
    }

    // ---- the pointer
    fn target_at(&self, x: f32, y: f32) -> Option<Target> {
        let inside = |r: Rect| x >= r.x as f32 && x < (r.x + r.w) as f32 && y >= r.y as f32 && y < (r.y + r.h) as f32;
        if let Some(e) = grid::entries(&self.work).into_iter().rev().find(|e| !e.hidden && inside(self.rect(e))) {
            return Some(Target::Widget(e.id));
        }
        if self.plus_rect().is_some_and(inside) {
            return Some(Target::Plus);
        }
        inside(self.bar_rect()).then_some(Target::StatusBar)
    }

    fn corner_at(&self, x: f32, y: f32) -> Option<(i64, i64)> {
        CORNERS.into_iter().find(|&c| self.handle(c).is_some_and(|r| x >= r.x as f32 && x < (r.x + r.w) as f32 && y >= r.y as f32 && y < (r.y + r.h) as f32))
    }

    /// A press: chooses what is under it and starts a drag; while resizing a corner handle starts the resize, and anywhere else keeps it.
    pub fn press_at(&mut self, x: f32, y: f32, now: u64) -> Vec<EditorOut> {
        let mut outs = Vec::new();
        self.touch(now);
        match self.state {
            State::Popup(_) => {}
            State::Moving => self.keep(&mut outs),
            State::Resizing => match self.corner_at(x, y) {
                Some(c) => self.drag = Some(Drag { x, y, grab: Grab::Corner(c), on: false, at: (x, y), hold: (0.0, 0.0) }),
                None => self.keep(&mut outs),
            },
            State::On => {
                if let Some(t) = self.target_at(x, y) {
                    self.target = t;
                    let hold = self.target_rect().map_or((0.0, 0.0), |r| (x - (r.x as f32 + r.w as f32 / 2.0), y - (r.y as f32 + r.h as f32 / 2.0)));
                    self.drag = Some(Drag { x, y, grab: Grab::Press, on: false, at: (x, y), hold });
                }
            }
        }
        outs
    }

    /// The pointer moved with a button down: past a few pixels a press on a widget carries it, a corner handle resizes it. Neighbours glide aside.
    pub fn drag(&mut self, x: f32, y: f32, now: u64) -> Vec<EditorOut> {
        let mut outs = Vec::new();
        let Some(d) = &mut self.drag else { return outs };
        d.at = (x, y);
        let (dx, dy) = (x - d.x, y - d.y);
        if !d.on && dx.abs() + dy.abs() < DRAG_PX {
            return outs;
        }
        d.on = true;
        let grab = d.grab;
        let grab = match grab {
            Grab::Press if self.entry().is_some() && self.begin(State::Moving) => Grab::Move,
            Grab::Press => {
                self.drag = None;
                return outs;
            }
            g => g,
        };
        if let Some(d) = &mut self.drag {
            d.grab = grab;
        }
        let Some(step) = &self.step else { return outs };
        let Target::Widget(id) = &self.target else { return outs };
        let Some(start) = grid::find(&step.base, id) else { return outs };
        let goal = match grab {
            Grab::Corner(c) => Some(grid::snap_corner(&step.base, self.area, &Entry { col: step.goal.col, row: step.goal.row, span: step.goal.span, rows: step.goal.rows, ..start }, c, dx, dy)),
            _ => grid::snap_move(&step.base, self.area, id, dx, dy).map(|(col, row)| Place { col, row, ..start.place() }),
        };
        if let Some(goal) = goal {
            let way = if dx.abs() >= dy.abs() { (dx.signum() as i64, 0) } else { (0, dy.signum() as i64) };
            self.aim(goal, Some(way), now, &mut outs);
        }
        outs
    }

    /// The button went up: a press that did not move opens the element's pop-up; a carried widget is put down and kept; a resize stays open.
    pub fn release(&mut self, now: u64) -> Vec<EditorOut> {
        let mut outs = Vec::new();
        let Some(d) = self.drag.take() else { return outs };
        self.touch(now);
        match (d.grab, d.on) {
            (Grab::Press, false) => self.open(if self.target == Target::Plus { Popup::Plus } else { Popup::Element }),
            (Grab::Move, _) => self.keep(&mut outs),
            _ => {}
        }
        outs
    }

    /// The pointer went away (the Magic Remote hides its cursor on a key); whether a gesture was dropped.
    pub fn cancel_pointer(&mut self) -> bool {
        self.drag.take().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roomy() -> Value {
        json!({"safe": {"x": 64, "y": 54}, "grid": {"cols": 12, "gutter": 20, "rows": 16}, "statusBar": {"height": 60, "gap": 20, "left": [], "right": []},
            "widgets": [{"id": "clock", "type": "clock", "col": 0, "row": 0, "span": 3, "rows": 4}, {"id": "weather", "type": "weather", "col": 3, "row": 0, "span": 3, "rows": 4},
                        {"id": "edge", "type": "weather", "col": 9, "row": 0, "span": 3, "rows": 4},
                        {"id": "dock", "type": "dock", "col": 0, "row": 9, "span": 12, "rows": 7, "tile": 120, "gap": 16, "padY": 40, "fade": 110}]})
    }

    fn cells(ed: &Editor, id: &str) -> (i64, i64, i64, i64) {
        let p = grid::find(ed.layout(), id).unwrap().place();
        (p.col, p.row, p.span, p.rows)
    }

    fn press(ed: &mut Editor, names: &[&str], now: u64) -> Vec<EditorOut> {
        let mut outs = Vec::new();
        for n in names {
            let dir = match *n {
                "up" => Some(Dir::Up),
                "down" => Some(Dir::Down),
                "left" => Some(Dir::Left),
                "right" => Some(Dir::Right),
                _ => None,
            };
            outs.extend(ed.key(n, dir, now));
        }
        outs
    }

    fn open_move(ed: &mut Editor, now: u64) {
        press(ed, &["ok"], now);
        assert_eq!(ed.popup(), Some(Popup::Element));
        assert!(ed.begin_move());
    }

    /// Nitin's layout: the clock above the weather card and the dock, free rows under them and above the clock.
    fn nitins() -> Value {
        json!({"safe": {"x": 64, "y": 54}, "grid": {"cols": 12, "gutter": 20, "rows": 16}, "statusBar": {"height": 60, "gap": 20, "left": [], "right": []},
            "widgets": [{"id": "clock", "type": "clock", "col": 5, "row": 2, "span": 2, "rows": 3}, {"id": "weather", "type": "weather", "col": 2, "row": 5, "span": 5, "rows": 9},
                        {"id": "dock", "type": "dock", "col": 7, "row": 5, "span": 3, "rows": 9, "tile": 120, "gap": 16, "padY": 40, "fade": 110}]})
    }

    fn resizing(l: &Value, id: &str) -> Editor {
        let mut ed = Editor::new(l, id, 0, 1.0);
        press(&mut ed, &["ok"], 1);
        assert!(ed.begin_resize());
        ed
    }

    /// Every card inside the grid, none overlapping another.
    fn sound(l: &Value) -> bool {
        let all = grid::entries(l);
        all.iter().all(|e| grid::fits(l, e) && !grid::overlaps(l, e))
    }

    #[test]
    fn a_resize_grows_every_side_of_the_clock_in_nitins_layout() {
        // (keys, clock, weather) after the keys; the rows below the weather card are what a push has to spare
        type Cells = (i64, i64, i64, i64);
        let table: &[(&[&str], Cells, Cells)] = &[
            (&["down"], (5, 2, 2, 4), (2, 6, 5, 9)),
            (&["down", "down"], (5, 2, 2, 5), (2, 7, 5, 9)),
            (&["right"], (5, 2, 3, 3), (2, 5, 5, 9)),
            (&["up"], (5, 1, 2, 4), (2, 5, 5, 9)),
            (&["left"], (4, 2, 3, 3), (2, 5, 5, 9)),
            (&["up", "up"], (5, 1, 2, 3), (2, 5, 5, 9)),
        ];
        for (keys, clock, weather) in table {
            let mut ed = resizing(&nitins(), "clock");
            for (i, k) in keys.iter().enumerate() {
                press(&mut ed, &[k], 10 + i as u64);
            }
            assert_eq!((cells(&ed, "clock"), cells(&ed, "weather")), (*clock, *weather), "{keys:?}");
            assert!(sound(&ed.work));
        }
    }

    #[test]
    fn a_resize_whose_push_runs_out_of_grid_sends_the_neighbour_to_free_cells() {
        let mut ed = resizing(&nitins(), "clock");
        press(&mut ed, &["down", "down", "down"], 10);
        assert!(ed.bump.is_none());
        assert_eq!(cells(&ed, "clock"), (5, 2, 2, 6));
        assert!(sound(&ed.work));
        assert_eq!(cells(&ed, "weather").2..=cells(&ed, "weather").3, 5..=9, "at its own size");
    }

    #[test]
    fn a_resize_that_nothing_can_make_room_for_bumps() {
        let full = json!({"safe": {"x": 64, "y": 54}, "grid": {"cols": 12, "gutter": 20, "rows": 16}, "statusBar": {"height": 60, "gap": 20, "left": [], "right": []},
            "widgets": [{"id": "clock", "type": "clock", "col": 0, "row": 0, "span": 2, "rows": 3}, {"id": "fill", "type": "weather", "col": 0, "row": 3, "span": 12, "rows": 13}]});
        let mut ed = resizing(&full, "clock");
        press(&mut ed, &["down"], 10);
        assert_eq!(cells(&ed, "clock"), (0, 0, 2, 3));
        assert_eq!(ed.bump.map(|b| b.dir), Some((0, 1)));
    }

    #[test]
    fn a_resize_never_goes_quiet_nor_breaks_the_grid() {
        // every card of a crowded layout, every walk of up to three arrows: the layout stays sound and a key that changed nothing bumped
        let crowded = json!({"safe": {"x": 64, "y": 54}, "grid": {"cols": 12, "gutter": 20, "rows": 16}, "statusBar": {"height": 60, "gap": 20, "left": [], "right": []},
            "widgets": [{"id": "clock", "type": "clock", "col": 0, "row": 0, "span": 3, "rows": 3}, {"id": "cal", "type": "calendar", "col": 3, "row": 0, "span": 3, "rows": 4},
                        {"id": "news", "type": "news", "col": 9, "row": 0, "span": 3, "rows": 4}, {"id": "home", "type": "onhome", "col": 0, "row": 5, "span": 4, "rows": 4},
                        {"id": "weather", "type": "weather", "col": 10, "row": 6, "span": 2, "rows": 3},
                        {"id": "dock", "type": "dock", "col": 0, "row": 12, "span": 12, "rows": 4, "tile": 120, "gap": 16, "padY": 40, "fade": 110}]});
        let dirs = ["up", "down", "left", "right"];
        for l in [crowded, nitins(), roomy()] {
            for w in grid::entries(&l) {
                for a in dirs {
                    for b in dirs {
                        for c in dirs {
                            let mut ed = resizing(&l, &w.id);
                            for (i, k) in [a, b, c].into_iter().enumerate() {
                                let (before, now) = (ed.work.clone(), 100 * (i as u64 + 1));
                                ed.bump = None;
                                press(&mut ed, &[k], now);
                                assert!(sound(&ed.work), "{} {a} {b} {c}", w.id);
                                assert!(ed.work != before || ed.bump.is_some(), "silent: {} {a} {b} {c}", w.id);
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_move_pushes_the_neighbour_aside_and_back_puts_everything_where_it_was() {
        let mut ed = Editor::new(&roomy(), "clock", 0, 1.0);
        open_move(&mut ed, 10);
        assert!(press(&mut ed, &["right"], 20).iter().all(|o| matches!(o, EditorOut::Preview(_))));
        assert_eq!((cells(&ed, "clock"), cells(&ed, "weather")), ((1, 0, 3, 4), (4, 0, 3, 4)));
        press(&mut ed, &["left"], 30);
        assert_eq!(cells(&ed, "weather"), (3, 0, 3, 4), "moving back lets the neighbour return");
        press(&mut ed, &["right", "right"], 40);
        let outs = press(&mut ed, &["back"], 50);
        assert!(matches!(outs.as_slice(), [EditorOut::Preview(_)]) && !ed.dirty(), "Back undoes the step");
        assert_eq!(ed.state(), State::On);
        open_move(&mut ed, 60);
        press(&mut ed, &["right"], 70);
        let outs = press(&mut ed, &["ok"], 80);
        assert!(matches!(outs.as_slice(), [EditorOut::Keep(l)] if *l == *ed.layout()));
        assert_eq!(ed.kept(), ed.layout());
        assert!(ed.dirty());
    }

    #[test]
    fn a_step_off_the_grid_bumps_and_one_onto_a_same_sized_widget_swaps_them() {
        let mut ed = Editor::new(&roomy(), "clock", 0, 1.0);
        open_move(&mut ed, 10);
        assert!(press(&mut ed, &["left"], 20).is_empty());
        assert_eq!(ed.bump(), Some(Bump { dir: (-1, 0), until: 20 + BUMP_MS }));
        assert!(ed.tick(20 + BUMP_MS).0 && ed.bump().is_none());
        press(&mut ed, &["right", "right", "right"], 30);
        assert_eq!((cells(&ed, "clock"), cells(&ed, "weather")), ((3, 0, 3, 4), (0, 0, 3, 4)), "a widget of the same size swaps places with the one it lands on");
        assert!(ed.bump().is_none());
    }

    #[test]
    fn an_arrow_grows_or_shrinks_the_side_it_points_at_and_a_widget_at_the_grid_edge_resizes_from_its_other_side() {
        let mut ed = Editor::new(&roomy(), "clock", 0, 1.0);
        press(&mut ed, &["ok"], 1);
        assert!(ed.begin_resize());
        press(&mut ed, &["right"], 2);
        assert_eq!((cells(&ed, "clock"), cells(&ed, "weather")), ((0, 0, 4, 4), (4, 0, 3, 4)));
        press(&mut ed, &["left", "left", "left"], 3);
        assert_eq!(cells(&ed, "clock").2, 2);
        assert!(press(&mut ed, &["left"], 4).is_empty() && ed.bump().is_some(), "below the smallest size nothing changes");
        press(&mut ed, &["down"], 5);
        assert_eq!(cells(&ed, "clock").3, 5);
        press(&mut ed, &["back"], 6);
        assert!(!ed.dirty());
        press(&mut ed, &["right", "right", "right", "ok"], 7);
        assert_eq!(ed.target(), &Target::Widget("edge".into()));
        assert!(ed.begin_resize());
        press(&mut ed, &["left"], 8);
        assert_eq!(cells(&ed, "edge"), (8, 0, 4, 4));
        press(&mut ed, &["right"], 9);
        assert_eq!(cells(&ed, "edge"), (9, 0, 3, 4));
    }

    #[test]
    fn smart_home_is_not_sized_below_what_its_cell_holds_at_the_text_size() {
        let layout = json!({"grid": {"cols": 12, "gutter": 20, "rows": 16}, "widgets": [{"id": "smart", "type": "onhome", "col": 0, "row": 0, "span": 6, "rows": 5, "title": "Smart home"}]});
        let mut big = Editor::new(&layout, "smart", 0, 2.0);
        assert!(big.begin_resize());
        assert!(press(&mut big, &["up"], 1).is_empty(), "five rows leave no room to take one away at 200 % text");
        assert!(big.bump().is_some());
        press(&mut big, &["down"], 2);
        assert_eq!(cells(&big, "smart").3, 6);
        let mut normal = Editor::new(&layout, "smart", 0, 1.0);
        assert!(normal.begin_resize());
        assert!(!press(&mut normal, &["up"], 1).is_empty(), "the same card may lose a row at 100 %");
    }

    #[test]
    fn a_new_widget_lands_at_the_first_free_spot_and_is_chosen() {
        let mut ed = Editor::new(&roomy(), "clock", 0, 1.0);
        assert_eq!(ed.plus_place().map(|p| (p.col, p.row)), Some((6, 0)));
        press(&mut ed, &["menu"], 1);
        assert_eq!(ed.popup(), Some(Popup::Plus));
        let outs = ed.add("clock", 2);
        assert!(matches!(outs.as_slice(), [EditorOut::Keep(_)]));
        assert_eq!(cells(&ed, "clock-2").0, 6);
        assert_eq!(cells(&ed, "clock-2").1, 0);
        assert_eq!(ed.target(), &Target::Widget("clock-2".into()));
        assert!(ed.dirty());
    }

    #[test]
    fn removing_keeps_the_dock_and_chooses_the_next_widget() {
        let mut ed = Editor::new(&roomy(), "weather", 0, 1.0);
        let outs = ed.remove(1);
        assert!(matches!(outs.as_slice(), [EditorOut::Keep(_)]) && grid::find(ed.layout(), "weather").is_none());
        assert_eq!(ed.target(), &Target::Widget("edge".into()));
        press(&mut ed, &["up"], 2);
        assert_eq!(ed.target(), &Target::StatusBar);
        press(&mut ed, &["down"], 3);
        assert_eq!(ed.target(), &Target::Widget("clock".into()));
        let mut dock = Editor::new(&roomy(), "dock", 0, 1.0);
        assert!(dock.remove(1).is_empty() && dock.bump().is_some() && grid::find(dock.layout(), "dock").is_some());
        let outs = ed.undo_changes();
        assert!(matches!(outs.as_slice(), [EditorOut::Keep(_)]) && !ed.dirty() && grid::find(ed.layout(), "weather").is_some());
        assert!(ed.undo_changes().is_empty());
    }

    #[test]
    fn editing_ends_by_itself_after_three_minutes_without_a_key_and_a_key_after_a_pause_shows_the_cue() {
        let mut ed = Editor::new(&roomy(), "clock", 0, 1.0);
        assert!(ed.wiggling());
        assert!(ed.tick(WIGGLE_MS).0 && !ed.wiggling());
        press(&mut ed, &["right"], 10_000);
        assert!(ed.cue());
        assert_eq!(ed.due_at(), Some(10_000 + CUE_MS), "nothing moves while the widget rests: the cue's end is the next change");
        assert!(ed.tick(10_000 + CUE_MS).0 && !ed.cue());
        press(&mut ed, &["right"], 10_500);
        assert!(!ed.cue(), "a key soon after another is not a return from idle");
        assert!(ed.tick(10_500 + IDLE_LEAVE_MS - 1).1.is_empty());
        assert_eq!(ed.tick(10_500 + IDLE_LEAVE_MS).1, vec![EditorOut::Leave]);
        let mut moving = Editor::new(&roomy(), "clock", 0, 1.0);
        open_move(&mut moving, 1);
        press(&mut moving, &["right"], 2);
        let outs = moving.tick(2 + IDLE_LEAVE_MS).1;
        assert!(matches!(outs.as_slice(), [EditorOut::Preview(_), EditorOut::Leave]) && !moving.dirty(), "a step in flight is undone, not kept");
    }

    #[test]
    fn a_pop_up_holds_the_keys_and_back_with_nothing_open_leaves() {
        let mut ed = Editor::new(&roomy(), "clock", 0, 1.0);
        press(&mut ed, &["ok"], 1);
        assert!(press(&mut ed, &["right", "back"], 2).is_empty() && ed.popup().is_some());
        ed.close_popup();
        assert_eq!(press(&mut ed, &["back"], 3), vec![EditorOut::Leave]);
    }

    #[test]
    fn the_plus_tile_is_reached_by_the_arrows_and_opens_its_menu_with_ok_or_a_click() {
        let mut ed = Editor::new(&roomy(), "weather", 0, 1.0);
        let spot = ed.plus_rect().expect("a free spot");
        let (x, y) = (spot.x as f32 + 2.0, spot.y as f32 + 2.0);
        // the first free spot is right of the weather card in the top row
        press(&mut ed, &["right"], 10);
        assert_eq!(*ed.target(), Target::Plus);
        press(&mut ed, &["ok"], 20);
        assert_eq!(ed.popup(), Some(Popup::Plus));
        ed.close_popup();
        ed.target = Target::StatusBar;
        ed.press_at(x, y, 30);
        ed.release(40);
        assert_eq!((ed.target(), ed.popup()), (&Target::Plus, Some(Popup::Plus)));
    }

    #[test]
    fn a_carried_widget_is_under_the_pointer_where_it_took_hold() {
        let mut ed = Editor::new(&roomy(), "clock", 0, 1.0);
        let r = ed.rect(&ed.entry().unwrap());
        let centre = (r.x as f32 + r.w as f32 / 2.0, r.y as f32 + r.h as f32 / 2.0);
        ed.press_at(centre.0 + 10.0, centre.1 - 6.0, 10);
        assert_eq!(ed.carried(), None, "a press is not yet a drag");
        ed.drag(centre.0 + 210.0, centre.1 + 34.0, 20);
        assert_eq!(ed.carried(), Some(("clock", (centre.0 + 200.0, centre.1 + 40.0))));
        ed.release(30);
        assert_eq!(ed.carried(), None);
    }

    #[test]
    fn the_pointer_carries_a_widget_a_cell_at_a_time_and_a_click_opens_its_pop_up() {
        let mut ed = Editor::new(&roomy(), "clock", 0, 1.0);
        let r = ed.rect(&grid::find(ed.layout(), "clock").unwrap());
        let (x, y) = (r.x as f32 + 20.0, r.y as f32 + 20.0);
        assert!(ed.press_at(x, y, 1).is_empty());
        assert!(ed.release(2).is_empty() && ed.popup() == Some(Popup::Element), "a click is an OK");
        ed.close_popup();
        ed.press_at(x, y, 3);
        assert!(ed.drag(x + 3.0, y, 4).is_empty(), "a few pixels are still a click");
        let stride = (r.w as f32 + 20.0) / 3.0;
        assert!(!ed.drag(x + stride, y, 5).is_empty());
        assert_eq!((ed.state(), cells(&ed, "clock"), cells(&ed, "weather")), (State::Moving, (1, 0, 3, 4), (4, 0, 3, 4)));
        let outs = ed.release(6);
        assert!(matches!(outs.as_slice(), [EditorOut::Keep(_)]) && ed.state() == State::On);
        assert!(ed.press_at(5.0, 5.0, 7).is_empty());
        assert_eq!(ed.target(), &Target::StatusBar);
    }

    #[test]
    fn a_corner_handle_resizes_while_resizing_and_a_click_elsewhere_keeps_it() {
        let mut ed = Editor::new(&roomy(), "clock", 0, 1.0);
        assert!(ed.handle((1, 1)).is_none(), "the handles are only there while resizing");
        assert!(ed.begin_resize());
        let h = ed.handle((1, 1)).unwrap();
        let (x, y) = ((h.x + h.w / 2) as f32, (h.y + h.h / 2) as f32);
        ed.press_at(x, y, 1);
        let stride = (ed.rect(&grid::find(ed.layout(), "clock").unwrap()).w as f32 + 20.0) / 3.0;
        ed.drag(x + stride, y, 2);
        assert_eq!(cells(&ed, "clock"), (0, 0, 4, 4));
        assert!(ed.release(3).is_empty() && ed.state() == State::Resizing);
        let outs = ed.press_at(900.0, 900.0, 4);
        assert!(matches!(outs.as_slice(), [EditorOut::Keep(_)]) && ed.state() == State::On);
    }
}
