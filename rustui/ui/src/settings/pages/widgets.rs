//! Home widgets (a page of Home & look): two rows, Edit on Home, which opens Home in editing (what is shown, where and how big is
//! decided there), and Reset to default. The reset is a whole layout handed to the shell, which saves it only if the profile and working
//! layout still match what the row was drawn from.

use crate::home::grid::{self, Entry};
use crate::settings::ctx::Ctx;
use crate::settings::page::Page;
use crate::settings::row::{Arg, Op, Row, ShellRequest};
use serde_json::Value;
use std::rc::Rc;

pub fn page() -> Page {
    Page::new("widgets", "Home widgets", "layout-grid").parent("look").rows(rows).summary(summary)
}

fn cards(layout: &Value) -> Vec<Entry> {
    grid::entries(layout).into_iter().filter(|e| !e.is_dock()).collect()
}

fn summary(c: &Ctx) -> String {
    format!("{} shown", cards(c.layout).iter().filter(|e| !e.hidden).count())
}

/// Whether the owner has a layout of their own (what the shipped one is compared with is what Home would write).
fn customised(layout: &Value) -> bool {
    grid::for_file(layout, &grid::shipped()).as_object().is_some_and(|o| !o.is_empty())
}

fn rows(c: &Ctx) -> Vec<Row> {
    let layout = c.layout;
    let based_on = Rc::new(layout.clone());
    let profile = c.helper("profiles").and_then(crate::home::dashboard::identity).map(|(id, stamp)| (id.to_owned(), stamp));
    let shipped = grid::shipped();
    vec![
        Row::link("edit").icon("layout-grid").label("Edit on Home").does(vec![Op::Shell(ShellRequest::EditHome)]),
        Row::seg("reset", &["Keep", "Reset"]).icon("rotate-ccw").label("Reset to default").index(Some(0)).enabled(customised(layout)).act(move |a| match a {
            Arg::Index(1) => vec![Op::Shell(ShellRequest::HomeLayout { layout: shipped.clone(), based_on: Rc::clone(&based_on), profile: profile.clone() })],
            _ => Vec::new(),
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::ctx::fixtures::World;
    use serde_json::json;

    fn world() -> World {
        let mut w = World::new(crate::host::sio::Sio::new(0));
        w.layout = grid::tidy_layout(&grid::shipped());
        w
    }

    fn row<'a>(r: &'a [Row], id: &str) -> &'a Row {
        r.iter().find(|x| x.id == id).unwrap_or_else(|| panic!("no row {id}"))
    }

    #[test]
    fn the_page_is_edit_on_home_and_reset_and_the_summary_counts_the_cards_shown() {
        let mut w = world();
        let r = rows(&w.ctx());
        assert_eq!(r.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), ["edit", "reset"]);
        assert!(matches!(&(row(&r, "edit").act.as_ref().unwrap())(Arg::Press)[..], [Op::Shell(ShellRequest::EditHome)]));
        assert!(!row(&r, "reset").enabled, "the shipped layout has nothing to reset");
        assert_eq!(summary(&w.ctx()), format!("{} shown", cards(&w.layout).iter().filter(|e| !e.hidden).count()));
        w.layout = json!({"widgets": [{"type": "clock"}, {"type": "weather", "hidden": true}, {"type": "dock"}, {"type": "news"}]});
        assert_eq!(summary(&w.ctx()), "2 shown", "the dock and a hidden card are not counted");
    }

    #[test]
    fn reset_puts_the_shipped_layout_back_only_when_there_is_a_layout_of_the_owners_own() {
        let mut w = world();
        let id = grid::order(&w.layout)[0].clone();
        w.layout = grid::hide(&w.layout, &id).expect("a card can be hidden");
        let r = rows(&w.ctx());
        let reset = row(&r, "reset");
        assert!(reset.enabled, "the owner has a layout of their own now");
        assert!((reset.act.as_ref().unwrap())(Arg::Index(0)).is_empty(), "Keep does nothing");
        let [Op::Shell(ShellRequest::HomeLayout { layout, .. })] = &(reset.act.as_ref().unwrap())(Arg::Index(1))[..] else { panic!() };
        assert_eq!(layout, &grid::shipped());
    }
}
