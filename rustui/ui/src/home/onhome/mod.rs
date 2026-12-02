//! On Home: Home Assistant's shared things as items on a card, and the sheets that open over Home for one of them.
//!
//! The helper's `onhome` topic says everything in words (a name, a line of status, a glyph, a tone, what OK does, the numbers a sheet moves;
//! `helper/app/src/onhome/tile.rs`): this module draws it and turns keys into the helper's `POST /v1/onhome/act` bodies. It knows nothing of
//! Home Assistant, its attributes or its services, and holds no address or token: the TV is one more LumaShow device to Home Assistant's
//! integration, which pushes what the owner shared and decides what the TV may do.
//!
//! **The card** ([`card`], with [`layout`], [`items`], [`parts`], [`smart`]). Items are raised glass mini cards in a grid the card's room
//! makes: small, wide and large, the owner's choice per item. OK on the card enters it, the D-pad moves between items, OK does the item's one
//! thing (a lamp or a switch is switched at once, shown before Home Assistant says so; a camera opens the viewer; a sensor opens its
//! history), a held OK opens a lamp's colour sheet, Back leaves. With no item
//! the card says why in one plate and OK opens Settings at the page.
//!
//! **The pop-up** ([`popup`], on the scaffold of [`crate::home::popup`]): a hold of OK on an item, or OK on one that has more to it than one
//! thing (a sensor's history, a thermostat), opens it over Home: the controls of that kind of item, and under them the card's own footer
//! (pin, move, hide and the card's size). The bodies are pure: [`Sheet`] (a switch, a fan, a cover, a lock, a scene), [`colour::ColourSheet`],
//! [`thermostat::ThermostatSheet`] and [`sensor::SensorSheet`]. A slider is sent once the key rests (a held key is one call, not forty) and at
//! most every quarter second while it is dragged, and what the person set is shown until Home Assistant's own answer is. A refusal comes back
//! in words and is said for a few seconds.

pub mod arrange;
pub mod card;
pub mod chart;
pub mod colour;
pub mod items;
pub mod layout;
pub mod sensor;
pub mod paint;
pub mod parts;
pub mod popup;
pub mod smart;
pub mod thermostat;

/// The tile of one of the owner's own lamps or thermostats as the helper makes it of the attributes Home Assistant reported
/// (`helper/app/tests/fixtures/owner_tiles.json`, which the helper's own test writes): what the sheets are tested with is what the helper says.
#[cfg(test)]
pub fn owner_tile(id: &str) -> Value {
    const TILES: &str = include_str!("../../../../../helper/app/tests/fixtures/owner_tiles.json");
    serde_json::from_str::<Vec<Value>>(TILES).expect("the helper's file").into_iter().find(|t| t["id"] == id).unwrap_or_else(|| panic!("{id} is not in the file"))
}

use serde_json::{Value, json};
use std::collections::HashMap;

pub const TOPIC: &str = "onhome";

/// The tiles of the topic, as they are listed.
pub fn tiles(topic: &Value) -> Vec<Value> {
    topic.get("tiles").and_then(Value::as_array).cloned().unwrap_or_default()
}

/// How many tiles the topic lists (without copying them).
pub fn tile_count(topic: &Value) -> usize {
    topic.get("tiles").and_then(Value::as_array).map_or(0, Vec::len)
}

/// The title of a kind of tile, as the helper's `group` names it.
pub fn group_title(group: &str) -> &'static str {
    match group {
        "lights" => "Lights",
        "switches" => "Switches & fans",
        "scenes" => "Scenes & scripts",
        "climate" => "Climate",
        "covers" => "Covers",
        "sensors" => "Sensors",
        "locks" => "Locks",
        "media" => "Media players",
        _ => "Other",
    }
}

/// One word for where the link stands, for the card's heading when the person is not doing anything with a tile.
pub fn heading_words(topic: &Value) -> String {
    match topic.get("state").and_then(Value::as_str) {
        Some("connected") => topic.get("words").and_then(Value::as_str).unwrap_or("").to_owned(),
        Some("waiting") => "Waiting for Home Assistant".into(),
        _ => String::new(),
    }
}

/// What the card says with no tile: a title, a line under it and the tone of its glyph (the helper's own words).
pub fn note_of(topic: &Value) -> (String, String, &'static str) {
    let text = |k: &str| topic.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
    match topic.get("state").and_then(Value::as_str) {
        None => ("Starting".into(), "Waiting for the helper".into(), "info"),
        Some("off") => ("Not switched on".into(), "Settings, Home & look, Home Assistant, On Home".into(), "info"),
        Some("unpaired") => ("Not paired".into(), "Pair the TV with Home Assistant first".into(), "info"),
        Some("problem") => ("Can't listen".into(), text("detail"), "warning"),
        Some("waiting") => ("Waiting for Home Assistant".into(), "The LumaShow integration has not connected".into(), "warning"),
        Some("empty") if topic.get("shared").and_then(Value::as_u64).unwrap_or(0) == 0 => ("Nothing shared yet".into(), "Share some with the TV in Home Assistant".into(), "info"),
        Some("empty") => ("Nothing on Home".into(), "Choose what to show in Settings".into(), "info"),
        Some(_) => (text("words"), text("detail"), "info"),
    }
}

// ---- the sheet

/// What a row does.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// A line of words, never focused.
    Info,
    Toggle,
    Slider { min: f64, max: f64, step: f64, unit: String },
    Action,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: &'static str,
    pub label: String,
    pub kind: Kind,
    /// The value as the row says it.
    pub value: String,
    /// The number a slider is at, `None` when it has none yet.
    pub num: Option<f64>,
    /// An answer that cannot be taken back (unlocking): drawn in the danger colour.
    pub danger: bool,
}

/// A control to send: the helper's `POST /v1/onhome/act` body.
#[derive(Clone, Debug, PartialEq)]
pub struct Act {
    pub id: String,
    pub verb: &'static str,
    pub value: Value,
}

fn has(verbs: &[&str], v: &str) -> bool {
    verbs.contains(&v)
}

fn num_text(v: f64) -> String {
    let r = (v * 10.0).round() / 10.0;
    if (r - r.round()).abs() < 1e-9 { format!("{}", r.round() as i64) } else { format!("{r:.1}") }
}

fn mode_word(mode: &str) -> String {
    match mode {
        "heat_cool" => "Heat/Cool".into(),
        "fan_only" => "Fan".into(),
        other => {
            let t = other.replace('_', " ");
            let mut c = t.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        }
    }
}

/// The rows of a tile's sheet, from the tile the helper made.
pub fn rows_of(tile: &Value) -> Vec<Row> {
    let id = tile.get("id").and_then(Value::as_str).unwrap_or("");
    let group = tile.get("group").and_then(Value::as_str).unwrap_or("");
    let ctl = tile.get("ctl").cloned().unwrap_or(Value::Null);
    let verbs: Vec<&str> = tile.get("verbs").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    let can: Vec<&str> = tile.get("can").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    let available = tile.get("available").and_then(Value::as_bool) != Some(false);
    let f = |k: &str| ctl.get(k).and_then(Value::as_f64);
    let on = ctl.get("on").and_then(Value::as_bool).unwrap_or(false);
    let mut rows: Vec<Row> = Vec::new();
    let row = |id: &'static str, label: &str, kind: Kind, value: String, num: Option<f64>| Row { id, label: label.to_owned(), kind, value, num, danger: false };
    let domain = id.split('.').next().unwrap_or("");
    let toggle = can.contains(&"toggle");
    if available {
        match group {
            "lights" => {
                if toggle {
                    rows.push(row("power", "Power", Kind::Toggle, if on { "On" } else { "Off" }.into(), None));
                }
                if has(&verbs, "turn_on") && ctl.get("dimmable").and_then(Value::as_bool) == Some(true) {
                    let b = f("brightness");
                    rows.push(row("brightness", "Brightness", Kind::Slider { min: 0.0, max: 100.0, step: 10.0, unit: "%".into() }, b.map_or("\u{2014}".into(), |b| format!("{}%", num_text(b))), b));
                }
                if has(&verbs, "turn_on")
                    && let Some(k) = ctl.get("kelvin").filter(|k| !k.is_null())
                {
                    let (lo, hi, now) = (k["min"].as_f64().unwrap_or(2000.0), k["max"].as_f64().unwrap_or(6500.0), k["now"].as_f64());
                    rows.push(row("kelvin", "Colour temperature", Kind::Slider { min: lo, max: hi, step: 250.0, unit: " K".into() }, now.map_or("\u{2014}".into(), |k| format!("{} K", num_text(k))), now));
                }
            }
            "switches" => {
                if toggle {
                    rows.push(row("power", "Power", Kind::Toggle, if on { "On" } else { "Off" }.into(), None));
                }
                if domain == "fan" && has(&verbs, "set_percentage") {
                    let p = f("percentage");
                    let step = f("step").filter(|s| *s >= 1.0).unwrap_or(10.0);
                    rows.push(row("percentage", "Speed", Kind::Slider { min: 0.0, max: 100.0, step, unit: "%".into() }, p.map_or("\u{2014}".into(), |p| format!("{}%", num_text(p))), p));
                }
            }
            "scenes" => {
                if can.contains(&"run") {
                    rows.push(row("run", if domain == "scene" { "Activate" } else { "Run" }, Kind::Action, String::new(), None));
                }
            }
            "covers" => {
                if has(&verbs, "open_cover") {
                    rows.push(row("open", "Open", Kind::Action, String::new(), None));
                }
                if has(&verbs, "close_cover") {
                    rows.push(row("close", "Close", Kind::Action, String::new(), None));
                }
                if has(&verbs, "stop_cover") {
                    rows.push(row("stop", "Stop", Kind::Action, String::new(), None));
                }
                if has(&verbs, "set_cover_position")
                    && let Some(p) = f("position")
                {
                    rows.push(row("position", "Position", Kind::Slider { min: 0.0, max: 100.0, step: 10.0, unit: "%".into() }, format!("{}%", num_text(p)), Some(p)));
                }
            }
            "locks" => {
                let state = ctl.get("state").and_then(Value::as_str).unwrap_or("");
                let sensitive: Vec<&str> = tile.get("sensitive").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
                if has(&verbs, "lock") && state != "locked" && state != "locking" {
                    rows.push(row("lock", "Lock", Kind::Action, String::new(), None));
                }
                // Unlocking asks first, and is the person's alone: a row only for a lock Home Assistant offers it for
                if state == "locked" && sensitive.contains(&"unlock") {
                    let mut r = row("unlock", "Unlock", Kind::Action, String::new(), None);
                    r.danger = true;
                    rows.push(r);
                } else if state == "locked" && has(&verbs, "lock") {
                    rows.push(row("unlockinfo", "Unlock", Kind::Info, "Not offered by Home Assistant".into(), None));
                }
            }
            "media" => {
                for (k, label) in [("artist", "Artist"), ("app", "App"), ("source", "Source")] {
                    if let Some(v) = ctl.get(k).and_then(Value::as_str).filter(|v| !v.is_empty()) {
                        rows.push(row("info", label, Kind::Info, v.to_owned(), None));
                    }
                }
            }
            _ => {}
        }
    }
    if let Some(area) = tile.get("area").and_then(Value::as_str).filter(|a| !a.is_empty()) {
        rows.push(row("room", "Room", Kind::Info, area.to_owned(), None));
    }
    rows
}

/// What a Left or Right on a slider comes to: one step on the row's grid, inside its range.
pub fn stepped(row: &Row, dir: i32) -> Option<f64> {
    let Kind::Slider { min, max, step, .. } = &row.kind else { return None };
    let now = row.num.unwrap_or(*min);
    // from nothing (a light that is off), the first press lands on the step above the lowest
    let v = ((now + f64::from(dir) * step) / step).round() * step;
    Some(((v.clamp(*min, *max)) * 100.0).round() / 100.0)
}

fn value_text(row: &Row, v: f64) -> String {
    match &row.kind {
        Kind::Slider { unit, .. } => format!("{}{unit}", num_text(v)),
        _ => num_text(v),
    }
}

/// How long a slider rests before it is sent, and how long what the person set is shown in place of what Home Assistant says.
const REST_MS: u64 = 300;
const HOLD_SHOWN_MS: u64 = 2500;
const NOTICE_MS: u64 = 4000;
/// A slider that is dragged is sent this often at the most, and its last value on release.
const DRAG_EVERY_MS: u64 = 250;

/// The sheet of one tile.
#[derive(Clone, Debug)]
pub struct Sheet {
    pub id: String,
    pending: Option<(Act, u64)>,
    /// When the last slider call was made: a drag is sent at most every [`DRAG_EVERY_MS`].
    last_sent: Option<u64>,
    /// What the person set, by row id: the text, the number, until when.
    shown: HashMap<&'static str, (String, f64, u64)>,
    pub notice: Option<(String, u64)>,
    /// The question "Unlock <name>?" is up: its two answers are the rows, Cancel in front.
    pub asking: bool,
}

/// What a key did.
#[derive(Clone, Debug, PartialEq)]
pub enum Done {
    Nothing,
    Close,
    /// Send this now.
    Send(Act),
    /// The person pressed Unlock in the question, with the remote: unlock this lock. Only [`Sheet::press`] makes this, from that answer, and the model sends it to the route only the shell may call; it is never an [`Act`].
    Unlock(String),
}

impl Sheet {
    pub fn new(id: &str) -> Self {
        Self { id: id.to_owned(), pending: None, last_sent: None, shown: HashMap::new(), notice: None, asking: false }
    }

    /// A sheet that opens on the question "Unlock <name>?" (OK on a locked lock's tile).
    pub fn asking(id: &str) -> Self {
        Self { asking: true, ..Self::new(id) }
    }

    /// The question, while it is up.
    pub fn ask(&self, tile: &Value) -> Option<String> {
        self.asking.then(|| format!("Unlock {}?", tile.get("name").and_then(Value::as_str).unwrap_or("this lock")))
    }

    /// The rows with what the person set put over what the tile says, while it is shown.
    pub fn rows(&self, tile: &Value, now: u64) -> Vec<Row> {
        if self.asking {
            // the safe answer first and in front
            let mut yes = Row { id: "unlock_yes", label: "Unlock".into(), kind: Kind::Action, value: String::new(), num: None, danger: true };
            yes.danger = true;
            return vec![Row { id: "cancel", label: "Cancel".into(), kind: Kind::Action, value: String::new(), num: None, danger: false }, yes];
        }
        let mut rows = rows_of(tile);
        for r in &mut rows {
            if let Some((text, num, until)) = self.shown.get(r.id)
                && now < *until
            {
                r.value = text.clone();
                if matches!(r.kind, Kind::Slider { .. }) {
                    r.num = Some(*num);
                }
            }
        }
        rows
    }

    /// OK on a switch or an action. Unlocking asks first (the question has Cancel and Unlock), and only the question's second answer unlocks.
    pub fn press(&mut self, id: &str) -> Done {
        let send = |me: &Self, verb: &'static str| Done::Send(Act { id: me.id.clone(), verb, value: Value::Null });
        match id {
            "power" => send(self, "toggle"),
            "cancel" => {
                self.asking = false;
                Done::Nothing
            }
            "unlock" => {
                self.asking = true;
                Done::Nothing
            }
            "unlock_yes" => {
                self.asking = false;
                Done::Unlock(self.id.clone())
            }
            "lock" => send(self, "lock"),
            "open" => send(self, "open"),
            "close" => send(self, "close"),
            "stop" => send(self, "stop"),
            "run" => send(self, "run"),
            _ => Done::Nothing,
        }
    }

    /// Back takes the question away before it takes the sheet away: whether it did.
    pub fn back(&mut self) -> bool {
        std::mem::replace(&mut self.asking, false)
    }

    fn slider<'a>(rows: &'a [Row], id: &str) -> Option<&'a Row> {
        rows.iter().find(|r| r.id == id && matches!(r.kind, Kind::Slider { .. }))
    }

    /// A value of a slider, shown at once in place of the tile's until Home Assistant answers, and sent when it has rested (`drag`: when its
    /// pace allows, which is the latest value then).
    fn set(&mut self, row: &Row, v: f64, drag: bool, now: u64) {
        let (verb, value) = match row.id {
            "brightness" | "kelvin" | "percentage" | "position" => (row.id, json!(v)),
            _ => return,
        };
        self.shown.insert(row.id, (value_text(row, v), v, now + HOLD_SHOWN_MS));
        let act = Act { id: self.id.clone(), verb, value };
        let at = if drag { self.pending.as_ref().map_or_else(|| self.last_sent.map_or(now, |l| (l + DRAG_EVERY_MS).max(now)), |p| p.1) } else { now + REST_MS };
        self.pending = Some((act, at));
    }

    /// Left or Right on a slider: one step on the row's grid.
    pub fn step(&mut self, id: &str, dir: i32, tile: &Value, now: u64) {
        let rows = self.rows(tile, now);
        if let Some(row) = Self::slider(&rows, id)
            && let Some(v) = stepped(row, dir)
        {
            self.set(row, v, false, now);
        }
    }

    /// The pointer is on a slider's track at the share `t` (0 to 1) of the way along it.
    pub fn drag(&mut self, id: &str, t: f32, tile: &Value, now: u64) {
        let rows = self.rows(tile, now);
        let Some(row) = Self::slider(&rows, id) else { return };
        let Kind::Slider { min, max, step, .. } = &row.kind else { return };
        let v = (min + f64::from(t.clamp(0.0, 1.0)) * (max - min)) / step;
        self.set(row, ((v.round() * step).clamp(*min, *max) * 100.0).round() / 100.0, true, now);
    }

    /// A value picked from a few (a fan's speeds): sent at once.
    pub fn choose(&mut self, id: &str, v: f64, tile: &Value, now: u64) -> Done {
        let rows = self.rows(tile, now);
        let Some(row) = Self::slider(&rows, id) else { return Done::Nothing };
        self.set(row, v, false, now);
        self.pending.take().map_or(Done::Nothing, |(act, _)| {
            self.last_sent = Some(now);
            Done::Send(act)
        })
    }

    /// The pointer let go: what a drag has set is sent now.
    pub fn release(&mut self, now: u64) {
        if let Some(p) = &mut self.pending {
            p.1 = now;
        }
    }

    /// A slider that has rested long enough: the control to send.
    pub fn due(&mut self, now: u64) -> Option<Act> {
        match &self.pending {
            Some((_, at)) if now >= *at => {
                self.last_sent = Some(now);
                self.pending.take().map(|(a, _)| a)
            }
            _ => None,
        }
    }

    pub fn waiting(&self) -> Option<u64> {
        self.pending.as_ref().map(|(_, at)| *at)
    }

    pub fn say(&mut self, words: &str, now: u64) {
        self.notice = Some((words.to_owned(), now + NOTICE_MS));
    }

    pub fn tick(&mut self, now: u64) -> bool {
        let mut changed = false;
        if self.notice.as_ref().is_some_and(|(_, until)| now >= *until) {
            self.notice = None;
            changed = true;
        }
        let before = self.shown.len();
        self.shown.retain(|_, (_, _, until)| now < *until);
        changed || self.shown.len() != before
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn light(on: bool, brightness: Option<i64>) -> Value {
        json!({"id": "light.lamp", "name": "Lamp", "area": "Kitchen", "group": "lights", "words": "On", "can": ["toggle"], "available": true,
               "verbs": ["turn_on", "turn_off", "toggle"], "ctl": {"on": on, "dimmable": true, "brightness": brightness, "kelvin": {"now": 3000, "min": 2000, "max": 6500}}})
    }

    #[test]
    fn a_light_has_power_brightness_and_colour_temperature_and_a_room_that_is_only_read() {
        let rows = rows_of(&light(true, Some(50)));
        assert_eq!(rows.iter().map(|r| (r.id, r.value.as_str())).collect::<Vec<_>>(), [("power", "On"), ("brightness", "50%"), ("kelvin", "3000 K"), ("room", "Kitchen")]);
        // off, it has no level to say
        let off = rows_of(&light(false, None));
        assert_eq!((off[0].value.as_str(), off[1].value.as_str()), ("Off", "\u{2014}"));
        // one that is only switched has only power
        let mut plain = light(true, Some(50));
        plain["ctl"]["dimmable"] = json!(false);
        plain["ctl"]["kelvin"] = Value::Null;
        assert_eq!(rows_of(&plain).iter().map(|r| r.id).collect::<Vec<_>>(), ["power", "room"]);
        // and one the integration shares for looking has none of the controls
        let mut shown = light(true, Some(50));
        shown["can"] = json!([]);
        shown["verbs"] = json!([]);
        assert_eq!(rows_of(&shown).iter().map(|r| r.id).collect::<Vec<_>>(), ["room"]);
    }

    #[test]
    fn a_slider_steps_on_its_grid_and_is_sent_once_it_rests() {
        let tile = light(true, Some(50));
        let mut s = Sheet::new("light.lamp");
        s.step("brightness", 1, &tile, 1000);
        assert_eq!(s.due(1000), None, "a slider is not sent at once");
        s.step("brightness", 1, &tile, 1100);
        assert_eq!(s.due(1200), None, "a held key keeps it waiting");
        assert_eq!(s.due(1500), Some(Act { id: "light.lamp".into(), verb: "brightness", value: json!(70.0) }), "two presses, two steps of ten, one call");
        // what was set is shown until Home Assistant's answer, then the tile's own value
        assert_eq!(s.rows(&tile, 1600)[1].value, "70%");
        assert_eq!(s.rows(&tile, 1100 + HOLD_SHOWN_MS)[1].value, "50%");
        // never beyond its range
        let top = light(true, Some(100));
        assert_eq!(stepped(&rows_of(&top)[1], 1), Some(100.0));
        assert_eq!(stepped(&rows_of(&light(true, Some(0)))[1], -1), Some(0.0));
    }

    #[test]
    fn a_drag_is_sent_at_the_pace_of_a_quarter_second_and_its_last_value_on_release() {
        let tile = light(true, Some(50));
        let mut s = Sheet::new("light.lamp");
        s.drag("brightness", 0.2, &tile, 1000);
        assert_eq!(s.due(1000).map(|a| a.value), Some(json!(20.0)), "the first is sent at once");
        for (t, share) in [(1050, 0.4), (1100, 0.6), (1200, 0.8)] {
            s.drag("brightness", share, &tile, t);
            assert_eq!(s.due(t), None, "{t}: too soon after the last call");
        }
        assert_eq!(s.due(1250).map(|a| a.value), Some(json!(80.0)), "the latest value when the pace allows");
        s.drag("brightness", 1.0, &tile, 1300);
        s.release(1310);
        assert_eq!(s.due(1310).map(|a| a.value), Some(json!(100.0)), "the last value goes on release");
    }

    #[test]
    fn a_choice_among_speeds_is_sent_at_once() {
        let tile = owner_tile("fan.living_room_vent_fan");
        let mut s = Sheet::new("fan.living_room_vent_fan");
        let Done::Send(act) = s.choose("percentage", 66.0, &tile, 0) else { panic!("not sent") };
        assert_eq!((act.verb, act.value), ("percentage", json!(66.0)));
        assert_eq!(s.due(10_000), None);
    }

    #[test]
    fn the_power_row_toggles_and_back_closes() {
        let mut s = Sheet::new("light.lamp");
        assert_eq!(s.press("power"), Done::Send(Act { id: "light.lamp".into(), verb: "toggle", value: Value::Null }));
        assert!(!s.back(), "nothing to take away: Back leaves the sheet");
    }

    #[test]
    fn a_cover_has_open_close_stop_and_a_position() {
        let tile = json!({"id": "cover.b", "name": "Blinds", "group": "covers", "can": ["sheet"], "available": true, "verbs": ["open_cover", "close_cover", "stop_cover", "set_cover_position"], "ctl": {"state": "open", "position": 60}});
        let rows = rows_of(&tile);
        assert_eq!(rows.iter().map(|r| r.id).collect::<Vec<_>>(), ["open", "close", "stop", "position"]);
        assert_eq!(Sheet::new("cover.b").press("close"), Done::Send(Act { id: "cover.b".into(), verb: "close", value: Value::Null }));
        // a cover that is a garage door is made with no verbs: nothing to press
        let mut barred = tile.clone();
        barred["verbs"] = json!([]);
        barred["can"] = json!([]);
        assert!(rows_of(&barred).is_empty());
    }

    #[test]
    fn a_thing_that_is_only_shown_has_rows_of_words_and_nothing_to_press() {
        let lock = json!({"id": "lock.front", "name": "Front door", "area": "Hall", "group": "locks", "words": "Locked", "can": [], "verbs": [], "available": true, "ctl": {}});
        assert_eq!(rows_of(&lock).iter().map(|r| r.kind.clone()).collect::<Vec<_>>(), [Kind::Info]);
        let gone = json!({"id": "light.x", "name": "X", "group": "lights", "can": [], "available": false, "ctl": {}});
        assert!(rows_of(&gone).is_empty(), "an unavailable thing offers nothing");
    }

    fn lock(state: &str, sensitive: &[&str]) -> Value {
        json!({"id": "lock.front", "name": "Front door", "area": "Hall", "group": "locks", "words": "Locked", "can": [], "available": true, "verbs": ["lock"], "sensitive": sensitive, "ctl": {"state": state}})
    }

    #[test]
    fn a_locked_lock_has_an_unlock_row_that_asks_first_and_an_open_one_has_a_lock_row() {
        let rows = rows_of(&lock("locked", &["unlock"]));
        assert_eq!(rows.iter().map(|r| (r.id, r.danger)).collect::<Vec<_>>(), [("unlock", true), ("room", false)]);
        assert_eq!(rows_of(&lock("unlocked", &["unlock"])).iter().map(|r| r.id).collect::<Vec<_>>(), ["lock", "room"], "an open lock is locked, not unlocked");
        // Home Assistant does not offer unlocking: the sheet says so and has no row to press
        let rows = rows_of(&lock("locked", &[]));
        assert_eq!(rows.iter().map(|r| (r.id, r.kind.clone())).collect::<Vec<_>>(), [("unlockinfo", Kind::Info), ("room", Kind::Info)]);
        // a lock that is only shown has no controls at all
        let mut shown = lock("locked", &["unlock"]);
        shown["verbs"] = json!([]);
        shown["sensitive"] = json!([]);
        assert_eq!(rows_of(&shown).iter().map(|r| r.id).collect::<Vec<_>>(), ["room"]);
    }

    #[test]
    fn the_unlock_question_has_cancel_in_front_and_only_the_second_answer_unlocks() {
        let tile = lock("locked", &["unlock"]);
        let mut s = Sheet::new("lock.front");
        assert_eq!(s.press("unlock"), Done::Nothing, "Unlock asks, it does not unlock");
        assert_eq!(s.ask(&tile).as_deref(), Some("Unlock Front door?"));
        let rows = s.rows(&tile, 0);
        assert_eq!(rows.iter().map(|r| (r.id, r.danger)).collect::<Vec<_>>(), [("cancel", false), ("unlock_yes", true)], "the safe answer is first");
        assert!(s.back() && !s.asking, "Back takes the question away and keeps the sheet");
        s.press("unlock");
        assert_eq!(s.press("cancel"), Done::Nothing);
        assert!(!s.asking);
        s.press("unlock");
        assert_eq!(s.press("unlock_yes"), Done::Unlock("lock.front".into()));
        assert!(!s.asking, "asked once, answered once");
        // a sheet that opens on the question (OK on a locked lock's tile)
        assert_eq!(Sheet::asking("lock.front").rows(&tile, 0).len(), 2);
    }

    #[test]
    fn nothing_on_any_sheet_makes_an_act_that_unlocks_or_unlatches() {
        let tiles = [lock("locked", &["unlock"]), lock("unlocked", &["unlock"]), lock("locked", &[]), light(true, Some(50)), owner_tile("fan.living_room_vent_fan")];
        for tile in tiles {
            let id = tile["id"].as_str().unwrap().to_owned();
            for asking in [false, true] {
                let mut s = if asking { Sheet::asking(&id) } else { Sheet::new(&id) };
                for row in s.rows(&tile, 0) {
                    s.step(row.id, 1, &tile, 0);
                    if let Done::Send(act) = s.press(row.id) {
                        assert!(!matches!(act.verb, "unlock" | "open") || id.starts_with("cover"), "{id} {}: {act:?}", row.id);
                    }
                    if let Some(act) = s.due(10_000) {
                        assert!(!matches!(act.verb, "unlock" | "open"));
                    }
                }
            }
        }
    }

    #[test]
    fn the_card_says_why_it_has_no_tile_in_the_helpers_words() {
        assert_eq!(note_of(&json!({"state": "off"})).0, "Not switched on");
        assert_eq!(note_of(&json!({"state": "unpaired"})).0, "Not paired");
        assert_eq!(note_of(&json!({"state": "waiting"})).0, "Waiting for Home Assistant");
        assert_eq!(note_of(&json!({"state": "empty", "shared": 0})).0, "Nothing shared yet");
        assert_eq!(note_of(&json!({"state": "empty", "shared": 4})).0, "Nothing on Home");
        assert_eq!(note_of(&Value::Null).0, "Starting");
        assert_eq!(heading_words(&json!({"state": "connected", "words": "6 things"})), "6 things");
    }
}
