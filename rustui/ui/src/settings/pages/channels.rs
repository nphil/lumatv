//! Auto tuning, Channel tuning and Channel Manager, the three pages of Inputs & channels that look after the TV's own channel list. The
//! helper does the work (`helper/app/src/channels.rs`, `/v1/channels/...`): a scan runs there for minutes, so leaving the page does not stop
//! it, and a page opened again shows how far it is.
//!
//! Auto tuning: a quick scan checks the RF channels the list already has and adds what is new, nothing is removed; a full scan rebuilds the
//! list, and the hidden channels and favourites are put back on the same channels when it ends. It asks first, because LG's scan clears
//! the list, and the tuner is not Live TV's for the minutes it runs. Channel tuning: one RF channel at a time, its signal live, with a tick
//! at the best reading since the channel was picked; it measures only when asked, because it takes the tuner. Channel Manager: hide,
//! favourite, reorder and delete, one channel at a time from a small menu.
//!
//! The page asks the helper for the scan's state once a second while it is open and something is running (a scan, a measurement), and not
//! at all otherwise.

use super::util::go;
use crate::settings::ctx::{Ctx, ask, toast};
use crate::settings::page::{Page, Read};
use crate::settings::row::{Arg, ChoiceSpec, Op, Pick, Row, Tone};
use serde_json::{Value, json};
use std::rc::Rc;

/// The helper's answers kept as documents: its channel list, what a scan or a measurement is doing, and the answer to a change.
const LIST: &str = "chan.list";
const STATUS: &str = "chan.status";
const ACT: &str = "chan.act";
/// The page's own state: whether it is open and polling, whether a scan was running at the last answer, the kind of scan picked, the RF
/// channel picked and the best signal of the channel since it was picked.
const ON: &str = "chan.on";
const WAS: &str = "chan.was";
const KIND: &str = "chan.kind";
const RF: &str = "chan.rf";
const BEST: &str = "chan.best";
const POLL: &str = "chan.poll";
const RETUNE: &str = "chan.retune";
/// The most channels the manager draws: a list of this size is more than any antenna or cable gives.
const MAX_ROWS: usize = 300;

const HIDDEN_WORDS: &str = "Hidden channels are skipped by the channel keys and stay in the list.";

pub fn auto() -> Page {
    Page::new("autotune", "Auto tuning", "search")
        .parent("inputs")
        .back("Inputs & channels")
        .reads(list_read)
        .rows(auto_rows)
        .opened(opened)
        .closed(closed_poll)
        .answered(answered)
}

pub fn tune() -> Page {
    Page::new("chantune", "Channel tuning", "antenna")
        .parent("inputs")
        .back("Inputs & channels")
        .reads(list_read)
        .rows(tune_rows)
        .opened(opened)
        .closed(closed_tune)
        .answered(answered)
}

pub fn manager() -> Page {
    // "Channel Manager" does not fit beside the breadcrumb at 200% text, so the page is titled for what it holds
    Page::new("chanmanager", "Channels", "list-checks")
        .parent("inputs")
        .back("Inputs & channels")
        .tabs(&["Channels", "Favourites"])
        .reads(list_read)
        .rows(manager_rows)
        .answered(manager_answered)
}

/// The rows of Live TV that open these pages.
pub fn links() -> Vec<Row> {
    vec![
        Row::link("autotune").icon("search").label("Auto tuning").detail("Scan for channels").does(go("autotune")),
        Row::link("chantune").icon("antenna").label("Channel tuning").detail("Measure one RF channel's signal").does(go("chantune")),
        Row::link("chanmanager").icon("list-checks").label("Channel Manager").detail("Hide, favourite, reorder and delete").does(go("chanmanager")),
    ]
}

fn list_read(_: &Ctx) -> Vec<Read> {
    vec![Read::Get { name: LIST, path: "/v1/channels" }]
}

fn get(name: &str, path: &str) -> Op {
    Op::Send { name: Some(name.into()), method: "GET", path: path.into(), body: None }
}

fn status_get() -> Op {
    get(STATUS, "/v1/channels/status")
}

fn list_get() -> Op {
    get(LIST, "/v1/channels")
}

fn post(path: &str, body: Value) -> Op {
    Op::Send { name: Some(ACT.into()), method: "POST", path: path.into(), body: Some(body) }
}

fn opened(_: &Ctx) -> Vec<Op> {
    vec![Op::Set(ON.into(), json!(true)), Op::Set(WAS.into(), json!(false)), status_get()]
}

/// Nothing more is asked, and a poll waiting is dropped.
fn stop_polling() -> Vec<Op> {
    vec![Op::Set(ON.into(), json!(false)), Op::Later { key: POLL.into(), ms: 0, then: Vec::new() }, Op::Later { key: RETUNE.into(), ms: 0, then: Vec::new() }]
}

/// Leaving Auto tuning leaves a scan running.
fn closed_poll(_: &Ctx) -> Vec<Op> {
    stop_polling()
}

/// Leaving Channel tuning lets go of the tuner.
fn closed_tune(_: &Ctx) -> Vec<Op> {
    let mut ops = stop_polling();
    ops.push(Op::Send { name: None, method: "POST", path: "/v1/channels/tune/stop".into(), body: None });
    ops
}

fn why(data: &Value) -> String {
    data.pointer("/error/message").and_then(Value::as_str).unwrap_or("the TV did not answer").to_owned()
}

fn answered(c: &Ctx, name: &str, data: &Value) -> Vec<Op> {
    match name {
        STATUS if c.local.flag(ON) => {
            let running = data["scan"]["phase"] == "running";
            let measuring = data["tune"].is_object();
            let mut ops = Vec::new();
            if c.local.flag(WAS) != running {
                ops.push(Op::Set(WAS.into(), json!(running)));
                // the scan ended: the list is the new one
                if !running {
                    ops.push(list_get());
                }
            }
            if let Some(best) = best_after(c, &data["tune"]) {
                ops.push(Op::Set(BEST.into(), best));
            }
            if running || measuring {
                ops.push(Op::Later { key: POLL.into(), ms: 1000, then: vec![status_get()] });
            }
            ops
        }
        ACT if data.get("error").is_some() => vec![toast(&why(data)), status_get()],
        ACT => vec![status_get(), list_get()],
        _ => Vec::new(),
    }
}

/// The best strength of the RF channel being measured, once a reading beats the one kept (a new channel starts over).
fn best_after(c: &Ctx, tune: &Value) -> Option<Value> {
    let (rf, strength) = (tune["rf"].as_u64()?, tune["strength"].as_u64()?);
    let kept = c.local.get(BEST);
    let same = kept["rf"].as_u64() == Some(rf);
    (!same || kept["strength"].as_u64() < Some(strength)).then(|| json!({"rf": rf, "strength": strength}))
}

fn docs_list<'a>(c: &Ctx<'a>) -> &'a Value {
    c.docs.get(LIST)
}

fn entries<'a>(c: &Ctx<'a>) -> &'a [Value] {
    docs_list(c)["channels"].as_array().map_or(&[], Vec::as_slice)
}

fn antenna(c: &Ctx) -> bool {
    docs_list(c)["mode"] != "cable"
}

fn count_words(n: usize) -> String {
    if n == 1 { "1 channel".into() } else { format!("{n} channels") }
}

// -------------------------------------------------------------------------------------------------------------------- Auto tuning

fn auto_rows(c: &Ctx) -> Vec<Row> {
    let status = c.docs.get(STATUS);
    let scan = &status["scan"];
    let running = scan["phase"] == "running";
    let busy = status["busy"].as_str().map(str::to_owned);
    let mut rows = Vec::new();

    if running {
        rows.push(Row::head("Scanning", 0));
        let kind = scan["kind"].as_str().unwrap_or("");
        let progress = scan["progress"].as_f64().unwrap_or(0.0);
        let mut meter = Row::slider("auto.progress", 0.0, 100.0, 1.0)
            .icon("search")
            .label(if kind == "quick" { "Quick scan" } else { "Full scan" })
            .tone(Tone::Accent)
            .num(progress)
            .value_text(&format!("{progress:.0}%"));
        meter.info = true;
        let found = scan["found"].as_u64().unwrap_or(0) as usize;
        let at = scan["rf"].as_u64().map(|rf| format!("RF {rf} \u{b7} ")).unwrap_or_default();
        meter.detail = if scan["stopping"] == true { "Stopping\u{2026}".into() } else { format!("{at}{} so far", count_words(found)) };
        rows.push(meter);
        rows.push(
            Row::action("auto.stop", "Stop")
                .icon("x")
                .label("Stop the scan")
                .detail("What it found so far is kept")
                .enabled(scan["stopping"] != true)
                .does(vec![post("/v1/channels/scan/stop", json!({}))]),
        );
        return rows;
    }

    rows.push(Row::head("Scan", 0));
    let kind = c.local.get(KIND).as_u64().filter(|k| *k < 2).unwrap_or(0) as usize;
    let mut kinds = Row::seg("auto.kind", &["Quick", "Full"]).icon("search").label("Scan type").index(Some(kind)).act(|a| match a {
        Arg::Index(i) => vec![Op::Set(KIND.into(), json!(i))],
        _ => Vec::new(),
    });
    kinds.detail = if kind == 0 { "Adds new channels, removes none".into() } else { "Rebuilds the list, keeps your edits".into() };
    kinds.help = "Quick checks the RF channels already in the list and adds what is new; nothing is removed. Full searches every RF channel and rebuilds the list: hidden channels and favourites are put back on the channels it finds again.".into();
    rows.push(kinds);
    let (title, body, yes) = if kind == 0 {
        ("Quick scan?", "Live TV stops while the TV checks each RF channel. Channels already in the list stay.", "Scan")
    } else {
        ("Full scan?", "Live TV stops for several minutes while the TV searches. The list is rebuilt: hidden channels and favourites are put back on the channels it finds again, and those it does not find again are gone.", "Scan")
    };
    let start = post("/v1/channels/scan", json!({"kind": if kind == 0 { "quick" } else { "full" }}));
    let mut go_row = Row::action("auto.start", "Start").icon("play").label("Start scan").enabled(busy.is_none()).does(ask("search", title, body, yes, "Cancel", false, vec![start]));
    if let Some(busy) = &busy {
        go_row.detail = busy.clone();
    }
    rows.push(go_row);

    let source = if antenna(c) { 0 } else { 1 };
    rows.push(Row::seg("auto.source", &["Antenna", "Cable"]).icon("cable").label("Signal source").index(Some(source)).act(move |a| match a {
        Arg::Index(i) if i != source => {
            let (name, mode) = if i == 0 { ("antenna", "antenna") } else { ("cable", "cable") };
            ask("cable", &format!("Switch to {name}?"), "The channel list of the other source is the one the TV shows. Scan after switching.", "Switch", "Cancel", false, vec![post("/v1/channels/mode", json!({"mode": mode}))])
        }
        _ => Vec::new(),
    }));
    rows.push(
        Row::info("auto.count").icon("tv").label("Channels in the list").value(&count_words(entries(c).len())).detail(&format!("{} hidden", entries(c).iter().filter(|e| e["hidden"] == true).count())),
    );

    rows.extend(result_rows(scan));
    if let Some(backup) = status["backup"].as_object() {
        let n = backup.get("count").and_then(Value::as_u64).unwrap_or(0) as usize;
        rows.push(Row::head("Hidden channels and favourites", 0));
        rows.push(
            Row::action("auto.restore", "Put back")
                .icon("undo-2")
                .label("Put back")
                .detail(&format!("From the copy kept before the last full scan ({})", count_words(n)))
                .does(vec![post("/v1/channels/restore", json!({}))]),
        );
    }
    rows
}

/// What the last scan did, in the owner's words.
fn result_rows(scan: &Value) -> Vec<Row> {
    let mut rows = Vec::new();
    if scan["phase"] == "failed" {
        rows.push(Row::head("Last scan", 0));
        rows.push(Row::info("auto.error").icon("circle-x").label("The scan did not finish").detail(scan["error"].as_str().unwrap_or("")).tone(Tone::Danger));
        return rows;
    }
    let r = &scan["result"];
    if scan["phase"] != "done" || !r.is_object() {
        return rows;
    }
    let n = |k: &str| r[k].as_u64().unwrap_or(0) as usize;
    rows.push(Row::head(if r["stopped"] == true { "Last scan (stopped)" } else { "Last scan" }, 0));
    rows.push(Row::info("auto.found").icon("tv").label("Channels now").value(&n("found").to_string()).detail(&format!("Before: {}. New: {}.", n("before"), n("new"))));
    if r["kind"] == "full" {
        if n("gone") > 0 {
            rows.push(Row::info("auto.gone").icon("circle-x").label("Not found again").value(&n("gone").to_string()).tone(Tone::Warning));
        }
        rows.push(Row::info("auto.back").icon("undo-2").label("Put back").value(&format!("{} hidden, {} favourites", n("hidden"), n("favorites"))));
        if n("missing") > 0 {
            rows.push(Row::info("auto.missing").icon("circle-x").label("Edits lost").value(&count_words(n("missing"))).detail("They were hidden or favourite, and the scan did not find them again.").tone(Tone::Warning));
        }
    } else {
        rows.push(Row::info("auto.saved").icon("signal").label("RF channels added to").value(&format!("{} of {}", n("saved"), n("checked"))));
        if let Some(silent) = r["silent"].as_array().filter(|s| !s.is_empty()) {
            let words = silent.iter().filter_map(Value::as_u64).map(|rf| rf.to_string()).collect::<Vec<_>>().join(", ");
            rows.push(Row::info("auto.silent").icon("signal").label("No signal on RF").value(&words).detail("Their channels stay in the list.").tone(Tone::Warning));
        }
    }
    rows
}

// -------------------------------------------------------------------------------------------------------------------- Channel tuning

fn rf_range(antenna: bool) -> Vec<u64> {
    if antenna { (2..=36).collect() } else { (1..=135).collect() }
}

/// A signal's word and colour.
fn verdict(locked: bool, strength: u64) -> (&'static str, Tone) {
    match (locked, strength) {
        (false, _) | (_, 0) => ("No signal", Tone::Danger),
        (_, 1..=39) => ("Weak", Tone::Danger),
        (_, 40..=69) => ("Fair", Tone::Warning),
        _ => ("Good", Tone::Positive),
    }
}

fn tune_rows(c: &Ctx) -> Vec<Row> {
    let status = c.docs.get(STATUS);
    let tune = &status["tune"];
    let measuring = tune.is_object();
    let rfs = rf_range(antenna(c));
    let picked = tune["rf"].as_u64().or_else(|| c.local.get(RF).as_u64()).or_else(|| entries(c).iter().find_map(|e| e["rf"].as_u64())).filter(|rf| rfs.contains(rf)).unwrap_or(rfs[0]);
    let options: Vec<String> = rfs.iter().map(|rf| format!("RF {rf}")).collect();
    let choices = rfs.clone();
    let mut pick = Row::stepper("tune.rf", &options).icon("antenna").label("RF channel").index(rfs.iter().position(|r| *r == picked)).act(move |a| match a {
        Arg::Index(i) => {
            let Some(&rf) = choices.get(i) else { return Vec::new() };
            let mut ops = vec![Op::Set(RF.into(), json!(rf))];
            if measuring {
                // a key held down tunes once, where it stops
                ops.push(Op::Later { key: RETUNE.into(), ms: 400, then: vec![post("/v1/channels/tune", json!({"rf": rf}))] });
            }
            ops
        }
        _ => Vec::new(),
    });
    let known: Vec<String> = entries(c).iter().filter(|e| e["rf"].as_u64() == Some(picked)).map(|e| format!("{} {}", e["number"].as_str().unwrap_or(""), e["name"].as_str().unwrap_or("")).trim().to_owned()).collect();
    pick.detail = if known.is_empty() { "Not in the list".into() } else { format!("In the list: {}", known.join(", ")) };

    let mut rows = vec![Row::head("Measure", 0), pick];
    let busy = status["busy"].as_str();
    rows.push(if measuring {
        Row::action("tune.go", "Stop").icon("x").label("Stop measuring").detail("Gives the tuner back to Live TV").does(vec![post("/v1/channels/tune/stop", json!({}))])
    } else {
        Row::action("tune.go", "Measure")
            .icon("play")
            .label("Measure this channel")
            .detail(busy.unwrap_or("Takes the tuner: Live TV stops while measuring"))
            .enabled(busy.is_none() && status["scan"]["phase"] != "running")
            .does(vec![post("/v1/channels/tune", json!({"rf": picked}))])
    });
    if !measuring {
        return rows;
    }

    let (locked, strength) = (tune["locked"] == true, tune["strength"].as_u64().unwrap_or(0));
    let (word, tone) = verdict(locked, strength);
    let best = c.local.get(BEST);
    let mut meter = Row::slider("tune.signal", 0.0, 100.0, 1.0)
        .icon("gauge")
        .label(&format!("Signal on RF {picked}"))
        .tone(tone)
        .mark(best["strength"].as_f64().filter(|_| best["rf"].as_u64() == Some(picked)))
        .num(strength as f64)
        .value_text(word);
    meter.info = true;
    let mut words = vec![format!("Strength {strength}%")];
    if let Some(q) = tune["quality"].as_u64() {
        words.push(format!("Quality {q}%"));
    }
    meter.detail = words.join(" \u{b7} ");
    rows.push(Row::head("Signal", 0));
    rows.push(meter);
    let found = &tune["found"];
    rows.push(Row::info("tune.found").icon("tv").label("Found on this channel").value(&match found["major"].as_u64() {
        Some(major) => format!("{major}.{} {}", found["minor"].as_u64().unwrap_or(0), found["name"].as_str().unwrap_or("")).trim().to_owned(),
        None if locked => "Reading\u{2026}".into(),
        None => "Nothing".into(),
    }));

    let in_list = tune["in_list"] == true;
    rows.push(Row::head("List", 0));
    rows.push(
        Row::action("tune.save", "Add")
            .icon("plus")
            .label(if in_list { "Update in the list" } else { "Add to the list" })
            .detail("Adds this RF channel's channels. Nothing else changes.")
            .enabled(locked)
            .does(vec![post("/v1/channels/tune/save", json!({}))]),
    );
    rows.push(
        Row::action("tune.delete", "Remove")
            .icon("trash-2")
            .label("Remove from the list")
            .detail("Deletes this RF channel's channels from the list")
            .danger()
            .enabled(in_list)
            .does(ask("trash-2", &format!("Remove RF {picked}?"), "Its channels leave the list, with their favourites. A scan finds them again.", "Remove", "Keep them", true, vec![post("/v1/channels/tune/delete", json!({}))])),
    );
    rows
}

// -------------------------------------------------------------------------------------------------------------------- Channel Manager

fn manager_answered(_: &Ctx, name: &str, data: &Value) -> Vec<Op> {
    match name {
        ACT if data.get("error").is_some() => vec![toast(&why(data)), list_get()],
        ACT => vec![list_get()],
        _ => Vec::new(),
    }
}

fn edit(body: Value) -> Op {
    post("/v1/channels/edit", body)
}

/// The menu of one channel: what it can be and where it can go.
fn menu(c: &Ctx, index: usize, group: Option<&str>) -> Op {
    let all = entries(c);
    let e = &all[index];
    let id = e["id"].as_str().unwrap_or("").to_owned();
    let name = format!("{} {}", e["number"].as_str().unwrap_or(""), e["name"].as_str().unwrap_or("")).trim().to_owned();
    let hidden = e["hidden"] == true;
    let mut options = Vec::new();
    // the order a move works in: the whole list, or the group's own
    let line: Vec<String> = match group {
        Some(g) => docs_list(c)["groups"].as_array().into_iter().flatten().find(|x| x["name"] == g).and_then(|x| x["channels"].as_array()).into_iter().flatten().filter_map(|i| i.as_str().map(str::to_owned)).collect(),
        None => all.iter().filter_map(|x| x["id"].as_str().map(str::to_owned)).collect(),
    };
    let at = line.iter().position(|i| *i == id);
    if group.is_none() {
        options.push(if hidden { Pick::new("show", "Show") } else { Pick::new("hide", "Hide") });
        for g in docs_list(c)["groups"].as_array().into_iter().flatten().filter_map(|g| g["name"].as_str()) {
            let has = e["favorites"].as_array().is_some_and(|f| f.iter().any(|x| x == g));
            options.push(if has { Pick::new(&format!("unfav:{g}"), &format!("Remove from favourites {g}")) } else { Pick::new(&format!("fav:{g}"), &format!("Add to favourites {g}")) });
        }
    } else {
        options.push(Pick::new("unfav", "Remove from this group"));
    }
    if at.is_some_and(|i| i > 0) {
        options.push(Pick::new("up", "Move up"));
    }
    if at.is_some_and(|i| i + 1 < line.len()) {
        options.push(Pick::new("down", "Move down"));
    }
    if group.is_none() {
        options.push(Pick::new("delete", "Delete from the list"));
    }
    let group = group.map(str::to_owned);
    let title = name.clone();
    Op::Pick(Rc::new(ChoiceSpec {
        title,
        options,
        current: String::new(),
        write: Box::new(move |to| {
            let ids = json!([id]);
            let neighbour = |step: isize| at.and_then(|i| line.get(i.checked_add_signed(step)?)).cloned();
            match (to, group.as_deref()) {
                ("hide", _) => vec![edit(json!({"action": "hide", "ids": ids}))],
                ("show", _) => vec![edit(json!({"action": "show", "ids": ids}))],
                ("up" | "down", g) => match neighbour(if to == "up" { -1 } else { 1 }) {
                    Some(other) => vec![edit(match g {
                        Some(g) => json!({"action": "favorite-move", "group": g, "id": id, "to": other}),
                        None => json!({"action": "move", "id": id, "to": other}),
                    })],
                    None => Vec::new(),
                },
                ("unfav", Some(g)) => vec![edit(json!({"action": "unfavorite", "ids": ids, "group": g}))],
                ("delete", _) => ask("trash-2", &format!("Delete {name}?"), "It leaves the list with its favourites. A scan finds it again.", "Delete", "Keep it", true, vec![edit(json!({"action": "delete", "ids": ids}))]),
                (other, _) => match other.split_once(':') {
                    Some(("fav", g)) => vec![edit(json!({"action": "favorite", "ids": ids, "group": g}))],
                    Some(("unfav", g)) => vec![edit(json!({"action": "unfavorite", "ids": ids, "group": g}))],
                    _ => Vec::new(),
                },
            }
        }),
    }))
}

fn manager_rows(c: &Ctx) -> Vec<Row> {
    let all = entries(c);
    let groups: Vec<&Value> = docs_list(c)["groups"].as_array().into_iter().flatten().collect();
    let mut rows = Vec::new();
    if docs_list(c).get("error").is_some() || all.is_empty() {
        let text = if docs_list(c).is_null() { "Reading the list\u{2026}" } else { "No channels yet. Auto tuning finds them." };
        rows.push(Row::empty("No channels", text, "tv", 0));
        rows.push(Row::empty("No favourites", text, "star", 1));
        return rows;
    }
    rows.push(Row::note(HIDDEN_WORDS, 0));
    for (i, e) in all.iter().enumerate().take(MAX_ROWS) {
        let hidden = e["hidden"] == true;
        let favourites: Vec<&str> = e["favorites"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        let mut tags = Vec::new();
        if hidden {
            tags.push("Hidden".to_owned());
        }
        if !favourites.is_empty() {
            tags.push(format!("Favourite {}", favourites.join(", ")));
        }
        let label = format!("{} {}", e["number"].as_str().unwrap_or(""), e["name"].as_str().unwrap_or("")).trim().to_owned();
        let op = menu(c, i, None);
        rows.push(Row::link(&format!("chan.{}", e["id"].as_str().unwrap_or(""))).icon(if hidden { "eye-off" } else { "tv" }).label(&label).value(&tags.join(" \u{b7} ")).does(vec![op]));
    }
    if all.len() > MAX_ROWS {
        rows.push(Row::note(&format!("The first {MAX_ROWS} of {} channels are shown.", all.len()), 0));
    }
    let mut any = false;
    for g in groups {
        let name = g["name"].as_str().unwrap_or("");
        let ids: Vec<&str> = g["channels"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        if ids.is_empty() {
            continue;
        }
        any = true;
        rows.push(Row::head(&format!("Favourites {name}"), 1));
        for id in ids.into_iter().take(MAX_ROWS) {
            let Some(i) = all.iter().position(|e| e["id"] == id) else { continue };
            let e = &all[i];
            let label = format!("{} {}", e["number"].as_str().unwrap_or(""), e["name"].as_str().unwrap_or("")).trim().to_owned();
            let op = menu(c, i, Some(name));
            rows.push(Row::link(&format!("fav.{name}.{id}")).icon("star").label(&label).does(vec![op]).tab(1));
        }
    }
    if !any {
        rows.push(Row::empty("No favourites", "Add a channel to a favourites group from the Channels tab.", "star", 1));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::ctx::fixtures::{World, lg_with};

    fn world() -> World {
        World::new(lg_with(&[], &[]))
    }

    fn list() -> Value {
        json!({
            "mode": "antenna",
            "groups": [{"id": "200", "name": "A", "channels": ["c2", "c1"]}, {"id": "201", "name": "B", "channels": []}],
            "channels": [
                {"id": "c1", "number": "7-1", "name": "SEVEN", "rf": 7, "hidden": false, "favorites": ["A"]},
                {"id": "c2", "number": "7-2", "name": "SEVEN2", "rf": 7, "hidden": true, "favorites": ["A"]},
                {"id": "c3", "number": "29-1", "name": "TWO", "rf": 29, "hidden": false, "favorites": []}
            ],
            "backup": null
        })
    }

    fn running(kind: &str) -> Value {
        json!({"scan": {"phase": "running", "kind": kind, "progress": 37, "rf": 14, "found": 5, "stopping": false}, "tune": null, "backup": null, "busy": null})
    }

    fn idle() -> Value {
        json!({"scan": {"phase": "idle"}, "tune": null, "backup": null, "busy": null})
    }

    fn row<'a>(rows: &'a [Row], id: &str) -> &'a Row {
        rows.iter().find(|r| r.id == id).unwrap_or_else(|| panic!("no row {id}: {rows:?}"))
    }

    fn press(r: &Row) -> Vec<Op> {
        (r.act.as_ref().expect("a row that acts"))(Arg::Press)
    }

    /// The `then` of a confirm sheet's yes.
    fn confirmed(ops: &[Op]) -> Vec<Op> {
        let [Op::Ask(ask)] = ops else { panic!("{ops:?}") };
        ask.answers.iter().find(|a| a.id == "yes").unwrap().then.clone()
    }

    fn sent(op: &Op) -> (&str, &Value) {
        let Op::Send { method: "POST", path, body: Some(b), .. } = op else { panic!("{op:?}") };
        (path, b)
    }

    #[test]
    fn a_scan_asks_before_it_starts_and_says_what_a_full_one_does() {
        let mut w = world();
        w.docs.set(LIST, list());
        w.docs.set(STATUS, idle());
        let quick = press(row(&auto_rows(&w.ctx()), "auto.start"));
        let then = confirmed(&quick);
        assert_eq!(sent(&then[0]), ("/v1/channels/scan", &json!({"kind": "quick"})));
        w.local.set(KIND, json!(1));
        let rows = auto_rows(&w.ctx());
        let ops = press(row(&rows, "auto.start"));
        let Op::Ask(sheet) = &ops[0] else { panic!() };
        assert!(sheet.body.contains("hidden channels and favourites are put back") && sheet.body.contains("are gone"), "{}", sheet.body);
        assert_eq!(sent(&confirmed(&ops)[0]), ("/v1/channels/scan", &json!({"kind": "full"})));
    }

    #[test]
    fn a_scan_under_way_shows_its_progress_and_a_stop_and_nothing_to_start() {
        let mut w = world();
        w.docs.set(LIST, list());
        w.docs.set(STATUS, running("full"));
        let rows = auto_rows(&w.ctx());
        assert!(rows.iter().all(|r| r.id != "auto.start"));
        let meter = row(&rows, "auto.progress");
        assert_eq!((meter.num, meter.value_text.as_deref()), (37.0, Some("37%")));
        assert_eq!(meter.detail, "RF 14 \u{b7} 5 channels so far");
        assert_eq!(sent(&press(row(&rows, "auto.stop"))[0]).0, "/v1/channels/scan/stop");
    }

    #[test]
    fn a_tuner_in_use_blocks_the_start_and_says_why() {
        let mut w = world();
        w.docs.set(LIST, list());
        w.docs.set(STATUS, json!({"scan": {"phase": "idle"}, "tune": null, "backup": null, "busy": "A player is streaming from the tuner."}));
        let rows = auto_rows(&w.ctx());
        let start = row(&rows, "auto.start");
        assert!(!start.enabled && start.detail.contains("streaming"));
    }

    #[test]
    fn the_result_of_a_full_scan_says_what_came_back_and_what_did_not() {
        let mut w = world();
        w.docs.set(LIST, list());
        w.docs.set(
            STATUS,
            json!({"scan": {"phase": "done", "result": {"kind": "full", "stopped": false, "before": 3, "found": 4, "new": 2, "gone": 1, "hidden": 1, "favorites": 2, "missing": 1}}, "tune": null, "backup": {"at": 1, "count": 3}, "busy": null}),
        );
        let rows = auto_rows(&w.ctx());
        assert_eq!(row(&rows, "auto.found").value, "4");
        assert_eq!(row(&rows, "auto.back").value, "1 hidden, 2 favourites");
        assert_eq!(row(&rows, "auto.gone").value, "1");
        assert_eq!(sent(&press(row(&rows, "auto.restore"))[0]).0, "/v1/channels/restore");
    }

    #[test]
    fn the_page_asks_once_a_second_only_while_something_runs_and_the_page_is_open() {
        let mut w = world();
        w.local.set(ON, json!(true));
        let again = |ops: &[Op]| ops.iter().any(|o| matches!(o, Op::Later { key, ms: 1000, then } if key == POLL && matches!(&then[..], [Op::Send { method: "GET", .. }])));
        assert!(again(&answered(&w.ctx(), STATUS, &running("quick"))));
        assert!(!again(&answered(&w.ctx(), STATUS, &idle())), "an idle TV is not asked again");
        w.local.set(ON, json!(false));
        assert!(answered(&w.ctx(), STATUS, &running("quick")).is_empty(), "nothing after the page closed");
        w.local.set(ON, json!(true));
        w.local.set(WAS, json!(true));
        let ended = answered(&w.ctx(), STATUS, &idle());
        assert!(ended.iter().any(|o| matches!(o, Op::Send { method: "GET", path, .. } if path == "/v1/channels")), "the new list is read when the scan ends");
    }

    #[test]
    fn leaving_auto_tuning_keeps_the_scan_and_leaving_channel_tuning_lets_go_of_the_tuner() {
        let w = world();
        assert!(closed_poll(&w.ctx()).iter().all(|o| !matches!(o, Op::Send { .. })));
        assert!(closed_tune(&w.ctx()).iter().any(|o| matches!(o, Op::Send { method: "POST", path, .. } if path == "/v1/channels/tune/stop")));
    }

    #[test]
    fn a_refused_change_says_why_and_a_good_one_reads_the_list_again() {
        let w = world();
        let refused = json!({"error": {"code": "refused", "message": "a scan is running"}});
        let ops = answered(&w.ctx(), ACT, &refused);
        assert!(matches!(&ops[0], Op::Act { payload, .. } if payload["message"] == "a scan is running"));
        assert!(matches!(&manager_answered(&w.ctx(), ACT, &json!({"channels": []}))[..], [Op::Send { method: "GET", .. }]));
    }

    #[test]
    fn measuring_is_asked_for_and_the_signal_reads_with_a_verdict_and_the_best_so_far() {
        let mut w = world();
        w.docs.set(LIST, list());
        w.docs.set(STATUS, idle());
        let rows = tune_rows(&w.ctx());
        assert!(rows.iter().all(|r| r.id != "tune.signal"), "nothing is tuned until asked");
        assert_eq!(row(&rows, "tune.rf").detail, "In the list: 7-1 SEVEN, 7-2 SEVEN2");
        assert_eq!(sent(&press(row(&rows, "tune.go"))[0]), ("/v1/channels/tune", &json!({"rf": 7})));
        w.docs.set(STATUS, json!({"scan": {"phase": "idle"}, "tune": {"rf": 29, "locked": true, "strength": 55, "quality": 80, "state": "TUNE_COMPLETED", "found": {"major": 2, "minor": 1, "name": "TWO"}, "in_list": true}, "busy": null}));
        w.local.set(BEST, json!({"rf": 29, "strength": 72}));
        let rows = tune_rows(&w.ctx());
        let meter = row(&rows, "tune.signal");
        assert_eq!((meter.tone, meter.value_text.as_deref(), meter.mark, meter.num), (Tone::Warning, Some("Fair"), Some(72.0), 55.0));
        assert_eq!(meter.detail, "Strength 55% \u{b7} Quality 80%");
        assert_eq!(row(&rows, "tune.found").value, "2.1 TWO");
        let later = answered(&{ w.local.set(ON, json!(true)); w.ctx() }, STATUS, &w.docs.get(STATUS).clone());
        assert!(later.iter().any(|o| matches!(o, Op::Later { key, ms: 1000, .. } if key == POLL)), "it keeps reading while measuring");
        assert!(!later.iter().any(|o| matches!(o, Op::Set(k, _) if k == BEST)), "55 does not beat 72");
    }

    #[test]
    fn moving_to_another_rf_channel_retunes_once_where_it_stops_and_removing_asks_first() {
        let mut w = world();
        w.docs.set(LIST, list());
        w.docs.set(STATUS, json!({"scan": {"phase": "idle"}, "tune": {"rf": 7, "locked": true, "strength": 90, "in_list": true}, "busy": null}));
        let rows = tune_rows(&w.ctx());
        let step = row(&rows, "tune.rf");
        let ops = (step.act.as_ref().unwrap())(Arg::Index(8));
        assert!(matches!(&ops[0], Op::Set(k, v) if k == RF && v == &json!(10)));
        let Op::Later { key, ms: 400, then } = &ops[1] else { panic!("{ops:?}") };
        assert_eq!(key, RETUNE);
        assert_eq!(sent(&then[0]), ("/v1/channels/tune", &json!({"rf": 10})));
        let remove = press(row(&rows, "tune.delete"));
        assert!(matches!(&remove[..], [Op::Ask(_)]), "deleting never goes straight through");
        assert_eq!(sent(&confirmed(&remove)[0]).0, "/v1/channels/tune/delete");
        assert_eq!(sent(&press(row(&rows, "tune.save"))[0]).0, "/v1/channels/tune/save", "adding is one press and changes nothing else");
    }

    #[test]
    fn the_manager_lists_each_channel_with_what_it_is_and_the_menu_edits_by_id() {
        let mut w = world();
        w.docs.set(LIST, list());
        let rows = manager_rows(&w.ctx());
        let hidden = row(&rows, "chan.c2");
        assert_eq!(hidden.value, "Hidden \u{b7} Favourite A");
        let ops = press(hidden);
        let [Op::Pick(spec)] = &ops[..] else { panic!("{ops:?}") };
        let values: Vec<&str> = spec.options.iter().map(|p| p.value.as_str()).collect();
        assert_eq!(values, ["show", "unfav:A", "fav:B", "up", "down", "delete"]);
        assert_eq!(sent(&(spec.write)("show")[0]), ("/v1/channels/edit", &json!({"action": "show", "ids": ["c2"]})));
        assert_eq!(sent(&(spec.write)("fav:B")[0]).1, &json!({"action": "favorite", "ids": ["c2"], "group": "B"}));
        assert_eq!(sent(&(spec.write)("up")[0]).1, &json!({"action": "move", "id": "c2", "to": "c1"}));
        let gone = (spec.write)("delete");
        assert_eq!(sent(&confirmed(&gone)[0]).1, &json!({"action": "delete", "ids": ["c2"]}), "a delete is confirmed first");
        // the first channel has nothing above it, the last nothing below
        let first = press(row(&rows, "chan.c1"));
        let [Op::Pick(spec)] = &first[..] else { panic!() };
        assert!(!spec.options.iter().any(|p| p.value == "up"));
    }

    #[test]
    fn favourites_move_inside_their_group_in_the_groups_own_order() {
        let mut w = world();
        w.docs.set(LIST, list());
        let rows = manager_rows(&w.ctx());
        let first = row(&rows, "fav.A.c2");
        let ops = press(first);
        let [Op::Pick(spec)] = &ops[..] else { panic!() };
        let values: Vec<&str> = spec.options.iter().map(|p| p.value.as_str()).collect();
        assert_eq!(values, ["unfav", "down"], "c2 leads group A");
        assert_eq!(sent(&(spec.write)("down")[0]).1, &json!({"action": "favorite-move", "group": "A", "id": "c2", "to": "c1"}));
        assert_eq!(sent(&(spec.write)("unfav")[0]).1, &json!({"action": "unfavorite", "ids": ["c2"], "group": "A"}));
    }
}
