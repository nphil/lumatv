//! Ready to watch, a page of Plugins: the helper's plugin that tells the TV when a title requested in Marquee has finished downloading
//! (`helper/app/src/ready.rs`). It asks first, in the words of its entry in the `plugins` topic; off is one press. While it is on, the page
//! draws what the plugin names (`plugin_rows`): how it is connected, what is snoozed, the server's address, the chip over full-screen
//! video, and the button that sends a test.

use super::plugin_rows::{Plugin, fact, field_rows, fields, text};
use crate::panels::hub;
use crate::settings::ctx::{Ctx, ask, toast};
use crate::settings::page::{Page, Read};
use crate::settings::row::{Arg, Op, Row};
use serde_json::{Value, json};

const ID: &str = "ready";
const PLUGIN: Plugin = Plugin { id: ID, sections: &["ready"] };
/// The name the switch's answer comes back under.
const SWITCH: &str = "ready.switch";

pub fn page() -> Page {
    Page::new("ready", "Ready to watch", "film")
        .parent("plugins")
        .reads(reads)
        .rows(rows)
        .summary(summary)
        .chip(chip)
        .answered(answered)
}

fn reads(_: &Ctx) -> Vec<Read> {
    vec![Read::owner(ID)]
}

/// The plugin's entry in the `plugins` topic: none from a helper that is not there, or older than the plugin.
fn entry<'a>(c: &'a Ctx) -> Option<&'a Value> {
    hub::plugin_of(c.helper("plugins")?, ID)
}

fn on(c: &Ctx) -> bool {
    entry(c).is_some_and(|e| text(e, "state") != "off")
}

/// The value of the row that opens the page: off, or how it stands in the plugin's words.
pub fn summary(c: &Ctx) -> String {
    match entry(c) {
        None => "Not available".into(),
        Some(_) if !on(c) => "Off".into(),
        Some(_) => fact(c, PLUGIN, "status").filter(|s| !s.is_empty()).unwrap_or_else(|| "On".into()),
    }
}

/// Connected is good news; connecting and waiting for the screen are news; anything else (a refusal, a server that does not answer) wants
/// the owner.
fn chip(c: &Ctx) -> Option<(String, &'static str)> {
    let words = summary(c);
    let tone = match () {
        _ if !on(c) || words == "On" || words.starts_with("Connecting") || words.starts_with("Waiting") => "info",
        _ if words.starts_with("Connected") => "positive",
        _ => "warning",
    };
    Some((words, tone))
}

fn answered(_: &Ctx, name: &str, data: &Value) -> Vec<Op> {
    let ok = data.get("ok").and_then(Value::as_bool) == Some(true);
    let why = || data.pointer("/error/message").and_then(Value::as_str).unwrap_or("the TV did not answer").to_string();
    match name {
        // switched on or off: the plugin's page came or went
        "topic:plugins" => vec![Op::Refresh],
        SWITCH if !ok => vec![toast(&format!("Not changed: {}", why()))],
        "action:ready:test" if !ok => vec![toast(&format!("Not sent: {}", why()))],
        _ => Vec::new(),
    }
}

fn switch(on: bool, code: &str) -> Op {
    let body = if on { json!({"on": true, "approve": code}) } else { json!({"on": false}) };
    Op::Send { name: Some(SWITCH.into()), method: "POST", path: format!("/v1/plugins/{ID}/switch"), body: Some(body) }
}

/// A glyph for the fields the plugin names.
fn icon(key: &str) -> &'static str {
    match key {
        "status" => "activity",
        "snooze" => "bell-off",
        "server" => "server",
        "chip" => "tv-minimal",
        "test" => "bell-ring",
        _ => "",
    }
}

fn rows(c: &Ctx) -> Vec<Row> {
    let Some(e) = entry(c) else {
        return vec![Row::empty("Not available", "The TV's helper is not answering, or does not have the Ready to watch plugin.", "film", 0)];
    };
    let (consent, code) = (text(e, "consent").to_string(), text(e, "approve").to_string());
    let shared = on(c);
    let mut rows = vec![Row::toggle("use").icon("film").label("Ready to watch").help(&consent).on(shared).detail(hub::failure(e).unwrap_or_default()).admin().act(move |a| match a {
        Arg::Toggle(true) => ask("film", "Tell this TV when a requested title is ready?", &consent, "Turn on", "Cancel", false, vec![switch(true, &code)]),
        Arg::Toggle(false) => vec![switch(false, "")],
        _ => Vec::new(),
    })];
    if !shared {
        return rows;
    }
    let Some(o) = c.owner(ID).filter(|o| o.known) else {
        rows.push(Row::note("The page comes once the plugin is running.", 0));
        return rows;
    };
    for (_, f) in fields(PLUGIN, &o.schema) {
        rows.extend(field_rows(c, PLUGIN, 0, f, icon(text(f, "key"))));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::ctx::fixtures::World;

    fn schema() -> Value {
        let fact = |key: &str| json!({"key": key, "label": key, "kind": {"type": "read-only", "value": {"capability": format!("plugin.{ID}.{key}")}}});
        json!({"sections": [{"id": "ready", "title": "Ready to watch", "fields": [
            fact("status"), fact("snooze"),
            {"key": "server", "label": "Server address", "kind": {"type": "text", "max_chars": 100, "secret": false}},
            {"key": "chip", "label": "Over full-screen video", "kind": {"type": "bool"}, "default": {"type": "bool", "value": true}},
            {"key": "test", "label": "Send a test", "kind": {"type": "action", "action": "test", "confirmation": "none", "verb": "Send"}}]}]})
    }

    fn world(state: &str) -> World {
        let mut w = World::new(crate::host::sio::Sio::new(0));
        w.topics.helper_up = true;
        w.topics.set_helper(
            "plugins",
            json!({"plugins": [], "firstParty": [{"id": ID, "name": "Ready to watch", "state": state, "firstParty": true,
                   "consent": "Shows a notice when a requested title is ready.", "approve": "c0de"}]}),
        );
        if state == "connected" {
            let mut o = crate::settings::src::Owner::new(ID);
            o.take(&json!({"ok": true, "version": 1, "schema": schema(), "effective": {"server": {"value": "http://192.168.1.69:8795"}, "chip": {"value": true}}}));
            w.owners.insert(ID.into(), o);
            w.topics.set_helper(&format!("plugin.{ID}.facts"), json!({"facts": {"status": "Connected to 192.168.1.69:8795", "snooze": "Nothing snoozed"}}));
        }
        w
    }

    fn row<'a>(rows: &'a [Row], id: &str) -> &'a Row {
        rows.iter().find(|r| r.id == id).unwrap_or_else(|| panic!("no row {id}"))
    }

    #[test]
    fn off_it_is_one_switch_that_asks_in_the_plugins_words() {
        let w = world("off");
        let c = w.ctx();
        assert_eq!(chip(&c), Some(("Off".into(), "info")));
        let r = rows(&c);
        assert_eq!(r.len(), 1, "the switch alone");
        let [Op::Ask(question)] = &(row(&r, "use").act.as_ref().unwrap())(Arg::Toggle(true))[..] else { panic!("it asks first") };
        assert_eq!(question.body, "Shows a notice when a requested title is ready.");
        assert!(
            matches!(&question.answers[1].then[..], [Op::Send { path, body: Some(b), .. }] if path.ends_with("/ready/switch") && b == &json!({"on": true, "approve": "c0de"}))
        );
    }

    #[test]
    fn on_it_says_how_it_stands_and_the_test_button_asks_the_plugin_to_send_one() {
        let w = world("connected");
        let c = w.ctx();
        assert_eq!(chip(&c), Some(("Connected to 192.168.1.69:8795".into(), "positive")));
        let r = rows(&c);
        assert_eq!((row(&r, "status").value.as_str(), row(&r, "snooze").value.as_str()), ("Connected to 192.168.1.69:8795", "Nothing snoozed"));
        assert_eq!(row(&r, "server").value, "http://192.168.1.69:8795");
        assert!(row(&r, "chip").on, "the chip over video is on unless turned off");
        assert!(matches!(&(row(&r, "test").act.as_ref().unwrap())(Arg::Press)[..], [Op::Send { path, .. }] if path == "/v1/plugins/ready/actions/test"));
    }
}
