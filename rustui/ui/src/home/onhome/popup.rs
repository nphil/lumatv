//! The pop-up of a Smart home card: what each kind of item shows over Home, as a [`popup::Spec`] on the scaffold, and what a key or the pointer
//! on it does, as a control to send. The bodies underneath are the pure sheets of this folder; this is the glue that makes rows of them and turns
//! the scaffold's asks back into their calls. The footer (pin, move, hide, the card's size) is the same for every kind of card.

use super::arrange::ALL;
use super::chart::{self};
use super::colour::{self, ColourSheet, Mode, Preset, Row as CRow};
use super::items::{Item, Kind, camera_of};
use super::layout::{Metrics, Size};
use super::sensor::{Doc, Load, RANGES, SensorSheet};
use super::smart::{Hidden, HiddenRoom, ROOM_POPUP, ROOMS_HIDDEN, RoomFoot, Smart};
use super::thermostat::{Row as TRow, ThermostatSheet};
use super::{Act, Done, Kind as RowKind, Sheet, num_text, rows_of};
use crate::home::clock;
use crate::home::popup::{self, Ask, Btn, Chart, Choice, Head, Row, Spec, Swatch, Timeline};
use crate::home::widgets::ago;
use crate::kit::segmented::Label;
use serde_json::Value;

/// How long a refusal is said in the header.
const NOTICE_MS: u64 = 4000;

/// What the card's footer offers for the item in front.
#[derive(Clone, Debug, PartialEq)]
pub struct Foot {
    /// The item's place among the cards (what Smart's pin, hide and resize take).
    pub index: usize,
    pub pinned: bool,
    /// The sizes the card offers, and the one it is in.
    pub sizes: Vec<Size>,
    pub size: Size,
}

/// What a pop-up of the room row is made from: a room button's, or the "+"'s list of the rooms out of the row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RoomCtx {
    Menu(RoomFoot),
    Hidden(Vec<HiddenRoom>),
}

/// What the pop-up is made from, as the model has it now.
pub struct Ctx<'a> {
    pub item: &'a Item,
    /// The helper's tile of the item (null for a camera and for the entry "Hidden").
    pub tile: &'a Value,
    pub foot: Option<&'a Foot>,
    pub hidden: &'a [Hidden],
    /// Set for the pop-ups of the room row, whose `item` is only a stand-in.
    pub room: Option<&'a RoomCtx>,
    pub twelve: bool,
    /// The type and spacing at the person's text size, which the pop-up's layout is made for.
    pub m: Metrics,
}

/// What an ask comes to, for the model to carry out.
#[derive(Clone, Debug, PartialEq)]
pub enum Next {
    Nothing,
    Close,
    Send(Act),
    /// The question "Unlock?" was answered Yes: the shell's route, never an [`Act`].
    Unlock(String),
    /// The sensor's range changed: ask the helper for its history again.
    Range,
    Pin,
    Unpin,
    Hide,
    /// The pop-up goes and the card is lifted.
    Move,
    Size(Size),
    /// A hidden card shows again.
    Show(String),
    /// The pop-up goes and the room button is lifted.
    RoomMove,
    /// The pop-up goes and the name of the room is asked for.
    RoomRename,
    RoomHide,
    /// A room under the "+" is in the row again.
    ShowRoom(String),
    /// The camera's whole view.
    Full(String),
}

#[derive(Clone, Debug)]
enum Body {
    Controls(Sheet),
    Light(ColourSheet),
    Climate(ThermostatSheet),
    History(SensorSheet),
    Camera(String),
    Hidden,
    RoomMenu,
    RoomsHidden,
}

#[derive(Clone, Debug)]
pub struct Popup {
    pub id: String,
    body: Body,
    pub state: popup::State,
    /// The light's wheel is open (and not only its swatches).
    wheel: bool,
    /// The reading of a chart the cursor is on.
    cursor: Option<usize>,
    notice: Option<(String, u64)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Foot3 {
    Pin,
    Move,
    Hide,
}

fn foot_acts(foot: &Foot) -> Vec<Foot3> {
    let mut v = vec![Foot3::Pin];
    if foot.pinned {
        v.push(Foot3::Move);
    }
    v.push(Foot3::Hide);
    v
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RoomAct {
    Move,
    Rename,
    Hide,
}

impl RoomAct {
    fn glyph(self) -> &'static str {
        match self {
            RoomAct::Move => "move",
            RoomAct::Rename => "pencil",
            RoomAct::Hide => "eye-off",
        }
    }
}

/// The buttons of a room's pop-up, in order: what its button may do ("All" can only be hidden, and the last button left cannot be).
fn room_acts(foot: &RoomFoot) -> Vec<RoomAct> {
    [(foot.can_move, RoomAct::Move), (foot.can_rename, RoomAct::Rename), (foot.can_hide, RoomAct::Hide)].into_iter().filter_map(|(on, a)| on.then_some(a)).collect()
}

fn size_icon(size: Size) -> &'static str {
    match size {
        Size::Small => "square",
        Size::Wide => "rectangle-horizontal",
        Size::Large => "maximize-2",
    }
}

fn footer(foot: &Foot) -> Row {
    let buttons = foot_acts(foot)
        .into_iter()
        .map(|a| match a {
            Foot3::Pin => Btn { label: if foot.pinned { "Pinned" } else { "Pin" }.into(), glyph: "pin", on: foot.pinned },
            Foot3::Move => Btn { label: "Move".into(), glyph: "move", on: false },
            Foot3::Hide => Btn { label: "Hide".into(), glyph: "eye-off", on: false },
        })
        .collect();
    let choice = (foot.sizes.len() > 1).then(|| Choice { id: "size".into(), title: "Card size".into(), labels: foot.sizes.iter().map(|s| Label::Icon(size_icon(*s).into())).collect(), chosen: foot.sizes.iter().position(|s| *s == foot.size) });
    Row::Bar { id: "foot".into(), buttons, choice, rule: true }
}

/// The footer's facts for the item `id`: `None` for the entry "Hidden" and for what is not among the cards.
pub fn foot_of(smart: &Smart, id: &str) -> Option<Foot> {
    let index = smart.items().iter().position(|i| i.id == id)?;
    let item = &smart.items()[index];
    (item.kind != Kind::Hidden).then(|| Foot { index, pinned: smart.is_pinned(item), sizes: smart.sizes_of(index).to_vec(), size: smart.size_in_grid(index).unwrap_or_else(|| item.face().default_size()) })
}

/// What the pop-up `id` of a room button (or of the "+") is made from: none for any other pop-up, and for a room that is gone.
pub fn room_popup(smart: &Smart, id: &str) -> Option<RoomCtx> {
    if id == ROOMS_HIDDEN {
        return Some(RoomCtx::Hidden(smart.hidden_rooms()));
    }
    smart.room_foot(id.strip_prefix(ROOM_POPUP)?).map(RoomCtx::Menu)
}

/// What the pop-up of this item is made of.
pub fn open(ctx: &Ctx, asking: bool) -> Popup {
    let item = ctx.item;
    let available = ctx.tile.get("available").and_then(Value::as_bool) != Some(false);
    let body = match item.kind {
        _ if matches!(ctx.room, Some(RoomCtx::Menu(_))) => Body::RoomMenu,
        _ if ctx.room.is_some() => Body::RoomsHidden,
        Kind::Camera => Body::Camera(camera_of(&item.id).unwrap_or("").to_owned()),
        Kind::Hidden => Body::Hidden,
        Kind::Sensor | Kind::Binary => Body::History(SensorSheet::new(&item.id)),
        Kind::Light if !asking && !ColourSheet::new(&item.id, ctx.tile).rows.is_empty() => Body::Light(ColourSheet::new(&item.id, ctx.tile)),
        Kind::Climate if !asking && available && ctx.tile.get("group").and_then(Value::as_str) == Some("climate") => Body::Climate(ThermostatSheet::new(&item.id, ctx.tile)),
        _ => Body::Controls(if asking { Sheet::asking(&item.id) } else { Sheet::new(&item.id) }),
    };
    let mut p = Popup { id: item.id.clone(), body, state: popup::State::default(), wheel: false, cursor: None, notice: None };
    let spec = p.spec(ctx, 0);
    p.state = popup::State::new(&spec);
    p.state.reveal(&ctx.m, &spec);
    p
}

fn join(parts: &[&str]) -> String {
    parts.iter().filter(|p| !p.is_empty()).copied().collect::<Vec<_>>().join(" \u{b7} ")
}

fn with_unit(value: &str, unit: &str) -> String {
    match unit {
        "" => value.to_owned(),
        u if u.starts_with('\u{b0}') || u == "%" => format!("{value}{u}"),
        u => format!("{value} {u}"),
    }
}

const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

/// A time of the range as a person says it: the clock for a day or less, the weekday and the clock beyond.
fn when(ms: f64, range: &str, twelve: bool) -> String {
    let c = clock::civil(ms as u64);
    let (t, ap) = c.time_words(twelve);
    let clock = if ap.is_empty() { t } else { format!("{t} {ap}") };
    if matches!(range, "7d" | "30d") { format!("{} {clock}", DAYS[c.weekday as usize % 7]) } else { clock }
}

fn span_words(range: &str) -> &'static str {
    match range {
        "1h" => "the last hour",
        "6h" => "the last 6 hours",
        "24h" => "the last 24 hours",
        "7d" => "the last 7 days",
        _ => "the last 30 days",
    }
}

fn preset_name(p: Preset) -> &'static str {
    match p {
        Preset::White(k) if k < 3200 => "Warm white",
        Preset::White(k) if k < 5000 => "Neutral white",
        Preset::White(_) => "Cool white",
        Preset::Colour(c) => match colour::rgb_to_hsv(c).0 {
            h if !(20.0..340.0).contains(&h) => "Red",
            h if h < 50.0 => "Orange",
            h if h < 170.0 => "Green",
            h if h < 260.0 => "Blue",
            _ => "Purple",
        },
    }
}

/// The few effects that show at once, with the one that runs inside them.
fn effect_window(s: &ColourSheet) -> (usize, usize) {
    const SHOWN: usize = 5;
    let n = s.effects.len();
    let start = s.effect.unwrap_or(0).saturating_sub(SHOWN / 2).min(n.saturating_sub(SHOWN));
    (start, (start + SHOWN).min(n))
}

/// A fan's speeds when it has only a few: the values its steps come to.
fn speeds(rows: &[super::Row]) -> Option<Vec<f64>> {
    let row = rows.iter().find(|r| r.id == "percentage")?;
    let RowKind::Slider { step, .. } = &row.kind else { return None };
    let n = (100.0 / step).round() as usize;
    (2..=5).contains(&n).then(|| (1..=n).map(|i| (100.0 * i as f64 / n as f64).round()).collect())
}

fn speed_labels(n: usize) -> Vec<Label> {
    let words: Vec<String> = match n {
        2 => vec!["Low".into(), "High".into()],
        3 => vec!["Low".into(), "Medium".into(), "High".into()],
        n => (1..=n).map(|i| i.to_string()).collect(),
    };
    Label::words(&words)
}

impl Popup {
    /// The camera this pop-up shows.
    pub fn camera(&self) -> Option<&str> {
        match &self.body {
            Body::Camera(c) => Some(c),
            _ => None,
        }
    }

    /// What kind of pop-up it is, for the state the harnesses read.
    pub fn kind(&self) -> &'static str {
        match self.body {
            Body::Controls(_) => "controls",
            Body::Light(_) => "colour",
            Body::Climate(_) => "thermostat",
            Body::History(_) => "history",
            Body::Camera(_) => "camera",
            Body::Hidden => "hidden",
            Body::RoomMenu => "room",
            Body::RoomsHidden => "rooms",
        }
    }

    pub fn is_hidden_list(&self) -> bool {
        matches!(self.body, Body::Hidden)
    }

    /// The path of the history of a sensor, asked when it opens and when its range changes.
    pub fn history_path(&self) -> Option<String> {
        match &self.body {
            Body::History(s) => Some(s.path()),
            _ => None,
        }
    }

    /// The helper's answer to the history: whether this pop-up took it.
    pub fn arrived(&mut self, status: u16, data: &Value) -> bool {
        match &mut self.body {
            Body::History(s) => s.arrived(status, data),
            _ => false,
        }
    }

    pub fn say(&mut self, words: &str, now: u64) {
        self.notice = Some((words.to_owned(), now + NOTICE_MS));
    }

    /// The question "Unlock?" is up.
    pub fn asking(&self) -> bool {
        matches!(&self.body, Body::Controls(s) if s.asking)
    }

    /// The topic changed: what it says becomes the pop-up's own unless the person is setting something.
    pub fn sync(&mut self, tile: &Value, now: u64) {
        match &mut self.body {
            Body::Light(s) => s.sync(tile, now),
            Body::Climate(s) => s.sync(tile, now),
            _ => {}
        }
    }

    // ---- what it shows

    pub fn spec(&self, ctx: &Ctx, now: u64) -> Spec {
        let item = ctx.item;
        let notice = self.notice.as_ref().filter(|(_, until)| now < *until).map(|(w, _)| w.clone());
        let mut head = Head { glyph: item.icon.clone(), tint: None, name: item.title(), line: join(&[&item.area, &item.words]), picture: None };
        let mut rows: Vec<Row> = Vec::new();
        let power = rows_of(ctx.tile).iter().any(|r| r.id == "power");
        if power && !matches!(self.body, Body::Hidden | Body::RoomMenu | Body::RoomsHidden) {
            rows.push(Row::Power { id: "power".into(), on: item.on });
        }
        match &self.body {
            Body::Controls(sheet) => self.controls(ctx, sheet, now, &mut head, &mut rows),
            Body::Light(sheet) => self.light(sheet, item, &mut head, &mut rows),
            Body::Climate(sheet) => Self::climate(sheet, item, &mut head, &mut rows),
            Body::History(sheet) => self.history(ctx, sheet, &mut head, &mut rows),
            Body::Camera(_) => {
                rows.push(Row::Preview);
                rows.push(Row::Action { id: "full".into(), label: "Full screen".into(), danger: false });
            }
            Body::Hidden => {
                head = Head { glyph: "eye-off".into(), tint: None, name: "Hidden".into(), line: format!("{} {}", ctx.hidden.len(), if ctx.hidden.len() == 1 { "card" } else { "cards" }), picture: None };
                if ctx.hidden.is_empty() {
                    rows.push(Row::Note("Nothing is hidden".into()));
                } else {
                    rows.push(Row::List { id: "hidden".into(), items: ctx.hidden.iter().map(|h| (h.name.clone(), h.room.clone())).collect() });
                }
            }
            Body::RoomMenu | Body::RoomsHidden => self.rooms(ctx, &mut head, &mut rows),
        }
        if !item.why.is_empty() && !rows.iter().any(|r| r.focusable() && !matches!(r, Row::Power { .. })) {
            rows.push(Row::Note(item.why.clone()));
        }
        if !self.asking()
            && !matches!(self.body, Body::Hidden | Body::RoomMenu | Body::RoomsHidden)
            && let Some(foot) = ctx.foot
        {
            rows.push(footer(foot));
        }
        Spec { head, rows, notice }
    }

    /// The pop-up of a room button (Move, Rename, Hide as icons only) and the one the "+" opens.
    fn rooms(&self, ctx: &Ctx, head: &mut Head, rows: &mut Vec<Row>) {
        match ctx.room {
            Some(RoomCtx::Menu(foot)) => {
                let n = foot.cards;
                *head = Head { glyph: if foot.room == ALL { "layout-grid" } else { "house" }.into(), tint: None, name: foot.name.clone(), line: format!("{n} {}", if n == 1 { "card" } else { "cards" }), picture: None };
                let buttons: Vec<Btn> = room_acts(foot).into_iter().map(|a| Btn { label: String::new(), glyph: a.glyph(), on: false }).collect();
                if buttons.is_empty() {
                    rows.push(Row::Note("Nothing to change here".into()));
                } else {
                    rows.push(Row::Bar { id: "room".into(), buttons, choice: None, rule: false });
                }
            }
            Some(RoomCtx::Hidden(list)) => {
                *head = Head { glyph: "eye-off".into(), tint: None, name: "Hidden rooms".into(), line: format!("{} {}", list.len(), if list.len() == 1 { "room" } else { "rooms" }), picture: None };
                if list.is_empty() {
                    rows.push(Row::Note("Nothing is hidden".into()));
                } else {
                    rows.push(Row::List { id: "rooms".into(), items: list.iter().map(|h| (h.name.clone(), String::new())).collect() });
                }
            }
            None => {}
        }
    }

    fn controls(&self, ctx: &Ctx, sheet: &Sheet, now: u64, head: &mut Head, rows: &mut Vec<Row>) {
        let list = sheet.rows(ctx.tile, now);
        if let Some(q) = sheet.ask(ctx.tile) {
            head.line = q;
        }
        let steps = speeds(&list);
        let mut facts: Vec<(String, String)> = Vec::new();
        for r in &list {
            match &r.kind {
                RowKind::Toggle => {}
                RowKind::Slider { min, max, .. } => {
                    let share = r.num.map(|n| ((n - min) / (max - min)).clamp(0.0, 1.0) as f32);
                    match (&steps, r.id) {
                        (Some(v), "percentage") => {
                            let chosen = r.num.and_then(|n| (n > 0.0).then(|| v.iter().position(|s| *s >= n - 0.5).unwrap_or(v.len() - 1)));
                            rows.push(Row::Segments { id: r.id.into(), title: "Speed".into(), labels: speed_labels(v.len()), chosen, on_move: false });
                        }
                        _ => rows.push(Row::Slider { id: r.id.into(), title: r.label.clone(), text: r.value.clone(), share, tint: None, stops: None }),
                    }
                }
                RowKind::Action => rows.push(Row::Action { id: r.id.into(), label: r.label.clone(), danger: r.danger }),
                RowKind::Info if r.id == "room" => {}
                RowKind::Info if r.id == "unlockinfo" => rows.push(Row::Note("Unlocking is not offered by Home Assistant".into())),
                RowKind::Info => facts.push((r.label.clone(), r.value.clone())),
            }
        }
        if !facts.is_empty() {
            rows.push(Row::Facts(facts));
        }
        if !rows.iter().any(|r| !matches!(r, Row::Power { .. })) && ctx.item.why.is_empty() {
            rows.push(Row::Note(ctx.item.words.clone()));
        }
    }

    fn light(&self, s: &ColourSheet, item: &Item, head: &mut Head, rows: &mut Vec<Row>) {
        if item.on {
            head.tint = Some(s.rgb());
        }
        let has = |r: CRow| s.rows.contains(&r);
        let full = self.wheel || !has(CRow::Hue);
        let level = |name: &str| Row::Slider { id: name.into(), title: "Brightness".into(), text: format!("{}%", (s.level * 100.0).round() as i64), share: Some(s.level), tint: Some(s.rgb()), stops: None };
        if full && has(CRow::Hue) {
            rows.push(Row::Ring { id: "hue".into(), hue: s.hue / 360.0, tint: s.rgb() });
            if has(CRow::Saturation) {
                let stops = vec![colour::hsv_to_rgb(s.hue, 0.0, 1.0), colour::hsv_to_rgb(s.hue, 1.0, 1.0)];
                rows.push(Row::Slider { id: "saturation".into(), title: "Saturation".into(), text: format!("{}%", (s.sat * 100.0).round() as i64), share: Some(s.sat), tint: None, stops: Some(stops) });
            }
        }
        if has(CRow::Brightness) {
            rows.push(level("brightness"));
        }
        if full && has(CRow::Temperature) {
            let (lo, hi) = s.kelvin_range;
            let stops = vec![crate::home::onhome::paint::kelvin_rgb(lo), crate::home::onhome::paint::kelvin_rgb(hi)];
            rows.push(Row::Slider { id: "temperature".into(), title: "Colour temperature".into(), text: format!("{} K", s.kelvin.round() as i64), share: Some(((s.kelvin - lo) / (hi - lo).max(1.0)).clamp(0.0, 1.0)), tint: None, stops: Some(stops) });
        }
        if has(CRow::Preset) {
            let mut items: Vec<Swatch> = s.presets.iter().map(|p| Swatch::Colour(p.rgb())).collect();
            let chosen = s.presets.get(s.preset).filter(|p| match (p, s.mode) {
                (Preset::White(k), Mode::White) => (*k as f32 - s.kelvin).abs() < 150.0,
                (Preset::Colour(c), Mode::Colour) => c.iter().zip(s.rgb()).all(|(a, b)| a.abs_diff(b) < 24),
                _ => false,
            });
            let name = chosen.map_or("Custom", |p| preset_name(*p)).to_owned();
            if has(CRow::Hue) && !self.wheel {
                items.push(Swatch::Wheel);
            }
            rows.push(Row::Swatches { id: "colour".into(), title: "Colour".into(), items, chosen: chosen.map(|_| s.preset), name });
        }
        if full && has(CRow::Effect) && !s.effects.is_empty() {
            let (a, b) = effect_window(s);
            let words: Vec<String> = s.effects[a..b].to_vec();
            rows.push(Row::Segments { id: "effect".into(), title: "Effect".into(), labels: Label::words(&words), chosen: s.effect.filter(|e| (a..b).contains(e)).map(|e| e - a), on_move: false });
        }
        head.line = join(&[&item.area, &item.words]);
    }

    fn climate(s: &ThermostatSheet, item: &Item, head: &mut Head, rows: &mut Vec<Row>) {
        let under = join(&[&s.current.map_or(String::new(), |c| format!("Now {}", ThermostatSheet::degrees(c))), s.action_words(), &s.humidity.map_or(String::new(), |h| format!("{}% humidity", num_text(h)))]);
        head.line = join(&[&item.area, s.action_words()]);
        let sets: Vec<TRow> = s.rows.iter().copied().filter(|r| *r != TRow::Mode).collect();
        if s.may_set && !sets.is_empty() {
            let last = sets.len() - 1;
            for (i, r) in sets.iter().enumerate() {
                let v = s.value(*r);
                let (id, title) = match r {
                    TRow::Set => ("set", "Set to"),
                    TRow::Low => ("low", "Heat to"),
                    _ => ("high", "Cool to"),
                };
                rows.push(Row::Stepper { id: id.into(), title: title.into(), text: v.map_or("\u{2014}".into(), ThermostatSheet::degrees), under: if i == last { under.clone() } else { String::new() }, ends: (v.is_some_and(|v| v <= s.min), v.is_some_and(|v| v >= s.max)) });
            }
        } else {
            rows.push(Row::Reading { big: s.current.map_or("\u{2014}".into(), ThermostatSheet::degrees), small: under });
            if !s.why.is_empty() {
                rows.push(Row::Note(s.why.clone()));
            }
        }
        if s.may_mode && !s.modes.is_empty() {
            let words: Vec<String> = s.modes.iter().map(|m| ThermostatSheet::mode_word(m)).collect();
            rows.push(Row::Segments { id: "mode".into(), title: String::new(), labels: Label::words(&words), chosen: s.modes.iter().position(|m| *m == s.mode), on_move: false });
        }
    }

    fn history(&self, ctx: &Ctx, s: &SensorSheet, head: &mut Head, rows: &mut Vec<Row>) {
        let range = s.range_id();
        let class = ctx.tile.pointer("/ctl/class").and_then(Value::as_str).unwrap_or("").replace('_', " ");
        let class = {
            let mut c = class.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        };
        head.line = join(&[&ctx.item.area, &class]);
        let words = ctx.item.words.clone();
        let ranges = Row::Segments { id: "range".into(), title: String::new(), labels: RANGES.iter().map(|r| Label::Word(r.1.into())).collect(), chosen: Some(s.range), on_move: true };
        match (&s.load, &s.doc) {
            (Load::Asking, _) => rows.push(Row::Note("Loading\u{2026}".into())),
            (Load::Failed(w), _) => rows.push(Row::Note(w.clone())),
            (Load::Ready, None) => rows.push(Row::Note("No history for this range".into())),
            (Load::Ready, Some(Doc::Number { from, to, unit, class, points, stats, now })) => {
                let Some(st) = stats.as_ref().filter(|_| !points.is_empty()) else {
                    rows.push(Row::Reading { big: now.map_or(words, |v| with_unit(&num_text(v), unit)), small: String::new() });
                    rows.push(Row::Note("No readings in this range".into()));
                    rows.push(ranges);
                    return;
                };
                let at = self.cursor.map(|c| c.min(points.len() - 1));
                let (big, small) = match at {
                    Some(i) => (with_unit(&num_text(points[i].1), unit), when(points[i].0, range, ctx.twelve)),
                    None => (now.map_or(words, |v| with_unit(&num_text(v), unit)), "Now".into()),
                };
                rows.push(Row::Reading { big, small });
                rows.push(Row::Facts(vec![
                    (format!("Low \u{b7} {}", when(st.min_at, range, ctx.twelve)), with_unit(&num_text(st.min), unit)),
                    ("Average".into(), with_unit(&num_text(st.avg), unit)),
                    (format!("High \u{b7} {}", when(st.max_at, range, ctx.twelve)), with_unit(&num_text(st.max), unit)),
                ]));
                let percent = chart::is_percent(class, unit, st.min, st.max);
                let axis = chart::axis(st.min, st.max, percent, 5);
                let step = axis.ticks.windows(2).map(|w| w[1] - w[0]).next().unwrap_or(1.0);
                let y_labels = axis.ticks.iter().map(|t| chart::tick_text(*t, step)).collect();
                let x_labels = chart::time_ticks(range, *from, *to, ctx.twelve, 6).into_iter().map(|t| (t.at, t.label)).collect();
                rows.push(Row::Chart(Chart { from: *from, to: *to, points: points.clone(), axis, y_labels, x_labels, marks: vec![(st.min_at, st.min), (st.max_at, st.max)], cursor: at }));
                let d = points[points.len() - 1].1 - points[0].1;
                let sentence = if d.abs() < (st.max - st.min).max(1e-9) * 0.05 { format!("Steady over {}", span_words(range)) } else { format!("{} {} over {}", if d > 0.0 { "Up" } else { "Down" }, with_unit(&num_text(d.abs()), unit), span_words(range)) };
                rows.push(Row::Note(sentence));
            }
            (Load::Ready, Some(Doc::Binary { from, to, bands, changes, last_change, .. })) => {
                rows.push(Row::Reading { big: words, small: String::new() });
                rows.push(Row::Facts(vec![
                    ("Changes".into(), changes.to_string()),
                    ("Last changed".into(), last_change.map_or_else(|| "\u{2014}".into(), |t| when(t, range, ctx.twelve))),
                    ("Ago".into(), last_change.map_or_else(|| "\u{2014}".into(), |t| ago((to - t).max(0.0) as u64))),
                ]));
                let legend = (ctx.tile.pointer("/ctl/yes").and_then(Value::as_str).unwrap_or("On").to_owned(), ctx.tile.pointer("/ctl/no").and_then(Value::as_str).unwrap_or("Off").to_owned());
                let x_labels = chart::time_ticks(range, *from, *to, ctx.twelve, 6).into_iter().map(|t| (t.at, t.label)).collect();
                rows.push(Row::Timeline(Timeline { from: *from, to: *to, bands: bands.clone(), x_labels, legend }));
            }
            (Load::Ready, Some(Doc::Text { changes, last_change })) => {
                rows.push(Row::Reading { big: changes.first().map_or(words, |c| c.1.clone()), small: String::new() });
                let mut facts: Vec<(String, String)> = Vec::new();
                if let Some(t) = last_change {
                    facts.push(("Last changed".into(), when(*t, range, ctx.twelve)));
                }
                facts.extend(changes.iter().take(4).map(|(t, w)| (when(*t, range, ctx.twelve), w.clone())));
                rows.push(Row::Facts(facts));
            }
        }
        rows.push(ranges);
    }

    // ---- what a key or the pointer does

    /// The rows have changed under the cursor: it stays on its row, and the body scrolls to keep that row whole in view.
    pub fn fit(&mut self, ctx: &Ctx, now: u64) {
        let spec = self.spec(ctx, now);
        self.state.fit(&spec);
        self.state.reveal(&ctx.m, &spec);
    }

    /// A key. Back takes away what is in front of the pop-up (the question, the wheel) before it takes the pop-up away.
    pub fn key(&mut self, ctx: &Ctx, name: &str, now: u64) -> Next {
        let spec = self.spec(ctx, now);
        let next = if name == "back" && self.back() {
            Next::Nothing
        } else {
            match self.state.key(&spec, name) {
                Some(Ask::Close) => Next::Close,
                Some(ask) => self.apply(ctx, ask, now),
                None => Next::Nothing,
            }
        };
        if next == Next::Nothing {
            self.fit(ctx, now);
        }
        next
    }

    fn back(&mut self) -> bool {
        if let Body::Controls(s) = &mut self.body
            && s.back()
        {
            return true;
        }
        let was = std::mem::replace(&mut self.wheel, false);
        if was {
            self.state.focus = None;
        }
        was
    }

    pub fn press(&mut self, ctx: &Ctx, lay: &popup::Layout, x: f32, y: f32, now: u64) -> Next {
        let spec = self.spec(ctx, now);
        let next = match self.state.press(&spec, lay, x, y) {
            Some(Ask::Close) => Next::Close,
            Some(ask) => self.apply(ctx, ask, now),
            None => Next::Nothing,
        };
        self.fit(ctx, now);
        next
    }

    pub fn drag(&mut self, ctx: &Ctx, lay: &popup::Layout, x: f32, y: f32, now: u64) -> Next {
        let spec = self.spec(ctx, now);
        match self.state.drag(&spec, lay, x, y) {
            Some(ask) => self.apply(ctx, ask, now),
            None => Next::Nothing,
        }
    }

    pub fn release(&mut self, now: u64) -> bool {
        if let Body::Controls(s) = &mut self.body {
            s.release(now);
        }
        self.state.release()
    }

    pub fn hover(&mut self, ctx: &Ctx, lay: &popup::Layout, x: f32, y: f32, now: u64) -> bool {
        let spec = self.spec(ctx, now);
        self.state.hover(&spec, lay, x, y)
    }

    /// The geometry the pointer is hit against.
    pub fn layout(&self, ctx: &Ctx, now: u64) -> popup::Layout {
        popup::layout(&ctx.m, &self.spec(ctx, now), self.state.top)
    }

    fn apply(&mut self, ctx: &Ctx, ask: Ask, now: u64) -> Next {
        match ask {
            Ask::Close => Next::Close,
            Ask::Pick { id, index } if id == "foot" => self.foot(ctx, index),
            Ask::Pick { id, index } if id == "size" => ctx.foot.and_then(|f| f.sizes.get(index).copied()).map_or(Next::Nothing, Next::Size),
            Ask::Pick { id, .. } if id == "full" => match &self.body {
                Body::Camera(cam) => Next::Full(cam.clone()),
                _ => Next::Nothing,
            },
            Ask::Pick { id, index } if id == "room" => match ctx.room {
                Some(RoomCtx::Menu(foot)) => match room_acts(foot).get(index) {
                    Some(RoomAct::Move) => Next::RoomMove,
                    Some(RoomAct::Rename) => Next::RoomRename,
                    Some(RoomAct::Hide) => Next::RoomHide,
                    None => Next::Nothing,
                },
                _ => Next::Nothing,
            },
            Ask::Pick { id, index } if id == "rooms" => match ctx.room {
                Some(RoomCtx::Hidden(list)) => list.get(index).map_or(Next::Nothing, |h| Next::ShowRoom(h.room.clone())),
                _ => Next::Nothing,
            },
            Ask::Pick { id, index } if id == "hidden" => ctx.hidden.get(index).map_or(Next::Nothing, |h| Next::Show(h.id.clone())),
            ask => self.body_ask(ctx, ask, now),
        }
    }

    fn foot(&self, ctx: &Ctx, index: usize) -> Next {
        let Some(foot) = ctx.foot else { return Next::Nothing };
        match foot_acts(foot).get(index) {
            Some(Foot3::Pin) if foot.pinned => Next::Unpin,
            Some(Foot3::Pin) => Next::Pin,
            Some(Foot3::Move) => Next::Move,
            Some(Foot3::Hide) => Next::Hide,
            None => Next::Nothing,
        }
    }

    fn body_ask(&mut self, ctx: &Ctx, ask: Ask, now: u64) -> Next {
        let wheel = &mut self.wheel;
        let cursor = &mut self.cursor;
        match &mut self.body {
            Body::Controls(s) => match ask {
                Ask::Pick { id, index } => {
                    if id == "percentage" {
                        let Some(v) = speeds(&s.rows(ctx.tile, now)).and_then(|v| v.get(index).copied()) else { return Next::Nothing };
                        return done(s.choose("percentage", v, ctx.tile, now));
                    }
                    if id == "power" {
                        return Next::Send(Act { id: s.id.clone(), verb: ctx.item.power_verb(!ctx.item.on), value: Value::Null });
                    }
                    done(s.press(&id))
                }
                Ask::Step { id, dir } => {
                    s.step(&id, dir, ctx.tile, now);
                    Next::Nothing
                }
                Ask::Along { id, t } => {
                    s.drag(&id, t, ctx.tile, now);
                    Next::Nothing
                }
                Ask::Close => Next::Close,
            },
            Body::Light(s) => {
                let row_of = |id: &str| match id {
                    "hue" => Some(CRow::Hue),
                    "saturation" => Some(CRow::Saturation),
                    "brightness" => Some(CRow::Brightness),
                    "temperature" => Some(CRow::Temperature),
                    "colour" => Some(CRow::Preset),
                    "effect" => Some(CRow::Effect),
                    _ => None,
                };
                match ask {
                    Ask::Pick { id, .. } if id == "power" => Next::Send(Act { id: s.id.clone(), verb: ctx.item.power_verb(!ctx.item.on), value: Value::Null }),
                    Ask::Pick { id, index } if id == "colour" => {
                        if index >= s.presets.len() {
                            *wheel = true;
                        } else {
                            s.pick(CRow::Preset, index, now);
                        }
                        Next::Nothing
                    }
                    Ask::Pick { id, index } if id == "effect" => {
                        let (a, _) = effect_window(s);
                        s.pick(CRow::Effect, a + index, now);
                        Next::Nothing
                    }
                    Ask::Step { id, dir } => {
                        if let Some(row) = row_of(&id)
                            && let Some(i) = s.rows.iter().position(|r| *r == row)
                        {
                            s.at = i;
                            s.key(if dir < 0 { "left" } else { "right" }, now);
                        }
                        Next::Nothing
                    }
                    Ask::Along { id, t } => {
                        if let Some(row) = row_of(&id) {
                            s.set_row(row, t, now);
                        }
                        Next::Nothing
                    }
                    _ => Next::Nothing,
                }
            }
            Body::Climate(s) => {
                let row_of = |id: &str| match id {
                    "set" => Some(TRow::Set),
                    "low" => Some(TRow::Low),
                    "high" => Some(TRow::High),
                    _ => None,
                };
                match ask {
                    Ask::Step { id, dir } => {
                        if s.may_set
                            && let Some(row) = row_of(&id)
                            && let Some(v) = s.value(row)
                        {
                            s.set(row, v + f64::from(dir) * s.step, now);
                        }
                        Next::Nothing
                    }
                    Ask::Pick { id, index } if id == "mode" => match s.choose(index, now) {
                        super::thermostat::Done::Send(act) => Next::Send(act),
                        _ => Next::Nothing,
                    },
                    _ => Next::Nothing,
                }
            }
            Body::History(s) => match ask {
                Ask::Pick { id, index } if id == "range" => {
                    *cursor = None;
                    match s.pick(index) {
                        super::sensor::Done::Ask(_) => Next::Range,
                        _ => Next::Nothing,
                    }
                }
                Ask::Step { id, dir } if id == "chart" => {
                    if let Some(Doc::Number { points, .. }) = &s.doc {
                        let n = points.len();
                        let stride = (n / 40).max(1) as i64;
                        let at = cursor.unwrap_or(n.saturating_sub(1)) as i64;
                        *cursor = Some((at + i64::from(dir) * stride).clamp(0, n as i64 - 1) as usize);
                    }
                    Next::Nothing
                }
                Ask::Along { id, t } if id == "chart" => {
                    if let Some(Doc::Number { points, .. }) = &s.doc
                        && !points.is_empty()
                    {
                        *cursor = Some((t.clamp(0.0, 1.0) * (points.len() - 1) as f32).round() as usize);
                    }
                    Next::Nothing
                }
                _ => Next::Nothing,
            },
            Body::Camera(_) | Body::Hidden | Body::RoomMenu | Body::RoomsHidden => Next::Nothing,
        }
    }

    // ---- time

    /// The controls that have rested long enough to be sent.
    pub fn tick(&mut self, now: u64) -> Vec<Act> {
        if self.notice.as_ref().is_some_and(|(_, until)| now >= *until) {
            self.notice = None;
        }
        match &mut self.body {
            Body::Controls(s) => {
                s.tick(now);
                s.due(now).into_iter().collect()
            }
            Body::Light(s) => s.tick(now),
            Body::Climate(s) => s.due(now).into_iter().collect(),
            _ => Vec::new(),
        }
    }

    /// When it next has something to do.
    pub fn due_at(&self) -> Option<u64> {
        let body = match &self.body {
            Body::Controls(s) => s.waiting(),
            Body::Light(s) => s.due_at(),
            Body::Climate(s) => s.due_at(),
            _ => None,
        };
        [body, self.notice.as_ref().map(|(_, until)| *until)].into_iter().flatten().min()
    }
}

fn done(d: Done) -> Next {
    match d {
        Done::Nothing => Next::Nothing,
        Done::Close => Next::Close,
        Done::Send(act) => Next::Send(act),
        Done::Unlock(id) => Next::Unlock(id),
    }
}

#[cfg(test)]
mod tests {
    use super::super::items::of_tile;
    use super::*;
    use crate::home::onhome::owner_tile;
    use serde_json::json;

    fn item_of(tile: &Value) -> Item {
        of_tile(tile).expect("an item")
    }

    fn foot(pinned: bool) -> Foot {
        Foot { index: 0, pinned, sizes: vec![Size::Small, Size::Wide], size: Size::Small }
    }

    fn ctx<'a>(item: &'a Item, tile: &'a Value, foot: Option<&'a Foot>) -> Ctx<'a> {
        Ctx { item, tile, foot, hidden: &[], room: None, twelve: true, m: Metrics::nominal(1.0) }
    }

    fn lock() -> Value {
        json!({"id": "lock.front", "name": "Front door", "area": "Hall", "group": "locks", "words": "Locked", "can": [], "available": true, "verbs": ["lock"], "sensitive": ["unlock"], "icon": "lock", "tone": "off", "ctl": {"state": "locked"}})
    }

    fn ids(spec: &Spec) -> Vec<String> {
        spec.rows.iter().filter_map(|r| r.id().map(str::to_owned)).collect()
    }

    #[test]
    fn the_footer_has_move_only_for_a_pinned_card_and_size_only_when_there_is_a_choice() {
        let tile = lock();
        let item = item_of(&tile);
        for (pinned, want) in [(false, vec![("Pin", false), ("Hide", false)]), (true, vec![("Pinned", true), ("Move", false), ("Hide", false)])] {
            let f = foot(pinned);
            let p = open(&ctx(&item, &tile, Some(&f)), false);
            let spec = p.spec(&ctx(&item, &tile, Some(&f)), 0);
            let Some(Row::Bar { buttons, choice, .. }) = spec.rows.last() else { panic!("no footer") };
            assert_eq!(buttons.iter().map(|b| (b.label.as_str(), b.on)).collect::<Vec<_>>(), want);
            assert_eq!(choice.as_ref().map(|c| c.labels.len()), Some(2));
        }
        let mut one = foot(false);
        one.sizes = vec![Size::Small];
        let p = open(&ctx(&item, &tile, Some(&one)), false);
        let Some(Row::Bar { choice, .. }) = p.spec(&ctx(&item, &tile, Some(&one)), 0).rows.pop() else { panic!() };
        assert!(choice.is_none());
    }

    #[test]
    fn the_footer_asks_pin_move_hide_and_a_size_by_what_the_card_offers() {
        let tile = lock();
        let item = item_of(&tile);
        let f = foot(true);
        let c = ctx(&item, &tile, Some(&f));
        let mut p = open(&c, false);
        let lay = p.layout(&c, 0);
        assert!(lay.pane.w > 0.0);
        let mut got = Vec::new();
        for ask in [Ask::Pick { id: "foot".into(), index: 0 }, Ask::Pick { id: "foot".into(), index: 1 }, Ask::Pick { id: "foot".into(), index: 2 }, Ask::Pick { id: "size".into(), index: 1 }, Ask::Pick { id: "size".into(), index: 2 }] {
            got.push(p.apply(&c, ask, 0));
        }
        assert_eq!(got, [Next::Unpin, Next::Move, Next::Hide, Next::Size(Size::Wide), Next::Nothing]);
        let f = foot(false);
        let c = ctx(&item, &tile, Some(&f));
        assert_eq!(p.apply(&c, Ask::Pick { id: "foot".into(), index: 0 }, 0), Next::Pin);
        assert_eq!(p.apply(&c, Ask::Pick { id: "foot".into(), index: 1 }, 0), Next::Hide, "no Move on a card that is not pinned");
    }

    #[test]
    fn the_unlock_question_replaces_the_rows_and_only_its_second_answer_unlocks() {
        let tile = lock();
        let item = item_of(&tile);
        let f = foot(false);
        let c = ctx(&item, &tile, Some(&f));
        let mut p = open(&c, false);
        assert_eq!(ids(&p.spec(&c, 0)), ["unlock", "foot"]);
        assert_eq!(p.apply(&c, Ask::Pick { id: "unlock".into(), index: 0 }, 0), Next::Nothing);
        let spec = p.spec(&c, 0);
        assert_eq!(ids(&spec), ["cancel", "unlock_yes"], "no footer while the question is up");
        assert_eq!(spec.head.line, "Unlock Front door?");
        assert_eq!(p.key(&c, "back", 0), Next::Nothing, "Back takes the question away");
        assert_eq!(p.key(&c, "back", 0), Next::Close);
        let mut p = open(&c, true);
        assert_eq!(p.apply(&c, Ask::Pick { id: "unlock_yes".into(), index: 0 }, 0), Next::Unlock("lock.front".into()));
    }

    #[test]
    fn a_fan_with_three_speeds_picks_one_at_once() {
        let mut tile = owner_tile("fan.living_room_vent_fan");
        tile["ctl"]["step"] = json!(33.4);
        let item = item_of(&tile);
        let c = ctx(&item, &tile, None);
        let mut p = open(&c, false);
        let spec = p.spec(&c, 0);
        let Some(Row::Segments { labels, .. }) = spec.rows.iter().find(|r| r.id() == Some("percentage")) else { panic!("no speeds") };
        assert_eq!(labels.len(), 3);
        let Next::Send(act) = p.apply(&c, Ask::Pick { id: "percentage".into(), index: 2 }, 0) else { panic!("not sent") };
        assert_eq!((act.verb, act.value), ("percentage", json!(100.0)));
    }

    #[test]
    fn a_light_has_brightness_and_swatches_and_the_wheel_opens_from_the_last_swatch_and_closes_on_back() {
        let tile = owner_tile("light.living_room_floor_lamp");
        let item = item_of(&tile);
        let c = ctx(&item, &tile, None);
        let mut p = open(&c, false);
        let simple = ids(&p.spec(&c, 0));
        assert!(simple.contains(&"brightness".to_owned()) && simple.contains(&"colour".to_owned()) && !simple.contains(&"hue".to_owned()), "{simple:?}");
        let Body::Light(s) = &p.body else { panic!("not a light") };
        let wheel = s.presets.len();
        p.apply(&c, Ask::Pick { id: "colour".into(), index: wheel }, 0);
        assert!(ids(&p.spec(&c, 0)).contains(&"hue".to_owned()));
        assert_eq!(p.key(&c, "back", 0), Next::Nothing);
        assert!(!ids(&p.spec(&c, 0)).contains(&"hue".to_owned()));
        assert_eq!(p.key(&c, "back", 0), Next::Close);
    }

    #[test]
    fn a_drag_on_the_brightness_is_sent_as_the_light_paces_it() {
        let tile = owner_tile("light.living_room_floor_lamp");
        let item = item_of(&tile);
        let c = ctx(&item, &tile, None);
        let mut p = open(&c, false);
        p.apply(&c, Ask::Along { id: "brightness".into(), t: 0.4 }, 1000);
        assert_eq!(p.tick(1000).iter().map(|a| (a.verb, a.value.clone())).collect::<Vec<_>>(), [("brightness", json!(40))]);
        p.apply(&c, Ask::Along { id: "brightness".into(), t: 0.9 }, 1050);
        assert!(p.tick(1100).is_empty(), "a quarter of a second between two calls");
        assert_eq!(p.tick(1300).len(), 1);
    }

    #[test]
    fn a_sensor_with_a_history_shows_its_reading_at_the_cursor_and_asks_again_for_another_range() {
        let tile = json!({"id": "sensor.hall_temperature", "name": "Hall temperature", "area": "Hall", "group": "sensors", "words": "24.7\u{b0}C", "can": [], "available": true, "verbs": [], "icon": "thermometer", "tone": "off", "ctl": {"kind": "number", "class": "temperature", "unit": "\u{b0}C", "number": true}});
        let item = item_of(&tile);
        let c = ctx(&item, &tile, None);
        let mut p = open(&c, false);
        assert_eq!(ids(&p.spec(&c, 0)), ["range"], "loading: only the ranges");
        let to = 1_790_000_000_000.0;
        let points: Vec<Value> = (0..48).map(|i| json!([to - 3_600_000.0 * (48 - i) as f64 / 2.0, 20.0 + f64::from(i) * 0.1])).collect();
        let doc = json!({"history": {"id": tile["id"], "range": "24h", "kind": "number", "from": to - 86_400_000.0, "to": to, "unit": "\u{b0}C", "class": "temperature", "points": points, "stats": {"min": 20.0, "max": 24.7, "avg": 22.0, "min_at": to - 86_000_000.0, "max_at": to, "now": 24.7, "now_at": to}}});
        assert!(p.arrived(200, &doc));
        assert_eq!(ids(&p.spec(&c, 0)), ["chart", "range"]);
        let reading = |p: &Popup| match &p.spec(&c, 0).rows[0] {
            Row::Reading { big, small } => (big.clone(), small.clone()),
            r => panic!("{r:?}"),
        };
        assert_eq!(reading(&p).1, "Now");
        p.apply(&c, Ask::Step { id: "chart".into(), dir: -1 }, 0);
        assert_ne!(reading(&p).1, "Now", "the reading follows the cursor");
        assert_eq!(p.apply(&c, Ask::Pick { id: "range".into(), index: 3 }, 0), Next::Range);
        assert!(p.history_path().unwrap().ends_with("range=7d"));
        assert_eq!(p.cursor, None);
    }

    #[test]
    fn the_hidden_list_shows_the_cards_and_ok_on_one_shows_it_again() {
        let tile = Value::Null;
        let mut item = item_of(&lock());
        item.kind = Kind::Hidden;
        let hidden = [Hidden { id: "light.a".into(), name: "Lamp".into(), room: "Hall".into() }, Hidden { id: "light.b".into(), name: "Desk".into(), room: "Study".into() }];
        let c = Ctx { item: &item, tile: &tile, foot: None, hidden: &hidden, room: None, twelve: true, m: Metrics::nominal(1.0) };
        let mut p = open(&c, false);
        let spec = p.spec(&c, 0);
        assert_eq!((spec.head.name.as_str(), ids(&spec)), ("Hidden", vec!["hidden".to_owned()]));
        assert_eq!(p.apply(&c, Ask::Pick { id: "hidden".into(), index: 1 }, 0), Next::Show("light.b".into()));
    }

    #[test]
    fn a_refusal_is_said_in_the_header_for_a_few_seconds() {
        let tile = lock();
        let item = item_of(&tile);
        let c = ctx(&item, &tile, None);
        let mut p = open(&c, false);
        p.say("Home Assistant did not do that", 100);
        assert_eq!(p.spec(&c, 200).notice.as_deref(), Some("Home Assistant did not do that"));
        assert_eq!(p.spec(&c, 100 + NOTICE_MS).notice, None);
        assert_eq!(p.due_at(), Some(100 + NOTICE_MS));
    }

    fn room_ctx<'a>(item: &'a Item, tile: &'a Value, room: &'a RoomCtx) -> Ctx<'a> {
        Ctx { item, tile, foot: None, hidden: &[], room: Some(room), twelve: true, m: Metrics::nominal(1.0) }
    }

    fn room_foot_of(room: &str, cards: usize, can_move: bool, can_hide: bool) -> RoomFoot {
        RoomFoot { room: room.into(), name: room.into(), cards, can_move, can_rename: can_move, can_hide }
    }

    fn glyphs(spec: &Spec) -> Vec<(String, String)> {
        spec.rows.iter().filter_map(|r| if let Row::Bar { buttons, .. } = r { Some(buttons.iter().map(|b| (b.glyph.to_string(), b.label.clone())).collect::<Vec<_>>()) } else { None }).flatten().collect()
    }

    #[test]
    fn a_rooms_pop_up_says_its_name_and_cards_and_has_move_rename_and_hide_as_bare_icons() {
        let tile = Value::Null;
        let item = item_of(&lock());
        let room = RoomCtx::Menu(room_foot_of("Kitchen", 4, true, true));
        let c = room_ctx(&item, &tile, &room);
        let mut p = open(&c, false);
        let spec = p.spec(&c, 0);
        assert_eq!((spec.head.name.as_str(), spec.head.line.as_str()), ("Kitchen", "4 cards"));
        assert_eq!(glyphs(&spec), [("move", ""), ("pencil", ""), ("eye-off", "")].map(|(g, l)| (g.to_owned(), l.to_owned())), "icons only: no sub-labels");
        assert_eq!(p.apply(&c, Ask::Pick { id: "room".into(), index: 0 }, 0), Next::RoomMove);
        assert_eq!(p.apply(&c, Ask::Pick { id: "room".into(), index: 1 }, 0), Next::RoomRename);
        assert_eq!(p.apply(&c, Ask::Pick { id: "room".into(), index: 2 }, 0), Next::RoomHide);
    }

    #[test]
    fn all_offers_hide_only_and_the_last_button_has_no_hide() {
        let tile = Value::Null;
        let item = item_of(&lock());
        let all = RoomCtx::Menu(room_foot_of("All", 1, false, true));
        let c = room_ctx(&item, &tile, &all);
        let mut p = open(&c, false);
        assert_eq!(glyphs(&p.spec(&c, 0)).iter().map(|g| g.0.as_str()).collect::<Vec<_>>(), ["eye-off"]);
        assert_eq!(p.apply(&c, Ask::Pick { id: "room".into(), index: 0 }, 0), Next::RoomHide);
        let last = RoomCtx::Menu(room_foot_of("Kitchen", 1, false, false));
        let c = room_ctx(&item, &tile, &last);
        let mut p = open(&c, false);
        let spec = p.spec(&c, 0);
        assert!(glyphs(&spec).is_empty() && spec.head.line == "1 card");
        assert_eq!(p.apply(&c, Ask::Pick { id: "room".into(), index: 0 }, 0), Next::Nothing);
    }

    #[test]
    fn the_hidden_rooms_list_names_them_and_ok_on_one_brings_it_back() {
        let tile = Value::Null;
        let item = item_of(&lock());
        let list = RoomCtx::Hidden(vec![HiddenRoom { room: "All".into(), name: "All".into() }, HiddenRoom { room: "Hall".into(), name: "Lobby".into() }]);
        let c = room_ctx(&item, &tile, &list);
        let mut p = open(&c, false);
        let spec = p.spec(&c, 0);
        assert_eq!((spec.head.name.as_str(), spec.head.line.as_str()), ("Hidden rooms", "2 rooms"));
        assert_eq!(ids(&spec), ["rooms".to_owned()]);
        assert_eq!(p.apply(&c, Ask::Pick { id: "rooms".into(), index: 1 }, 0), Next::ShowRoom("Hall".into()));
    }
}
