//! The signed-in profile's dashboards. Each row opens Home's dashboards sheet, where they are switched, renamed and removed; "New dashboard"
//! opens that sheet's New dashboard step.

use crate::home::dashboard;
use crate::settings::ctx::Ctx;
use crate::settings::page::{Page, Read};
use crate::settings::row::{Op, Row, ShellRequest};
use serde_json::{Value, json};

const READ: &str = "dashboards.read";
const BOOK: &str = "dashboards.book";
const WHO: &str = "dashboards.who";
const PROBLEM: &str = "dashboards.problem";

pub fn page() -> Page {
    Page::new("dashboards", "Dashboards", "layout-grid").parent("profiles").back("Profiles")
        .rows(rows).reads(reads).opened(opened).answered(answered)
}

fn signed_in<'a>(c: &'a Ctx) -> Option<(&'a str, Option<u64>)> {
    c.helper("profiles").and_then(dashboard::identity)
}

fn book_identity(book: &Value) -> Option<(&str, Option<u64>)> {
    Some((book.get("profile")?.as_str()?, book.get("profileCreated").and_then(Value::as_u64)))
}

fn book<'a>(c: &'a Ctx) -> Option<&'a Value> {
    let book = c.local.get(BOOK);
    book_identity(book).filter(|id| Some(*id) == signed_in(c)).map(|_| book)
}

fn reads(c: &Ctx) -> Vec<Read> {
    if signed_in(c).is_some() { vec![Read::Get { name: READ, path: dashboard::PATH }] } else { Vec::new() }
}

fn opened(c: &Ctx) -> Vec<Op> {
    vec![Op::Set(WHO.into(), json!(signed_in(c))), Op::Set(PROBLEM.into(), Value::Null)]
}

fn answered(c: &Ctx, call: &str, reply: &Value) -> Vec<Op> {
    let profile = signed_in(c);
    if call == "topic:profiles" {
        if c.local.get(WHO) == &json!(profile) { return Vec::new(); }
        let mut ops = opened(c);
        ops.push(Op::Set(BOOK.into(), Value::Null));
        ops.push(Op::Refresh);
        return ops;
    }
    if call != READ { return Vec::new(); }
    let Some((profile, created)) = profile else { return Vec::new(); };
    let status = c.docs.get(&format!("{call}.status")).as_u64().unwrap_or_default() as u16;
    if let Some(doc) = dashboard::document(reply, profile, created).filter(|_| status == 200) {
        let names: Vec<_> = dashboard::list(doc).iter().map(|d| json!({"id": dashboard::text(d, "id"), "name": dashboard::text(d, "name")})).collect();
        return vec![Op::Set(BOOK.into(), json!({"profile": profile, "profileCreated": created, "active": doc["active"], "dashboards": names}))];
    }
    if status == 200 { return Vec::new(); }
    vec![Op::Set(PROBLEM.into(), json!("Dashboards aren’t available right now.")), Op::Set(BOOK.into(), Value::Null)]
}

fn absent(c: &Ctx) -> Vec<Row> {
    if signed_in(c).is_none() {
        return vec![Row::empty("No signed-in profile", "", "user", 0)];
    }
    let said = c.local.get(PROBLEM).as_str().map_or_else(|| Row::empty("Reading dashboards…", "", "layout-grid", 0), |message| Row::empty(message, "", "info", 0));
    vec![said, Row::action("retry", "Reload").icon("refresh-cw").label("Reload dashboards").does(vec![Op::Set(PROBLEM.into(), Value::Null), Op::Refresh])]
}

fn rows(c: &Ctx) -> Vec<Row> {
    let Some(book) = book(c) else { return absent(c) };
    let active = dashboard::text(book, "active");
    let mut rows: Vec<Row> = dashboard::list(book).iter().map(|d| {
        let (id, name) = (dashboard::text(d, "id"), dashboard::text(d, "name"));
        let in_use = id == active;
        Row::link(&format!("d:{id}")).icon("layout-grid").label(name).value(if in_use { "In use" } else { "" }).selected(in_use)
            .does(vec![Op::Shell(ShellRequest::Dashboards { new: false })])
    }).collect();
    rows.push(Row::link("new").icon("plus").label("New dashboard").does(vec![Op::Shell(ShellRequest::Dashboards { new: true })]));
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::ctx::fixtures::World;
    use crate::settings::row::Arg;

    #[test]
    fn rows_open_the_home_sheets_and_belong_to_the_signed_in_profile() {
        let mut w = World::new(crate::host::sio::Sio::new(0));
        w.topics.set_helper("profiles", json!({"ready": true, "active": "ana"}));
        w.local.set(BOOK, json!({"profile":"ana","active":"home","dashboards":[{"id":"home","name":"Home"},{"id":"news","name":"News"}]}));
        let list = rows(&w.ctx());
        let press = |id: &str| (list.iter().find(|r| r.id == id).unwrap().act.as_ref().unwrap())(Arg::Press);
        assert!(matches!(&press("d:news")[..], [Op::Shell(ShellRequest::Dashboards { new: false })]));
        assert!(matches!(&press("new")[..], [Op::Shell(ShellRequest::Dashboards { new: true })]));
        w.topics.set_helper("profiles", json!({"ready": true, "active": "ana", "profiles": [{"id":"ana","profileCreated":24}]}));
        assert!(!rows(&w.ctx()).iter().any(|r| r.label == "News"), "an old book is private even if the new profile reuses the ID");
        w.topics.set_helper("profiles", json!({"ready": true, "active": "owner"}));
        assert!(!rows(&w.ctx()).iter().any(|r| r.label == "News"));
    }
}
