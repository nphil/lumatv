//! The overlay cards' model (`panels/Overlays.qml` of the QML shell): the queue of [`super::cards`] fed from the plugin hub and kept up to date
//! with what is on the screen, what the keys do, and when to look again. Nothing is drawn here; the surface measures a card's height (the queue
//! needs it to know how many fit) and draws what [`Overlay::shown`] says.
//!
//! - **Sources:** a notification the hub says is news (`posted`) is a card; a card at the `ringing` priority is one while it exists; the plugin ending
//!   its record takes the card away. The camera pop-up is the doorbell's own card: this queue only makes room for it and takes in a ring both say.
//! - **Keys:** OK acts (the record's first button, else the drawer opens) and Back dismisses, the top card's, once it has been up `armMs`.
//!   Every other key is the app's.
//! - **Switch:** the Rust shell answers the kind `cards`; with it on the queue runs whatever `overlays.enabled` says (that is the QML's switch).

use super::cards::{self, Config, Ctx, Entry, Offer, Queue};
use super::plugins::{Card, Note};
use super::ready;
use crate::kit::screen::Effect;
use crate::panels::hold::{Hold, Released};
use crate::panels::layer::HOLD_MS;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

/// What the cards ask of the shell besides effects.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Intent {
    /// OK on a card with no action of its own: the notification drawer.
    OpenDrawer,
    /// OK on a Ready to watch card: the app, with what it opens.
    Launch { app: String, params: Value },
    /// OK held on a Ready to watch card: the snooze sheet, for this requester (empty when nobody is named).
    SnoozeReady { who: String },
}

pub struct Overlay {
    cfg: Config,
    queue: Queue,
    shown: Vec<Entry>,
    armed: bool,
    wake_at: u64,
    dnd: bool,
    camera_up: bool,
    drawer_ready: bool,
    intents: Vec<Intent>,
    /// Something changed that the next refresh must look at.
    dirty: bool,
    /// The Ready to watch titles already seen, with the revision: a title is news once, and again when its revision moves.
    ready_seen: HashMap<String, u64>,
    /// Full-screen video is playing, and whether the chip is on over it.
    video: bool,
    ready_chip: bool,
    /// The snooze sheet can be opened here.
    can_snooze: bool,
    /// OK is down on the card with this key: a tap opens, a hold snoozes.
    ok: Hold,
    pressed: Option<String>,
}

impl Overlay {
    pub fn new(theme_overlays: &Value) -> Self {
        let mut cfg = Config::from_theme(theme_overlays);
        cfg.enabled = true;
        Self { cfg, queue: Queue::new(), shown: Vec::new(), armed: false, wake_at: 0, dnd: false, camera_up: false, drawer_ready: false, intents: Vec::new(), dirty: false, ready_seen: HashMap::new(), video: false, ready_chip: false, can_snooze: false, ok: Hold::default(), pressed: None }
    }

    pub fn config(&self) -> &Config {
        &self.cfg
    }

    /// The owner's numbers changed (`overlays` in the theme): the queue stays.
    pub fn set_config(&mut self, theme_overlays: &Value) {
        self.cfg = Config::from_theme(theme_overlays);
        self.cfg.enabled = true;
        self.dirty = true;
    }

    /// OK can open the notification drawer here.
    pub fn set_drawer_ready(&mut self, on: bool) {
        if self.drawer_ready != on {
            self.drawer_ready = on;
            self.dirty = true;
        }
    }

    /// Do not disturb: a PIN, an alert, the keyboard, a panel, the viewer, the saver: nothing shows, what waits is kept.
    pub fn set_dnd(&mut self, dnd: bool) {
        if self.dnd != dnd {
            self.dnd = dnd;
            self.dirty = true;
        }
    }

    /// The camera pop-up is up: it has a slot and the top of the column.
    pub fn set_camera(&mut self, up: bool) {
        if self.camera_up != up {
            self.camera_up = up;
            self.dirty = true;
        }
    }

    /// Full-screen video is playing.
    pub fn set_video(&mut self, on: bool) {
        if self.video != on {
            self.video = on;
            self.dirty = true;
        }
    }

    /// The snooze sheet can be opened (the menu is a kind of this process).
    pub fn set_can_snooze(&mut self, on: bool) {
        self.can_snooze = on;
    }

    /// Whether the top card is the chip over video: it takes no keys.
    pub fn chip_up(&self) -> bool {
        self.video && self.shown.first().is_some_and(|e| e.ready.is_some())
    }

    pub fn drawer_ready(&self) -> bool {
        self.drawer_ready
    }

    pub fn camera_up(&self) -> bool {
        self.camera_up
    }

    /// New notifications of the hub (`Changed::posted`).
    pub fn posted(&mut self, notes: &[Note], now: u64) {
        for n in notes {
            if let Some(e) = cards::from_note(n, &self.cfg, now) {
                self.take(e, now);
            }
        }
    }

    fn take(&mut self, e: Entry, now: u64) {
        self.queue.offer(e, &self.cfg, now);
        self.dirty = true;
    }

    /// The helper's topic `ready` changed: a title that is new, and was published a moment ago, is a card; several that come together are one.
    pub fn ready(&mut self, data: &Value, now: u64) {
        let (chip, titles) = ready::parse(data);
        if chip != self.ready_chip {
            self.ready_chip = chip;
            self.dirty = true;
        }
        let present: HashSet<&str> = titles.iter().map(|t| t.id.as_str()).collect();
        self.ready_seen.retain(|id, _| present.contains(id.as_str()));
        let mut fresh = Vec::new();
        for t in titles {
            if self.ready_seen.get(&t.id).is_some_and(|rev| *rev >= t.rev) {
                continue;
            }
            self.ready_seen.insert(t.id.clone(), t.rev);
            if t.fresh(now) {
                fresh.push(t);
            }
        }
        if fresh.is_empty() {
            return;
        }
        if let Some(e) = self.queue.ready_batch(now) {
            let card = e.ready.as_mut().expect("a ready entry");
            for t in fresh {
                match card.titles.iter_mut().find(|o| o.id == t.id) {
                    Some(o) => *o = t,
                    None => card.titles.push(t),
                }
            }
            e.title = card.featured().title.clone();
            self.dirty = true;
        } else if let Some(e) = cards::from_ready(fresh, &self.cfg, now) {
            self.take(e, now);
        }
    }

    /// The hub's notifications changed: a record the plugin ended (or that expired) takes its card with it.
    pub fn reconcile(&mut self, notes: &[Note]) {
        let present: HashSet<String> = notes.iter().map(|n| format!("n:{}/{}", n.plugin_id, n.id)).collect();
        if self.queue.reconcile("note", &present) {
            self.dirty = true;
        }
    }

    /// The hub's cards changed: those at the `ringing` priority are cards of the queue while they exist.
    pub fn sync_cards(&mut self, hub_cards: &[Card], now: u64) {
        let mut present = HashSet::new();
        for c in hub_cards {
            let Some(e) = cards::from_card(c, &self.cfg, now) else { continue };
            // one that started ringing long ago and was there before this surface is not news
            if c.created_at > 0.0 && now as f64 / 1000.0 - c.created_at > 120.0 && self.queue.find(&e.key).is_none() {
                continue;
            }
            present.insert(e.key.clone());
            if matches!(self.queue.offer(e, &self.cfg, now), Offer::New | Offer::Updated) {
                self.dirty = true;
            }
        }
        if self.queue.reconcile("card", &present) {
            self.dirty = true;
        }
    }

    /// The camera pop-up showed a card of this kind: a doorbell record of the same ring is not a second card.
    pub fn camera_shown(&mut self, kind: &str, now: u64) {
        self.queue.camera_shown(kind, &self.cfg, now);
        self.dirty = true;
    }

    pub fn needs_refresh(&self, now: u64) -> bool {
        self.dirty || (self.wake_at > 0 && now >= self.wake_at)
    }

    /// Looks at the queue again: what shows now, whether the keys are the top card's, when to look next. `room` is the column's room: where its
    /// first card may start and where its last may end (the placement's zone, less the camera's card when that is up, wherever the column is
    /// anchored), `height_of` a card's height as it is drawn.
    pub fn refresh(&mut self, room: (f64, f64), height_of: &mut dyn FnMut(&Entry) -> f64, now: u64) {
        self.dirty = false;
        let mut ctx = Ctx { dnd: self.dnd, camera: self.camera_up, video: self.video, chip: self.ready_chip, top: room.0, limit: room.1, height_of };
        let sel = self.queue.select(&mut ctx, &self.cfg, now);
        self.shown = sel.visible.iter().filter_map(|k| self.queue.find(k).cloned()).collect();
        self.armed = self.queue.armed(&sel.visible, &self.cfg, now);
        self.wake_at = sel.wake_at;
    }

    /// The cards on the screen, top first.
    pub fn shown(&self) -> &[Entry] {
        &self.shown
    }

    /// Something waits or shows (the queue is not empty).
    pub fn pending(&self) -> bool {
        !self.queue.list().is_empty()
    }

    pub fn armed(&self) -> bool {
        self.armed && !self.shown.is_empty() && !self.chip_up()
    }

    /// The keys the cards take by name while an app has the focus.
    pub fn takes(&self) -> Vec<&'static str> {
        if self.armed() { vec!["ok", "back"] } else { Vec::new() }
    }

    pub fn take_intents(&mut self) -> Vec<Intent> {
        std::mem::take(&mut self.intents)
    }

    /// A press of OK or Back: true when it was the top card's (the key is not the app's).
    pub fn key(&mut self, name: &str, now: u64, out: &mut Vec<Effect>) -> bool {
        if !self.armed() {
            return false;
        }
        let Some(top) = self.shown.first().cloned() else { return false };
        match name {
            "back" => {
                self.dismiss(&top, now);
                true
            }
            // where a hold snoozes, OK is decided on its release
            "ok" if top.ready.as_ref().is_some_and(|r| !r.test()) && self.can_snooze => {
                self.ok.press(now, HOLD_MS);
                self.pressed = Some(top.key.clone());
                true
            }
            "ok" if top.ready.is_some() => {
                self.open_ready(&top, now);
                true
            }
            "ok" => {
                let ok = cards::ok_of(&top, self.drawer_ready);
                self.dismiss(&top, now);
                match ok.action {
                    Some(a) => {
                        let action = a.get("action").and_then(Value::as_str).unwrap_or("").to_string();
                        if !action.is_empty() {
                            let body = a.get("target").and_then(Value::as_str).map_or_else(|| json!({}), |t| json!({"target": t}));
                            out.push(Effect::Post { path: format!("/v1/plugins/{}/actions/{action}", top.plugin_id), body });
                        }
                    }
                    None if self.drawer_ready => self.intents.push(Intent::OpenDrawer),
                    None => {}
                }
                true
            }
            _ => false,
        }
    }

    /// The release of OK: a tap on a Ready to watch card opens its title, after a hold it is nothing more.
    pub fn key_up(&mut self, name: &str, now: u64) {
        if name != "ok" || self.ok.release() != Released::Tap {
            return;
        }
        if let Some(e) = self.pressed.take().and_then(|k| self.shown.iter().find(|e| e.key == k).cloned()) {
            self.open_ready(&e, now);
        }
    }

    /// The timers: the hold of OK that asks for the snooze sheet.
    pub fn tick(&mut self, now: u64) {
        if !self.ok.tick(now) {
            return;
        }
        if let Some(e) = self.pressed.take().and_then(|k| self.shown.iter().find(|e| e.key == k).cloned()) {
            let who = e.ready.as_ref().and_then(|r| r.featured().who()).unwrap_or("").to_string();
            self.intents.push(Intent::SnoozeReady { who });
            self.dismiss(&e, now);
        }
    }

    /// OK on a Ready to watch card: Marquee opens on the title (the Settings page's test opens nothing), and the card is done.
    fn open_ready(&mut self, e: &Entry, now: u64) {
        if let Some(r) = e.ready.as_ref().filter(|r| !r.test()) {
            self.intents.push(Intent::Launch { app: ready::MARQUEE.into(), params: r.featured().open() });
        }
        self.dismiss(e, now);
    }

    fn dismiss(&mut self, e: &Entry, now: u64) {
        self.queue.dismiss(&e.key, now);
        self.dirty = true;
    }

    pub fn due_at(&self) -> Option<u64> {
        if self.dirty { Some(0) } else { [(self.wake_at > 0).then_some(self.wake_at), self.ok.due_at()].into_iter().flatten().min() }
    }

    pub fn state(&self) -> Value {
        json!({
            "shown": self.shown.iter().map(cards::entry_json).collect::<Vec<_>>(),
            "armed": self.armed(),
            "pending": self.pending(),
            "dnd": self.dnd,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T0: u64 = 1_800_000_000_000;

    fn note(id: &str, kind: &str) -> Note {
        Note {
            plugin_id: "ha".into(),
            plugin: "Home Assistant".into(),
            id: id.into(),
            channel: "ha".into(),
            channel_title: "Home Assistant".into(),
            channel_icon: "base.icons/home".into(),
            revision: 1,
            received_at: 1.0,
            expires_at: 0.0,
            title: "Low battery".into(),
            body: "Door sensor is at 5 %".into(),
            actions: vec![json!({"id": "clear", "label": "Clear", "action": "clear"})],
            kind: kind.into(),
            level: String::new(),
            privacy: String::new(),
            score: Value::Null,
            importance: String::new(),
            channel_kind: String::new(),
        }
    }

    fn refresh(o: &mut Overlay, now: u64) {
        o.refresh((134.0, 810.0), &mut |_| 150.0, now);
    }

    #[test]
    fn a_posted_notification_is_a_card_whose_keys_are_the_apps_for_the_first_600_ms() {
        let mut o = Overlay::new(&json!({}));
        o.posted(&[note("n1", "")], T0);
        assert!(o.needs_refresh(T0));
        refresh(&mut o, T0);
        assert_eq!(o.shown().len(), 1);
        assert!(!o.armed() && o.takes().is_empty(), "a press made as it arrived was meant for the app");
        let mut fx = Vec::new();
        assert!(!o.key("back", T0 + 100, &mut fx));
        assert_eq!(o.due_at(), Some(T0 + 600), "it looks again when the keys become the card's");
        refresh(&mut o, T0 + 600);
        assert!(o.armed());
        assert_eq!(o.takes(), vec!["ok", "back"]);
    }

    #[test]
    fn ok_runs_the_first_action_back_dismisses_and_a_dismissed_record_is_not_shown_again() {
        let mut o = Overlay::new(&json!({}));
        o.posted(&[note("n1", "")], T0);
        refresh(&mut o, T0);
        refresh(&mut o, T0 + 700);
        let mut fx = Vec::new();
        assert!(o.key("ok", T0 + 800, &mut fx));
        assert_eq!(fx, vec![Effect::Post { path: "/v1/plugins/ha/actions/clear".into(), body: json!({}) }]);
        refresh(&mut o, T0 + 800);
        assert!(o.shown().is_empty());
        o.posted(&[note("n1", "")], T0 + 900);
        refresh(&mut o, T0 + 900);
        assert!(o.shown().is_empty(), "the same revision is not news again");
        let mut changed = note("n1", "");
        changed.revision = 2;
        o.posted(&[changed], T0 + 1000);
        refresh(&mut o, T0 + 1000);
        assert_eq!(o.shown().len(), 1, "a changed record is");
        refresh(&mut o, T0 + 1700);
        assert!(o.key("back", T0 + 1800, &mut fx));
        assert!(fx.len() == 1, "back runs nothing");
    }

    #[test]
    fn ok_on_a_card_without_an_action_opens_the_drawer_when_it_can_and_only_dismisses_otherwise() {
        let mut plain = note("n2", "");
        plain.actions.clear();
        let mut o = Overlay::new(&json!({}));
        o.set_drawer_ready(true);
        o.posted(&[plain.clone()], T0);
        refresh(&mut o, T0);
        refresh(&mut o, T0 + 700);
        let mut fx = Vec::new();
        assert!(o.key("ok", T0 + 800, &mut fx));
        assert!(fx.is_empty());
        assert_eq!(o.take_intents(), vec![Intent::OpenDrawer]);
        let mut p = Overlay::new(&json!({}));
        p.posted(&[plain], T0);
        refresh(&mut p, T0);
        refresh(&mut p, T0 + 700);
        assert!(p.key("ok", T0 + 800, &mut fx));
        assert!(p.take_intents().is_empty());
    }

    #[test]
    fn nothing_shows_while_the_host_is_busy_and_what_waits_comes_back() {
        let mut o = Overlay::new(&json!({}));
        o.set_dnd(true);
        o.posted(&[note("n1", "")], T0);
        refresh(&mut o, T0);
        assert!(o.shown().is_empty() && o.pending());
        o.set_dnd(false);
        refresh(&mut o, T0 + 2_000);
        assert_eq!(o.shown().len(), 1);
    }

    #[test]
    fn a_record_the_plugin_ended_takes_its_card_and_a_record_posted_again_is_news() {
        let mut o = Overlay::new(&json!({}));
        o.posted(&[note("n1", "")], T0);
        refresh(&mut o, T0);
        refresh(&mut o, T0 + 700);
        let mut fx = Vec::new();
        o.key("back", T0 + 800, &mut fx);
        o.reconcile(&[]);
        o.posted(&[note("n1", "")], T0 + 900);
        refresh(&mut o, T0 + 900);
        assert_eq!(o.shown().len(), 1, "gone from the hub, so forgotten as dismissed");
        o.reconcile(&[]);
        refresh(&mut o, T0 + 950);
        assert!(o.shown().is_empty() && !o.pending());
    }

    #[test]
    fn a_ringing_card_is_a_card_while_it_exists_and_an_old_one_is_not_news() {
        let ring = |id: &str, created: f64| Card {
            plugin_id: "timers".into(),
            plugin: "Timers".into(),
            id: id.into(),
            revision: 1,
            created_at: created,
            expires_at: 0.0,
            priority: "ringing".into(),
            content: json!({"title": "Pasta", "detail": "Time's up", "kind": "timer", "icon": "timer"}),
            actions: vec![json!({"id": "stop", "label": "Stop", "action": "stop"})],
        };
        let mut o = Overlay::new(&json!({}));
        o.sync_cards(&[ring("t1", T0 as f64 / 1000.0 - 5.0), ring("old", T0 as f64 / 1000.0 - 600.0)], T0);
        refresh(&mut o, T0);
        assert_eq!(o.shown().len(), 1);
        assert_eq!(o.shown()[0].title, "Pasta");
        o.sync_cards(&[], T0 + 1000);
        refresh(&mut o, T0 + 1000);
        assert!(o.shown().is_empty(), "the plugin ended it");
    }

    #[test]
    fn the_camera_popup_has_the_top_and_a_doorbell_it_showed_is_not_a_second_card() {
        let mut o = Overlay::new(&json!({}));
        o.camera_shown("doorbell", T0);
        let mut bell = note("d1", "doorbell");
        bell.channel = "doorbell".into();
        o.posted(&[bell], T0 + 2_000);
        refresh(&mut o, T0 + 2_000);
        assert!(o.shown().is_empty(), "folded into the camera's card");
        let mut seen = Vec::new();
        o.set_camera(true);
        o.posted(&[note("n9", "timer")], T0 + 3_000);
        o.refresh((134.0 + 469.0 + 16.0, 810.0), &mut |e| {
            seen.push(e.key.clone());
            150.0
        }, T0 + 3_000);
        assert_eq!(o.shown().len(), 1, "one slot beside the window");
        assert!(!seen.is_empty(), "the heights were asked for");
    }

    fn ready_topic(items: Value) -> Value {
        json!({"chip": true, "items": items})
    }

    fn title(id: &str, rev: u64, by: &[&str], pub_at: u64) -> Value {
        json!({"id": id, "rev": rev, "kind": "movie", "title": id, "ratingKey": "42", "tmdb": 7, "by": by, "pubAt": pub_at})
    }

    #[test]
    fn a_ready_title_is_news_once_and_not_when_it_was_published_before_this_screen_came() {
        let mut o = Overlay::new(&json!({}));
        o.ready(&ready_topic(json!([title("old", 1, &["Sam"], T0 - 120_000)])), T0);
        refresh(&mut o, T0);
        assert!(o.shown().is_empty(), "published two minutes ago");
        o.ready(&ready_topic(json!([title("new", 1, &["Sam"], T0)])), T0);
        refresh(&mut o, T0);
        assert_eq!(o.shown().len(), 1);
        let mut fx = Vec::new();
        refresh(&mut o, T0 + 700);
        assert!(o.key("back", T0 + 800, &mut fx));
        refresh(&mut o, T0 + 800);
        o.ready(&ready_topic(json!([title("new", 1, &["Sam"], T0)])), T0 + 900);
        refresh(&mut o, T0 + 900);
        assert!(o.shown().is_empty(), "the same revision is not news again");
        o.ready(&ready_topic(json!([title("new", 2, &["Sam"], T0 + 1000)])), T0 + 1000);
        refresh(&mut o, T0 + 1000);
        assert_eq!(o.shown().len(), 1, "a title whose revision moved is");
    }

    #[test]
    fn titles_that_arrive_together_share_a_card_and_later_ones_are_cards_of_their_own() {
        let mut o = Overlay::new(&json!({}));
        o.ready(&ready_topic(json!([title("a", 1, &["Sam"], T0)])), T0);
        refresh(&mut o, T0);
        o.ready(&ready_topic(json!([title("a", 1, &["Sam"], T0), title("b", 1, &["Isabel"], T0 + 1000)])), T0 + 1000);
        refresh(&mut o, T0 + 1000);
        assert_eq!(o.shown().len(), 1);
        assert_eq!(o.shown()[0].ready.as_ref().unwrap().titles.len(), 2);
        o.ready(&ready_topic(json!([title("c", 1, &["Sam"], T0 + 9000)])), T0 + 9000);
        refresh(&mut o, T0 + 9000);
        assert_eq!(o.shown().len(), 2, "after the first has stood a while a new one is its own card");
    }

    #[test]
    fn ok_on_a_ready_card_opens_marquee_on_the_title_and_held_asks_to_snooze_that_requester() {
        let mut o = Overlay::new(&json!({}));
        o.set_can_snooze(true);
        o.ready(&ready_topic(json!([title("a", 1, &["Sam"], T0)])), T0);
        refresh(&mut o, T0);
        refresh(&mut o, T0 + 700);
        let mut fx = Vec::new();
        assert!(o.key("ok", T0 + 800, &mut fx));
        o.key_up("ok", T0 + 900);
        refresh(&mut o, T0 + 900);
        assert!(o.shown().is_empty(), "a tap opens the title and ends the card");
        let launch = o.take_intents();
        assert!(matches!(&launch[..], [Intent::Launch { app, params }] if app == "com.beb.plxnative" && params["open"]["plex"]["ratingKey"] == "42"), "{launch:?}");
        o.ready(&ready_topic(json!([title("b", 1, &["Isabel"], T0 + 5000)])), T0 + 5000);
        refresh(&mut o, T0 + 5000);
        refresh(&mut o, T0 + 5700);
        assert!(o.key("ok", T0 + 5800, &mut fx));
        assert!(o.due_at().is_some_and(|d| d <= T0 + 5800 + HOLD_MS), "it looks again when the hold is up");
        o.tick(T0 + 5800 + HOLD_MS);
        o.key_up("ok", T0 + 5800 + HOLD_MS + 50);
        assert_eq!(o.take_intents(), vec![Intent::SnoozeReady { who: "Isabel".into() }], "a hold is not also a tap");
    }

    #[test]
    fn over_video_the_chip_takes_no_keys_and_without_the_chip_the_notice_waits_for_the_video_to_end() {
        let mut o = Overlay::new(&json!({}));
        o.set_video(true);
        o.ready(&ready_topic(json!([title("a", 1, &["Sam"], T0)])), T0);
        refresh(&mut o, T0);
        refresh(&mut o, T0 + 700);
        assert_eq!(o.shown().len(), 1);
        assert!(!o.armed() && o.takes().is_empty(), "the chip is not asked anything");
        let mut quiet = Overlay::new(&json!({}));
        quiet.set_video(true);
        quiet.ready(&json!({"chip": false, "items": [title("a", 1, &["Sam"], T0)]}), T0);
        refresh(&mut quiet, T0);
        assert!(quiet.shown().is_empty(), "the chip is off: it waits");
        quiet.set_video(false);
        refresh(&mut quiet, T0 + 1000);
        assert_eq!(quiet.shown().len(), 1, "and comes when the video ends");
    }
}
