//! The pop-ups of Home's editing: what one OK on an element, the "+" and its two sheets say, as specs of the pop-up scaffold ([`super::popup`]),
//! and what a key or a click in them asks of Home ([`Act`]). Pure: [`super::model`] turns an act into the editor's call or a theme patch. The Add
//! widget sheet is a row of pictures like the clock's faces, each a real card drawn small ([`super::thumbs_surface`]).
//!
//! An element's menu holds only what that element can do: a widget has Move, Resize and Remove with its own option on top (the clock's style, a
//! glass slider that applies as it moves); the dock has Move, Resize and Apps, never Remove; the top bar has no size and no move, only the date,
//! the profile's side and Wallpaper.

use super::bar_date::Place as DatePlace;
use super::calendar_card::Design;
use super::clock_card::Face;
use super::editor::{Popup, Target};
use super::grid;
use super::popup::{Ask, Btn, Head, Layout, Row, Spec, State};
use crate::kit::segmented::Label;

/// The words of the date's slider: `DatePlace::CHOICES` in order.
const DATE_WORDS: [&str; 5] = ["Centre", "Left", "Right", "Off", "Card"];
/// The size, in grid columns and rows, each type of [`grid::ADDABLE`] is drawn at on the Add widget sheet: one that a new card of it is likely to get.
pub const SHOWN: [(i64, i64); 5] = [(3, 4), (3, 4), (3, 6), (4, 6), (4, 7)];
/// The pictures of the Add widget sheet in lines of this many: three where the text is large, because the sheet may not run past the screen.
fn add_cols(scale: f32) -> usize {
    if scale >= 1.25 { 3 } else { 2 }
}

/// What the menus need to know of Home.
#[derive(Clone, Debug, PartialEq)]
pub struct Facts {
    pub target: Target,
    /// The widget's type ("clock", "dock"); empty for the top bar.
    pub kind: String,
    /// The widget's own name when it has one (a Smart home card is titled).
    pub title: String,
    /// The index into [`Face::ALL`] the chosen clock shows, and the px its content has on Home (the faces and designs are shown as that card).
    pub clock: usize,
    pub card: Option<(f32, f32)>,
    /// The index into [`Design::ALL`] the chosen calendar card shows.
    pub calendar: usize,
    pub date: DatePlace,
    pub profile_left: bool,
    /// Something was changed since editing began: "Undo changes" has something to undo.
    pub dirty: bool,
    /// The owner's text size.
    pub scale: f32,
}

/// What a key or a click in a pop-up asks of Home.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// Nothing for Home to do; the sheet may have changed and is drawn again.
    None,
    Close,
    Move,
    Resize,
    Remove,
    /// The dock's All Apps (show, hide and order).
    Apps,
    Wallpaper,
    ClockStyle(&'static str),
    CalendarDesign(&'static str),
    Date(DatePlace),
    ProfileLeft(bool),
    OpenAdd,
    OpenNewDashboard,
    Undo,
    /// Add a widget of this type at the "+" spot.
    Add(&'static str),
}

fn act_row(id: &str, label: &str, danger: bool) -> Row {
    Row::Action { id: id.into(), label: label.into(), danger }
}

/// A widget's own actions: quiet icon buttons with a short word, as the scaffold's other pop-ups have them.
fn actions(buttons: &[(&'static str, &str)]) -> Row {
    Row::Bar { id: "acts".into(), buttons: buttons.iter().map(|(glyph, label)| Btn { label: (*label).into(), glyph, on: false }).collect(), choice: None, rule: false }
}

fn words(w: &[&str]) -> Vec<Label> {
    w.iter().map(|w| Label::Word((*w).into())).collect()
}

fn segments(id: &str, title: &str, labels: &[&str], chosen: usize) -> Row {
    Row::Segments { id: id.into(), title: title.into(), labels: words(labels), chosen: Some(chosen), on_move: true }
}

/// The pictures to pick a calendar's design from, in lines of this many, each the card it is on.
const DESIGN_COLS: usize = 3;

fn thumbs(id: &str, title: &str, labels: Vec<&str>, chosen: usize, cols: usize, like: Option<(f32, f32)>) -> Row {
    Row::Thumbs { id: id.into(), title: title.into(), labels: labels.into_iter().map(str::to_owned).collect(), chosen: Some(chosen), cols, like }
}

/// The clock's faces as the card it is on: as wide and as tall as that card, in lines of four, or of three where the card is much wider than tall.
fn faces(f: &Facts) -> Row {
    let like = f.card.filter(|(w, h)| *w > 0.0 && *h > 0.0);
    let cols = if like.is_some_and(|(w, h)| w >= 2.2 * h) { 3 } else { 4 };
    thumbs("style", "Style", Face::ALL.iter().map(|f| f.short()).collect(), f.clock, cols, like)
}

pub struct Menu {
    pub which: Popup,
    pub state: State,
}

impl Menu {
    /// The menu of `which`; the New dashboard sheet is the dashboards' (`home/dashboard_sheet.rs`), so it has none here.
    pub fn new(which: Popup, facts: &Facts) -> Option<Self> {
        if which == Popup::NewDashboard {
            return None;
        }
        let mut me = Self { which, state: State::default() };
        me.state = State::new(&me.spec(facts));
        Some(me)
    }

    pub fn spec(&self, f: &Facts) -> Spec {
        let head = |glyph: &str, name: &str, line: &str| Head { glyph: glyph.into(), tint: None, name: name.into(), line: line.into(), picture: None };
        match self.which {
            Popup::Element => self.element(f),
            Popup::Plus => {
                let mut rows = vec![act_row("add", "Add widget", false), act_row("dash", "New dashboard", false)];
                if f.dirty {
                    rows.push(act_row("undo", "Undo changes", false));
                }
                Spec { head: head("plus", "Home", "Add to it, or start another"), rows, notice: None }
            }
            Popup::Add => {
                let labels = grid::ADDABLE.iter().map(|k| grid::type_of(k).map_or(*k, |t| t.title).to_owned()).collect();
                Spec { head: head("plus", "Add widget", ""), rows: vec![Row::Thumbs { id: "widget".into(), title: String::new(), labels, chosen: None, cols: add_cols(f.scale), like: None }], notice: None }
            }
            Popup::NewDashboard => unreachable!("the dashboards' sheet owns it"),
        }
    }

    fn element(&self, f: &Facts) -> Spec {
        let (glyph, name, line, rows) = match &f.target {
            Target::StatusBar => {
                let date = DatePlace::CHOICES.iter().position(|p| *p == f.date).unwrap_or(0);
                let rows = vec![segments("date", "Date", &DATE_WORDS, date), segments("profile", "Profile button", &["Left", "Right"], usize::from(!f.profile_left)), actions(&[("image", "Wallpaper")])];
                ("layers", "Top bar".to_owned(), "Date, profile and wallpaper", rows)
            }
            Target::Plus => unreachable!("the + tile opens its own menu"),
            Target::Widget(_) if f.kind == "dock" => ("layout-grid", "Dock".to_owned(), "Your apps", vec![actions(&[("move", "Move"), ("maximize-2", "Resize"), ("layout-grid", "Apps")])]),
            Target::Widget(_) => {
                let ty = grid::type_of(&f.kind);
                let name = if f.title.is_empty() { ty.map_or("Widget", |t| t.title).to_owned() } else { f.title.clone() };
                let mut rows = Vec::new();
                if f.kind == "clock" {
                    rows.push(faces(f));
                }
                if f.kind == "calendar" {
                    rows.push(thumbs("design", "Design", Design::ALL.iter().map(|d| d.name()).collect(), f.calendar, DESIGN_COLS, f.card.filter(|(w, h)| *w > 0.0 && *h > 0.0)));
                }
                rows.push(actions(&[("move", "Move"), ("maximize-2", "Resize"), ("trash-2", "Remove")]));
                (ty.map_or("layout-grid", |t| t.icon), name, "", rows)
            }
        };
        Spec { head: Head { glyph: glyph.into(), tint: None, name, line: line.into(), picture: None }, rows, notice: None }
    }

    /// A key. Back (and Menu) puts the pop-up away.
    pub fn key(&mut self, f: &Facts, name: &str) -> Act {
        let spec = self.spec(f);
        let name = if name == "menu" { "back" } else { name };
        let ask = self.state.key(&spec, name);
        self.asked(ask, f)
    }

    /// A press at (`x`, `y`); `lay` is the scaffold's layout of this menu's spec.
    pub fn press(&mut self, f: &Facts, lay: &Layout, x: f32, y: f32) -> Act {
        let ask = self.state.press(&self.spec(f), lay, x, y);
        self.asked(ask, f)
    }

    /// The pointer is over (`x`, `y`). Whether anything changed.
    pub fn hover(&mut self, f: &Facts, lay: &Layout, x: f32, y: f32) -> bool {
        self.state.hover(&self.spec(f), lay, x, y)
    }

    /// The act of button `index` of the element's actions row.
    fn action(&self, index: usize, f: &Facts) -> Act {
        let names = match (&f.target, f.kind.as_str()) {
            (Target::StatusBar, _) => &[Act::Wallpaper][..],
            (_, "dock") => &[Act::Move, Act::Resize, Act::Apps],
            _ => &[Act::Move, Act::Resize, Act::Remove],
        };
        names.get(index).cloned().unwrap_or(Act::None)
    }

    fn asked(&mut self, ask: Option<Ask>, f: &Facts) -> Act {
        match ask {
            Some(Ask::Close) => Act::Close,
            Some(Ask::Pick { id, index }) => match id.as_str() {
                "acts" => self.action(index, f),
                "widget" => grid::ADDABLE.get(index).map_or(Act::None, |k| Act::Add(k)),
                "style" => Face::ALL.get(index).map_or(Act::None, |f| Act::ClockStyle(f.id())),
                "design" => Design::ALL.get(index).map_or(Act::None, |d| Act::CalendarDesign(d.id())),
                "date" => DatePlace::CHOICES.get(index).map_or(Act::None, |p| Act::Date(*p)),
                "profile" => Act::ProfileLeft(index == 0),
                "add" => Act::OpenAdd,
                "dash" => Act::OpenNewDashboard,
                "undo" => Act::Undo,
                _ => Act::None,
            },
            _ => {
                self.state.fit(&self.spec(f));
                Act::None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(target: Target, kind: &str) -> Facts {
        Facts { target, kind: kind.into(), title: String::new(), clock: 1, card: Some((536.0, 149.0)), calendar: 0, date: DatePlace::Centre, profile_left: false, dirty: false, scale: 1.0 }
    }

    fn ids(m: &Menu, f: &Facts) -> Vec<String> {
        m.spec(f)
            .rows
            .iter()
            .flat_map(|r| match r {
                Row::Bar { buttons, .. } => buttons.iter().map(|b| b.label.to_lowercase()).collect(),
                r => r.id().map(str::to_owned).into_iter().collect::<Vec<_>>(),
            })
            .collect()
    }

    #[test]
    fn each_element_offers_only_what_it_can_do() {
        let ids_of = |t: Target, k: &str| {
            let f = facts(t, k);
            ids(&Menu::new(Popup::Element, &f).unwrap(), &f)
        };
        assert_eq!(ids_of(Target::Widget("clock".into()), "clock"), ["style", "move", "resize", "remove"]);
        assert_eq!(ids_of(Target::Widget("calendar".into()), "calendar"), ["design", "move", "resize", "remove"]);
        assert_eq!(ids_of(Target::Widget("news".into()), "news"), ["move", "resize", "remove"]);
        assert_eq!(ids_of(Target::Widget("dock".into()), "dock"), ["move", "resize", "apps"], "the dock is never removed");
        assert_eq!(ids_of(Target::StatusBar, ""), ["date", "profile", "wallpaper"], "the bar has no size and no move");
    }

    #[test]
    fn a_clock_face_is_picked_with_ok_on_its_picture_the_pictures_walk_by_lines_and_remove_is_one_ok_away() {
        let f = facts(Target::Widget("clock".into()), "clock");
        let mut m = Menu::new(Popup::Element, &f).unwrap();
        assert_eq!(m.key(&f, "left"), Act::None, "walking over the pictures picks nothing; the cursor opens on the face in use, the second");
        assert_eq!(m.key(&f, "ok"), Act::ClockStyle("digital"));
        assert_eq!(m.key(&f, "down"), Act::None, "down is the next line of pictures; a card much wider than tall has three to a line");
        assert_eq!(m.key(&f, "ok"), Act::ClockStyle("analog"));
        assert_eq!(m.key(&f, "down"), Act::None);
        assert_eq!(m.key(&f, "down"), Act::None, "the last line leaves to the actions row, on Move");
        assert_eq!(m.key(&f, "right"), Act::None);
        assert_eq!(m.key(&f, "right"), Act::None);
        assert_eq!(m.key(&f, "ok"), Act::Remove);
        assert_eq!(m.key(&f, "back"), Act::Close);
    }

    #[test]
    fn undo_changes_shows_only_when_there_is_something_to_undo() {
        let mut f = facts(Target::StatusBar, "");
        let m = Menu::new(Popup::Plus, &f).unwrap();
        assert_eq!(ids(&m, &f), ["add", "dash"]);
        f.dirty = true;
        assert_eq!(ids(&m, &f), ["add", "dash", "undo"]);
    }

    #[test]
    fn the_add_sheet_is_one_row_of_pictures_with_no_sub_label_and_ok_adds_the_one_under_the_cursor() {
        let f = facts(Target::StatusBar, "");
        let mut m = Menu::new(Popup::Add, &f).unwrap();
        let spec = m.spec(&f);
        assert_eq!(spec.head.line, "");
        assert!(matches!(&spec.rows[..], [Row::Thumbs { labels, cols: 2, .. }] if labels.len() == grid::ADDABLE.len()));
        assert_eq!(m.key(&f, "right"), Act::None);
        assert_eq!(m.key(&f, "down"), Act::None);
        assert_eq!(m.key(&f, "ok"), Act::Add("news"), "the second line's second picture");
        assert_eq!(m.key(&f, "back"), Act::Close);
        let big = Facts { scale: 2.0, ..f };
        assert!(matches!(&Menu::new(Popup::Add, &big).unwrap().spec(&big).rows[..], [Row::Thumbs { cols: 3, .. }]));
    }
}
