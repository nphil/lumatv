//! The At home and Cameras cards are gone; Smart home is the one widget. A stored dashboard that still has them is rewritten once:
//! the first retired card, on a dashboard with no Smart home card, becomes one in the same place and size, and every other retired
//! card is removed.

use super::Problem;
use crate::profiles::{Error, Store, hash_file, pretty, read_json, write_atomic};
use lumatv_home_grid::grid::{self, Entry};
use serde_json::{Value, json};
use std::path::Path;

/// The `cards` version of the profile index once every stored dashboard has been through [`layout`].
pub(in crate::profiles) const CARDS_VERSION: u32 = 1;

const RETIRED: [&str; 2] = ["homeassistant", "cameras"];

fn retired(w: &Value) -> bool {
    w["type"].as_str().is_some_and(|t| RETIRED.contains(&t))
}

fn without(layout: &Value, widgets: Vec<Value>) -> Value {
    let mut out = layout.clone();
    out["widgets"] = Value::Array(widgets);
    out
}

/// The layout without its retired cards, or `None` when it had none. A layout with no `widgets` list inherits the shipped one, which
/// has no retired card.
pub(super) fn layout(layout: &Value) -> Option<Value> {
    let list = layout.get("widgets")?.as_array()?;
    let first = list.iter().position(retired)?;
    let keep = |list: &[Value]| list.iter().filter(|w| !retired(w)).cloned().collect::<Vec<_>>();
    if list.iter().any(|w| w["type"] == "onhome") {
        return Some(without(layout, keep(list)));
    }
    let min = grid::type_of("onhome").expect("Smart home is a widget type").min;
    // Sizes are judged in the editor's uniform rows, the unit `min` is written in. A layout in pixel rows keeps them unless the card
    // has to grow.
    let typed = |l: &[Value]| l.iter().filter(|w| grid::entry_of(w).is_some()).count();
    let at = typed(&list[..first]);
    let uniform = grid::to_uniform(layout);
    let seen = grid::entries(&uniform)[at].clone();
    let (base, index, grow) = if seen.span >= min.0 && seen.rows >= min.1 {
        (layout.clone(), first, false)
    } else {
        let first = grid::widgets(&uniform).iter().position(retired).expect("the first retired card survives tidying");
        (uniform, first, true)
    };
    let list = grid::widgets(&base);
    let old = grid::entry_of(&list[index]).expect("a retired card has a type");
    let rest = keep(list);
    let before = keep(&list[..index]).len();
    let card = Entry { id: String::new(), kind: "onhome".into(), span: if grow { old.span.max(min.0) } else { old.span }, rows: if grow { old.rows.max(min.1) } else { old.rows }, title: None, ..old };
    let (cols, _) = grid::grid(&base);
    let rest_layout = without(&base, rest.clone());
    let fits = card.col + card.span <= cols && card.row + card.rows <= grid::row_count(&base)
        && (card.hidden || grid::blocker(&rest_layout, &card).is_none());
    if !fits {
        return Some(rest_layout);
    }
    let mut placed = rest;
    let id = grid::new_id(&rest_layout, "onhome");
    let mut w = json!({"id": id, "type": "onhome", "col": card.col, "row": card.row, "span": card.span, "rows": card.rows});
    if card.hidden {
        w["hidden"] = json!(true);
    }
    placed.insert(before, w);
    Some(without(&base, placed))
}

fn rewrite(path: &Path) -> Result<Option<Value>, Error> {
    let Some(stored) = read_json(path).filter(Value::is_object) else { return Ok(None) };
    let Some(next) = layout(&stored) else { return Ok(None) };
    write_atomic(path, &pretty(&next), 0o644)?;
    Ok(Some(next))
}

impl Store {
    /// Gives every profile's stored dashboards, once, the same treatment: its working copy of the active one, the mirror in its
    /// folder and the layouts of the others in `dashboards.json`.
    pub(in crate::profiles) fn take_cards(&mut self) -> Result<(), Error> {
        for id in self.index.order.clone() {
            let dir = self.dir_of(&id);
            rewrite(&dir.join("layout.json"))?;
            if id == self.index.work.id {
                rewrite(&self.layout_file())?;
                self.index.work.layout = hash_file(&self.layout_file());
            }
            let files = super::Files::new(&dir);
            let Ok(Some(mut bank)) = super::read_bank(&files.bank) else { continue };
            let mut changed = false;
            for d in &mut bank.dashboards {
                if let Some(next) = d.layout.as_ref().and_then(layout) {
                    d.layout = Some(next);
                    changed = true;
                }
            }
            if changed {
                let bytes = super::bank_bytes(&bank).map_err(|p: Problem| Error::Io(format!("{p:?}")))?;
                super::write_private(&files.bank, &bytes, 0o600).map_err(|p: Problem| Error::Io(format!("{p:?}")))?;
            }
        }
        self.index.cards = CARDS_VERSION;
        self.write_index()
    }
}

#[cfg(test)]
mod tests;
