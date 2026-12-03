//! The pop-ups of Home's editing: what one OK on an element, the "+" and its two sheets say, as specs of the pop-up scaffold ([`super::popup`]),
//! and what a key or a click in them asks of Home ([`Act`]). Pure: [`super::model`] turns an act into the editor's call or a theme patch, and
//! [`super::edit_menus_surface`] draws the Add widget grid, the one sheet the scaffold has no row for.
//!
//! An element's menu holds only what that element can do: a widget has Move, Resize and Remove with its own option on top (the clock's style, a
//! glass slider that applies as it moves); the dock has Move, Resize and Apps, never Remove; the top bar has no size and no move, only the date,
//! the profile's side and Wallpaper.

use super::bar_date::Place as DatePlace;
use super::editor::{Popup, Target};
use super::grid;
use super::popup::{Ask, Head, Layout, Row, Spec, State};
use crate::kit::segmented::Label;
use ui::geometry::Frame;

/// The clock's styles as the widget's `settings.style` names them, in the order of its slider.
pub const CLOCK_STYLES: [&str; 2] = ["analog", "digital"];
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
    /// The index into [`CLOCK_STYLES`] the chosen clock shows.
    pub clock: usize,
    pub date: DatePlace,
    pub profile_left: bool,
    /// Something was changed since editing began: "Undo changes" has something to undo.
    pub dirty: bool,
    /// The name a new dashboard starts with.
    pub next_name: String,
}

/// What a sheet asks of the dashboards (the list and the helper are `home/dashboard.rs`'s).
#[derive(Clone, Debug, PartialEq)]
pub enum Dash {
    /// The name field was chosen.
    Name,
    Create { copy: bool, name: String },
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
    Date(DatePlace),
    ProfileLeft(bool),
    OpenAdd,
    OpenNewDashboard,
    Undo,
    /// Add a widget of this type at the "+" spot.
    Add(&'static str),
    Dashboard(Dash),
}

fn act_row(id: &str, label: &str, danger: bool) -> Row {
    Row::Action { id: id.into(), label: label.into(), danger }
}

fn words(w: &[&str]) -> Vec<Label> {
    w.iter().map(|w| Label::Word((*w).into())).collect()
}

fn segments(id: &str, title: &str, labels: &[&str], chosen: usize) -> Row {
    Row::Segments { id: id.into(), title: title.into(), labels: words(labels), chosen: Some(chosen), on_move: true }
}

pub struct Menu {
    pub which: Popup,
    pub state: State,
    /// The tile of the Add widget grid the cursor is on (row by row).
    pub tile: usize,
    /// The New dashboard sheet: a copy of this Home rather than a blank one, and the name.
    pub copy: bool,
    pub name: String,
}

impl Menu {
    pub fn new(which: Popup, facts: &Facts) -> Self {
        let mut me = Self { which, state: State::default(), tile: 0, copy: false, name: facts.next_name.clone() };
        me.state = State::new(&me.spec(facts));
        me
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
            Popup::NewDashboard => Spec {
                head: head("layers", "New dashboard", "Empty, or a copy of this one"),
                rows: vec![segments("kind", "Start from", &["Blank", "A copy"], usize::from(self.copy)), act_row("name", &format!("Name: {}", self.name), false), act_row("create", "Create", false)],
                notice: None,
            },
        }
    }

    fn element(&self, f: &Facts) -> Spec {
        let (glyph, name, line, rows) = match &f.target {
            Target::StatusBar => {
                let date = DatePlace::CHOICES.iter().position(|p| *p == f.date).unwrap_or(0);
                let rows = vec![segments("date", "Date", &DATE_WORDS, date), segments("profile", "Profile button", &["Left", "Right"], usize::from(!f.profile_left)), act_row("wallpaper", "Wallpaper", false)];
                ("layers", "Top bar".to_owned(), "Date, profile and wallpaper", rows)
            }
            Target::Widget(_) if f.kind == "dock" => ("layout-grid", "Dock".to_owned(), "Your apps", vec![act_row("move", "Move", false), act_row("resize", "Resize", false), act_row("apps", "Apps", false)]),
            Target::Widget(_) => {
                let ty = grid::type_of(&f.kind);
                let name = if f.title.is_empty() { ty.map_or("Widget", |t| t.title).to_owned() } else { f.title.clone() };
                let mut rows = Vec::new();
                if f.kind == "clock" {
                    rows.push(segments("style", "Style", &["Analogue", "Digital"], f.clock));
                }
                rows.extend([act_row("move", "Move", false), act_row("resize", "Resize", false), act_row("remove", "Remove", true)]);
                (ty.map_or("layout-grid", |t| t.icon), name, "Widget", rows)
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

    fn asked(&mut self, ask: Option<Ask>, f: &Facts) -> Act {
        match ask {
            Some(Ask::Close) => Act::Close,
            Some(Ask::Pick { id, index }) => match id.as_str() {
                "move" => Act::Move,
                "resize" => Act::Resize,
                "remove" => Act::Remove,
                "apps" => Act::Apps,
                "wallpaper" => Act::Wallpaper,
                "style" => CLOCK_STYLES.get(index).map_or(Act::None, |s| Act::ClockStyle(s)),
                "date" => DatePlace::CHOICES.get(index).map_or(Act::None, |p| Act::Date(*p)),
                "profile" => Act::ProfileLeft(index == 0),
                "add" => Act::OpenAdd,
                "dash" => Act::OpenNewDashboard,
                "undo" => Act::Undo,
                "kind" => {
                    self.copy = index == 1;
                    Act::None
                }
                "name" => Act::Dashboard(Dash::Name),
                "create" => Act::Dashboard(Dash::Create { copy: self.copy, name: self.name.clone() }),
                _ => Act::None,
            },
            _ => {
                self.state.fit(&self.spec(f));
                Act::None
            }
        }
    }
}

/// The four tiles of the Add widget grid in `area`, two by two.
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
        Facts { target, kind: kind.into(), title: String::new(), clock: 1, date: DatePlace::Centre, profile_left: false, dirty: false, next_name: "Dashboard".into() }
    }

    fn ids(m: &Menu, f: &Facts) -> Vec<String> {
        m.spec(f).rows.iter().filter_map(|r| r.id().map(str::to_owned)).collect()
    }

    #[test]
    fn each_element_offers_only_what_it_can_do() {
        let ids_of = |t: Target, k: &str| {
            let f = facts(t, k);
            ids(&Menu::new(Popup::Element, &f), &f)
        };
        assert_eq!(ids_of(Target::Widget("clock".into()), "clock"), ["style", "move", "resize", "remove"]);
        assert_eq!(ids_of(Target::Widget("news".into()), "news"), ["move", "resize", "remove"]);
        assert_eq!(ids_of(Target::Widget("dock".into()), "dock"), ["move", "resize", "apps"], "the dock is never removed");
        assert_eq!(ids_of(Target::StatusBar, ""), ["date", "profile", "wallpaper"], "the bar has no size and no move");
    }

    #[test]
    fn the_clock_style_applies_as_the_slider_moves_and_remove_is_one_ok_away() {
        let f = facts(Target::Widget("clock".into()), "clock");
        let mut m = Menu::new(Popup::Element, &f);
        assert_eq!(m.key(&f, "left"), Act::ClockStyle("analog"), "the slider opens on the style, which is digital");
        assert_eq!(m.key(&f, "down"), Act::None);
        assert_eq!(m.key(&f, "down"), Act::None);
        assert_eq!(m.key(&f, "down"), Act::None);
        assert_eq!(m.key(&f, "ok"), Act::Remove);
        assert_eq!(m.key(&f, "back"), Act::Close);
    }

    #[test]
    fn undo_changes_shows_only_when_there_is_something_to_undo() {
        let mut f = facts(Target::StatusBar, "");
        let m = Menu::new(Popup::Plus, &f);
        assert_eq!(ids(&m, &f), ["add", "dash"]);
        f.dirty = true;
        assert_eq!(ids(&m, &f), ["add", "dash", "undo"]);
    }

    #[test]
    fn the_add_grid_walks_its_two_by_two_and_adds_the_tile_under_the_cursor() {
        let f = facts(Target::StatusBar, "");
        let mut m = Menu::new(Popup::Add, &f);
        assert_eq!(m.key(&f, "left"), Act::None);
        assert_eq!(m.key(&f, "down"), Act::None);
        assert_eq!(m.key(&f, "right"), Act::None);
        assert_eq!(m.key(&f, "ok"), Act::Add("onhome"), "bottom right is Smart home");
        assert_eq!(m.key(&f, "down"), Act::None);
        assert_eq!(m.tile, 3, "the edge stays");
        let lay = crate::home::popup::layout(&Metrics::nominal(1.0), &m.spec(&f), 0);
        let area = Menu::add_area(&lay).expect("the grid");
        let t = tiles(area);
        let c = |f: &Frame| (f.x + f.w / 2.0, f.y + f.h / 2.0);
        let (x, y) = c(&t[2]);
        assert_eq!(m.press(&f, &lay, x, y), Act::Add("news"));
    }

    #[test]
    fn a_new_dashboard_remembers_blank_or_copy_for_create() {
        let f = facts(Target::StatusBar, "");
        let mut m = Menu::new(Popup::NewDashboard, &f);
        assert_eq!(m.key(&f, "right"), Act::None);
        assert!(m.copy);
        m.key(&f, "down");
        m.key(&f, "down");
        assert_eq!(m.key(&f, "ok"), Act::Dashboard(Dash::Create { copy: true, name: "Dashboard".into() }));
    }
}
