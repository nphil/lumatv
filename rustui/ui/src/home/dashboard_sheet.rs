//! The dashboards sheets of Home, on the pop-up scaffold ([`super::popup`]): the list of the profile's dashboards (OK on one switches to it,
//! the buttons under the list make, rename and remove), the New dashboard sheet (blank or a copy of this one, a name) and the question before a
//! removal. This module is pure: [`Sheet`] says what shows and what a key or the pointer asks of the helper (`/v1/profiles/dashboards`), and the
//! model sends it and tells the sheet what came back.

use super::dashboard::{self, Guard};
use super::onhome::layout::Metrics;
use super::popup::{self, Ask, Btn, Head, LIST_WINDOW, Row, Spec, State};
use crate::kit::segmented::Label;
use serde_json::{Value, json};

/// The helper keeps this many dashboards for a profile at the most.
const MAX: usize = 8;
const NAME_ASKED: &str = "Enter a name with 1–32 characters.";

/// What the keyboard is asked a name for.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Naming {
    Rename(String),
    New,
}

#[derive(Clone, Debug, PartialEq)]
enum Step {
    /// The helper has not answered yet.
    Reading,
    List,
    /// `from_list`: Back goes to the list, else it puts the sheet away (it was opened from the editor's "+").
    New { copy: bool, name: String, from_list: bool },
    /// The question before a removal, for the dashboard with this id.
    Remove(String),
}

/// What a request in flight was for.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Sent {
    Read,
    Switch(String),
    Rename,
    Remove,
    Create(String),
}

/// What the model has to do after a key or a press.
#[derive(Debug, PartialEq)]
pub(super) enum Out {
    Nothing,
    Close,
    /// Ask the keyboard for a name.
    Name { prompt: String, text: String },
    Send(Value, Sent),
}

/// The dashboard Home now stands on, after a switch or a creation.
pub(super) struct Made {
    pub guard: Guard,
    pub active: String,
    pub layout: Value,
}

pub(super) enum After {
    Stay,
    /// The revision moved under the sheet: read again.
    Reread,
    /// The sheet is put away with this said.
    Failed(&'static str),
    Done { toast: String, made: Made },
}

pub(super) struct Sheet {
    step: Step,
    /// Where the sheet goes once the first read has come: the list, or New dashboard.
    first: Step,
    guard: Option<Guard>,
    entries: Vec<(String, String)>,
    active: String,
    /// The dashboard that Rename and Remove act on: the entry the cursor or the pointer was last on.
    front: usize,
    pub state: State,
    pub sent: Option<(u64, Sent)>,
    notice: Option<String>,
    pub naming: Option<Naming>,
    /// What a blank dashboard is made of: the dock of the Home the sheet opened over.
    blank: Value,
}

impl Sheet {
    pub fn new(blank: Value, new: bool) -> Self {
        let first = if new { Step::New { copy: false, name: String::new(), from_list: false } } else { Step::List };
        let mut s = Self { step: Step::Reading, first, guard: None, entries: Vec::new(), active: String::new(), front: 0, state: State::default(), sent: None, notice: None, naming: None, blank };
        s.reset();
        s
    }

    fn name_of(&self, id: &str) -> &str {
        self.entries.iter().find(|(i, _)| i == id).map_or("", |(_, n)| n)
    }

    /// "Dashboard 3": the first number that names none of them.
    fn fresh_name(&self) -> String {
        (self.entries.len() + 1..).map(|n| format!("Dashboard {n}")).find(|n| !self.entries.iter().any(|(_, e)| e.eq_ignore_ascii_case(n))).unwrap_or_default()
    }

    /// Whether the entry in front is the one in use.
    fn front_in_use(&self) -> bool {
        self.entries.get(self.front).is_some_and(|(id, _)| *id == self.active)
    }

    /// The buttons under the list, by what they do: removal is not offered for the dashboard in use, nor making one when the helper's room is full.
    fn buttons(&self) -> Vec<&'static str> {
        let mut b = Vec::new();
        if self.entries.len() < MAX {
            b.push("new");
        }
        b.push("rename");
        if !self.front_in_use() {
            b.push("remove");
        }
        b
    }

    pub fn spec(&self) -> Spec {
        let act = |id: &str, label: &str, danger: bool| Row::Action { id: id.into(), label: label.into(), danger };
        let bar = |id: &str, buttons: Vec<Btn>| Row::Bar { id: id.into(), buttons, choice: None, rule: true };
        let btn = |label: &str, glyph: &'static str| Btn { label: label.into(), glyph, on: false };
        let (glyph, name, line, rows) = match &self.step {
            Step::Reading => ("layout-grid", "Dashboards".to_owned(), String::new(), vec![Row::Note("Reading dashboards…".into())]),
            Step::List => {
                let items = self.entries.iter().map(|(id, name)| (name.clone(), if *id == self.active { "In use".to_owned() } else { String::new() })).collect();
                let buttons = self.buttons().into_iter().map(|b| match b {
                    "new" => btn("New dashboard", "plus"),
                    "rename" => btn("Rename", "type"),
                    _ => btn("Remove", "trash-2"),
                }).collect();
                ("layout-grid", "Dashboards".to_owned(), format!("{} of {MAX}", self.entries.len()), vec![Row::List { id: "list".into(), items }, bar("bar", buttons)])
            }
            Step::New { copy, name, .. } => (
                "plus",
                "New dashboard".to_owned(),
                String::new(),
                vec![
                    Row::Segments { id: "start".into(), title: "Start with".into(), labels: Label::words(&["Blank".to_owned(), "Copy of this one".to_owned()]), chosen: Some(usize::from(*copy)), on_move: true },
                    act("name", &format!("Name: {name}"), false),
                    bar("foot", vec![btn("Create", "check"), btn("Cancel", "x")]),
                ],
            ),
            Step::Remove(id) => ("trash-2", format!("Remove “{}”?", self.name_of(id)), "Only this dashboard goes.".to_owned(), vec![act("keep", "Keep it", false), act("remove", "Remove", true)]),
        };
        Spec { head: Head { glyph: glyph.into(), tint: None, name, line, picture: None }, rows, notice: self.notice.clone() }
    }

    /// A new step, or new rows: the cursor starts again on the sheet's first control, in the list on the entry in front.
    fn reset(&mut self) {
        let spec = self.spec();
        self.state = State::new(&spec);
        if matches!(self.step, Step::List) {
            self.stand_on(self.front);
        }
    }

    fn stand_on(&mut self, entry: usize) {
        self.state.cursor = entry;
        self.state.window = self.state.window.min(entry).max((entry + 1).saturating_sub(LIST_WINDOW));
    }

    fn on_list(&self, spec: &Spec) -> bool {
        self.state.at(spec).is_some_and(|i| matches!(spec.rows[i], Row::List { .. }))
    }

    /// The sheet's reading of the helper: the entries, the one in use and the revision to write against.
    fn take(&mut self, doc: &Value) {
        self.guard = Some(Guard::of(doc));
        self.active = dashboard::text(doc, "active").to_owned();
        self.entries = dashboard::list(doc).iter().map(|d| (dashboard::text(d, "id").to_owned(), dashboard::text(d, "name").to_owned())).collect();
        self.front = self.front.min(self.entries.len().saturating_sub(1));
    }

    pub fn key(&mut self, m: &Metrics, name: &str) -> Out {
        let name = if name == "menu" { "back" } else { name };
        self.notice = None;
        let spec = self.spec();
        let was_list = self.on_list(&spec);
        let ask = self.state.key(&spec, name);
        let spec = self.spec();
        let now_list = self.on_list(&spec);
        if now_list && !was_list {
            self.stand_on(self.front);
        } else if now_list && matches!(self.step, Step::List) {
            self.front = self.state.cursor.min(self.entries.len().saturating_sub(1));
        }
        self.asked(m, ask)
    }

    pub fn press(&mut self, m: &Metrics, x: f32, y: f32) -> Out {
        self.notice = None;
        let spec = self.spec();
        let lay = popup::layout(m, &spec, self.state.top);
        let ask = self.state.press(&spec, &lay, x, y);
        self.asked(m, ask)
    }

    /// The pointer is over (`x`, `y`): over an entry of the list it is the one Rename and Remove act on. Whether the sheet looks different.
    pub fn hover(&mut self, m: &Metrics, x: f32, y: f32) -> bool {
        let spec = self.spec();
        let lay = popup::layout(m, &spec, self.state.top);
        let changed = self.state.hover(&spec, &lay, x, y);
        if let Some((row, Some(cell))) = self.state.hover
            && matches!(self.step, Step::List)
            && matches!(spec.rows.get(row), Some(Row::List { .. }))
        {
            let to = (self.state.window + cell).min(self.entries.len().saturating_sub(1));
            if to != self.front {
                self.front = to;
                return true;
            }
        }
        changed
    }

    fn asked(&mut self, m: &Metrics, ask: Option<Ask>) -> Out {
        match ask {
            None => {
                let spec = self.spec();
                self.state.reveal(m, &spec);
                Out::Nothing
            }
            Some(Ask::Close) => self.back(),
            Some(Ask::Pick { id, index }) => self.picked(&id, index),
            Some(_) => Out::Nothing,
        }
    }

    fn back(&mut self) -> Out {
        match self.step {
            Step::List | Step::Reading | Step::New { from_list: false, .. } => Out::Close,
            Step::New { .. } | Step::Remove(_) => {
                self.step = Step::List;
                self.reset();
                Out::Nothing
            }
        }
    }

    fn picked(&mut self, id: &str, index: usize) -> Out {
        let Some(guard) = self.guard.clone() else { return Out::Nothing };
        let step = self.step.clone();
        match (&step, id) {
            (Step::List, "list") => match self.entries.get(index).cloned() {
                Some((id, _)) if id == self.active => Out::Close,
                Some((id, name)) => self.send(guard.body("activate", &id), Sent::Switch(name)),
                None => Out::Nothing,
            },
            (Step::List, "bar") => match self.buttons().get(index) {
                Some(&"new") => {
                    self.step = Step::New { copy: false, name: self.fresh_name(), from_list: true };
                    self.reset();
                    Out::Nothing
                }
                Some(&"rename") => match self.entries.get(self.front).cloned() {
                    Some((id, name)) => {
                        self.naming = Some(Naming::Rename(id));
                        Out::Name { prompt: format!("Rename {name}"), text: name }
                    }
                    None => Out::Nothing,
                },
                Some(&"remove") => {
                    if let Some((id, _)) = self.entries.get(self.front) {
                        self.step = Step::Remove(id.clone());
                        self.reset();
                    }
                    Out::Nothing
                }
                _ => Out::Nothing,
            },
            (Step::New { .. }, "start") => {
                if let Step::New { copy, .. } = &mut self.step {
                    *copy = index == 1;
                }
                Out::Nothing
            }
            (Step::New { name, .. }, "name") => {
                self.naming = Some(Naming::New);
                Out::Name { prompt: "Dashboard name".into(), text: name.clone() }
            }
            (Step::New { copy, name, .. }, "foot") if index == 0 => {
                let (copy, name) = (*copy, name.trim().to_owned());
                if !dashboard::name_ok(&name) {
                    self.notice = Some(NAME_ASKED.into());
                    return Out::Nothing;
                }
                let mut body = guard.body("save", "");
                body["name"] = json!(name);
                body["activate"] = json!(true);
                // a copy is made by the helper from the working layout, widget settings and all; a blank one is the dock alone
                if !copy {
                    body["layout"] = self.blank.clone();
                }
                self.send(body, Sent::Create(name))
            }
            (Step::New { .. }, "foot") => self.back(),
            (Step::Remove(_), "keep") => self.back(),
            (Step::Remove(id), "remove") => {
                let body = guard.body("delete", id);
                self.send(body, Sent::Remove)
            }
            _ => Out::Nothing,
        }
    }

    /// One request at a time: the sheet waits for the answer.
    fn send(&mut self, body: Value, sent: Sent) -> Out {
        if self.sent.is_some() {
            return Out::Nothing;
        }
        Out::Send(body, sent)
    }

    /// The keyboard gave a name.
    pub fn named(&mut self, text: &str) -> Out {
        let Some(naming) = self.naming.take() else { return Out::Nothing };
        let name = text.trim();
        if !dashboard::name_ok(name) {
            self.notice = Some(NAME_ASKED.into());
            return Out::Nothing;
        }
        match (naming, &mut self.step, &self.guard) {
            (Naming::New, Step::New { name: shown, .. }, _) => {
                *shown = name.to_owned();
                Out::Nothing
            }
            (Naming::Rename(id), _, Some(guard)) => {
                let mut body = guard.body("save", &id);
                body["name"] = json!(name);
                self.send(body, Sent::Rename)
            }
            _ => Out::Nothing,
        }
    }

    /// The helper answered the request the sheet had out; `who` is the person at the TV.
    pub fn answered(&mut self, sent: Sent, status: u16, data: &Value, who: (&str, Option<u64>)) -> After {
        let Some(doc) = (status == 200).then(|| dashboard::document(data, who.0, who.1)).flatten() else {
            let code = data.pointer("/error/code").and_then(Value::as_str);
            let said = dashboard::error(status, data);
            if matches!(sent, Sent::Read) || code == Some("profile_changed") {
                return After::Failed(said);
            }
            self.notice = Some(said.into());
            if matches!(sent, Sent::Remove) {
                self.step = Step::List;
            }
            self.reset();
            return if code == Some("stale_revision") { After::Reread } else { After::Stay };
        };
        let first = matches!(sent, Sent::Read) && matches!(self.step, Step::Reading);
        self.take(doc);
        let made = || {
            let active = dashboard::text(doc, "active");
            Made { guard: Guard::of(doc), active: active.to_owned(), layout: dashboard::find(doc, active).and_then(|d| d.get("layout")).cloned().unwrap_or(Value::Null) }
        };
        match sent {
            Sent::Switch(name) => return After::Done { toast: format!("Dashboard: {name}"), made: made() },
            Sent::Create(name) => return After::Done { toast: format!("New dashboard: {name}"), made: made() },
            Sent::Rename | Sent::Remove => {
                self.step = Step::List;
                if matches!(sent, Sent::Remove) {
                    self.notice = Some("Dashboard removed.".into());
                }
            }
            Sent::Read => {}
        }
        if first {
            self.step = self.first.clone();
            let fresh = self.fresh_name();
            if let Step::New { name, .. } = &mut self.step {
                *name = fresh;
            }
            self.front = self.entries.iter().position(|(id, _)| *id == self.active).unwrap_or(0);
        }
        self.reset();
        After::Stay
    }
}

/// What a blank dashboard starts from: the dock of `layout`, placed as it is there.
pub(super) fn blank(layout: &Value) -> Value {
    let mut draft = dashboard::changed_widgets(layout);
    if let Some(widgets) = draft.get_mut("widgets").and_then(Value::as_array_mut) {
        widgets.retain(|w| w.get("type").and_then(Value::as_str) == Some("dock"));
    }
    draft
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m() -> Metrics {
        Metrics::nominal(1.0)
    }

    fn doc(active: &str, names: &[(&str, &str)]) -> Value {
        json!({"ok": true, "data": {"profile": "ana", "profileCreated": 7, "active": active, "revision": "r1",
            "dashboards": names.iter().map(|(id, n)| json!({"id": id, "name": n, "layout": {"widgets": []}})).collect::<Vec<_>>()}})
    }

    fn read(new: bool) -> Sheet {
        let mut s = Sheet::new(json!({"widgets": [{"id": "dock", "type": "dock"}]}), new);
        let d = doc("home", &[("home", "Home"), ("dashboard-2", "Movies")]);
        assert!(matches!(s.answered(Sent::Read, 200, &d, ("ana", Some(7))), After::Stay));
        s
    }

    fn keys(s: &mut Sheet, names: &[&str]) -> Out {
        names.iter().map(|k| s.key(&m(), k)).last().unwrap()
    }

    #[test]
    fn the_list_opens_on_the_dashboard_in_use_and_ok_on_another_switches() {
        let mut s = read(false);
        assert_eq!(s.state.cursor, 0);
        assert_eq!(s.key(&m(), "ok"), Out::Close, "OK on the one in use puts the sheet away");
        let Out::Send(body, Sent::Switch(name)) = keys(&mut s, &["down", "ok"]) else { panic!("a switch") };
        assert_eq!((name.as_str(), body["action"].as_str(), body["id"].as_str(), body["revision"].as_str()), ("Movies", Some("activate"), Some("dashboard-2"), Some("r1")));
    }

    #[test]
    fn remove_is_not_offered_for_the_dashboard_in_use_and_asks_before_it_removes() {
        let mut s = read(false);
        let labels = |s: &Sheet| s.spec().rows.iter().find_map(|r| if let Row::Bar { buttons, .. } = r { Some(buttons.iter().map(|b| b.label.clone()).collect::<Vec<_>>()) } else { None }).unwrap();
        assert_eq!(labels(&s), ["New dashboard", "Rename"]);
        keys(&mut s, &["down"]);
        assert_eq!(labels(&s), ["New dashboard", "Rename", "Remove"], "the entry in front is another");
        // down to the buttons and along to Remove: the list's entry stays the one acted on
        assert_eq!(keys(&mut s, &["down", "right", "right", "ok"]), Out::Nothing);
        assert_eq!(s.spec().head.name, "Remove “Movies”?");
        assert_eq!(keys(&mut s, &["ok"]), Out::Nothing, "Keep it is in front and goes back to the list");
        assert!(matches!(s.step, Step::List));
        keys(&mut s, &["down", "right", "right", "ok", "down"]);
        let Out::Send(body, Sent::Remove) = s.key(&m(), "ok") else { panic!("the removal") };
        assert_eq!((body["action"].as_str(), body["id"].as_str()), (Some("delete"), Some("dashboard-2")));
    }

    #[test]
    fn a_new_dashboard_is_blank_or_a_copy_with_a_name_the_keyboard_gave() {
        let mut s = read(true);
        assert!(matches!(&s.step, Step::New { name, copy: false, from_list: false } if name == "Dashboard 3"));
        let Out::Name { text, .. } = keys(&mut s, &["down", "ok"]) else { panic!("the keyboard") };
        assert_eq!(text, "Dashboard 3");
        assert_eq!(s.named("  "), Out::Nothing);
        assert_eq!(s.notice.as_deref(), Some(NAME_ASKED), "an empty name is not taken");
        s.naming = Some(Naming::New);
        s.named(" Evening ");
        let Out::Send(blank_body, Sent::Create(name)) = keys(&mut s, &["down", "ok"]) else { panic!("create") };
        assert_eq!((name.as_str(), blank_body["activate"].as_bool(), blank_body["id"].as_str()), ("Evening", Some(true), Some("")));
        assert_eq!(blank_body["layout"], json!({"widgets": [{"id": "dock", "type": "dock"}]}));
        let mut c = read(true);
        keys(&mut c, &["right"]);
        let Out::Send(copy_body, _) = keys(&mut c, &["down", "down", "ok"]) else { panic!("create") };
        assert!(copy_body.get("layout").is_none(), "the helper copies the working layout itself");
        assert_eq!(c.key(&m(), "back"), Out::Close, "from the editor's menu Back puts the sheet away");
    }

    #[test]
    fn a_refused_step_keeps_the_sheet_and_a_moved_revision_is_read_again() {
        let mut s = read(false);
        let dup = json!({"ok": false, "error": {"code": "duplicate_name"}});
        assert!(matches!(s.answered(Sent::Rename, 409, &dup, ("ana", Some(7))), After::Stay));
        assert_eq!(s.spec().notice.as_deref(), Some("A dashboard already has that name."));
        let stale = json!({"ok": false, "error": {"code": "stale_revision"}});
        assert!(matches!(s.answered(Sent::Remove, 409, &stale, ("ana", Some(7))), After::Reread));
        assert!(matches!(s.answered(Sent::Read, 409, &stale, ("ana", Some(7))), After::Failed(_)), "a list that cannot be read is not shown");
    }

    #[test]
    fn another_persons_reply_is_not_taken() {
        let mut s = Sheet::new(Value::Null, false);
        assert!(matches!(s.answered(Sent::Read, 200, &doc("home", &[("home", "Home")]), ("isabel", Some(7))), After::Failed(_)));
    }

    #[test]
    fn the_blank_dashboard_starts_from_the_dock_alone() {
        let layout = json!({"grid": {"cols": 12, "rows": 16}, "widgets": [
            {"id": "clock", "type": "clock", "col": 0, "row": 0, "span": 4, "rows": 3},
            {"id": "dock", "type": "dock", "col": 0, "row": 12, "span": 12, "rows": 4}]});
        let ids: Vec<_> = blank(&layout)["widgets"].as_array().unwrap().iter().map(|w| w["id"].as_str().unwrap().to_owned()).collect();
        assert_eq!(ids, ["dock"]);
    }
}
