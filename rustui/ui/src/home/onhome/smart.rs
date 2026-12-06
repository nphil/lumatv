//! The card's behaviour, apart from how it is drawn: which room and which item is in front, what a key or a press does with it, the state the
//! person asked for that is shown before Home Assistant confirms it, and the arrangement the profile gives the cards (pins, hidden, sizes, the
//! order of the rest; [`super::arrange`]).
//!
//! The model of Home owns one [`Smart`] and gives it the topics, the card's box and the keys; what comes out ([`Out`]) is what the model asks of
//! the rest: a control to send, the pop-up of a card, a change of the arrangement. Nothing here draws or reads a clock: the time is given.

use super::arrange::{ALL, Arrangement, Card};
use super::items::{self, Item, Kind, Press};
use super::layout::{self, Grid, Metrics, Plan, Size};
use super::parts::{self, Cell, Measure, Readout, Words};
use super::Act;
use crate::home::widgets::{PAD_SIDE, PAD_TOP};
use crate::kit::focus::Dir;
use serde_json::{Value, json};
use std::collections::HashMap;
use ui::geometry::Frame;

/// How long what the person asked for is shown in place of what Home Assistant says, once it has said it did it: its state comes by the
/// topic a moment later, and if it does not, the card goes back to what the topic says.
pub const CONFIRM_MS: u64 = 3000;
/// How long it is shown while the control is on its way (the integration answers within 15 s).
pub const AWAIT_MS: u64 = 17_000;
/// How long an asked state stands over the reports that follow its own.
pub const SETTLE_MS: u64 = 1000;
/// A lamp that has no colour of its own shows a warm white: 3000 K.
pub const WARM_WHITE: [u8; 3] = [255, 177, 110];
/// How often a drag on a brightness bar sends its value (the colour sheet's pace).
pub const DRAG_EVERY_MS: u64 = 250;

/// The colours a large lamp card offers as swatches: the whites (where the lamp has a white range) and the colours (where it has colour), as the
/// colour sheet has them.
pub const WHITES: [u32; 3] = [2700, 4000, 6500];
pub const COLOURS: [[u8; 3]; 5] = [[255, 60, 48], [255, 159, 10], [48, 209, 88], [10, 132, 255], [191, 90, 242]];

/// A swatch of a lamp's row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Swatch {
    White(u32),
    Colour([u8; 3]),
}

/// The swatches the lamp `item` has, in the order of its row.
pub fn swatches(item: &Item) -> Vec<Swatch> {
    let mut out = Vec::new();
    if item.ctl.kelvin_range.is_some() {
        out.extend(WHITES.iter().map(|k| Swatch::White(*k)));
    }
    if item.ctl.colour {
        out.extend(COLOURS.iter().map(|c| Swatch::Colour(*c)));
    }
    out
}

/// What the person asked for, shown at once.
#[derive(Clone, Debug, PartialEq)]
struct Over {
    id: String,
    on: bool,
    asked: u64,
    until: u64,
    /// The topic has said it: it stands only a moment more, over the reports that follow it.
    settled: bool,
}

/// A thing the model is asked to do because of a key.
#[derive(Clone, Debug, PartialEq)]
pub enum Out {
    Nothing,
    /// The card is left.
    Leave,
    /// A control to send now; `seq` names it, for the answer.
    Act { seq: u64, act: Act },
    /// The pop-up of the card with this id (a lamp's colours, a thermostat, a sensor's history, a camera's view; "hidden" for the list of
    /// what the profile hid).
    Popup(String),
    /// Words to say for a few seconds: why a press did nothing.
    Said(String),
    /// The question "Unlock <name>?".
    Unlock(String),
    /// A change of the profile's arrangement: the body of `POST /v1/onhome/arrange`.
    Arrange(Value),
}

/// The id of the pop-up of a room's button: this and the room's name ("All" too).
pub const ROOM_POPUP: &str = "room:";
/// The id of the pop-up the "+" opens: the rooms that are not in the row.
pub const ROOMS_HIDDEN: &str = "rooms:hidden";

/// What a room's pop-up offers, and what it says in its header.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomFoot {
    /// The room as Home Assistant names it ("All" for the view of every card).
    pub room: String,
    /// The name the row shows.
    pub name: String,
    /// How many cards it has (not counting what the profile hid).
    pub cards: usize,
    pub can_move: bool,
    pub can_rename: bool,
    pub can_hide: bool,
}

/// A room that is not in the row: what the list under the "+" shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HiddenRoom {
    pub room: String,
    pub name: String,
}

/// A read-out of a card the pointer is on, in the coordinates of the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Control {
    /// Its card: a place in [`Smart::items`].
    pub item: usize,
    pub kind: Readout,
    pub shape: Frame,
    pub hit: Frame,
}

/// A drag on a brightness bar.
#[derive(Clone, Debug, PartialEq)]
struct Drag {
    id: String,
    shape: Frame,
    value: u8,
    sent: Option<u64>,
    /// The value shown has not been sent.
    dirty: bool,
}

/// A thing this profile has hidden: what the list of "Hidden" shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hidden {
    pub id: String,
    pub name: String,
    pub room: String,
}

fn cards_of(all: &[Item]) -> Vec<Card<'_>> {
    all.iter().map(|i| Card { id: i.card_id(), room: &i.area }).collect()
}

pub struct Smart {
    /// The cards of the topics, in the base order, as they are (a camera or a tile).
    base: Vec<Item>,
    /// The cards with what the person asked for shown over them and the sizes the profile gave.
    all: Vec<Item>,
    /// What is in the view: the pinned cards, the rest, and at the end of All the entry "Hidden · N".
    items: Vec<Item>,
    arr: Arrangement,
    rooms: Vec<String>,
    /// The rooms the profile took out of the row ("All" too), the ones the "+" lists.
    hidden_rooms: Vec<String>,
    view: String,
    /// The focus is on the room row.
    room_focus: bool,
    /// ... and on its "+", the end of it.
    plus_focus: bool,
    /// The room pills' places in the card's space, as the card drew them (it publishes them after each sync), and the pill the pointer is on.
    pills: std::cell::RefCell<Vec<Frame>>,
    hover_room: Option<usize>,
    /// The read-out the pointer is on, in its card's space.
    hover_ctl: Option<Frame>,
    /// The widget is entered: a card or the row has the focus.
    entered: bool,
    metrics: Metrics,
    card: Option<Frame>,
    content: (f32, f32),
    plan: Plan,
    off: usize,
    /// The height each card has asked of its row (what its words need, `fit_words`).
    need: HashMap<String, f32>,
    /// The read-outs of each card in `items`, where `fit_words` has placed them.
    cells: Vec<Option<Cell>>,
    focus: Option<String>,
    /// OK is down on this item since this time.
    pressed: Option<(String, u64)>,
    hover: Option<String>,
    over: Vec<Over>,
    /// Brightness the person set: the card, the percent, until when.
    levels: Vec<(String, u8, u64)>,
    /// How long each item took to say what was asked of it (ms): a slow lamp is waited for as long as it takes, a quick one is not.
    lags: HashMap<String, u64>,
    /// Asked states whose stand ran out before the topic said them: a late answer still tells how slow the item is.
    lapsed: Vec<Over>,
    /// The last `now` any call saw: the topic's arrival has no clock of its own.
    clock: u64,
    drag: Option<Drag>,
    /// The history each sensor card draws its trend or chart from: asked once, and again when it is old.
    series: HashMap<String, (super::sensor::Doc, u64)>,
    asked: HashMap<String, u64>,
    /// Controls on their way: the number, the item.
    acts: Vec<(u64, String)>,
    seq: u64,
    /// The colour each lamp last showed lit, for one that is switched on again before the topic says.
    colours: HashMap<String, [u8; 3]>,
}

impl Default for Smart {
    fn default() -> Self {
        Self::new()
    }
}

impl Smart {
    pub fn new() -> Self {
        let metrics = Metrics::nominal(1.0);
        let grid = layout::grid(1.0, 1.0, false, &metrics);
        Self {
            base: Vec::new(),
            all: Vec::new(),
            items: Vec::new(),
            arr: Arrangement::new(),
            rooms: Vec::new(),
            hidden_rooms: Vec::new(),
            view: ALL.to_owned(),
            room_focus: false,
            plus_focus: false,
            pills: std::cell::RefCell::new(Vec::new()),
            hover_room: None,
            hover_ctl: None,
            entered: false,
            metrics,
            card: None,
            content: (0.0, 0.0),
            plan: layout::plan(grid, &[]),
            off: 0,
            need: HashMap::new(),
            cells: Vec::new(),
            focus: None,
            pressed: None,
            hover: None,
            over: Vec::new(),
            levels: Vec::new(),
            lags: HashMap::new(),
            lapsed: Vec::new(),
            clock: 0,
            drag: None,
            series: HashMap::new(),
            asked: HashMap::new(),
            acts: Vec::new(),
            seq: 0,
            colours: HashMap::new(),
        }
    }

    // ---- what it holds

    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn item(&self, id: &str) -> Option<&Item> {
        self.items.iter().find(|i| i.id == id)
    }

    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    pub fn grid(&self) -> &Grid {
        &self.plan.grid
    }

    pub fn metrics(&self) -> &Metrics {
        &self.metrics
    }

    /// The first row of the view.
    pub fn offset(&self) -> usize {
        self.off
    }

    /// The rooms of the row: "All" and then the rooms; none where there is no row.
    pub fn rooms(&self) -> &[String] {
        &self.rooms
    }

    /// The names the buttons of the row show: the person's, else Home Assistant's.
    pub fn room_labels(&self) -> Vec<String> {
        self.rooms.iter().map(|r| self.room_label(r).to_owned()).collect()
    }

    /// The name a room is shown by.
    pub fn room_label<'a>(&'a self, room: &'a str) -> &'a str {
        self.arr.room_label(room)
    }

    /// Whether the row ends in the "+" (something is out of it).
    pub fn has_plus(&self) -> bool {
        !self.rooms.is_empty() && !self.hidden_rooms.is_empty()
    }

    /// Whether the focus is on the "+".
    pub fn plus_focused(&self) -> bool {
        self.room_focused() && self.plus_focus && self.has_plus()
    }

    /// The rooms under the "+", "All" first when it is one.
    pub fn hidden_rooms(&self) -> Vec<HiddenRoom> {
        self.hidden_rooms.iter().map(|r| HiddenRoom { room: r.clone(), name: if r == ALL { ALL.to_owned() } else { self.room_label(r).to_owned() } }).collect()
    }

    /// What the pop-up of the button `room` offers.
    pub fn room_foot(&self, room: &str) -> Option<RoomFoot> {
        if !self.rooms.iter().any(|r| r == room) {
            return None;
        }
        let cards = self.cards();
        let all = room == ALL;
        Some(RoomFoot {
            room: room.to_owned(),
            name: if all { ALL.to_owned() } else { self.room_label(room).to_owned() },
            cards: cards.iter().filter(|c| !self.arr.is_hidden(c.id) && (all || c.room == room)).count(),
            can_move: !all && self.rooms.iter().filter(|r| *r != ALL).count() > 1,
            can_rename: !all,
            can_hide: self.arr.can_hide_room(room, &cards),
        })
    }

    /// The view that is shown: "All" or a room of the row.
    pub fn view(&self) -> &str {
        &self.view
    }

    /// The place of the view in the room row.
    pub fn room_index(&self) -> Option<usize> {
        self.rooms.iter().position(|r| *r == self.view)
    }

    /// Whether the room row is a place focus is on.
    pub fn room_focused(&self) -> bool {
        self.room_focus && self.entered
    }

    /// The item in front: its place in the list.
    pub fn focused(&self) -> Option<usize> {
        let id = self.focus.as_deref()?;
        self.items.iter().position(|i| i.id == id)
    }

    pub fn focus_id(&self) -> Option<&str> {
        self.focus.as_deref()
    }

    /// The item OK is down on, and since when.
    pub fn pressed(&self) -> Option<(usize, u64)> {
        let (id, at) = self.pressed.as_ref()?;
        Some((self.items.iter().position(|i| i.id == *id)?, *at))
    }

    /// The item the pointer is over.
    pub fn hovered(&self) -> Option<usize> {
        let id = self.hover.as_deref()?;
        self.items.iter().position(|i| i.id == id)
    }

    /// Whether a held OK on the item in front does something: it opens the card's pop-up. Not while a card is lifted.
    pub fn can_hold(&self) -> bool {
        self.arr.moving().is_none() && self.focused().is_some()
    }

    /// The size an item has in the grid, which may be less than it wants.
    pub fn size_in_grid(&self, index: usize) -> Option<Size> {
        self.plan.placed.get(index).map(|p| p.size)
    }

    /// The sizes the card at `index` offers: those that have something to add to what it shows.
    pub fn sizes_of(&self, index: usize) -> &'static [Size] {
        self.items.get(index).map_or(&[], |i| i.face().offers())
    }

    /// Whether the widget is in use: a card has the focus or the pointer is over one. The sorted order does not change then.
    pub fn in_use(&self) -> bool {
        self.entered || self.hover.is_some() || self.arr.moving().is_some() || self.drag.is_some()
    }

    /// The card that is lifted (Move), for the drawing: it lifts, and the others that are not pinned dim.
    pub fn lifted(&self) -> Option<&str> {
        self.arr.moving()
    }

    /// Whether the card at `index` dims while another is lifted: a card that is not pinned cannot be a target.
    pub fn dimmed(&self, index: usize) -> bool {
        self.arr.moving().is_some() && self.items.get(index).is_none_or(|i| !self.is_pinned(i))
    }

    /// Whether the item is pinned in the view that is shown.
    pub fn is_pinned(&self, item: &Item) -> bool {
        item.kind != Kind::Hidden && self.arr.is_pinned(&self.view, item.card_id())
    }

    /// What the profile has hidden, in the base order: the list the entry "Hidden · N" opens.
    pub fn hidden_list(&self) -> Vec<Hidden> {
        let cards = self.cards();
        let hidden = self.arr.hidden_of(&cards);
        hidden.iter().filter_map(|id| self.all.iter().find(|i| i.card_id() == id)).map(|i| Hidden { id: i.card_id().to_owned(), name: i.title(), room: i.area.clone() }).collect()
    }

    fn cards(&self) -> Vec<Card<'_>> {
        cards_of(&self.all)
    }

    // ---- the data

    /// The topics changed: the items are made again. Whether anything changed.
    pub fn set_topics(&mut self, onhome: &Value, cameras: &Value) -> bool {
        let base = items::of_topics(onhome, cameras);
        if base == self.base {
            return false;
        }
        for i in &base {
            if let Some(rgb) = i.rgb {
                self.colours.insert(i.id.clone(), rgb);
            }
        }
        // what the person asked for stands until the topic says it is done. A report of the old state (a slow lamp's echo, the integration's
        // poll that has not heard of the command yet) is not an answer and does not undo it; the stand ends with its time, and from then on the
        // topic is the truth, whoever changed the item.
        let (clock, lags) = (self.clock, &mut self.lags);
        self.lapsed.retain(|o| clock < o.asked + AWAIT_MS);
        self.lapsed.retain(|o| {
            let said = base.iter().any(|i| i.id == o.id && i.on == o.on);
            if said {
                lags.insert(o.id.clone(), clock.saturating_sub(o.asked));
            }
            !said
        });
        // Govee, for one, says an item's state again as it was, then as it is, within a third of a second of the command: once the asked state
        // is said it stands a moment more over what follows, and then the topic is the truth.
        for o in &mut self.over {
            if !o.settled && base.iter().any(|i| i.id == o.id && i.on == o.on) {
                lags.insert(o.id.clone(), clock.saturating_sub(o.asked));
                o.settled = true;
                o.until = o.until.min(clock + SETTLE_MS);
            }
        }
        self.over.retain(|o| base.iter().any(|i| i.id == o.id));
        for (id, v, until) in &mut self.levels {
            if base.iter().any(|i| i.id == *id && i.on && i.ctl.brightness.is_some_and(|b| b.abs_diff(*v) <= 1)) {
                *until = (*until).min(clock + SETTLE_MS);
            }
        }
        self.levels.retain(|(id, ..)| base.iter().any(|i| i.id == *id));
        self.base = base;
        self.rebuild();
        true
    }

    /// The profile's arrangement (topic `onhome_arrange`) changed, or is another profile's. Whether anything changed.
    pub fn set_arrangement(&mut self, doc: &Value) -> bool {
        let changed = self.arr.set_topic(doc, self.in_use());
        if changed {
            self.rebuild();
        }
        changed
    }

    /// The card is `card` on the screen, at a text size and with these measures (those of the kit, once the surface has them).
    pub fn set_geometry(&mut self, card: Option<Frame>, metrics: Metrics) -> bool {
        let content = card.map_or((0.0, 0.0), |c| ((c.w - 2.0 * PAD_SIDE).max(10.0), (c.h - 2.0 * PAD_TOP).max(10.0)));
        if card == self.card && metrics == self.metrics && content == self.content {
            return false;
        }
        self.card = card;
        self.metrics = metrics;
        self.content = content;
        self.relayout();
        true
    }

    /// The cards as the topics say, with what the person asked for put over them, the room and the order the arrangement gives, and the entry
    /// for what is hidden.
    fn rebuild(&mut self) {
        let mut all = self.base.clone();
        for o in &self.over {
            if let Some(i) = all.iter_mut().find(|i| i.id == o.id) {
                i.on = o.on;
                i.words = if o.on { "On" } else { "Off" }.into();
                i.tone = if o.on { "on" } else { "off" }.into();
                i.rgb = (o.on && i.is_lamp()).then(|| i.rgb.or_else(|| self.colours.get(&i.id).copied()).unwrap_or(WARM_WHITE));
            }
        }
        let shown = self.drag.as_ref().map(|d| (d.id.clone(), d.value));
        for (id, v) in self.levels.iter().map(|(id, v, _)| (id.clone(), *v)).chain(shown) {
            if let Some(i) = all.iter_mut().find(|i| i.id == id) {
                i.ctl.brightness = Some(v);
                i.level = (f32::from(v) / 100.0).clamp(0.05, 1.0);
                i.on = true;
                i.words = format!("On \u{b7} {v}%");
                i.tone = "on".into();
                i.rgb = i.rgb.or_else(|| self.colours.get(&i.id).copied()).or(Some(WARM_WHITE));
            }
        }
        for i in &mut all {
            let own = self.arr.size_of(i.card_id()).filter(|s| i.face().offers().contains(s));
            i.size = own.unwrap_or_else(|| i.face().default_size());
        }
        self.all = all;
        let cards = cards_of(&self.all);
        self.rooms = self.arr.rooms(&cards);
        self.hidden_rooms = self.arr.hidden_rooms(&cards);
        if self.hidden_rooms.is_empty() {
            self.plus_focus = false;
        }
        self.view = self.arr.view(&self.rooms);
        let ids = self.arr.visible(&cards, &self.view);
        let hidden = self.arr.hidden_of(&cards).len();
        let mut items: Vec<Item> = ids.iter().filter_map(|id| self.all.iter().find(|i| i.card_id() == id)).cloned().collect();
        if self.view == ALL && hidden > 0 {
            items.push(items::of_hidden(hidden));
        }
        self.items = items;
        if self.focus.as_ref().is_some_and(|f| !self.items.iter().any(|i| i.id == *f)) {
            self.focus = if self.entered { self.items.first().map(|i| i.id.clone()) } else { None };
        }
        self.relayout();
    }

    fn relayout(&mut self) {
        let wanted: Vec<Size> = self.items.iter().map(|i| i.size).collect();
        let need: Vec<f32> = self.items.iter().map(|i| self.need.get(&i.id).copied().unwrap_or(0.0)).collect();
        self.plan = layout::plan_for(self.content.0, self.content.1, !self.rooms.is_empty(), &self.metrics, &wanted, &|i, _, _| need[i]);
        self.cells.clear();
        if let Some(i) = self.focused() {
            self.off = self.plan.offset_for(i, self.off);
        } else {
            self.off = self.off.min(self.plan.max_offset());
        }
    }

    /// The words of the card at `index` as its cell has them: the room as a caption in All, the name, the state.
    fn words_of<'a>(&'a self, item: &'a Item, name: &'a str) -> Words<'a> {
        Words { caption: (self.view == ALL && !item.area.is_empty()).then(|| self.room_label(&item.area)), name, state: &item.words }
    }

    /// The surface measured the words (`measure`): rows are made as high as the cards in them need and the read-outs have their places. Whether
    /// the rows changed. Called when the items, the text size or the card's box changed, before drawing.
    pub fn fit_words(&mut self, measure: Measure) -> bool {
        let view_h = self.plan.view_h();
        let need: HashMap<String, f32> = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(i, item)| {
                let size = self.plan.placed.get(i)?.size;
                let (w, h) = self.plan.grid.cell_of(size);
                let title = item.title();
                let c = parts::cell(item.face(), size, self.words_of(item, &title), w, h, view_h, &self.metrics, measure);
                (c.height > h + 0.01).then(|| (item.id.clone(), c.height))
            })
            .collect();
        let changed = need != self.need;
        if changed {
            self.need = need;
            self.relayout();
        }
        let cells: Vec<Option<Cell>> = self
            .items
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let (r, p) = (self.plan.rect(i, 0)?, self.plan.placed.get(i)?);
                let title = item.title();
                Some(parts::cell(item.face(), p.size, self.words_of(item, &title), r.w, r.h, view_h, &self.metrics, measure))
            })
            .collect();
        self.cells = cells;
        changed
    }

    /// The read-outs of the card at `index`, in the card's own coordinates, once `fit_words` has placed them.
    pub fn cell(&self, index: usize) -> Option<&Cell> {
        self.cells.get(index)?.as_ref()
    }

    // ---- the room row

    /// A room is chosen: the cards are those of the room, from the top, and the sorted part takes up the order it has. The body that keeps the
    /// choice for the profile.
    pub fn set_room(&mut self, index: usize, now: u64) -> Out {
        let Some(room) = self.rooms.get(index).cloned() else { return Out::Nothing };
        if room == self.view {
            return Out::Nothing;
        }
        let body = self.arr.set_view(&room, now);
        self.off = 0;
        self.rebuild();
        // the card in front is the first of the new view, unless it is in it
        if self.entered && !self.room_focus && self.focus.is_none() {
            self.focus = self.items.first().map(|i| i.id.clone());
        }
        self.off = 0;
        self.relayout();
        Out::Arrange(body)
    }

    /// The next room (`by` 1) or the one before (-1); the ends hold.
    fn step_room(&mut self, by: i32, now: u64) -> Out {
        let Some(at) = self.room_index() else { return Out::Nothing };
        let to = (at as i64 + i64::from(by)).clamp(0, self.rooms.len() as i64 - 1) as usize;
        if to == at { Out::Nothing } else { self.set_room(to, now) }
    }

    /// The card's room pills, as drawn, for the pointer.
    pub fn publish_pills(&self, pills: Vec<Frame>) {
        *self.pills.borrow_mut() = pills;
    }

    /// The room pill under the point (`x`, `y`) of the screen.
    pub fn room_at(&self, x: f32, y: f32) -> Option<usize> {
        let card = self.card?;
        self.pills.borrow().iter().position(|f| Frame::new(card.x + f.x, card.y + f.y, f.w, f.h).contains(x, y))
    }

    /// The pointer is on pill `i`, or on none. Whether the cue moved.
    pub fn hover_room_at(&mut self, i: Option<usize>) -> bool {
        std::mem::replace(&mut self.hover_room, i) != i
    }

    /// The pointer is on read-out `c`, or on none. Whether the cue moved.
    pub fn hover_control(&mut self, c: Option<Control>) -> bool {
        let local = c.zip(c.and_then(|c| self.screen_rect(c.item))).map(|(c, r)| Frame::new(c.hit.x - r.x, c.hit.y - r.y, c.hit.w, c.hit.h));
        std::mem::replace(&mut self.hover_ctl, local) != local
    }

    pub fn hovered_control(&self) -> Option<Frame> {
        self.hover_ctl
    }

    pub fn hovered_room(&self) -> Option<usize> {
        self.hover_room
    }

    /// A click on room pill `i` chooses that room, and the focus is on the row.
    pub fn click_room(&mut self, i: usize, now: u64) -> Out {
        self.entered = true;
        self.room_focus = true;
        self.plus_focus = false;
        if i == self.rooms.len() && self.has_plus() {
            self.plus_focus = true;
            return Out::Popup(ROOMS_HIDDEN.to_owned());
        }
        if self.room_index() == Some(i) || i >= self.rooms.len() { Out::Nothing } else { self.set_room(i, now) }
    }

    // ---- keys

    /// The history of the sensor `id` that its card draws, when it has come.
    pub fn series(&self, id: &str) -> Option<&super::sensor::Doc> {
        self.series.get(id).map(|(d, _)| d)
    }

    /// The sensors whose cards show a trend or a chart and have none (or an old one), to be asked for: each is marked as asked at `now`.
    pub fn series_wanted(&mut self, now: u64) -> Vec<String> {
        const STALE_MS: u64 = 10 * 60_000;
        let want: Vec<String> = self
            .items
            .iter()
            .zip(&self.cells)
            .filter(|(_, c)| c.as_ref().is_some_and(|c| c.spots.iter().any(|s| matches!(s.kind, Readout::Trend | Readout::Chart))))
            .map(|(i, _)| i.id.clone())
            .filter(|id| self.asked.get(id).is_none_or(|t| now >= t + STALE_MS))
            .collect();
        for id in &want {
            self.asked.insert(id.clone(), now);
        }
        want
    }

    /// A sensor's history came (the helper's document for `GET /v1/onhome/history`). Whether a card showed it.
    pub fn set_series(&mut self, doc: &Value, now: u64) -> bool {
        let Some(id) = doc.get("id").and_then(Value::as_str).map(str::to_owned) else { return false };
        let Some(parsed) = super::sensor::parse(doc) else { return false };
        self.series.insert(id.clone(), (parsed, now));
        self.items.iter().any(|i| i.id == id)
    }

    /// The card is entered: the item that was in front, else the first.
    pub fn enter(&mut self) {
        // nothing is still pressed and no menu is still open from a visit that was cut short (a sheet over it, the layout changed)
        self.pressed = None;
        self.arr.cancel_move();
        self.arr.cancel_room_move();
        self.entered = true;
        self.room_focus = false;
        if self.focused().is_none() {
            self.focus = self.items.first().map(|i| i.id.clone());
        }
        if let Some(i) = self.focused() {
            self.off = self.plan.offset_for(i, self.off);
        }
    }

    /// The card is left: nothing is pressed, no menu is open, nothing is lifted, and the sorted part may take up its order.
    pub fn leave(&mut self) {
        self.pressed = None;
        self.drag = None;
        self.arr.cancel_move();
        self.arr.cancel_room_move();
        self.entered = false;
        self.room_focus = false;
        self.release();
    }

    /// The sorted order is taken up if the widget is not in use.
    fn release(&mut self) {
        if !self.in_use() && self.arr.apply_order() {
            self.rebuild();
        }
    }

    fn focus_index(&mut self, i: usize) {
        self.focus = self.items.get(i).map(|it| it.id.clone());
        self.off = self.plan.offset_for(i, self.off);
    }

    /// A D-pad key moves to the item that lies that way; Up from the top row goes to the room row. Whether it moved.
    pub fn go(&mut self, dir: Dir) -> bool {
        if self.room_focus {
            return false;
        }
        let Some(from) = self.focused() else {
            self.enter();
            return self.focused().is_some();
        };
        match self.plan.step(from, dir) {
            Some(to) => {
                self.focus_index(to);
                true
            }
            None if dir == Dir::Up && !self.rooms.is_empty() => {
                self.room_focus = true;
                self.plus_focus = false;
                true
            }
            None => false,
        }
    }

    /// OK went down on the item in front. While its menu is open the menu has the keys: nothing under it is pressed.
    pub fn press_down(&mut self, now: u64) {
        if self.pressed.is_none() && self.arr.moving().is_none() && !self.room_focus
            && let Some(id) = self.focus.clone().filter(|id| self.items.iter().any(|i| i.id == *id))
        {
            self.pressed = Some((id, now));
        }
    }

    /// OK went up without being held: what it does.
    pub fn press_up(&mut self, now: u64) -> Out {
        let Some((id, _)) = self.pressed.take() else { return Out::Nothing };
        let Some(i) = self.items.iter().position(|it| it.id == id) else { return Out::Nothing };
        self.press(i, now)
    }

    /// The press of OK on the item `i`: it switches a light, a switch, a plug or a fan, runs a scene, locks a lock (an unlock asks first); on
    /// everything else it opens the pop-up.
    pub fn press(&mut self, i: usize, now: u64) -> Out {
        self.focus_index(i);
        let item = self.items[i].clone();
        match item.press {
            Press::Toggle => self.toggle(&item, now),
            Press::Run => self.act(&item, "run", Value::Null, now),
            Press::Lock => self.act(&item, "lock", Value::Null, now),
            Press::Unlock => Out::Unlock(item.id),
            Press::Refused => Out::Said(item.why),
            Press::Popup => Out::Popup(item.id),
        }
    }

    /// OK held as long as a hold is: the pop-up of the item in front, whatever it is.
    pub fn hold(&mut self) -> Out {
        if self.room_focused() && self.pressed.is_none() {
            return self.room_menu();
        }
        let Some((id, _)) = self.pressed.take() else { return Out::Nothing };
        match self.item(&id) {
            // a thing the TV may not control has nothing for a pop-up to show: the held OK says why, as the short one does
            Some(item) if item.press == Press::Refused => Out::Said(item.why.clone()),
            Some(item) => Out::Popup(item.id.clone()),
            None => Out::Nothing,
        }
    }

    /// The pop-up of the room button in front: none on the "+", which has no menu of its own, and none for a room that is gone.
    fn room_menu(&self) -> Out {
        match self.room_index().filter(|_| !self.plus_focused()).and_then(|i| self.rooms.get(i)) {
            Some(room) => Out::Popup(format!("{ROOM_POPUP}{room}")),
            None => Out::Nothing,
        }
    }

    /// The press is over without an OK (the card was left, a sheet took the keys).
    pub fn cancel_press(&mut self) {
        self.pressed = None;
    }

    fn act(&mut self, item: &Item, verb: &'static str, value: Value, now: u64) -> Out {
        self.clock = now;
        self.seq += 1;
        self.acts.push((self.seq, item.id.clone()));
        Out::Act { seq: self.seq, act: Act { id: item.card_id().to_owned(), verb, value } }
    }

    /// Switches a lamp, a switch or a fan: the new state is shown at once and stands until the topic says it, or the control fails.
    fn toggle(&mut self, item: &Item, now: u64) -> Out {
        let on = !item.on;
        self.over.retain(|o| o.id != item.id);
        self.over.push(Over { id: item.id.clone(), on, asked: now, until: now + AWAIT_MS, settled: false });
        let out = self.act(item, item.power_verb(on), Value::Null, now);
        self.rebuild();
        out
    }

    /// The answer to the control `seq`: it was done (`error` none), or it was refused or failed, in words that Home says. A control that
    /// failed is taken back: the card shows what the topic says again.
    pub fn answered(&mut self, seq: u64, error: Option<&str>, now: u64) -> bool {
        self.clock = now;
        let Some(at) = self.acts.iter().position(|(s, _)| *s == seq) else { return false };
        let (_, id) = self.acts.remove(at);
        match error {
            None => {
                let wait = self.lags.get(&id).map_or(CONFIRM_MS, |lag| (lag * 2).clamp(CONFIRM_MS, AWAIT_MS));
                for o in self.over.iter_mut().filter(|o| o.id == id) {
                    o.until = now + wait;
                }
                for l in self.levels.iter_mut().filter(|l| l.0 == id) {
                    l.2 = now + wait;
                }
            }
            Some(_) => {
                self.over.retain(|o| o.id != id);
                self.levels.retain(|l| l.0 != id);
                self.rebuild();
            }
        }
        true
    }

    /// OK went down on the item `i` with the pointer: it is in front and pressed.
    pub fn press_item(&mut self, i: usize, now: u64) {
        self.entered = true;
        self.room_focus = false;
        self.focus_index(i);
        self.pressed = self.items.get(i).map(|it| (it.id.clone(), now));
    }

    /// The change that was shown at once was refused: the topic's arrangement is shown again.
    pub fn forget_arrangement(&mut self) {
        if self.arr.forget_local() {
            self.rebuild();
        }
    }

    /// Time passes: what was shown in place of the topic and has outlasted its time goes. Whether anything changed.
    pub fn tick(&mut self, now: u64) -> bool {
        self.clock = now;
        let before = self.over.len() + self.levels.len();
        let lapsed = &mut self.lapsed;
        self.over.retain(|o| {
            let stands = now < o.until;
            if !stands {
                lapsed.push(o.clone());
            }
            stands
        });
        self.levels.retain(|(.., until)| now < *until);
        let local = self.arr.tick(now);
        if local || self.over.len() + self.levels.len() != before {
            self.rebuild();
            return true;
        }
        false
    }

    /// When the next thing that is shown for a time ends.
    pub fn due_at(&self) -> Option<u64> {
        let over = self.over.iter().map(|o| o.until);
        let levels = self.levels.iter().map(|l| l.2);
        over.chain(levels).chain(self.arr.due_at()).min()
    }

    // ---- the profile's arrangement

    /// The card at `index`, when the arrangement can act on it (not the entry "Hidden · N").
    fn card_at(&self, index: usize) -> Option<&Item> {
        self.items.get(index).filter(|i| i.kind != Kind::Hidden)
    }

    /// The card is pinned: it goes to the end of the pinned cards of the view that is shown.
    pub fn pin(&mut self, index: usize, now: u64) -> Out {
        let Some(id) = self.card_at(index).map(|i| i.card_id().to_owned()) else { return Out::Nothing };
        let body = self.arr.pin(&id, &self.view.clone(), now);
        self.changed_arrangement();
        Out::Arrange(body)
    }

    /// The card goes back to the sorted part of the view.
    pub fn unpin(&mut self, index: usize, now: u64) -> Out {
        let Some(id) = self.card_at(index).map(|i| i.card_id().to_owned()) else { return Out::Nothing };
        let body = self.arr.unpin(&id, &self.view.clone(), now);
        self.changed_arrangement();
        Out::Arrange(body)
    }

    /// The card is out of every view for this profile; the focus goes to the card that takes its place.
    pub fn hide(&mut self, index: usize, now: u64) -> Out {
        let Some(id) = self.card_at(index).map(|i| i.card_id().to_owned()) else { return Out::Nothing };
        let body = self.arr.hide(&id, now);
        self.focus = None;
        self.rebuild();
        if self.entered && !self.room_focus {
            self.focus_index(index.min(self.items.len().saturating_sub(1)));
            if self.items.is_empty() {
                self.focus = None;
            }
        }
        Out::Arrange(body)
    }

    /// A card of the list of "Hidden" shows again.
    pub fn show(&mut self, id: &str, now: u64) -> Out {
        if !self.arr.hidden_of(&self.cards()).iter().any(|h| h == id) {
            return Out::Nothing;
        }
        let body = self.arr.show(id, now);
        self.rebuild();
        Out::Arrange(body)
    }

    /// The card's size, as it is offered (`sizes_of`); the default size is no choice, it clears it. The grid repacks at once.
    pub fn resize(&mut self, index: usize, size: Size, now: u64) -> Out {
        let Some(item) = self.card_at(index) else { return Out::Nothing };
        if !item.face().offers().contains(&size) {
            return Out::Nothing;
        }
        let (id, default) = (item.card_id().to_owned(), item.face().default_size());
        let body = self.arr.size(&id, (size != default).then_some(size), now);
        self.changed_arrangement();
        Out::Arrange(body)
    }

    /// The arrangement changed under the card in front: the cards are made again and the view keeps it in sight.
    fn changed_arrangement(&mut self) {
        self.rebuild();
        if let Some(i) = self.focused() {
            self.off = self.plan.offset_for(i, self.off);
        }
    }

    /// The pinned card at `index` is lifted. Not a card that is not pinned.
    pub fn begin_move(&mut self, index: usize) -> bool {
        let Some(item) = self.card_at(index) else { return false };
        let id = item.card_id().to_owned();
        self.pressed = None;
        if !self.arr.begin_move(&self.view, &id) {
            return false;
        }
        self.entered = true;
        self.focus_index(index);
        self.rebuild();
        true
    }

    /// How many of the cards in the view are pinned (they stand first).
    fn pinned(&self) -> usize {
        self.items.iter().take_while(|i| self.is_pinned(i)).count()
    }

    /// The pinned card to take the place of when the lifted one goes `dir` by geometry: the nearest in that direction by how far it overlaps the
    /// lifted card across, then by the distance of the centres.
    fn pinned_target(&self, from: usize, dir: Dir) -> Option<usize> {
        let me = self.plan.rect(from, 0)?;
        let mut best: Option<((f32, f32, f32), usize)> = None;
        for to in (0..self.pinned()).filter(|t| *t != from) {
            let Some(r) = self.plan.rect(to, 0) else { continue };
            let gap = match dir {
                Dir::Up => me.y - r.bottom(),
                Dir::Down => r.y - me.bottom(),
                _ => continue,
            };
            if gap < -0.5 {
                continue;
            }
            let overlap = (me.right().min(r.right()) - me.x.max(r.x)).max(0.0);
            let centres = ((r.x + r.w / 2.0) - (me.x + me.w / 2.0)).abs();
            // straight above or below first, then the nearest row, the widest overlap, the nearest centre
            let key = (if overlap > 0.0 { 0.0 } else { 1.0 }, gap.max(0.0) * 1000.0 - overlap, centres);
            if best.is_none_or(|(k, _)| key < k) {
                best = Some((key, to));
            }
        }
        best.map(|(_, to)| to)
    }

    /// The lifted card takes the place of the pinned card at `to` of the list.
    fn move_onto(&mut self, to: usize) -> bool {
        let Some(id) = self.items.get(to).map(|i| i.card_id().to_owned()) else { return false };
        let Some(at) = self.arr.pins_of(&self.view).iter().position(|p| *p == id) else { return false };
        let moved = self.arr.move_to(at);
        if moved {
            let keep = self.focus.clone();
            self.rebuild();
            self.focus = keep;
            if let Some(i) = self.focused() {
                self.off = self.plan.offset_for(i, self.off);
            }
        }
        moved
    }

    /// A key while a card is lifted: Left and Right take it to the place before or after among the pinned cards, Up and Down to the pinned card
    /// straight above or below on the screen; OK puts it down, Back puts the order back as it was.
    fn move_key(&mut self, name: &str, now: u64) -> Out {
        let Some(from) = self.focused() else {
            self.arr.cancel_move();
            return Out::Nothing;
        };
        let target = match name {
            "left" => from.checked_sub(1),
            "right" => Some(from + 1).filter(|t| *t < self.pinned()),
            "up" => self.pinned_target(from, Dir::Up),
            "down" => self.pinned_target(from, Dir::Down),
            "ok" => {
                let body = self.arr.drop_move(now);
                self.moved_on();
                return body.map_or(Out::Nothing, Out::Arrange);
            }
            "back" | "menu" => {
                self.arr.cancel_move();
                self.moved_on();
                return Out::Nothing;
            }
            _ => None,
        };
        if let Some(to) = target {
            self.move_onto(to);
        }
        Out::Nothing
    }

    /// The room button `room` is lifted (from its pop-up). The focus is on the row.
    pub fn begin_room_move(&mut self, room: &str) -> bool {
        self.pressed = None;
        let cards = cards_of(&self.all);
        if !self.arr.begin_room_move(room, &cards) {
            return false;
        }
        self.entered = true;
        self.room_focus = true;
        self.plus_focus = false;
        self.rebuild();
        true
    }

    /// The room button leaves the row (its cards stay in All).
    pub fn hide_room(&mut self, room: &str, now: u64) -> Out {
        let cards = cards_of(&self.all);
        let Some(body) = self.arr.hide_room(room, &cards, now) else { return Out::Nothing };
        self.rebuild();
        Out::Arrange(body)
    }

    /// A room under the "+" is in the row again, where it was.
    pub fn show_room(&mut self, room: &str, now: u64) -> Out {
        let body = self.arr.show_room(room, now);
        self.rebuild();
        Out::Arrange(body)
    }

    /// The room is shown by `to` on this TV for this profile; empty goes back to Home Assistant's name.
    pub fn rename_room(&mut self, room: &str, to: &str, now: u64) -> Out {
        let Some(body) = self.arr.rename_room(room, to, now) else { return Out::Nothing };
        self.rebuild();
        Out::Arrange(body)
    }

    /// A key while a room is lifted: Left and Right take it one place along the row, OK puts it down, Back puts the order back as it was.
    fn room_move_key(&mut self, name: &str, now: u64) -> Out {
        let from = self.arr.moving_room().and_then(|m| self.rooms.iter().position(|r| r == m)).and_then(|i| self.moving_room_place(i));
        let to = match name {
            "left" => from.and_then(|f| f.checked_sub(1)),
            "right" => from.map(|f| f + 1),
            "ok" => {
                let body = self.arr.drop_room_move(now);
                self.rebuild();
                return body.map_or(Out::Nothing, Out::Arrange);
            }
            "back" | "menu" => {
                self.arr.cancel_room_move();
                self.rebuild();
                return Out::Nothing;
            }
            _ => None,
        };
        if let Some(to) = to {
            self.move_room_onto(to);
        }
        Out::Nothing
    }

    /// The place of the lifted room among the rooms of the row, not counting "All".
    fn moving_room_place(&self, row_index: usize) -> Option<usize> {
        row_index.checked_sub(self.rooms.iter().take_while(|r| *r == ALL).count())
    }

    fn move_room_onto(&mut self, place: usize) -> bool {
        let moved = self.arr.move_room_to(place);
        if moved {
            self.rebuild();
        }
        moved
    }

    /// The card is put down, or put back: the cards stand where the arrangement says.
    fn moved_on(&mut self) {
        let keep = self.focus.clone();
        self.rebuild();
        self.focus = keep;
        self.release();
    }

    // ---- the pointer

    fn content_origin(&self) -> Option<(f32, f32)> {
        self.card.map(|c| (c.x + PAD_SIDE, c.y + PAD_TOP))
    }

    /// The item under the point (`x`, `y`) of the screen.
    pub fn hit(&self, x: f32, y: f32) -> Option<usize> {
        let (ox, oy) = self.content_origin()?;
        self.plan.hit(x - ox, y - oy, self.off)
    }

    /// Whether the point (`x`, `y`) of the screen is on the card.
    pub fn contains(&self, x: f32, y: f32) -> bool {
        self.card.is_some_and(|c| c.contains(x, y))
    }

    /// The pointer is over `index`, or over nothing. Whether the cue moved.
    pub fn hover_item(&mut self, index: Option<usize>) -> bool {
        let id = index.and_then(|i| self.items.get(i)).map(|i| i.id.clone());
        let changed = id != self.hover;
        self.hover = id;
        if changed {
            self.release();
        }
        changed
    }

    /// The wheel: the view moves a row without moving the item in front.
    pub fn scroll(&mut self, by: i32) -> bool {
        let max = self.plan.max_offset();
        let to = (self.off as i64 + i64::from(by)).clamp(0, max as i64) as usize;
        let changed = to != self.off;
        self.off = to;
        changed
    }

    /// The point of the screen the item `i` has its first pixel at, at rest: for the pointer's hit test and for the surface.
    pub fn screen_rect(&self, i: usize) -> Option<Frame> {
        let (ox, oy) = self.content_origin()?;
        let r = self.plan.rect(i, self.off)?;
        Some(Frame::new(ox + r.x, oy + r.y, r.w, r.h))
    }

    /// The read-out under the point (`x`, `y`) of the screen whose hit area holds it: a press that starts there acts on the control and never
    /// toggles the card or opens its pop-up. Needs `fit_words`; not while a card is lifted or for a card that cannot be reached.
    pub fn control_at(&self, x: f32, y: f32) -> Option<Control> {
        if self.arr.moving().is_some() {
            return None;
        }
        let i = self.hit(x, y)?;
        let (item, cell, r) = (self.items.get(i)?, self.cell(i)?, self.screen_rect(i)?);
        if item.gone {
            return None;
        }
        let at = |f: Frame| Frame::new(r.x + f.x, r.y + f.y, f.w, f.h);
        cell.spots.iter().find_map(|s| {
            let hit = at(s.hit?);
            hit.contains(x, y).then(|| Control { item: i, kind: s.kind, shape: at(s.shape), hit })
        })
    }

    /// The pointer went down on the read-out `c` at `x`: a bar starts a drag (the value shown at once, sent while it moves and on release), a
    /// swatch, a speed, a mode or a switch acts. The card is in front.
    pub fn control_down(&mut self, c: &Control, x: f32, now: u64) -> Out {
        let Some(item) = self.items.get(c.item).cloned() else { return Out::Nothing };
        self.entered = true;
        self.room_focus = false;
        self.focus_index(c.item);
        let along = parts::level_at(c.shape, x);
        let n = |count: usize| parts::segment_at(c.shape, count, x);
        match c.kind {
            Readout::Brightness => {
                let value = (along * 100.0).round().clamp(1.0, 100.0) as u8;
                self.drag = Some(Drag { id: item.id.clone(), shape: c.shape, value, sent: None, dirty: true });
                self.rebuild();
                Out::Nothing
            }
            Readout::Switch => self.toggle(&item, now),
            Readout::Swatches => match n(swatches(&item).len()).map(|i| swatches(&item)[i]) {
                Some(Swatch::White(k)) => self.act(&item, "kelvin", json!(k), now),
                Some(Swatch::Colour(rgb)) => self.act(&item, "colour", json!({"rgb": rgb}), now),
                None => Out::Nothing,
            },
            Readout::Speed => match n(item.ctl.steps.len()).map(|i| item.ctl.steps[i]) {
                Some(p) => self.act(&item, "percentage", json!(p), now),
                None => Out::Nothing,
            },
            Readout::Modes => match n(item.ctl.modes.len()).map(|i| item.ctl.modes[i].clone()) {
                Some(mode) => self.act(&item, "hvac_mode", json!(mode), now),
                None => Out::Nothing,
            },
            _ => Out::Nothing,
        }
    }

    /// The pointer moved to `x` during a drag: the value is shown at once and sent at most every [`DRAG_EVERY_MS`].
    pub fn control_move(&mut self, x: f32, now: u64) -> Out {
        let Some(d) = self.drag.as_mut() else { return Out::Nothing };
        let value = (parts::level_at(d.shape, x) * 100.0).round().clamp(1.0, 100.0) as u8;
        if value != d.value {
            d.value = value;
            d.dirty = true;
            self.rebuild();
        }
        self.send_level(now, false)
    }

    /// The pointer was let go: the value it ended on is sent.
    pub fn control_up(&mut self, x: f32, now: u64) -> Out {
        let Some(d) = self.drag.as_ref() else { return Out::Nothing };
        let value = (parts::level_at(d.shape, x) * 100.0).round().clamp(1.0, 100.0) as u8;
        if let Some(d) = self.drag.as_mut() {
            d.value = value;
            d.dirty = true;
        }
        let out = self.send_level(now, true);
        self.drag = None;
        self.release();
        out
    }

    fn send_level(&mut self, now: u64, last: bool) -> Out {
        // a lamp that has not answered the last value is not sent another: it would replay them all; the final one goes when the finger lifts
        let in_flight = self.drag.as_ref().is_some_and(|d| self.acts.iter().any(|(_, id)| *id == d.id));
        let Some(d) = self.drag.as_mut() else { return Out::Nothing };
        if !d.dirty || (!last && (in_flight || d.sent.is_some_and(|at| now < at + DRAG_EVERY_MS))) {
            return Out::Nothing;
        }
        d.sent = Some(now);
        d.dirty = false;
        let (id, value) = (d.id.clone(), d.value);
        self.levels.retain(|l| l.0 != id);
        self.levels.push((id.clone(), value, now + AWAIT_MS));
        self.rebuild();
        let Some(item) = self.item(&id).cloned() else { return Out::Nothing };
        self.act(&item, "brightness", json!(value), now)
    }

    /// The card whose brightness bar is dragged, and its level now (0 to 1), for the drawing.
    pub fn dragging(&self) -> Option<(usize, f32)> {
        let d = self.drag.as_ref()?;
        Some((self.items.iter().position(|i| i.id == d.id)?, f32::from(d.value) / 100.0))
    }

    /// A card is lifted to be moved.
    pub fn is_moving(&self) -> bool {
        self.arr.moving().is_some() || self.arr.moving_room().is_some()
    }

    /// With the pointer a lifted card is dragged: where it is, the pinned card under it makes way (the others part around it).
    pub fn drag_over(&mut self, x: f32, y: f32) -> bool {
        if self.arr.moving_room().is_some() {
            let place = self.room_at(x, y).filter(|i| *i < self.rooms.len()).and_then(|i| self.moving_room_place(i));
            return place.is_some_and(|p| self.move_room_onto(p));
        }
        let Some(from) = self.focused().filter(|_| self.arr.moving().is_some()) else { return false };
        match self.hit(x, y).filter(|to| *to != from && *to < self.pinned()) {
            Some(to) => self.move_onto(to),
            None => false,
        }
    }

    /// The lifted card is let go (the pointer): put down where it is. The body for the arrangement, if it moved.
    pub fn drop_lifted(&mut self, now: u64) -> Out {
        if self.arr.moving_room().is_some() {
            return self.room_move_key("ok", now);
        }
        if self.arr.moving().is_none() {
            return Out::Nothing;
        }
        self.move_key("ok", now)
    }

    /// A key while the card is entered. `None` when it is not one the card has, which leaves the card.
    pub fn key(&mut self, name: &str, now: u64) -> Option<Out> {
        if self.arr.moving_room().is_some() {
            return Some(self.room_move_key(name, now));
        }
        if self.arr.moving().is_some() {
            return Some(self.move_key(name, now));
        }
        // the channel keys change the room from anywhere in the widget, the list back at its top
        match name {
            "chup" => return Some(self.step_room(1, now)),
            "chdown" => return Some(self.step_room(-1, now)),
            _ => {}
        }
        if self.room_focus {
            return match name {
                "left" if self.plus_focus => {
                    self.plus_focus = false;
                    Some(Out::Nothing)
                }
                "right" if self.has_plus() && !self.plus_focus && self.room_index() == Some(self.rooms.len() - 1) => {
                    self.plus_focus = true;
                    Some(Out::Nothing)
                }
                "right" if self.plus_focus => Some(Out::Nothing),
                "ok" if self.plus_focused() => Some(Out::Popup(ROOMS_HIDDEN.to_owned())),
                "menu" => Some(self.room_menu()),
                "left" => Some(self.step_room(-1, now)),
                "right" => Some(self.step_room(1, now)),
                "down" | "ok" => {
                    self.plus_focus = false;
                    self.room_focus = false;
                    if self.focused().is_none() {
                        self.focus = self.items.first().map(|i| i.id.clone());
                    }
                    Some(Out::Nothing)
                }
                "up" => Some(Out::Nothing),
                "back" => None,
                _ => None,
            };
        }
        let dir = match name {
            "up" => Some(Dir::Up),
            "down" => Some(Dir::Down),
            "left" => Some(Dir::Left),
            "right" => Some(Dir::Right),
            _ => None,
        };
        match name {
            // Back from a card puts the focus on the room row; on the row it leaves
            "back" if !self.rooms.is_empty() => {
                self.room_focus = true;
                self.plus_focus = false;
                Some(Out::Nothing)
            }
            "back" => None,
            "ok" => Some(if self.pressed.is_some() { self.press_up(now) } else { self.press_up_now(now) }),
            // the Menu key is a hold on the item in front: the same pop-up
            "menu" => Some(match self.focused().map(|i| &self.items[i]) {
                Some(item) if item.press == Press::Refused => Out::Said(item.why.clone()),
                Some(item) => Out::Popup(item.id.clone()),
                None => Out::Nothing,
            }),
            _ => {
                self.go(dir?);
                Some(Out::Nothing)
            }
        }
    }

    /// OK as one key (a key that went down and up in one step: the pointer's click, a test).
    fn press_up_now(&mut self, now: u64) -> Out {
        self.press_down(now);
        self.press_up(now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lamp(id: &str, on: bool) -> Value {
        json!({"id": id, "name": id, "group": "lights", "words": if on { "On" } else { "Off" }, "tone": if on { "on" } else { "off" }, "icon": "lightbulb", "available": true, "can": ["toggle"], "verbs": ["turn_on", "turn_off", "toggle"],
               "ctl": {"on": on, "dimmable": true, "brightness": if on { json!(60) } else { Value::Null }, "colour": true, "rgb": if on { json!([255, 0, 128]) } else { Value::Null }, "kelvin": null, "effects": []}})
    }

    fn sensor() -> Value {
        json!({"id": "sensor.t", "name": "Hall", "group": "sensors", "words": "21.4\u{b0}C", "tone": "info", "icon": "thermometer", "available": true, "can": [], "verbs": [], "ctl": {"kind": "number", "value": 21.4, "unit": "\u{b0}C", "class": "temperature"}})
    }

    fn smart(tiles: Value, cameras: Value) -> Smart {
        let mut s = Smart::new();
        // a 6 by 5 card of the editor's grid
        s.set_geometry(Some(Frame::new(100.0, 400.0, 886.0, 265.0)), Metrics::nominal(1.0));
        s.set_topics(&json!({"state": "connected", "tiles": tiles}), &cameras);
        s
    }

    #[test]
    fn entering_puts_the_first_item_in_front_and_the_keys_move_among_them_without_wrapping() {
        let mut s = smart(json!([lamp("light.a", true), lamp("light.b", false), sensor()]), Value::Null);
        assert_eq!(s.focused(), None);
        s.enter();
        assert_eq!(s.focused(), Some(0));
        assert!(s.go(Dir::Right) && s.focused() == Some(1));
        assert!(s.go(Dir::Right) && s.focused() == Some(2));
        assert!(!s.go(Dir::Right), "the end holds");
        assert!(!s.go(Dir::Up) && !s.go(Dir::Down), "one row");
        assert!(s.go(Dir::Left) && s.focused() == Some(1));
        // entered again, the item that was in front is
        s.leave();
        s.enter();
        assert_eq!(s.focused(), Some(1));
        // Back is not a key the card has: it leaves
        assert_eq!(s.key("back", 0), None);
    }

    #[test]
    fn a_toggle_is_shown_at_once_and_stands_until_the_topic_says_it() {
        let mut s = smart(json!([lamp("light.a", false)]), Value::Null);
        s.enter();
        s.press_down(1000);
        assert_eq!(s.pressed().map(|p| p.0), Some(0), "down is a press before it is a toggle");
        assert!(!s.item("light.a").unwrap().on, "nothing has changed yet");
        let Out::Act { seq, act } = s.press_up(1090) else { panic!("a control") };
        assert_eq!((act.id.as_str(), act.verb), ("light.a", "on"), "the state the card shows is not wanted: it asks for the other, never a toggle");
        let lamp_now = s.item("light.a").unwrap();
        assert_eq!((lamp_now.on, lamp_now.words.as_str(), lamp_now.rgb), (true, "On", Some(WARM_WHITE)), "shown on in the same step as the key");
        // Home Assistant did it: the state stands a moment more, until the topic says it
        assert!(s.answered(seq, None, 1200));
        assert!(s.item("light.a").unwrap().on);
        s.set_topics(&json!({"tiles": [lamp("light.a", true)]}), &Value::Null);
        assert_eq!(s.item("light.a").unwrap().rgb, Some([255, 0, 128]), "the topic's own colour replaces the guess");
        assert_eq!(s.due_at(), Some(1200 + SETTLE_MS), "said: it stands a moment more over what follows");
        s.tick(1200 + SETTLE_MS);
        assert!(s.due_at().is_none(), "and then nothing is left to wait for");
        // and a topic that never says it: the card goes back to what is
        let mut s = smart(json!([lamp("light.a", false)]), Value::Null);
        s.enter();
        let Out::Act { seq, .. } = s.key("ok", 1000).unwrap() else { panic!() };
        s.answered(seq, None, 1100);
        assert!(s.item("light.a").unwrap().on);
        assert_eq!(s.due_at(), Some(1100 + CONFIRM_MS));
        assert!(s.tick(1100 + CONFIRM_MS));
        assert!(!s.item("light.a").unwrap().on, "eased back to what Home Assistant says");
    }

    fn topics(s: &mut Smart, tiles: Vec<Value>) {
        s.set_topics(&json!({"state": "connected", "tiles": tiles}), &Value::Null);
    }

    fn press_ok(s: &mut Smart, now: u64) -> (u64, &'static str) {
        let Out::Act { seq, act } = s.key("ok", now).unwrap() else { panic!("a control") };
        (seq, act.verb)
    }

    /// A slow integration (Govee's cloud) says the old state again after the command, and the new one a moment later: the card does not
    /// flip back, and the next press asks for what the card shows is not wanted.
    #[test]
    fn a_slow_echo_of_the_old_state_does_not_undo_the_press() {
        let mut s = smart(json!([lamp("light.a", false)]), Value::Null);
        s.enter();
        let (seq, verb) = press_ok(&mut s, 1000);
        assert_eq!(verb, "on");
        s.answered(seq, None, 1100);
        // the echo: the lamp is still off for the integration, only something else about it moved
        let mut echo = lamp("light.a", false);
        echo["words"] = json!("Off \u{b7} warming");
        topics(&mut s, vec![echo]);
        assert!(s.item("light.a").unwrap().on, "the old state is not an answer");
        s.tick(2000);
        assert!(s.item("light.a").unwrap().on);
        topics(&mut s, vec![lamp("light.a", true)]);
        // then Govee's own flicker: the old state again, then the new, a few tenths of a second apart
        topics(&mut s, vec![lamp("light.a", false)]);
        assert!(s.item("light.a").unwrap().on, "the report that follows the answer does not flip it back");
        topics(&mut s, vec![lamp("light.a", true)]);
        assert!(s.item("light.a").unwrap().on);
        s.tick(2000 + SETTLE_MS);
        assert!(s.item("light.a").unwrap().on && s.due_at().is_none(), "answered: nothing left standing");
    }

    #[test]
    fn rapid_presses_each_ask_for_the_state_after_the_one_shown_and_never_toggle() {
        let mut s = smart(json!([lamp("light.a", false)]), Value::Null);
        s.enter();
        let verbs: Vec<_> = (0..5).map(|i| press_ok(&mut s, 1000 + i * 120).1).collect();
        assert_eq!(verbs, ["on", "off", "on", "off", "on"]);
        assert!(s.item("light.a").unwrap().on, "what the last press asked is what is shown");
        // a lamp that only offers a toggle is toggled
        let mut only = lamp("light.b", false);
        only["verbs"] = json!(["toggle"]);
        let mut s = smart(json!([only]), Value::Null);
        s.enter();
        assert_eq!(press_ok(&mut s, 1000).1, "toggle");
    }

    /// Someone else flips the lamp while the card waits: it is shown when the wait is over, and a change after the answer is shown at once.
    #[test]
    fn an_outside_change_wins_when_the_wait_is_over_and_at_once_after_the_answer() {
        let mut s = smart(json!([lamp("light.a", false)]), Value::Null);
        s.enter();
        let (seq, _) = press_ok(&mut s, 1000);
        s.answered(seq, None, 1100);
        assert!(s.tick(1100 + CONFIRM_MS) && !s.item("light.a").unwrap().on, "no answer in the wait: the topic is the truth");
        let (seq, _) = press_ok(&mut s, 5000);
        s.answered(seq, None, 5100);
        topics(&mut s, vec![lamp("light.a", true)]);
        topics(&mut s, vec![lamp("light.a", false)]);
        assert!(s.item("light.a").unwrap().on, "within a moment of the answer a report of the old state is taken for its echo");
        s.tick(5100 + SETTLE_MS);
        assert!(!s.item("light.a").unwrap().on, "and a change that stays is drawn");
    }

    /// A lamp that took 6 s to answer is given 12 s next time, not 3.
    #[test]
    fn a_slow_lamp_is_waited_for_as_long_as_it_has_taken() {
        let mut s = smart(json!([lamp("light.a", false)]), Value::Null);
        s.enter();
        let (seq, _) = press_ok(&mut s, 1000);
        s.answered(seq, None, 1100);
        s.tick(7000);
        topics(&mut s, vec![lamp("light.a", true)]);
        let (seq, _) = press_ok(&mut s, 8000);
        s.answered(seq, None, 8100);
        assert_eq!(s.due_at(), Some(8100 + 12_000));
    }

    #[test]
    fn a_brightness_asked_stands_over_the_old_level_and_a_slow_lamp_is_not_sent_a_burst() {
        let mut s = smart(json!([lamp("light.a", true)]), Value::Null);
        s.levels.push(("light.a".into(), 80, 1000 + AWAIT_MS));
        s.rebuild();
        let mut old = lamp("light.a", true);
        old["ctl"]["brightness"] = json!(20);
        topics(&mut s, vec![old]);
        assert_eq!(s.item("light.a").unwrap().ctl.brightness, Some(80), "the old level is no answer");
        let mut done = lamp("light.a", true);
        done["ctl"]["brightness"] = json!(80);
        topics(&mut s, vec![done]);
        s.tick(1000 + SETTLE_MS);
        assert!(s.due_at().is_none());
    }

    #[test]
    fn the_menu_key_opens_the_pop_up_of_the_card_in_front_as_a_hold_does() {
        let mut s = smart(json!([lamp("light.a", true)]), Value::Null);
        s.enter();
        assert_eq!(s.key("menu", 1000), Some(Out::Popup("light.a".into())));
    }

    #[test]
    fn a_control_that_fails_is_taken_back_and_says_why() {
        let mut s = smart(json!([lamp("light.a", true), lamp("light.b", false)]), Value::Null);
        s.enter();
        let Out::Act { seq: a, .. } = s.key("ok", 1000).unwrap() else { panic!() };
        s.go(Dir::Right);
        let Out::Act { seq: b, .. } = s.key("ok", 1010).unwrap() else { panic!() };
        assert_eq!((s.item("light.a").unwrap().on, s.item("light.b").unwrap().on), (false, true), "both shown at once");
        // the first fails; the second is not touched by it
        assert!(s.answered(a, Some("Home Assistant cannot reach it right now"), 1200));
        assert_eq!((s.item("light.a").unwrap().on, s.item("light.b").unwrap().on), (true, true));
        assert!(!s.answered(a, None, 1300), "an answer is taken once");
        s.answered(b, None, 1300);
    }

    #[test]
    fn what_a_press_opens_depends_on_what_the_item_is() {
        let cams = json!({"cameras": [{"id": "front", "name": "Front door", "online": true}]});
        let lock = json!({"id": "lock.f", "name": "Front", "group": "locks", "words": "Locked", "tone": "ok", "icon": "lock", "available": true, "can": ["unlock"], "verbs": ["lock"], "ctl": {"state": "locked"}});
        let mut s = smart(json!([sensor(), lock, lamp("light.a", true)]), cams);
        s.enter();
        assert_eq!(s.key("ok", 10), Some(Out::Popup("camera:front".into())), "the camera opens its pop-up");
        s.focus_index(1);
        assert_eq!(s.key("ok", 20), Some(Out::Popup("sensor.t".into())), "a sensor opens its pop-up");
        s.focus_index(2);
        assert_eq!(s.key("ok", 30), Some(Out::Unlock("lock.f".into())), "a locked lock asks first");
        s.focus_index(3);
        // a held OK on a lamp opens its pop-up, and its release is not a toggle
        s.press_down(100);
        assert_eq!(s.hold(), Out::Popup("light.a".into()));
        assert_eq!(s.press_up(900), Out::Nothing);
        assert!(s.item("light.a").unwrap().on, "the hold did not switch it");
    }

    #[test]
    fn the_pointer_finds_the_item_under_it_and_the_wheel_moves_the_view() {
        let tiles: Vec<Value> = (0..12).map(|i| lamp(&format!("light.l{i}"), i % 2 == 0)).collect();
        let mut s = smart(Value::Array(tiles), Value::Null);
        let r = s.screen_rect(1).unwrap();
        assert_eq!(s.hit(r.x + 4.0, r.y + 4.0), Some(1));
        assert_eq!(s.hit(5.0, 5.0), None);
        let (cols, rows) = (s.grid().cols, s.grid().rows);
        assert_eq!(s.plan().max_offset(), 12usize.div_ceil(cols) - rows, "the view scrolls by rows");
        let below = s.screen_rect(cols).unwrap();
        assert!(s.scroll(1) && s.offset() == 1);
        let r = s.screen_rect(cols).unwrap();
        assert!(r.y < below.y);
        assert_eq!(s.hit(r.x + 4.0, r.y + 4.0), Some(cols), "the point finds the item where the view is now");
        assert!(!s.scroll(-2) || s.offset() == 0);
        assert!(!s.scroll(-1), "the start holds");
        assert!(s.hover_item(Some(3)) && !s.hover_item(Some(3)) && s.hovered() == Some(3));
    }

    #[test]
    fn the_view_follows_the_item_in_front_by_whole_strides() {
        let tiles: Vec<Value> = (0..12).map(|i| lamp(&format!("light.l{i}"), false)).collect();
        let mut s = smart(Value::Array(tiles), Value::Null);
        s.enter();
        let (cols, view) = (s.grid().cols, s.plan().rows_in_view(0));
        for _ in 0..view - 1 {
            s.go(Dir::Down);
        }
        assert_eq!(s.offset(), 0, "the last row in view needs no scroll");
        s.go(Dir::Down);
        assert_eq!(s.offset(), 1);
        for _ in 0..20 {
            s.go(Dir::Down);
        }
        let last_row = 12usize.div_ceil(cols) - 1;
        assert_eq!((s.focused(), s.offset()), (Some(last_row * cols), 12usize.div_ceil(cols) - view));
        for _ in 0..20 {
            s.go(Dir::Up);
        }
        assert_eq!((s.focused(), s.offset()), (Some(0), 0));
    }

    #[test]
    fn a_resize_is_said_to_the_helper_kept_until_the_topic_has_it_and_the_kinds_own_size_clears_the_choice() {
        let mut s = smart(json!([lamp("light.a", true), lamp("light.b", false)]), Value::Null);
        let out = s.resize(0, Size::Wide, 5);
        assert_eq!(out, Out::Arrange(json!({"size": "light.a", "to": "wide"})));
        assert_eq!(s.plan().placed[0].size, Size::Wide, "kept until the topic says it");
        assert!(s.due_at().is_some());
        s.set_arrangement(&arrangement(json!({"sizes": {"light.a": "wide"}})));
        assert_eq!(s.plan().placed[0].size, Size::Wide);
        assert_eq!(s.due_at(), None, "the topic has it now");
        assert_eq!(s.resize(0, Size::Small, 8), Out::Arrange(json!({"size": "light.a", "to": null})));
    }

    #[test]
    fn a_size_the_card_does_not_offer_is_refused() {
        let scene = json!({"id": "scene.m", "name": "Movie", "group": "scenes", "words": "Scene", "tone": "muted", "icon": "sparkles", "available": true, "can": ["run"], "verbs": ["turn_on"], "ctl": {}});
        let mut s = smart(json!([scene]), Value::Null);
        assert_eq!(s.sizes_of(0), &[Size::Small]);
        assert_eq!(s.resize(0, Size::Large, 0), Out::Nothing);
        s.set_arrangement(&arrangement(json!({"sizes": {"scene.m": "large"}})));
        assert_eq!(s.items()[0].size, Size::Small, "a size the card does not offer is not shown");
    }

    fn arrangement(extra: Value) -> Value {
        let mut t = json!({"rev": 1, "view": "All", "pins": {}, "hidden": [], "sizes": {}, "order": []});
        for (k, v) in extra.as_object().unwrap() {
            t[k] = v.clone();
        }
        t
    }

    /// A card with room for three rows of three small cards and the room row.
    fn tall(tiles: Value, cameras: Value, arr: Value) -> Smart {
        let mut s = Smart::new();
        s.set_geometry(Some(Frame::new(100.0, 100.0, 886.0, 493.0)), Metrics::nominal(1.0));
        s.set_arrangement(&arr);
        s.set_topics(&json!({"state": "connected", "tiles": tiles}), &cameras);
        s
    }

    fn lamps(n: usize) -> Value {
        Value::Array((0..n).map(|i| lamp(&format!("light.l{i}"), false)).collect())
    }

    fn in_room(mut tile: Value, room: &str) -> Value {
        tile["area"] = json!(room);
        tile
    }

    fn ids(s: &Smart) -> Vec<String> {
        s.items().iter().map(|i| i.id.clone()).collect()
    }

    #[test]
    fn the_cards_stand_pinned_first_then_sorted_and_a_pin_goes_to_the_end_and_back_to_the_sorted_part() {
        let mut s = tall(lamps(5), Value::Null, arrangement(json!({"pins": {"All": ["light.l3", "light.l1"]}, "order": ["light.l4", "light.l0", "light.l2"]})));
        assert_eq!(ids(&s), ["light.l3", "light.l1", "light.l4", "light.l0", "light.l2"]);
        let at = s.items().iter().position(|i| i.id == "light.l4").unwrap();
        assert_eq!(s.pin(at, 10), Out::Arrange(json!({"pin": "light.l4", "view": "All"})));
        assert_eq!(ids(&s), ["light.l3", "light.l1", "light.l4", "light.l0", "light.l2"], "the end of the pins");
        assert_eq!(s.unpin(0, 11), Out::Arrange(json!({"unpin": "light.l3", "view": "All"})));
        assert_eq!(ids(&s), ["light.l1", "light.l4", "light.l0", "light.l2", "light.l3"], "an unpinned card goes back among the sorted ones, after those the order knows");
    }

    #[test]
    fn the_sorted_order_waits_while_the_card_is_in_use_and_is_taken_up_when_it_is_left() {
        let mut s = tall(lamps(3), Value::Null, arrangement(json!({"order": ["light.l0", "light.l1", "light.l2"]})));
        s.enter();
        s.set_arrangement(&arrangement(json!({"rev": 2, "order": ["light.l2", "light.l1", "light.l0"]})));
        assert_eq!(ids(&s), ["light.l0", "light.l1", "light.l2"], "held while a card is in front");
        s.leave();
        assert_eq!(ids(&s), ["light.l2", "light.l1", "light.l0"]);
        // the pointer over a card holds it too
        s.hover_item(Some(0));
        s.set_arrangement(&arrangement(json!({"rev": 3, "order": ["light.l0", "light.l1", "light.l2"]})));
        assert_eq!(ids(&s)[0], "light.l2");
        s.hover_item(None);
        assert_eq!(ids(&s)[0], "light.l0");
    }

    #[test]
    fn hiding_leaves_one_entry_at_the_end_of_all_that_lists_them_and_show_brings_a_card_back() {
        let mut s = tall(lamps(3), Value::Null, arrangement(json!({})));
        s.enter();
        assert_eq!(s.hide(1, 5), Out::Arrange(json!({"hide": "light.l1"})));
        assert_eq!(ids(&s), ["light.l0", "light.l2", "hidden"]);
        assert_eq!(s.items()[2].name, "Hidden \u{b7} 1");
        assert_eq!(s.focus_id(), Some("light.l2"), "the focus lands on the card that took its place");
        assert_eq!(s.hidden_list(), [Hidden { id: "light.l1".into(), name: "light.l1".into(), room: String::new() }]);
        s.focus_index(2);
        assert_eq!(s.key("ok", 6), Some(Out::Popup("hidden".into())));
        assert_eq!(s.hide(2, 7), Out::Nothing, "the entry cannot be hidden, pinned or sized");
        assert_eq!(s.show("light.l1", 8), Out::Arrange(json!({"show": "light.l1"})));
        assert_eq!(ids(&s), ["light.l0", "light.l1", "light.l2"], "no entry when nothing is hidden");
        assert_eq!(s.show("light.l1", 9), Out::Nothing);
    }

    #[test]
    fn the_room_row_lists_the_rooms_and_the_keys_choose_among_them() {
        let tiles = json!([in_room(lamp("light.k1", false), "Kitchen"), in_room(lamp("light.k2", false), "Kitchen"), in_room(lamp("light.b1", false), "Bedroom"), lamp("light.x", false)]);
        let mut s = tall(tiles, Value::Null, arrangement(json!({})));
        assert_eq!(s.rooms(), ["All", "Bedroom", "Kitchen"]);
        s.enter();
        assert!(!s.room_focused());
        assert_eq!(s.key("up", 0), Some(Out::Nothing));
        assert!(s.room_focused(), "Up from the top row goes to the row");
        assert_eq!(s.key("right", 1), Some(Out::Arrange(json!({"view": "Bedroom"}))), "a room is chosen as soon as it is in front");
        assert_eq!(ids(&s), ["light.b1"]);
        assert_eq!(s.key("right", 2), Some(Out::Arrange(json!({"view": "Kitchen"}))));
        assert_eq!(s.key("right", 3), Some(Out::Nothing), "the end holds");
        assert_eq!(s.key("up", 4), Some(Out::Nothing));
        assert_eq!(s.key("down", 5), Some(Out::Nothing));
        assert!(!s.room_focused() && s.focus_id() == Some("light.k1"));
        // Back from a card is the row, Back on the row leaves the card
        assert_eq!(s.key("back", 6), Some(Out::Nothing));
        assert!(s.room_focused());
        assert_eq!(s.key("back", 7), None);
        // left and right at a card's edge never change the room
        s.enter();
        s.key("right", 8);
        s.key("right", 9);
        assert_eq!(s.view(), "Kitchen");
        // the channel keys change the room from a card, at once, and hold at the ends
        assert_eq!(s.key("chdown", 10), Some(Out::Arrange(json!({"view": "Bedroom"}))));
        assert_eq!(s.offset(), 0);
        assert_eq!(s.key("chdown", 11), Some(Out::Arrange(json!({"view": "All"}))));
        assert_eq!(s.key("chdown", 12), Some(Out::Nothing));
        assert_eq!(ids(&s).len(), 4);
        assert_eq!(s.key("chup", 13), Some(Out::Arrange(json!({"view": "Bedroom"}))));
    }

    #[test]
    fn no_room_row_when_no_card_has_a_room_and_the_room_the_profile_chose_comes_back() {
        let s = tall(lamps(2), Value::Null, arrangement(json!({"view": "Kitchen"})));
        assert!(s.rooms().is_empty());
        let mut s = tall(json!([in_room(lamp("light.k1", false), "Kitchen"), in_room(lamp("light.b1", false), "Bedroom")]), Value::Null, arrangement(json!({"view": "Kitchen"})));
        assert_eq!((s.view(), ids(&s)), ("Kitchen", vec!["light.k1".to_owned()]));
        s.enter();
        assert_eq!(s.key("up", 0), Some(Out::Nothing));
        assert!(s.room_focused());
        let mut none = tall(lamps(2), Value::Null, arrangement(json!({})));
        none.enter();
        none.key("up", 0);
        assert!(!none.room_focused(), "no row, nowhere to go");
        assert_eq!(none.key("back", 1), None);
    }

    #[test]
    fn another_profile_swaps_the_rooms_pins_hidden_and_sizes_at_once() {
        let tiles = json!([in_room(lamp("light.a", false), "Kitchen"), in_room(lamp("light.b", false), "Bedroom"), lamp("light.c", false)]);
        let mut s = tall(tiles, Value::Null, arrangement(json!({"rev": 9, "profile": "ana", "view": "Kitchen", "hidden": ["light.c"], "sizes": {"light.a": "large"}})));
        assert_eq!((s.view(), ids(&s)), ("Kitchen", vec!["light.a".to_owned()]));
        s.pin(0, 1);
        assert!(s.due_at().is_some());
        s.set_arrangement(&arrangement(json!({"rev": 2, "profile": "isabel", "view": "Bedroom", "pins": {"All": ["light.c"]}})));
        assert_eq!((s.view(), ids(&s)), ("Bedroom", vec!["light.b".to_owned()]));
        assert_eq!(s.due_at(), None, "what the last profile changed is not shown to this one");
        assert_eq!(s.key("chdown", 2), Some(Out::Arrange(json!({"view": "All"}))));
        assert_eq!(ids(&s), ["light.c", "light.a", "light.b"]);
        assert_eq!(s.items()[1].size, Size::Small);
    }

    /// Nine small lamps in a 3 by 3 view, all pinned in the order of their numbers, then `sizes` as given.
    fn pinned_grid(n: usize, sizes: Value) -> Smart {
        let pins: Vec<String> = (0..n).map(|i| format!("light.l{i}")).collect();
        tall(lamps(n), Value::Null, arrangement(json!({"pins": {"All": pins}, "sizes": sizes})))
    }

    fn lift(s: &mut Smart, id: &str) {
        s.enter();
        let at = s.items().iter().position(|i| i.id == id).unwrap();
        s.focus_index(at);
        assert!(s.begin_move(at));
    }

    #[test]
    fn a_lifted_card_moves_in_four_directions_over_small_wide_and_large_cards() {
        let mut s = pinned_grid(7, json!({"light.l0": "wide"}));
        let at = |s: &Smart, id: &str| s.plan().rect(s.items().iter().position(|i| i.id == id).unwrap(), 0).unwrap();
        // the wide card has two columns, the rest follow; the geometry the keys read
        let (w, a, b) = (at(&s, "light.l0"), at(&s, "light.l1"), at(&s, "light.l3"));
        assert!(w.w > a.w && (a.y - w.y).abs() < 1.0, "l1 is beside the wide card");
        assert!(b.y > w.y, "l3 is on the next row");
        // Down from l1 goes onto the card below it, taking its place
        lift(&mut s, "light.l1");
        s.key("down", 1);
        assert!(at(&s, "light.l1").y > a.y, "l1 is a row lower, in the place of the card that was under it");
        // Up takes it back to the row it was in
        s.key("up", 2);
        assert!((at(&s, "light.l1").y - a.y).abs() < 1.0);
        // Left and Right: the place before and after among the pinned cards
        s.key("right", 3);
        assert_eq!(ids(&s)[..3], ["light.l0", "light.l2", "light.l1"]);
        s.key("left", 4);
        s.key("left", 5);
        assert_eq!(ids(&s)[..2], ["light.l1", "light.l0"]);
        assert_eq!(s.key("left", 6), Some(Out::Nothing), "the first place holds");
        assert_eq!(s.focus_id(), Some("light.l1"), "the focus goes with the card");
        // OK puts it down: one place for where it ended
        assert_eq!(s.key("ok", 7), Some(Out::Arrange(json!({"place": "light.l1", "view": "All", "at": 0}))));
        assert!(s.lifted().is_none());
    }

    #[test]
    fn back_puts_the_order_back_and_a_card_put_down_where_it_was_posts_nothing() {
        let mut s = pinned_grid(4, json!({}));
        lift(&mut s, "light.l0");
        s.key("right", 1);
        s.key("right", 2);
        assert_eq!(ids(&s), ["light.l1", "light.l2", "light.l0", "light.l3"]);
        assert_eq!(s.key("back", 3), Some(Out::Nothing));
        assert_eq!(ids(&s), ["light.l0", "light.l1", "light.l2", "light.l3"]);
        assert!(s.lifted().is_none() && s.due_at().is_none());
        lift(&mut s, "light.l0");
        s.key("right", 4);
        s.key("left", 5);
        assert_eq!(s.key("ok", 6), Some(Out::Nothing), "nothing moved: nothing to say");
    }

    #[test]
    fn a_card_that_is_not_pinned_is_never_a_target_and_cannot_be_moved() {
        let pins = json!({"pins": {"All": ["light.l0", "light.l1"]}});
        let mut s = tall(lamps(6), Value::Null, arrangement(pins));
        s.enter();
        s.focus_index(3);
        assert!(!s.begin_move(3), "Move is refused for a card that is not pinned");
        assert!(s.lifted().is_none());
        assert!(s.begin_move(0));
        assert!(s.dimmed(3) && !s.dimmed(1) && !s.dimmed(0), "the cards that are not pinned dim");
        s.key("down", 1);
        assert_eq!(ids(&s)[..2], ["light.l0", "light.l1"], "nothing pinned lies below: it stays");
        s.key("right", 2);
        s.key("right", 3);
        assert_eq!(ids(&s)[..2], ["light.l1", "light.l0"], "right goes to the next pinned card and stops there");
        assert_eq!(ids(&s)[2], "light.l2");
        // the pointer too: dragging over a card that is not pinned does nothing
        let r = s.screen_rect(3).unwrap();
        assert!(!s.drag_over(r.x + 5.0, r.y + 5.0));
        let r = s.screen_rect(0).unwrap();
        assert!(s.drag_over(r.x + 5.0, r.y + 5.0));
        assert_eq!(s.drop_lifted(9), Out::Nothing, "back where it was");
        assert!(s.begin_move(0));
        let r = s.screen_rect(1).unwrap();
        assert!(s.drag_over(r.x + 5.0, r.y + 5.0));
        assert_eq!(s.drop_lifted(10), Out::Arrange(json!({"place": "light.l0", "view": "All", "at": 1})));
    }

    #[test]
    fn the_cameras_head_the_list_without_a_cap_and_a_room_row_follows_their_rooms() {
        let cams = json!({"cameras": [{"id": "a", "online": true, "room": "Garden"}, {"id": "b", "online": true, "room": "Garden"}, {"id": "c", "online": true, "room": "Garden"}]});
        let s = tall(json!([lamp("light.k", false)]), cams, arrangement(json!({})));
        assert_eq!(ids(&s), ["camera:a", "camera:b", "camera:c", "light.k"]);
        assert_eq!(s.rooms(), ["All", "Garden"]);
        let hidden = tall(json!([lamp("light.k", false)]), json!({"cameras": [{"id": "a", "online": true, "room": "Garden"}]}), arrangement(json!({"hidden": ["a"]})));
        assert!(hidden.rooms().is_empty(), "a room of hidden cards only is not listed");
        assert_eq!(hidden.hidden_list().len(), 1);
    }

    fn wide_text(_: parts::Line, _: bool, t: &str) -> f32 {
        t.chars().count() as f32 * 14.0
    }

    #[test]
    fn rows_grow_to_the_words_their_cards_need_and_the_read_outs_are_placed() {
        let mut long = lamp("light.l0", true);
        long["name"] = json!("The very long name of the lamp over the dining table");
        let mut s = tall(json!([long, lamp("light.l1", false)]), Value::Null, arrangement(json!({"sizes": {"light.l1": "large"}})));
        let base = s.plan().heights.clone();
        let grew = s.fit_words(&wide_text);
        assert!(grew, "a name of that length needs more than a row has");
        assert!(s.plan().heights[0] > base[0]);
        assert!(!s.fit_words(&wide_text), "the second pass finds the rows as they are");
        assert!(s.cell(0).is_some() && s.cell(1).is_some());
    }

    #[test]
    fn a_press_on_a_read_out_acts_on_it_a_brightness_drag_shows_at_once_and_is_sent_at_a_pace() {
        let mut s = tall(json!([lamp("light.l0", true)]), Value::Null, arrangement(json!({"sizes": {"light.l0": "large"}})));
        s.fit_words(&wide_text);
        let cell = s.cell(0).unwrap().clone();
        let spot = cell.spots.iter().find(|p| p.kind == Readout::Brightness).expect("a large lamp has a brightness bar");
        let r = s.screen_rect(0).unwrap();
        let (shape, y) = (Frame::new(r.x + spot.shape.x, r.y + spot.shape.y, spot.shape.w, spot.shape.h), r.y + spot.shape.y + spot.shape.h / 2.0);
        let at = |f: f32| shape.x + shape.w * f;
        let c = s.control_at(at(0.5), y).expect("the bar is under the pointer");
        assert_eq!((c.item, c.kind), (0, Readout::Brightness));
        assert_eq!(s.control_down(&c, at(0.5), 0), Out::Nothing);
        assert_eq!(s.dragging().map(|(i, v)| (i, (v * 100.0).round() as u32)), Some((0, 50)), "shown at once");
        assert_eq!(s.item("light.l0").unwrap().ctl.brightness, Some(50));
        let Out::Act { seq, act } = s.control_move(at(0.8), 10) else { panic!("the first value goes at once") };
        assert_eq!((act.verb, act.value), ("brightness", json!(80)));
        assert_eq!(s.control_move(at(0.85), 100), Out::Nothing, "at most one in 250 ms");
        assert_eq!(s.control_move(at(0.86), 400), Out::Nothing, "a lamp that has not answered is not sent another value: it would replay them");
        s.answered(seq, None, 410);
        let Out::Act { act, .. } = s.control_move(at(0.87), 700) else { panic!("answered: the latest value goes") };
        assert_eq!((act.verb, act.value), ("brightness", json!(87)));
        let Out::Act { act, .. } = s.control_up(at(0.9), 720) else { panic!("the last value is always sent") };
        assert_eq!((act.verb, act.value), ("brightness", json!(90)));
        assert!(s.dragging().is_none());
        assert_eq!(s.item("light.l0").unwrap().ctl.brightness, Some(90), "stays until the topic says it");
        assert!(s.control_at(r.x - 5.0, r.y - 5.0).is_none());
    }

    #[test]
    fn a_lifted_card_has_no_read_outs_to_press() {
        let mut s = pinned_grid(2, json!({"light.l0": "large"}));
        s.fit_words(&wide_text);
        let r = s.screen_rect(0).unwrap();
        let spot = s.cell(0).unwrap().spots.iter().copied().find(|p| p.hit.is_some()).unwrap();
        let h = spot.hit.unwrap();
        let (x, y) = (r.x + h.x + h.w / 2.0, r.y + h.y + h.h / 2.0);
        assert!(s.control_at(x, y).is_some());
        assert!(s.begin_move(0));
        assert!(s.control_at(x, y).is_none());
    }

    fn rooms_card(extra: Value) -> Smart {
        let tiles = json!([in_room(lamp("light.k1", false), "Kitchen"), in_room(lamp("light.b1", false), "Bedroom"), in_room(lamp("light.h1", false), "Hall")]);
        tall(tiles, Value::Null, arrangement(extra))
    }

    fn on_row(s: &mut Smart) {
        s.enter();
        s.key("up", 0);
        assert!(s.room_focused());
    }

    #[test]
    fn a_held_ok_or_the_menu_key_on_a_room_opens_its_pop_up_and_all_offers_only_hide() {
        let mut s = rooms_card(json!({}));
        on_row(&mut s);
        assert_eq!(s.hold(), Out::Popup("room:All".into()));
        let foot = s.room_foot("All").unwrap();
        assert_eq!((foot.can_move, foot.can_rename, foot.can_hide, foot.cards), (false, false, true, 3));
        s.key("right", 1);
        assert_eq!(s.key("menu", 2), Some(Out::Popup("room:Bedroom".into())));
        let foot = s.room_foot("Bedroom").unwrap();
        assert_eq!((foot.can_move, foot.can_rename, foot.can_hide, foot.cards), (true, true, true, 1));
        assert_eq!(s.room_foot("Attic"), None);
    }

    #[test]
    fn hide_takes_the_button_out_keeps_its_cards_in_all_and_the_plus_lists_it() {
        let mut s = rooms_card(json!({"view": "Bedroom"}));
        assert!(!s.has_plus());
        assert_eq!(s.hide_room("Bedroom", 1), Out::Arrange(json!({"room_hide": "Bedroom", "order": ["Bedroom", "Hall", "Kitchen"]})));
        assert_eq!(s.rooms(), ["All", "Hall", "Kitchen"]);
        assert!(s.view() == "All" && s.has_plus());
        assert_eq!(ids(&s).len(), 3, "its card still shows in All");
        assert_eq!(s.hidden_rooms(), [HiddenRoom { room: "Bedroom".into(), name: "Bedroom".into() }]);
        on_row(&mut s);
        s.key("right", 2);
        s.key("right", 3);
        assert!(!s.plus_focused(), "the plus is after the last room");
        assert_eq!(s.key("right", 4), Some(Out::Nothing));
        assert!(s.plus_focused());
        assert_eq!(s.key("ok", 5), Some(Out::Popup(ROOMS_HIDDEN.into())));
        assert_eq!(s.key("menu", 6), Some(Out::Nothing), "the plus has no menu of its own");
        assert_eq!(s.key("left", 7), Some(Out::Nothing));
        assert!(!s.plus_focused() && s.view() == "Kitchen");
        assert_eq!(s.show_room("Bedroom", 8), Out::Arrange(json!({"room_show": "Bedroom"})));
        assert!(!s.has_plus());
        assert_eq!(s.rooms(), ["All", "Bedroom", "Hall", "Kitchen"]);
    }

    #[test]
    fn a_click_on_the_plus_opens_the_hidden_rooms() {
        let mut s = rooms_card(json!({"rooms": {"order": [], "hidden": ["Hall"], "names": {}}}));
        let n = s.rooms().len();
        assert_eq!(s.click_room(n, 0), Out::Popup(ROOMS_HIDDEN.into()));
        assert!(s.plus_focused());
        assert_eq!(s.click_room(1, 1), Out::Arrange(json!({"view": "Bedroom"})));
        assert!(!s.plus_focused());
    }

    #[test]
    fn the_last_button_cannot_be_hidden_and_with_all_hidden_the_widget_opens_on_the_first_room() {
        let mut s = rooms_card(json!({"rooms": {"order": [], "hidden": ["All", "Hall", "Kitchen"], "names": {}}}));
        assert_eq!(s.rooms(), ["Bedroom"]);
        assert_eq!(s.view(), "Bedroom");
        assert!(!s.room_foot("Bedroom").unwrap().can_hide);
        assert_eq!(s.hide_room("Bedroom", 0), Out::Nothing);
        assert_eq!(s.hidden_rooms().iter().map(|h| h.room.as_str()).collect::<Vec<_>>(), ["All", "Hall", "Kitchen"]);
        let mut open = rooms_card(json!({"rooms": {"order": [], "hidden": ["All"], "names": {}}}));
        assert_eq!(open.view(), "Bedroom");
        assert_eq!(open.show_room("All", 0), Out::Arrange(json!({"room_show": "All"})));
        assert_eq!(open.rooms()[0], "All");
    }

    #[test]
    fn a_renamed_room_is_shown_by_its_name_on_the_button_and_as_the_caption_in_all() {
        let mut s = rooms_card(json!({}));
        assert_eq!(s.rename_room("Kitchen", "Cooking", 0), Out::Arrange(json!({"room_name": "Kitchen", "to": "Cooking"})));
        assert_eq!(s.rooms(), ["All", "Bedroom", "Hall", "Kitchen"]);
        assert_eq!(s.room_labels(), ["All", "Bedroom", "Hall", "Cooking"]);
        let kitchen = s.items().iter().find(|i| i.id == "light.k1").unwrap().clone();
        assert_eq!(s.words_of(&kitchen, "Lamp").caption, Some("Cooking"));
        assert_eq!(s.rename_room(ALL, "Everything", 1), Out::Nothing);
        assert_eq!(s.rename_room("Kitchen", "", 2), Out::Arrange(json!({"room_name": "Kitchen", "to": ""})));
        assert_eq!(s.room_labels()[3], "Kitchen");
    }

    #[test]
    fn a_lifted_room_is_carried_along_the_row_and_dropped_or_put_back() {
        let mut s = rooms_card(json!({"view": "Bedroom"}));
        assert!(!s.begin_room_move(ALL));
        assert!(s.begin_room_move("Bedroom"));
        assert!(s.is_moving() && s.room_focused());
        assert_eq!(s.key("left", 1), Some(Out::Nothing), "it is first among the rooms: it holds");
        assert_eq!(s.key("right", 2), Some(Out::Nothing));
        assert_eq!(s.rooms(), ["All", "Hall", "Bedroom", "Kitchen"]);
        assert_eq!(s.view(), "Bedroom", "the room stays the one in front");
        assert_eq!(s.key("ok", 3), Some(Out::Arrange(json!({"room_place": "Bedroom", "at": 1, "order": ["Bedroom", "Hall", "Kitchen"]}))));
        assert!(!s.is_moving());
        assert!(s.begin_room_move("Bedroom"));
        s.key("right", 4);
        assert_eq!(s.key("back", 5), Some(Out::Nothing));
        assert_eq!(s.rooms(), ["All", "Hall", "Bedroom", "Kitchen"], "Back puts the order back");
        assert!(s.begin_room_move("Hall") && s.drop_lifted(6) == Out::Nothing, "dropped where it was: nothing to say");
    }
}
