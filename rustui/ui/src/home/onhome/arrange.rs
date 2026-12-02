//! The signed-in profile's arrangement of the Smart home card: which room is chosen, which cards are pinned (in each room's view and in All), which
//! are hidden, what size each has, and the order of the rest. The helper keeps it per profile (topic `onhome_arrange`, `POST /v1/onhome/arrange`);
//! this is what the card reads of it and what a change of the person's becomes.
//!
//! Pure: nothing here draws or reads a clock; the time is given. A card is known here by the id the helper knows it by (an entity's, or a
//! camera's own).
//!
//! A change shows at once and stands until the topic says it (or [`KEEP_MS`] pass); each is one body for the route. The sorted part of a view
//! (the helper's `order`) is held while the widget is in use and taken up when it is not.

use super::layout::Size;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// The view that has every card.
pub const ALL: &str = "All";
/// How long what the person changed is shown in place of the topic, once asked, if the topic does not say it.
pub const KEEP_MS: u64 = 5000;

/// The arrangement as the helper's topic says it.
#[derive(Clone, Debug, PartialEq)]
pub struct Doc {
    pub rev: u64,
    /// The signed-in profile's id; empty while the profiles are not up.
    pub profile: String,
    /// The room last chosen.
    pub view: String,
    /// The pinned cards of each view, in order; the key of All is [`ALL`].
    pub pins: BTreeMap<String, Vec<String>>,
    pub hidden: Vec<String>,
    pub sizes: BTreeMap<String, Size>,
    /// Every card for this profile by the sorted rule, best first.
    pub order: Vec<String>,
}

impl Default for Doc {
    fn default() -> Self {
        Self::from_topic(&Value::Null)
    }
}

impl Doc {
    pub fn from_topic(v: &Value) -> Self {
        let strings = |v: Option<&Value>| -> Vec<String> { v.and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect()).unwrap_or_default() };
        Self {
            rev: v.get("rev").and_then(Value::as_u64).unwrap_or(0),
            profile: v.get("profile").and_then(Value::as_str).unwrap_or_default().to_owned(),
            view: v.get("view").and_then(Value::as_str).unwrap_or(ALL).to_owned(),
            pins: v.get("pins").and_then(Value::as_object).map(|o| o.iter().map(|(k, l)| (k.clone(), strings(Some(l)))).collect()).unwrap_or_default(),
            hidden: strings(v.get("hidden")),
            sizes: v.get("sizes").and_then(Value::as_object).map(|o| o.iter().filter_map(|(k, s)| Some((k.clone(), Size::from_id(s.as_str()?)?))).collect()).unwrap_or_default(),
            order: strings(v.get("order")),
        }
    }

    /// Whether what the person chooses (not the helper's own order) is the same.
    fn same_choices(&self, other: &Doc) -> bool {
        self.view == other.view && self.hidden == other.hidden && self.sizes == other.sizes && self.pins == other.pins
    }
}

/// A card as the arrangement needs to know it: its id, and its room (the area; none for a thing that has none).
#[derive(Clone, Copy, Debug)]
pub struct Card<'a> {
    pub id: &'a str,
    pub room: &'a str,
}

/// A pinned card that is lifted: its place in the view's pins as it was, and as it is now.
#[derive(Clone, Debug)]
struct Moving {
    id: String,
    view: String,
    before: Vec<String>,
    pins: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Arrangement {
    topic: Doc,
    /// What the person changed, with the time it is shown until.
    local: Option<(Doc, u64)>,
    /// The sorted order as the cards use it: the topic's, taken up when the widget is not in use.
    order: Vec<String>,
    moving: Option<Moving>,
}

impl Arrangement {
    pub fn new() -> Self {
        Self::default()
    }

    /// The topic says the arrangement. `in_use`: a card has the focus or the pointer is over the widget, so the sorted order is not taken up.
    /// A document of another profile replaces everything: what the person had changed and what was lifted go. Whether anything shown may have
    /// changed.
    pub fn set_topic(&mut self, v: &Value, in_use: bool) -> bool {
        let doc = Doc::from_topic(v);
        if doc == self.topic {
            return false;
        }
        if doc.profile != self.topic.profile {
            self.local = None;
            self.moving = None;
        }
        if self.local.as_ref().is_some_and(|(l, _)| doc.same_choices(l)) {
            self.local = None;
        }
        self.topic = doc;
        if !in_use {
            self.order.clone_from(&self.topic.order);
        }
        true
    }

    /// The sorted order is taken up (the widget is not in use any more, or a room was chosen). Whether it changed the order.
    pub fn apply_order(&mut self) -> bool {
        let changed = self.order != self.topic.order;
        if changed {
            self.order.clone_from(&self.topic.order);
        }
        changed
    }

    /// The choices that are shown: the person's, until the topic says them, else the topic's.
    pub fn current(&self) -> &Doc {
        self.local.as_ref().map_or(&self.topic, |(d, _)| d)
    }

    /// What was shown in place of the topic has outlasted its time. Whether it changed anything.
    pub fn tick(&mut self, now: u64) -> bool {
        if self.local.as_ref().is_some_and(|(_, until)| now >= *until) {
            self.local = None;
            return true;
        }
        false
    }

    pub fn due_at(&self) -> Option<u64> {
        self.local.as_ref().map(|(_, until)| *until)
    }

    /// The change was refused: the topic's arrangement is shown again.
    pub fn forget_local(&mut self) -> bool {
        self.moving = None;
        self.local.take().is_some()
    }

    fn is_hidden(&self, id: &str) -> bool {
        self.current().hidden.iter().any(|h| h == id)
    }

    // ---- what is shown

    /// The rooms of the row: "All", then the rooms alphabetically (case ignored). A room is the room of a card that is shown; a thing with no
    /// room is in All only. Nothing, when no card has a room: there is no row.
    pub fn rooms(&self, cards: &[Card]) -> Vec<String> {
        let mut rooms: Vec<&str> = cards.iter().filter(|c| !c.room.is_empty() && !self.is_hidden(c.id)).map(|c| c.room).collect();
        rooms.sort_by_key(|r| r.to_lowercase());
        rooms.dedup();
        if rooms.is_empty() {
            return Vec::new();
        }
        std::iter::once(ALL).chain(rooms).map(str::to_owned).collect()
    }

    /// The view that is shown: the room last chosen while it is one of `rooms`, else All.
    pub fn view(&self, rooms: &[String]) -> String {
        let chosen = &self.current().view;
        if rooms.contains(chosen) { chosen.clone() } else { ALL.to_owned() }
    }

    /// The pins of `view`, in order: where a card is lifted, as it is now.
    pub fn pins_of(&self, view: &str) -> Vec<String> {
        match &self.moving {
            Some(m) if m.view == view => m.pins.clone(),
            _ => self.current().pins.get(view).cloned().unwrap_or_default(),
        }
    }

    pub fn is_pinned(&self, view: &str, id: &str) -> bool {
        self.pins_of(view).iter().any(|p| p == id)
    }

    /// The cards of `view` in the order they stand: the pinned ones in their order, then the rest by the sorted order, a card the order does
    /// not know after those in the base order of `cards`. A hidden card is left out.
    pub fn visible(&self, cards: &[Card], view: &str) -> Vec<String> {
        let shown: Vec<&Card> = cards.iter().filter(|c| !self.is_hidden(c.id) && (view == ALL || c.room == view)).collect();
        let mut ids: Vec<String> = Vec::with_capacity(shown.len());
        for pin in self.pins_of(view) {
            if shown.iter().any(|c| c.id == pin) && !ids.contains(&pin) {
                ids.push(pin);
            }
        }
        let mut rest: Vec<(usize, usize, &str)> = shown.iter().enumerate().filter(|(_, c)| !ids.iter().any(|i| i == c.id)).map(|(n, c)| (self.order.iter().position(|o| o == c.id).unwrap_or(usize::MAX), n, c.id)).collect();
        rest.sort();
        ids.extend(rest.into_iter().map(|(.., id)| id.to_owned()));
        ids
    }

    /// The cards of `cards` this profile has hidden, in the base order.
    pub fn hidden_of(&self, cards: &[Card]) -> Vec<String> {
        cards.iter().filter(|c| self.is_hidden(c.id)).map(|c| c.id.to_owned()).collect()
    }

    /// The size the profile gave a card, if it did.
    pub fn size_of(&self, id: &str) -> Option<Size> {
        self.current().sizes.get(id).copied()
    }

    // ---- the person's changes: each is shown at once and is the body for `POST /v1/onhome/arrange`

    fn edit(&mut self, now: u64, f: impl FnOnce(&mut Doc)) {
        let mut doc = self.current().clone();
        f(&mut doc);
        self.local = Some((doc, now + KEEP_MS));
    }

    /// The card goes to the end of the pinned cards of `view`.
    pub fn pin(&mut self, id: &str, view: &str, now: u64) -> Value {
        self.edit(now, |d| {
            let pins = d.pins.entry(view.to_owned()).or_default();
            pins.retain(|p| p != id);
            pins.push(id.to_owned());
        });
        json!({"pin": id, "view": view})
    }

    /// The card goes back to the sorted part of `view`.
    pub fn unpin(&mut self, id: &str, view: &str, now: u64) -> Value {
        self.edit(now, |d| {
            if let Some(pins) = d.pins.get_mut(view) {
                pins.retain(|p| p != id);
                if pins.is_empty() {
                    d.pins.remove(view);
                }
            }
        });
        json!({"unpin": id, "view": view})
    }

    /// The card is out of every view for this profile.
    pub fn hide(&mut self, id: &str, now: u64) -> Value {
        self.edit(now, |d| {
            if !d.hidden.iter().any(|h| h == id) {
                d.hidden.push(id.to_owned());
            }
        });
        json!({"hide": id})
    }

    pub fn show(&mut self, id: &str, now: u64) -> Value {
        self.edit(now, |d| d.hidden.retain(|h| h != id));
        json!({"show": id})
    }

    /// The card's size; none clears it, back to the kind's own.
    pub fn size(&mut self, id: &str, to: Option<Size>, now: u64) -> Value {
        self.edit(now, |d| match to {
            Some(s) => {
                d.sizes.insert(id.to_owned(), s);
            }
            None => {
                d.sizes.remove(id);
            }
        });
        json!({"size": id, "to": to.map(Size::id)})
    }

    /// The room chosen; the person's choice is kept for the profile.
    pub fn set_view(&mut self, view: &str, now: u64) -> Value {
        self.edit(now, |d| d.view = view.to_owned());
        self.apply_order();
        json!({"view": view})
    }

    // ---- Move

    /// The pinned card `id` of `view` is lifted. Not a card that is not pinned there.
    pub fn begin_move(&mut self, view: &str, id: &str) -> bool {
        self.moving = None;
        let pins = self.pins_of(view);
        if !pins.iter().any(|p| p == id) {
            return false;
        }
        self.moving = Some(Moving { id: id.to_owned(), view: view.to_owned(), before: pins.clone(), pins });
        true
    }

    /// The card that is lifted.
    pub fn moving(&self) -> Option<&str> {
        self.moving.as_ref().map(|m| m.id.as_str())
    }

    /// The lifted card takes the place `at` among the pinned cards (the others make way). Whether it moved.
    pub fn move_to(&mut self, at: usize) -> bool {
        let Some(m) = self.moving.as_mut() else { return false };
        let Some(from) = m.pins.iter().position(|p| *p == m.id) else { return false };
        let to = at.min(m.pins.len() - 1);
        if to == from {
            return false;
        }
        let id = m.pins.remove(from);
        m.pins.insert(to, id);
        true
    }

    /// The card is put down where it is: the body that says so, none when it is where it was.
    pub fn drop_move(&mut self, now: u64) -> Option<Value> {
        let m = self.moving.take()?;
        if m.pins == m.before {
            return None;
        }
        let at = m.pins.iter().position(|p| *p == m.id)?;
        self.edit(now, |d| {
            d.pins.insert(m.view.clone(), m.pins.clone());
        });
        Some(json!({"place": m.id, "view": m.view, "at": at}))
    }

    /// Back: the order is as it was before the card was lifted.
    pub fn cancel_move(&mut self) {
        self.moving = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cards() -> Vec<Card<'static>> {
        vec![
            Card { id: "273", room: "Entry" },
            Card { id: "light.a", room: "Kitchen" },
            Card { id: "light.b", room: "hall" },
            Card { id: "fan.c", room: "Kitchen" },
            Card { id: "sensor.d", room: "" },
            Card { id: "scene.e", room: "Bedroom" },
        ]
    }

    fn topic(extra: Value) -> Value {
        let mut t = json!({"rev": 1, "profile": "ana", "view": "All", "pins": {}, "hidden": [], "sizes": {}, "order": []});
        for (k, v) in extra.as_object().unwrap() {
            t[k] = v.clone();
        }
        t
    }

    fn arr(extra: Value) -> Arrangement {
        let mut a = Arrangement::new();
        a.set_topic(&topic(extra), false);
        a
    }

    #[test]
    fn the_rooms_are_all_then_the_rooms_of_what_is_shown_alphabetically_and_none_without_a_room() {
        let a = arr(json!({}));
        assert_eq!(a.rooms(&cards()), ["All", "Bedroom", "Entry", "hall", "Kitchen"], "a thing with no room is in All only; case is ignored in the order");
        let mut hidden = arr(json!({"hidden": ["scene.e"], "view": "Bedroom"}));
        assert_eq!(hidden.rooms(&cards()), ["All", "Entry", "hall", "Kitchen"], "a room with no card shown is not listed");
        assert_eq!(hidden.view(&hidden.rooms(&cards())), "All", "a room that is gone is not shown");
        assert!(hidden.rooms(&[Card { id: "x", room: "" }]).is_empty(), "no room at all: no row");
        hidden.set_topic(&topic(json!({"rev": 2, "view": "Kitchen"})), false);
        assert_eq!(hidden.view(&hidden.rooms(&cards())), "Kitchen", "the room last chosen is the view");
    }

    #[test]
    fn a_view_shows_the_pinned_in_their_order_then_the_sorted_part_and_leaves_the_hidden_out() {
        let order = json!(["scene.e", "light.b", "fan.c", "light.a", "sensor.d", "273"]);
        let a = arr(json!({"order": order, "pins": {"All": ["light.a", "273"], "Kitchen": ["fan.c"]}, "hidden": ["sensor.d"]}));
        assert_eq!(a.visible(&cards(), ALL), ["light.a", "273", "scene.e", "light.b", "fan.c"]);
        assert_eq!(a.visible(&cards(), "Kitchen"), ["fan.c", "light.a"], "each view has its own pins; a card of another room is not in it");
        let unknown = arr(json!({"order": ["light.b"], "pins": {"All": ["gone.x", "light.a"]}}));
        assert_eq!(unknown.visible(&cards(), ALL), ["light.a", "light.b", "273", "fan.c", "sensor.d", "scene.e"], "a pin that no longer exists is skipped; a card the order lacks follows in the base order");
    }

    #[test]
    fn the_sorted_order_is_held_while_the_widget_is_in_use_and_taken_up_when_it_is_not() {
        let mut a = arr(json!({"order": ["light.a", "light.b"]}));
        assert_eq!(a.visible(&cards(), ALL)[..2], ["light.a", "light.b"]);
        assert!(a.set_topic(&topic(json!({"rev": 2, "order": ["light.b", "light.a"]})), true));
        assert_eq!(a.visible(&cards(), ALL)[..2], ["light.a", "light.b"], "held while in use");
        assert!(a.apply_order());
        assert_eq!(a.visible(&cards(), ALL)[..2], ["light.b", "light.a"], "taken up when the widget is let go");
        assert!(!a.apply_order());
        // a room switch takes it up too
        a.set_topic(&topic(json!({"rev": 3, "order": ["light.a", "light.b"]})), true);
        a.set_view("Kitchen", 0);
        assert_eq!(a.visible(&cards(), ALL)[..2], ["light.a", "light.b"]);
    }

    #[test]
    fn pinning_goes_to_the_end_of_that_views_pins_and_unpinning_returns_the_card_to_the_sorted_part() {
        let mut a = arr(json!({"order": ["light.a", "light.b", "fan.c"], "pins": {"All": ["light.b"]}}));
        let body = a.pin("light.a", ALL, 100);
        assert_eq!(body, json!({"pin": "light.a", "view": "All"}));
        assert_eq!(a.visible(&cards(), ALL)[..3], ["light.b", "light.a", "fan.c"], "shown at once, at the end of the pins");
        assert_eq!(a.pins_of("Kitchen"), Vec::<String>::new(), "the pin is of that view only");
        let body = a.unpin("light.b", ALL, 110);
        assert_eq!(body, json!({"unpin": "light.b", "view": "All"}));
        assert_eq!(a.visible(&cards(), ALL)[..3], ["light.a", "light.b", "fan.c"], "an unpinned card goes back to its sorted place");
        assert!(!a.is_pinned(ALL, "light.b") && a.is_pinned(ALL, "light.a"));
    }

    #[test]
    fn hiding_takes_a_card_out_of_every_view_and_showing_brings_it_back() {
        let mut a = arr(json!({"pins": {"Kitchen": ["light.a"]}}));
        assert_eq!(a.hide("light.a", 0), json!({"hide": "light.a"}));
        assert!(!a.visible(&cards(), ALL).contains(&"light.a".to_owned()) && !a.visible(&cards(), "Kitchen").contains(&"light.a".to_owned()));
        assert_eq!(a.hidden_of(&cards()), ["light.a"]);
        assert_eq!(a.show("light.a", 1), json!({"show": "light.a"}));
        assert!(a.hidden_of(&cards()).is_empty());
        assert_eq!(a.visible(&cards(), "Kitchen")[0], "light.a", "its pin is still its pin");
    }

    #[test]
    fn a_size_is_shown_at_once_and_none_clears_it() {
        let mut a = arr(json!({}));
        assert_eq!(a.size("light.a", Some(Size::Large), 0), json!({"size": "light.a", "to": "large"}));
        assert_eq!(a.size_of("light.a"), Some(Size::Large));
        assert_eq!(a.size("light.a", None, 1), json!({"size": "light.a", "to": null}));
        assert_eq!(a.size_of("light.a"), None);
    }

    #[test]
    fn a_change_stands_until_the_topic_says_it_or_it_runs_out_and_a_refusal_takes_it_back() {
        let mut a = arr(json!({}));
        a.hide("light.a", 1000);
        assert_eq!(a.due_at(), Some(1000 + KEEP_MS));
        // the topic says something else (the helper's order): the change stands
        a.set_topic(&topic(json!({"rev": 2, "order": ["x"]})), false);
        assert!(a.current().hidden.contains(&"light.a".to_owned()));
        // the topic says it: the topic's is shown, and there is nothing to wait for
        a.set_topic(&topic(json!({"rev": 3, "hidden": ["light.a"]})), false);
        assert_eq!(a.due_at(), None);
        // a change the topic never says goes
        a.show("light.a", 2000);
        assert!(!a.tick(2000 + KEEP_MS - 1) && a.tick(2000 + KEEP_MS));
        assert_eq!(a.current().hidden, ["light.a"]);
        // refused
        a.show("light.a", 3000);
        assert!(a.forget_local() && a.current().hidden == ["light.a"]);
    }

    #[test]
    fn another_profiles_arrangement_replaces_everything_including_what_was_asked_and_lifted() {
        let mut a = arr(json!({"rev": 9, "pins": {"All": ["light.a", "light.b"]}}));
        // the same profile's newer document keeps what was asked and lifted
        a.hide("fan.c", 0);
        a.set_topic(&topic(json!({"rev": 10, "pins": {"All": ["light.a", "light.b"]}, "order": ["x"]})), false);
        assert!(a.due_at().is_some());
        a.hide("fan.c", 0);
        assert!(a.begin_move(ALL, "light.a"));
        a.set_topic(&topic(json!({"rev": 2, "profile": "isabel", "view": "Kitchen", "pins": {"Kitchen": ["fan.c"]}, "hidden": ["light.b"]})), false);
        assert!(a.moving().is_none() && a.due_at().is_none());
        assert_eq!((a.current().view.as_str(), a.current().hidden.clone(), a.pins_of(ALL)), ("Kitchen", vec!["light.b".to_owned()], Vec::<String>::new()));
    }

    #[test]
    fn a_pinned_card_is_lifted_moved_among_the_pins_and_put_down_as_one_place_or_back_as_it_was() {
        let mut a = arr(json!({"pins": {"All": ["273", "light.a", "light.b"]}}));
        assert!(!a.begin_move(ALL, "fan.c"), "a card that is not pinned cannot be moved");
        assert!(!a.begin_move("Kitchen", "light.a"), "nor one pinned in another view");
        assert!(a.begin_move(ALL, "273"));
        assert!(a.move_to(2) && !a.move_to(2));
        assert_eq!(a.visible(&cards(), ALL)[..3], ["light.a", "light.b", "273"], "the others make way");
        assert_eq!(a.drop_move(5), Some(json!({"place": "273", "view": "All", "at": 2})));
        assert_eq!(a.pins_of(ALL), ["light.a", "light.b", "273"]);
        // Back: as it was, and nothing to post
        assert!(a.begin_move(ALL, "light.b") && a.move_to(0));
        a.cancel_move();
        assert_eq!(a.pins_of(ALL), ["light.a", "light.b", "273"]);
        // put down where it was: nothing to post
        assert!(a.begin_move(ALL, "light.b") && a.move_to(0) && a.move_to(1));
        assert_eq!(a.drop_move(6), None);
    }
}
