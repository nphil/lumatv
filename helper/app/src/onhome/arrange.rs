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
}

impl Default for Arrangement {
    fn default() -> Self {
        Self { rev: 0, view: ALL.to_owned(), pins: BTreeMap::new(), hidden: Vec::new(), sizes: BTreeMap::new() }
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
        json!({"rev": self.rev, "view": self.view, "pins": self.pins, "hidden": self.hidden, "sizes": self.sizes})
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
        let ops: Vec<&str> = ["pin", "unpin", "place", "hide", "show", "size"].into_iter().filter(|k| fields.contains_key(*k)).collect();
        let op = match ops.as_slice() {
            [] if fields.contains_key("view") => "view",
            [] => return Err("say pin, unpin, place, hide, show, size or view".into()),
            [one] => one,
            _ => return Err("one change per call".into()),
        };
        let allowed: &[&str] = match op {
            "pin" | "unpin" => &[op, "view"],
            "place" => &["place", "view", "at"],
            "size" => &["size", "to"],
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
