//! One person's arrangement of the Smart home card: which room they last looked at, the cards they pinned per view, the cards they hid
//! and the sizes they gave. It belongs to the profile (`profiles/<id>/onhome.json`, next to its look and layouts), so each person changes
//! their own and nobody's change reaches another's. Which things are on the TV at all stays the owner's list (`Picks`).
//!
//! Pure: no clock, no socket. The caller says which ids exist (what is shown, and the cameras).

use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::io;
use std::path::Path;

/// The view that has every card.
pub const ALL: &str = "All";
/// The most views that keep pins (the rooms of a house; every other view has none).
pub const MAX_VIEWS: usize = 32;
/// The longest name of a view, in characters.
pub const MAX_VIEW_NAME: usize = 64;
/// The most cards pinned in one view.
pub const MAX_PINS: usize = 64;
/// The most cards a person hides.
pub const MAX_HIDDEN: usize = 64;
/// The most cards a person sizes.
pub const MAX_SIZED: usize = 64;
/// The most rooms that keep an order, a name or a place under "+".
pub const MAX_ROOMS: usize = 64;
/// The longest name a person gives a room, in characters.
pub const MAX_ROOM_NAME: usize = 40;
/// The longest an id is (Home Assistant's own limit is 255; the TV's is `tile::domain_of`'s).
const MAX_ID: usize = 128;
/// The biggest file read back: every list at its cap with the longest ids is about 280 KB, a real one a few KB.
pub const FILE_MAX: u64 = 320 * 1024;

pub const SIZES: [&str; 3] = ["small", "wide", "large"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arrangement {
    /// Counts every change, so a screen can tell its copy is old.
    pub rev: u64,
    /// The room last looked at: `All` or a room's name.
    pub view: String,
    pub pins: BTreeMap<String, Vec<String>>,
    pub hidden: Vec<String>,
    pub sizes: BTreeMap<String, String>,
    pub rooms: Rooms,
}

/// How this person has the row of rooms: the order, the rooms left out of it, and the names they gave. A room is the Home Assistant area's
/// name (or a camera's room); "All" is never in `order` or `names`, and is the only view that can be in `hidden` without being a room.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rooms {
    /// The rooms in the order the person put them; one not in it stands after these, alphabetically.
    pub order: Vec<String>,
    pub hidden: Vec<String>,
    pub names: BTreeMap<String, String>,
}

impl Rooms {
    fn stored(&self) -> Value {
        json!({"order": self.order, "hidden": self.hidden, "names": self.names})
    }

    fn load(doc: &Value) -> Self {
        let room_list = |v: &Value, all: bool| -> Vec<String> {
            let mut out: Vec<String> = Vec::new();
            for r in v.as_array().into_iter().flatten().filter_map(Value::as_str) {
                if view_ok(r) && (all || r != ALL) && !out.iter().any(|o| o == r) && out.len() < MAX_ROOMS {
                    out.push(r.to_owned());
                }
            }
            out
        };
        let names = doc["names"]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(room, n)| Some((room, name_of(n.as_str()?)?)))
            .filter(|(room, _)| view_ok(room) && *room != ALL)
            .take(MAX_ROOMS)
            .map(|(room, n)| (room.clone(), n))
            .collect();
        Self { order: room_list(&doc["order"], false), hidden: room_list(&doc["hidden"], true), names }
    }

    /// The order the person sees now (`seen`, every room with a card, hidden ones in their places) becomes the stored order, the rooms it
    /// does not name keeping theirs after it: a place is then a place among what is on the screen.
    fn adopt(&mut self, seen: &[String]) {
        let rest: Vec<String> = self.order.iter().filter(|r| !seen.contains(r)).cloned().collect();
        self.order = seen.iter().cloned().chain(rest).collect();
    }
}

/// A name as kept: trimmed, cut to [`MAX_ROOM_NAME`] characters; none for one that is empty or has a control character.
fn name_of(text: &str) -> Option<String> {
    let t = text.trim();
    (!t.is_empty() && !t.chars().any(char::is_control)).then(|| t.chars().take(MAX_ROOM_NAME).collect::<String>().trim_end().to_owned())
}

impl Default for Arrangement {
    fn default() -> Self {
        Self { rev: 0, view: ALL.to_owned(), pins: BTreeMap::new(), hidden: Vec::new(), sizes: BTreeMap::new(), rooms: Rooms::default() }
    }
}

fn view_ok(view: &str) -> bool {
    !view.is_empty() && view.chars().count() <= MAX_VIEW_NAME && !view.chars().any(char::is_control)
}

fn id_ok(id: &str) -> bool {
    !id.is_empty() && id.len() <= MAX_ID && !id.chars().any(char::is_control)
}

fn clean(list: &Value, cap: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in list.as_array().into_iter().flatten().filter_map(Value::as_str) {
        if id_ok(id) && !out.iter().any(|o| o == id) && out.len() < cap {
            out.push(id.to_owned());
        }
    }
    out
}

/// A room's name as the body gives it; `all` lets "All" through (it can be hidden, never moved or renamed).
fn room_of(text: &str, all: bool) -> Result<String, String> {
    if !view_ok(text) {
        return Err(format!("a room is a name of at most {MAX_VIEW_NAME} characters"));
    }
    if text == ALL && !all {
        return Err("All stays first and keeps its name".into());
    }
    Ok(text.to_owned())
}

/// Takes the order the screen shows (`order` of the body, when it has one) into `rooms`.
fn adopt_seen(rooms: &mut Rooms, order: Option<&Value>) -> Result<(), String> {
    let Some(order) = order else { return Ok(()) };
    let list = order.as_array().ok_or("order is a list of rooms")?;
    if list.len() > MAX_ROOMS {
        return Err(format!("at most {MAX_ROOMS} rooms keep a place"));
    }
    let mut seen: Vec<String> = Vec::new();
    for r in list {
        let room = room_of(r.as_str().ok_or("order is a list of rooms")?, false)?;
        if !seen.contains(&room) {
            seen.push(room);
        }
    }
    rooms.adopt(&seen);
    Ok(())
}

/// Whether `next` is a change of `rooms`; it takes its place if so.
fn set_rooms(rooms: &mut Rooms, next: Rooms) -> bool {
    let changed = *rooms != next;
    *rooms = next;
    changed
}

impl Arrangement {
    /// What the file says, cut to the caps; a missing or damaged file is an empty arrangement.
    pub fn load(path: &Path) -> Self {
        let Ok(meta) = std::fs::metadata(path) else { return Self::default() };
        if meta.len() > FILE_MAX {
            return Self::default();
        }
        let doc = std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or(Value::Null);
        let mut pins = BTreeMap::new();
        for (view, list) in doc["pins"].as_object().into_iter().flatten() {
            let list = clean(list, MAX_PINS);
            if view_ok(view) && !list.is_empty() && pins.len() < MAX_VIEWS {
                pins.insert(view.clone(), list);
            }
        }
        let sizes = doc["sizes"]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(id, s)| id_ok(id) && s.as_str().is_some_and(|s| SIZES.contains(&s)))
            .take(MAX_SIZED)
            .map(|(id, s)| (id.clone(), s.as_str().unwrap_or_default().to_owned()))
            .collect();
        Self {
            rev: doc["rev"].as_u64().unwrap_or(0),
            view: doc["view"].as_str().filter(|v| view_ok(v)).unwrap_or(ALL).to_owned(),
            pins,
            hidden: clean(&doc["hidden"], MAX_HIDDEN),
            sizes,
            rooms: Rooms::load(&doc["rooms"]),
        }
    }

    /// Writes the file whole (a temporary one renamed over it), or removes it when there is nothing in it.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if *self == Self::default() {
            return match std::fs::remove_file(path) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            };
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, self.stored().to_string())?;
        std::fs::rename(tmp, path)
    }

    fn stored(&self) -> Value {
        json!({"rev": self.rev, "view": self.view, "pins": self.pins, "hidden": self.hidden, "sizes": self.sizes, "rooms": self.rooms.stored()})
    }

    /// The topic's document: what is stored and the sorted order of the cards.
    pub fn doc(&self, order: &[String]) -> Value {
        let mut doc = self.stored();
        if let Some(map) = doc.as_object_mut() {
            map.insert("order".into(), json!(order));
        }
        doc
    }

    /// Applies one change of `POST /v1/onhome/arrange`; `known` says whether an id is a card that exists (shown, or a camera). Whether it
    /// changed anything: a change to what already is changes nothing, and the revision stays.
    pub fn apply(&mut self, body: &Value, known: &dyn Fn(&str) -> bool) -> Result<bool, String> {
        let fields = body.as_object().ok_or("the body is not a JSON object")?;
        let ops: Vec<&str> = ["pin", "unpin", "place", "hide", "show", "size", "room_place", "room_hide", "room_show", "room_name"].into_iter().filter(|k| fields.contains_key(*k)).collect();
        let op = match ops.as_slice() {
            [] if fields.contains_key("view") => "view",
            [] => return Err("say pin, unpin, place, hide, show, size, room_place, room_hide, room_show, room_name or view".into()),
            [one] => one,
            _ => return Err("one change per call".into()),
        };
        let allowed: &[&str] = match op {
            "pin" | "unpin" => &[op, "view"],
            "place" => &["place", "view", "at"],
            "size" => &["size", "to"],
            "room_place" => &["room_place", "at", "order"],
            "room_hide" => &["room_hide", "order"],
            "room_name" => &["room_name", "to"],
            "view" => &["view"],
            _ => &[op],
        };
        if let Some(extra) = fields.keys().find(|k| !allowed.contains(&k.as_str())) {
            return Err(format!("{extra} is not a field of {op}"));
        }
        let text = |key: &str| -> Result<&str, String> { fields.get(key).and_then(Value::as_str).ok_or_else(|| format!("{key} must be text")) };
        let view = |fields: &Map<String, Value>| -> Result<String, String> {
            let v = fields.get("view").and_then(Value::as_str).filter(|v| view_ok(v));
            v.map(str::to_owned).ok_or_else(|| format!("a view is a name of at most {MAX_VIEW_NAME} characters"))
        };
        let changed = match op {
            "view" => {
                let v = view(fields)?;
                std::mem::replace(&mut self.view, v.clone()) != v
            }
            "pin" => {
                let (id, v) = (text("pin")?, view(fields)?);
                if !known(id) {
                    return Err("that is not a card on Home".into());
                }
                if !self.pins.contains_key(&v) && self.pins.len() >= MAX_VIEWS {
                    return Err(format!("pins are kept for at most {MAX_VIEWS} views"));
                }
                let list = self.pins.entry(v).or_default();
                if list.iter().any(|p| p == id) {
                    false
                } else if list.len() >= MAX_PINS {
                    return Err(format!("at most {MAX_PINS} cards are pinned in a view"));
                } else {
                    list.push(id.to_owned());
                    true
                }
            }
            "unpin" => {
                let (id, v) = (text("unpin")?, view(fields)?);
                let pinned = self.pins.get(&v).is_some_and(|l| l.iter().any(|p| p == id));
                if !pinned && !known(id) {
                    return Err("that is not a card on Home".into());
                }
                if let Some(list) = self.pins.get_mut(&v) {
                    list.retain(|p| p != id);
                    if list.is_empty() {
                        self.pins.remove(&v);
                    }
                }
                pinned
            }
            "place" => {
                let (id, v) = (text("place")?, view(fields)?);
                let at = fields.get("at").and_then(Value::as_u64).ok_or("place needs the position it goes to")? as usize;
                let list = self.pins.get_mut(&v).ok_or("that card is not pinned here")?;
                let from = list.iter().position(|p| p == id).ok_or("that card is not pinned here")?;
                let to = at.min(list.len() - 1);
                let moved = list.remove(from);
                list.insert(to, moved);
                from != to
            }
            "hide" => {
                let id = text("hide")?;
                if !known(id) {
                    return Err("that is not a card on Home".into());
                }
                if self.hidden.iter().any(|h| h == id) {
                    false
                } else if self.hidden.len() >= MAX_HIDDEN {
                    return Err(format!("at most {MAX_HIDDEN} cards are hidden"));
                } else {
                    self.hidden.push(id.to_owned());
                    true
                }
            }
            "show" => {
                let id = text("show")?;
                let hidden = self.hidden.iter().any(|h| h == id);
                if !hidden && !known(id) {
                    return Err("that is not a card on Home".into());
                }
                self.hidden.retain(|h| h != id);
                hidden
            }
            "room_place" => {
                let room = room_of(text("room_place")?, false)?;
                let at = fields.get("at").and_then(Value::as_u64).ok_or("room_place needs the position it goes to")? as usize;
                let mut next = self.rooms.clone();
                adopt_seen(&mut next, fields.get("order"))?;
                next.order.retain(|r| *r != room);
                let to = at.min(next.order.len());
                next.order.insert(to, room);
                if next.order.len() > MAX_ROOMS {
                    return Err(format!("at most {MAX_ROOMS} rooms keep a place"));
                }
                set_rooms(&mut self.rooms, next)
            }
            "room_hide" => {
                let room = room_of(text("room_hide")?, true)?;
                let mut next = self.rooms.clone();
                adopt_seen(&mut next, fields.get("order"))?;
                if !next.hidden.contains(&room) {
                    if next.hidden.len() >= MAX_ROOMS {
                        return Err(format!("at most {MAX_ROOMS} rooms are hidden"));
                    }
                    next.hidden.push(room);
                }
                set_rooms(&mut self.rooms, next)
            }
            "room_show" => {
                let room = room_of(text("room_show")?, true)?;
                let mut next = self.rooms.clone();
                next.hidden.retain(|r| *r != room);
                set_rooms(&mut self.rooms, next)
            }
            "room_name" => {
                let room = room_of(text("room_name")?, false)?;
                let to = fields.get("to").and_then(Value::as_str).ok_or("a name is text, empty for the room's own")?;
                if to.chars().any(char::is_control) {
                    return Err("a name has no control characters".into());
                }
                let mut next = self.rooms.clone();
                match name_of(to) {
                    Some(n) => {
                        if next.names.len() >= MAX_ROOMS && !next.names.contains_key(&room) {
                            return Err(format!("at most {MAX_ROOMS} rooms are named"));
                        }
                        next.names.insert(room, n);
                    }
                    None => {
                        next.names.remove(&room);
                    }
                }
                set_rooms(&mut self.rooms, next)
            }
            _ => {
                let id = text("size")?;
                if !known(id) && !self.sizes.contains_key(id) {
                    return Err("that is not a card on Home".into());
                }
                match fields.get("to") {
                    Some(Value::Null) => self.sizes.remove(id).is_some(),
                    Some(Value::String(s)) if SIZES.contains(&s.as_str()) => {
                        if self.sizes.len() >= MAX_SIZED && !self.sizes.contains_key(id) {
                            return Err(format!("at most {MAX_SIZED} cards are sized"));
                        }
                        self.sizes.insert(id.to_owned(), s.clone()).as_deref() != Some(s.as_str())
                    }
                    _ => return Err("a size is small, wide or large, or null for the card's own".into()),
                }
            }
        };
        if changed {
            self.rev += 1;
        }
        Ok(changed)
    }

    /// The sizes the owner had set before sizes were each person's, taken once into this arrangement: a size already given stays.
    pub fn adopt_sizes(&mut self, sizes: &BTreeMap<String, String>) -> bool {
        let mut changed = false;
        for (id, s) in sizes {
            if self.sizes.len() < MAX_SIZED && id_ok(id) && SIZES.contains(&s.as_str()) && !self.sizes.contains_key(id) {
                self.sizes.insert(id.clone(), s.clone());
                changed = true;
            }
        }
        if changed {
            self.rev += 1;
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known(id: &str) -> bool {
        id.starts_with("light.") || id == "273"
    }

    fn apply(a: &mut Arrangement, body: Value) -> Result<bool, String> {
        a.apply(&body, &known)
    }

    #[test]
    fn pins_keep_their_order_per_view_and_a_place_moves_one() {
        let mut a = Arrangement::default();
        for id in ["light.a", "light.b", "light.c"] {
            assert_eq!(apply(&mut a, json!({"pin": id, "view": "Kitchen"})), Ok(true));
        }
        assert_eq!(apply(&mut a, json!({"pin": "light.a", "view": "All"})), Ok(true));
        assert_eq!(apply(&mut a, json!({"pin": "light.a", "view": "Kitchen"})), Ok(false), "pinned twice is one pin");
        assert_eq!(apply(&mut a, json!({"place": "light.c", "view": "Kitchen", "at": 0})), Ok(true));
        assert_eq!(apply(&mut a, json!({"place": "light.a", "view": "Kitchen", "at": 99})), Ok(true), "past the end is the end");
        assert_eq!(a.pins["Kitchen"], ["light.c", "light.b", "light.a"]);
        assert_eq!(a.pins["All"], ["light.a"], "another view has its own pins");
        assert_eq!(apply(&mut a, json!({"unpin": "light.a", "view": "All"})), Ok(true));
        assert!(!a.pins.contains_key("All"), "an empty list is no list");
        assert!(apply(&mut a, json!({"place": "light.b", "view": "Hall", "at": 0})).is_err(), "only a pinned card is placed");
    }

    #[test]
    fn unknown_ids_fields_and_sizes_are_refused_and_change_nothing() {
        let mut a = Arrangement::default();
        let before = a.clone();
        for body in [
            json!({"pin": "switch.x", "view": "All"}),
            json!({"hide": "switch.x"}),
            json!({"size": "switch.x", "to": "wide"}),
            json!({"pin": "light.a"}),
            json!({"pin": "light.a", "view": "All", "at": 1}),
            json!({"hide": "light.a", "view": "All"}),
            json!({"pin": "light.a", "hide": "light.b", "view": "All"}),
            json!({"size": "light.a", "to": "huge"}),
            json!({"size": "light.a"}),
            json!({"view": "All", "extra": 1}),
            json!({"view": ""}),
            json!({"colour": "red"}),
            json!("pin"),
        ] {
            assert!(apply(&mut a, body.clone()).is_err(), "{body}");
        }
        assert_eq!(a, before);
    }

    #[test]
    fn a_change_to_what_already_is_keeps_the_revision() {
        let mut a = Arrangement::default();
        assert_eq!(apply(&mut a, json!({"hide": "273"})), Ok(true));
        assert_eq!(apply(&mut a, json!({"hide": "273"})), Ok(false));
        assert_eq!(apply(&mut a, json!({"view": "All"})), Ok(false));
        assert_eq!(apply(&mut a, json!({"size": "273", "to": "large"})), Ok(true));
        assert_eq!(apply(&mut a, json!({"size": "273", "to": null})), Ok(true));
        assert_eq!(apply(&mut a, json!({"show": "273"})), Ok(true));
        assert_eq!(a.rev, 4);
        assert_eq!(a.doc(&["273".into()])["order"], json!(["273"]));
    }

    #[test]
    fn a_card_that_went_away_can_still_be_unpinned_shown_and_unsized() {
        let mut a = Arrangement { hidden: vec!["light.gone".into()], sizes: [("light.gone".to_owned(), "wide".to_owned())].into(), pins: [("All".to_owned(), vec!["light.gone".to_owned()])].into(), ..Arrangement::default() };
        assert_eq!(apply(&mut a, json!({"unpin": "light.gone", "view": "All"})), Ok(true));
        assert_eq!(apply(&mut a, json!({"show": "light.gone"})), Ok(true));
        assert_eq!(apply(&mut a, json!({"size": "light.gone", "to": null})), Ok(true));
        assert_eq!(a.hidden.len() + a.pins.len() + a.sizes.len(), 0);
    }

    #[test]
    fn every_list_is_capped_in_a_call_and_in_a_file() {
        let many = |_: &str| true;
        let mut a = Arrangement::default();
        for i in 0..MAX_PINS {
            a.apply(&json!({"pin": format!("light.p{i}"), "view": "All"}), &many).unwrap();
        }
        assert!(a.apply(&json!({"pin": "light.over", "view": "All"}), &many).is_err());
        for i in 0..MAX_VIEWS - 1 {
            a.apply(&json!({"pin": "light.p0", "view": format!("room{i}")}), &many).unwrap();
        }
        assert!(a.apply(&json!({"pin": "light.p0", "view": "one room more"}), &many).is_err());
        for i in 0..MAX_HIDDEN {
            a.apply(&json!({"hide": format!("light.h{i}")}), &many).unwrap();
        }
        assert!(a.apply(&json!({"hide": "light.over"}), &many).is_err());
        for i in 0..MAX_SIZED {
            a.apply(&json!({"size": format!("light.s{i}"), "to": "wide"}), &many).unwrap();
        }
        assert!(a.apply(&json!({"size": "light.over", "to": "wide"}), &many).is_err());
        assert!(a.apply(&json!({"size": "light.s0", "to": "large"}), &many).unwrap(), "a size already kept can still change at the cap");

        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("onhome.json");
        let wide = json!({"view": "x".repeat(MAX_VIEW_NAME + 1), "pins": {"All": (0..200).map(|i| format!("light.p{i}")).collect::<Vec<_>>()},
                          "hidden": (0..200).map(|i| format!("light.h{i}")).collect::<Vec<_>>(),
                          "sizes": (0..200).map(|i| (format!("light.s{i}"), json!("wide"))).collect::<Map<_, _>>()});
        std::fs::write(&file, wide.to_string()).unwrap();
        let b = Arrangement::load(&file);
        assert_eq!((b.view.as_str(), b.pins["All"].len(), b.hidden.len(), b.sizes.len()), (ALL, MAX_PINS, MAX_HIDDEN, MAX_SIZED));
        assert!(serde_json::to_vec(&a.stored()).unwrap().len() as u64 <= FILE_MAX, "a full arrangement fits the biggest file read");
        std::fs::write(&file, vec![b' '; FILE_MAX as usize + 1]).unwrap();
        assert_eq!(Arrangement::load(&file), Arrangement::default(), "a file past the cap is not read");
    }

    #[test]
    fn a_room_is_placed_among_the_rooms_on_the_screen_and_all_stays_first_and_keeps_its_name() {
        let mut a = Arrangement::default();
        let seen = json!(["Bedroom", "Hall", "Kitchen"]);
        assert_eq!(apply(&mut a, json!({"room_place": "Kitchen", "at": 0, "order": seen})), Ok(true));
        assert_eq!(a.rooms.order, ["Kitchen", "Bedroom", "Hall"], "the alphabetical order the person saw is kept but for the room that moved");
        assert_eq!(apply(&mut a, json!({"room_place": "Kitchen", "at": 99})), Ok(true), "past the end is the end");
        assert_eq!(a.rooms.order, ["Bedroom", "Hall", "Kitchen"]);
        assert_eq!(apply(&mut a, json!({"room_place": "Kitchen", "at": 2})), Ok(false), "a place it is at changes nothing");
        let before = a.clone();
        for body in [
            json!({"room_place": "All", "at": 1}),
            json!({"room_name": "All", "to": "Everything"}),
            json!({"room_place": "Hall", "at": 0, "order": ["All", "Hall"]}),
            json!({"room_place": "Hall"}),
            json!({"room_place": "Hall", "at": 0, "to": "x"}),
            json!({"room_hide": "Hall", "at": 0}),
            json!({"room_show": "Hall", "order": []}),
            json!({"room_name": "Hall"}),
            json!({"room_name": "Hall", "to": "a\nb"}),
            json!({"room_place": "", "at": 0}),
        ] {
            assert!(apply(&mut a, body.clone()).is_err(), "{body}");
        }
        assert_eq!(a, before);
    }

    #[test]
    fn all_can_be_hidden_and_a_hidden_room_keeps_its_place_until_it_is_shown() {
        let mut a = Arrangement::default();
        assert_eq!(apply(&mut a, json!({"room_hide": "Hall", "order": ["Bedroom", "Hall", "Kitchen"]})), Ok(true));
        assert_eq!(apply(&mut a, json!({"room_hide": "All"})), Ok(true));
        assert_eq!(apply(&mut a, json!({"room_hide": "Hall"})), Ok(false));
        assert_eq!((a.rooms.hidden.as_slice(), a.rooms.order.as_slice()), (["Hall".to_owned(), "All".to_owned()].as_slice(), ["Bedroom".to_owned(), "Hall".to_owned(), "Kitchen".to_owned()].as_slice()));
        assert_eq!(apply(&mut a, json!({"room_show": "All"})), Ok(true));
        assert_eq!(apply(&mut a, json!({"room_show": "All"})), Ok(false));
        assert_eq!(apply(&mut a, json!({"room_show": "Hall"})), Ok(true));
        assert_eq!(a.rooms, Rooms { order: vec!["Bedroom".into(), "Hall".into(), "Kitchen".into()], ..Rooms::default() });
        assert_eq!(a.rev, 4);
    }

    #[test]
    fn a_name_is_trimmed_cut_at_forty_characters_and_an_empty_one_goes_back_to_the_areas() {
        let mut a = Arrangement::default();
        assert_eq!(apply(&mut a, json!({"room_name": "Kitchen", "to": "  Cooking  "})), Ok(true));
        assert_eq!(a.rooms.names["Kitchen"], "Cooking");
        assert_eq!(apply(&mut a, json!({"room_name": "Kitchen", "to": "Cooking"})), Ok(false));
        assert_eq!(apply(&mut a, json!({"room_name": "Hall", "to": "x".repeat(60)})), Ok(true));
        assert_eq!(a.rooms.names["Hall"].chars().count(), MAX_ROOM_NAME);
        assert_eq!(apply(&mut a, json!({"room_name": "Kitchen", "to": ""})), Ok(true));
        assert_eq!(apply(&mut a, json!({"room_name": "Hall", "to": "   "})), Ok(true));
        assert!(a.rooms.names.is_empty(), "an empty name is the area's own");
    }

    #[test]
    fn the_room_lists_are_capped_in_a_call_and_in_a_file_and_the_rooms_come_back_from_the_file() {
        let mut a = Arrangement::default();
        let many: Vec<String> = (0..MAX_ROOMS).map(|i| format!("room{i}")).collect();
        for r in &many {
            apply(&mut a, json!({"room_hide": r})).unwrap();
            apply(&mut a, json!({"room_name": r, "to": "n"})).unwrap();
        }
        assert!(apply(&mut a, json!({"room_hide": "one more"})).is_err());
        assert!(apply(&mut a, json!({"room_name": "one more", "to": "n"})).is_err());
        assert!(apply(&mut a, json!({"room_place": "one more", "at": 0, "order": many})).is_err(), "a place past the cap is refused");
        assert_eq!(apply(&mut a, json!({"room_place": "room0", "at": 3, "order": many})), Ok(true));
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("onhome.json");
        a.save(&file).unwrap();
        assert_eq!(Arrangement::load(&file), a);
        let wide = json!({"rooms": {"order": (0..200).map(|i| format!("r{i}")).chain(["All".to_owned()]).collect::<Vec<_>>(),
                                    "hidden": (0..200).map(|i| format!("r{i}")).collect::<Vec<_>>(),
                                    "names": (0..200).map(|i| (format!("r{i}"), json!("n"))).collect::<Map<_, _>>()}});
        std::fs::write(&file, wide.to_string()).unwrap();
        let b = Arrangement::load(&file);
        assert_eq!((b.rooms.order.len(), b.rooms.hidden.len(), b.rooms.names.len()), (MAX_ROOMS, MAX_ROOMS, MAX_ROOMS));
        assert!(serde_json::to_vec(&a.stored()).unwrap().len() as u64 <= FILE_MAX);
    }

    #[test]
    fn what_is_saved_comes_back_and_nothing_saved_leaves_no_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("onhome.json");
        let mut a = Arrangement::default();
        a.save(&file).unwrap();
        assert!(!file.exists());
        apply(&mut a, json!({"pin": "light.a", "view": "Kitchen"})).unwrap();
        apply(&mut a, json!({"view": "Kitchen"})).unwrap();
        a.save(&file).unwrap();
        assert_eq!(Arrangement::load(&file), a);
        let empty = Arrangement::default();
        empty.save(&file).unwrap();
        assert!(!file.exists());
        assert_eq!(Arrangement::load(&file), Arrangement::default());
    }

    #[test]
    fn sizes_taken_from_the_owners_list_are_taken_once_and_never_over_a_size_given() {
        let mut a = Arrangement { sizes: [("light.a".to_owned(), "large".to_owned())].into(), ..Arrangement::default() };
        let old: BTreeMap<String, String> = [("light.a", "wide"), ("light.b", "wide"), ("light.c", "huge")].into_iter().map(|(k, v)| (k.to_owned(), v.to_owned())).collect();
        assert!(a.adopt_sizes(&old));
        assert_eq!((a.sizes["light.a"].as_str(), a.sizes["light.b"].as_str(), a.sizes.len()), ("large", "wide", 2));
        assert!(!a.adopt_sizes(&old));
    }
}
