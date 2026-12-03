//! The pop-ups of Home's editing: what one OK on an element, the "+" and its two sheets say, as specs of the pop-up scaffold ([`super::popup`]),
//! and what a key or a click in them asks of Home ([`Act`]). Pure: [`super::model`] turns an act into the editor's call or a theme patch, and
//! [`super::edit_menus_surface`] draws the Add widget grid, the one sheet the scaffold has no row for.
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
use ui::geometry::Frame;

/// The words of the date's slider: `DatePlace::CHOICES` in order.
const DATE_WORDS: [&str; 5] = ["Centre", "Left", "Right", "Off", "Card"];
/// The room between the tiles of the Add widget grid.
const TILE_GAP: f32 = 12.0;

/// What the menus need to know of Home.
#[derive(Clone, Debug, PartialEq)]
pub struct Facts {
    pub target: Target,
    /// The widget's type ("clock", "dock"); empty for the top bar.
    pub kind: String,
    /// The widget's own name when it has one (a Smart home card is titled).
    pub title: String,
    /// The index into [`Face::ALL`] the chosen clock shows.
    pub clock: usize,
    /// The index into [`Design::ALL`] the chosen calendar card shows.
    pub calendar: usize,
    pub date: DatePlace,
    pub profile_left: bool,
    /// Something was changed since editing began: "Undo changes" has something to undo.
    pub dirty: bool,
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

/// The pictures to pick a clock's face or a calendar's design from, in lines of this many.
const FACE_COLS: usize = 4;
const DESIGN_COLS: usize = 3;

fn thumbs(id: &str, title: &str, labels: Vec<&str>, chosen: usize, cols: usize) -> Row {
    Row::Thumbs { id: id.into(), title: title.into(), labels: labels.into_iter().map(str::to_owned).collect(), chosen: Some(chosen), cols }
}

pub struct Menu {
    pub which: Popup,
    pub state: State,
    /// The tile of the Add widget grid the cursor is on (row by row).
    pub tile: usize,
}

impl Menu {
    /// The menu of `which`; the New dashboard sheet is the dashboards' (`home/dashboard_sheet.rs`), so it has none here.
    pub fn new(which: Popup, facts: &Facts) -> Option<Self> {
        if which == Popup::NewDashboard {
            return None;
        }
        let mut me = Self { which, state: State::default(), tile: 0 };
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
            Popup::Add => Spec { head: head("plus", "Add widget", "It goes to the next free spot"), rows: vec![Row::Preview], notice: None },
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
                    rows.push(thumbs("style", "Style", Face::ALL.iter().map(|f| f.short()).collect(), f.clock, FACE_COLS));
                }
                if f.kind == "calendar" {
                    rows.push(thumbs("design", "Design", Design::ALL.iter().map(|d| d.name()).collect(), f.calendar, DESIGN_COLS));
                }
                rows.push(actions(&[("move", "Move"), ("maximize-2", "Resize"), ("trash-2", "Remove")]));
                (ty.map_or("layout-grid", |t| t.icon), name, "", rows)
            }
        };
        Spec { head: Head { glyph: glyph.into(), tint: None, name, line: line.into(), picture: None }, rows, notice: None }
    }

    /// A key. Back (and Menu) puts the pop-up away.
    pub fn key(&mut self, f: &Facts, name: &str) -> Act {
        if self.which == Popup::Add {
            return self.add_key(name);
        }
        let spec = self.spec(f);
        let name = if name == "menu" { "back" } else { name };
        let ask = self.state.key(&spec, name);
        self.asked(ask, f)
    }

    /// A press at (`x`, `y`); `lay` is the scaffold's layout of this menu's spec.
    pub fn press(&mut self, f: &Facts, lay: &Layout, x: f32, y: f32) -> Act {
        let spec = self.spec(f);
        if self.which == Popup::Add
            && let Some(t) = Self::add_area(lay).and_then(|a| tile_at(a, x, y))
        {
            self.tile = t;
            return Act::Add(grid::ADDABLE[t]);
        }
        let ask = self.state.press(&spec, lay, x, y);
        self.asked(ask, f)
    }

    /// The pointer is over (`x`, `y`): the cursor follows it on the Add grid. Whether anything changed.
    pub fn hover(&mut self, f: &Facts, lay: &Layout, x: f32, y: f32) -> bool {
        if self.which == Popup::Add {
            return match Self::add_area(lay).and_then(|a| tile_at(a, x, y)) {
                Some(t) if t != self.tile => {
                    self.tile = t;
                    true
                }
                _ => false,
            };
        }
        self.state.hover(&self.spec(f), lay, x, y)
    }

    /// Where the Add widget grid is: the scaffold's Preview row.
    pub fn add_area(lay: &Layout) -> Option<Frame> {
        lay.rows.first().and_then(|r| r.parts.first()).copied()
    }

    fn add_key(&mut self, name: &str) -> Act {
        let (col, row) = (self.tile % 2, self.tile / 2);
        let n = grid::ADDABLE.len().div_ceil(2);
        let to = match name {
            "left" if col > 0 => row * 2 + col - 1,
            "right" if col < 1 => row * 2 + col + 1,
            "up" if row > 0 => (row - 1) * 2 + col,
            "down" if row + 1 < n => (row + 1) * 2 + col,
            "ok" => return Act::Add(grid::ADDABLE[self.tile]),
            "back" | "menu" => return Act::Close,
            _ => self.tile,
        };
        self.tile = to.min(grid::ADDABLE.len() - 1);
        Act::None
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

/// The tiles of the Add widget grid in `area`, two by two.
pub fn tiles(area: Frame) -> Vec<Frame> {
    let n = grid::ADDABLE.len();
    let (w, h) = (((area.w - TILE_GAP) / 2.0).floor(), ((area.h - TILE_GAP * (n.div_ceil(2) - 1) as f32) / n.div_ceil(2) as f32).floor());
    (0..n).map(|i| Frame::new(area.x + (i % 2) as f32 * (w + TILE_GAP), area.y + (i / 2) as f32 * (h + TILE_GAP), w, h)).collect()
}

fn tile_at(area: Frame, x: f32, y: f32) -> Option<usize> {
    tiles(area).iter().position(|t| x >= t.x && x < t.x + t.w && y >= t.y && y < t.y + t.h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::onhome::layout::Metrics;

    fn facts(target: Target, kind: &str) -> Facts {
        Facts { target, kind: kind.into(), title: String::new(), clock: 1, calendar: 0, date: DatePlace::Centre, profile_left: false, dirty: false }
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
        assert_eq!(m.key(&f, "down"), Act::None, "down is the next line of pictures");
        assert_eq!(m.key(&f, "ok"), Act::ClockStyle("world"));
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
    fn the_add_grid_walks_its_two_by_two_and_adds_the_tile_under_the_cursor() {
        let f = facts(Target::StatusBar, "");
        let mut m = Menu::new(Popup::Add, &f).unwrap();
        assert_eq!(m.key(&f, "left"), Act::None);
        assert_eq!(m.key(&f, "down"), Act::None);
        assert_eq!(m.key(&f, "right"), Act::None);
        assert_eq!(m.key(&f, "ok"), Act::Add("news"), "the second row's right is News");
        assert_eq!(m.key(&f, "down"), Act::None);
        assert_eq!(m.key(&f, "ok"), Act::Add("onhome"), "the odd one out is on the last row, and the edge stays");
        let lay = crate::home::popup::layout(&Metrics::nominal(1.0), &m.spec(&f), 0);
        let area = Menu::add_area(&lay).expect("the grid");
        let t = tiles(area);
        let c = |f: &Frame| (f.x + f.w / 2.0, f.y + f.h / 2.0);
        let (x, y) = c(&t[2]);
        assert_eq!(m.press(&f, &lay, x, y), Act::Add("weather"));
    }
}
