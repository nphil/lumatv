//! Home Assistant, a page of Plugins (`settings/PageHomeAssistant.qml`, `PluginRows.js`): the settings page of LumaShow's Home Assistant
//! plugin, drawn from the schema the helper serves for it (`GET /v1/settings/home-assistant`) and written through the same route, so a choice
//! made here is the plugin's setting, as it is on the Show. The pickers (the doorbell's events) are lists the plugin makes from Home Assistant (`plugin_rows`).
//!
//! What is not here, on purpose: the address and the access token. They are the owner's alone, given from a shell on the TV
//! (`lumatv-helper ha-link`, the token on standard input) so that no key press, no route of the helper and no plugin can set either. This
//! page shows the address and whether a token is kept, and can forget them: that only ever takes access away.
//!
//! The plugin asks first, as the cameras do: off, the page is its switch in the words of its entry under `firstParty` in the `plugins`
//! topic, and the Smart home card, the doorbell pop-up, Home Assistant's alerts and the weather's entity are gone; off is
//! one press. The link outlasts the switch: the TV's voice and its ESPHome device use it whatever the switch says.

use crate::panels::hub;
use super::plugin_rows::{Plugin, ask_all, field_rows, fields, text};
use crate::settings::ctx::{Ctx, ask, toast};
use crate::settings::page::{Page, Read};
use crate::settings::row::{Arg, Op, Row};
use serde_json::{Value, json};

const ID: &str = "home-assistant";
/// The sections the plugin declares that are still drawn, in the order the tabs are (a section it does not declare leaves its tab with a
/// line saying so). Its room, lights-and-scenes and presence sections set the At home card, which Smart home replaced, and are left out.
const PLUGIN: Plugin = Plugin { id: ID, sections: &["connection", "doorbell", "notifications"] };
/// The name the switch's answer comes back under.
const SWITCH: &str = "homeassistant.switch";

pub fn page() -> Page {
    Page::new("homeassistant", "Home Assistant", "house-wifi")
        .parent("plugins")
        .tabs(&["Connection", "Doorbell", "Alerts"])
        .reads(reads)
        .rows(rows)
        .summary(words)
        .chip(chip)
        .opened(opened)
        .answered(answered)
}

fn reads(_: &Ctx) -> Vec<Read> {
    vec![Read::owner(ID)]
}

fn opened(_: &Ctx) -> Vec<Op> {
    vec![Op::Set("asked".into(), json!(""))]
}

/// Where it stands, in one word (`PluginHub.haState`; see [`hub::ha_state`]).
pub fn state(c: &Ctx) -> String {
    hub::ha_state(c.helper("plugins").unwrap_or(&Value::Null), c.helper("ha.link").unwrap_or(&Value::Null))
}

/// A short phrase for a row that opens the page (`PluginHub.haWords`).
pub fn words(c: &Ctx) -> String {
    hub::ha_words(c.helper("plugins").unwrap_or(&Value::Null), c.helper("ha.link").unwrap_or(&Value::Null)).into()
}

/// The plugin's switch: its entry under `firstParty` (the program's own, under `plugins`, has no words to approve). None from a helper
/// that is not there.
fn switch_entry<'a>(c: &'a Ctx) -> Option<&'a Value> {
    c.helper("plugins")?.get("firstParty")?.as_array()?.iter().find(|p| p.get("id").and_then(Value::as_str) == Some(ID))
}

fn switch(on: bool, code: &str) -> Op {
    let body = if on { json!({"on": true, "approve": code}) } else { json!({"on": false}) };
    Op::Send { name: Some(SWITCH.into()), method: "POST", path: format!("/v1/plugins/{ID}/switch"), body: Some(body) }
}

fn chip(c: &Ctx) -> Option<(String, &'static str)> {
    let tone = match state(c).as_str() {
        "connected" => "positive",
        "refused" | "inert" => "danger",
        "off" | "unlinked" | "connecting" => "info",
        _ => "warning",
    };
    Some((words(c), tone))
}

fn answered(c: &Ctx, name: &str, data: &Value) -> Vec<Op> {
    match name {
        // the link or the plugin came or went: the page's schema may have appeared or gone
        "topic:plugins" | "topic:ha.link" => vec![Op::Refresh],
        SWITCH if data.get("ok").and_then(Value::as_bool) != Some(true) => {
            vec![toast(&format!("Not changed: {}", data.pointer("/error/message").and_then(Value::as_str).unwrap_or("the TV did not answer")))]
        }
        // The lists are asked again when the page is opened and when the link comes up or goes; the last answer stays until the next.
        "owner:home-assistant" => {
            let Some(o) = c.owner(ID).filter(|o| o.known) else { return Vec::new() };
            let key = state(c);
            if c.local.text("asked") == key {
                return Vec::new();
            }
            let mut ops = vec![Op::Set("asked".into(), json!(key))];
            ops.extend(ask_all(PLUGIN, &o.schema));
            ops
        }
        _ => Vec::new(),
    }
}

fn link<'a>(c: &'a Ctx, key: &str) -> Option<&'a Value> {
    c.helper("ha.link").and_then(|l| l.get(key)).filter(|v| !v.is_null())
}

fn rows(c: &Ctx) -> Vec<Row> {
    let Some(e) = switch_entry(c) else {
        return (0..PLUGIN.sections.len()).map(|t| Row::empty("Not available", "The TV's helper is not answering.", "house-wifi", t)).collect();
    };
    let (consent, code) = (text(e, "consent").to_string(), text(e, "approve").to_string());
    let on = text(e, "state") != "off";
    let mut rows = vec![Row::toggle("use").tab(0).icon("house-wifi").label("Home Assistant").help(&consent).on(on).detail(hub::failure(e).unwrap_or_default()).admin().act(move |a| match a {
        Arg::Toggle(true) => ask("house-wifi", "Use Home Assistant?", &consent, "Turn on", "Cancel", false, vec![switch(true, &code)]),
        Arg::Toggle(false) => vec![switch(false, "")],
        _ => Vec::new(),
    })];
    if !on {
        rows.extend((1..PLUGIN.sections.len()).map(|t| Row::empty("Home Assistant is off", "Switch it on under Connection.", "power", t)));
        return rows;
    }
    let token = link(c, "token").is_some_and(|t| t.as_bool() != Some(false));
    let mut own = vec![
        Row::link("onhome").tab(0).icon("house-wifi").label("On the TV").help("The lights, sensors and devices Home Assistant shares with this TV, and which of them Home's Smart home card shows. Shared and controlled from Home Assistant's LumaShow integration").value(&super::onhome::words(c)).does(vec![Op::Open { page: "onhome".into(), arg: crate::settings::row::PageArg::None }]),
        {
            let mut r = Row::info("address").tab(0).icon("globe").label("Address").help("Set with lumatv-helper ha-link, in a shell on the TV");
            r.value = link(c, "address").map(crate::host::sio::js::string).filter(|a| !a.is_empty()).unwrap_or_else(|| "Not set".into());
            r
        },
        {
            let mut r = Row::info("token").tab(0).icon("key-round").label("Access token").help("Kept on this TV and never shown. Set with lumatv-helper ha-link, in a shell on the TV");
            r.value = if token { "Saved" } else { "Not saved" }.into();
            r
        },
        Row::action("forget", "Forget")
            .tab(0)
            .icon("unplug")
            .label("Forget link")
            .help("Deletes the saved address and token")
            .danger()
            .enabled(token && state(c) != "off")
            .admin()
            .does(ask("unplug", "Forget the link?", "The saved address and token are deleted. Linking again is done from a shell on the TV.", "Forget", "Cancel", true, vec![Op::Send { name: None, method: "POST", path: format!("/v1/plugins/{ID}/actions/lease.ha.forget"), body: Some(json!({})) }])),
    ];
    let Some(o) = c.owner(ID).filter(|o| o.known) else {
        // no page from the plugin yet: the first tab only, the others say why
        own.extend((1..PLUGIN.sections.len()).map(|t| Row::empty("Not available yet", &format!("{} is set once Home Assistant is linked and the plugin is running.", ["", "The doorbell", "Alerts"][t]), "house-wifi", t)));
        rows.extend(own);
        return rows;
    };
    let mut first = Vec::new();
    let mut rest = Vec::new();
    for (tab, f) in fields(PLUGIN, &o.schema) {
        let made = field_rows(c, PLUGIN, tab, f, icon(f.get("key").and_then(Value::as_str).unwrap_or("")));
        if tab == 0 { first.extend(made) } else { rest.extend(made) }
    }
    for t in 1..PLUGIN.sections.len() {
        if !rest.iter().any(|r| r.tab == t) {
            rest.push(Row::empty("Nothing to set", "The plugin has no settings for this.", "house-wifi", t));
        }
    }
    rows.extend(first);
    rows.extend(own);
    rows.extend(rest);
    rows
}

/// A glyph for the fields the plugin names; the rest have none (the QML rows have none either).
fn icon(key: &str) -> &'static str {
    match key {
        "state" => "plug",
        "notify_doorbell" | "notify_ha" => "bell",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::ctx::fixtures::World;

    fn schema() -> Value {
        json!({"sections": [
            {"id": "connection", "title": "Connection", "fields": [{"key": "state", "label": "Connection", "kind": {"type": "read-only", "value": {"capability": "plugin.home-assistant.link"}}}]},
            {"id": "room", "title": "This room", "fields": [{"key": "room", "label": "Room", "kind": {"type": "choice", "options": {"provider": "rooms"}}}]},
            {"id": "doorbell", "title": "Doorbell", "fields": [
                {"key": "doorbell", "label": "Doorbell", "kind": {"type": "ordered-set", "max_items": 2, "options": {"provider": "doorbells"}}},
                {"key": "notify_doorbell", "label": "Tell me when it rings", "kind": {"type": "bool"}}]},
            {"id": "presence", "title": "Who is in the room", "fields": [{"key": "hold", "label": "Still here for", "kind": {"type": "integer", "min": 10, "max": 600, "step": 10, "unit": "s"}}]},
            {"id": "notifications", "title": "Notifications", "fields": [{"key": "notify_ha", "label": "Home Assistant's notifications", "kind": {"type": "bool"}}]}
        ]})
    }

    fn world(link: &str) -> World {
        let mut w = World::new(crate::host::sio::Sio::new(0));
        w.topics.helper_up = true;
        let entry = json!({"id": ID, "name": "Home Assistant", "state": "on", "firstParty": true, "consent": "Shows what Home Assistant shares.", "approve": "c0de"});
        w.topics.set_helper("plugins", json!({"plugins": [{"id": "home-assistant", "state": "connected"}], "firstParty": [entry]}));
        w.topics.set_helper("ha.link", json!({"state": link, "address": "http://ha.local:8123", "token": true}));
        let mut o = crate::settings::src::Owner::new(ID);
        o.take(&json!({"ok": true, "version": 1, "schema": schema(), "effective": {
            "room": {"value": "kitchen"}, "doorbell": {"value": ["event.front"]}, "hold": {"value": 60}, "notify_ha": {"value": true}}}));
        w.owners.insert(ID.into(), o);
        w
    }

    fn row<'a>(rows: &'a [Row], id: &str) -> &'a Row {
        rows.iter().find(|r| r.id == id).unwrap_or_else(|| panic!("no row {id}"))
    }

    #[test]
    fn the_page_says_where_the_link_stands_in_the_words_of_the_plugin_hub() {
        let mut w = world("connected");
        assert_eq!((words(&w.ctx()), chip(&w.ctx())), ("Connected".into(), Some(("Connected".into(), "positive"))));
        w.topics.set_helper("ha.link", json!({"state": "auth_failed"}));
        assert_eq!(chip(&w.ctx()), Some(("Token refused".into(), "danger")));
        w.topics.set_helper("ha.link", json!({"state": "off"}));
        assert_eq!(words(&w.ctx()), "Not linked");
        w.topics.set_helper("plugins", json!({"plugins": [], "firstParty": []}));
        assert_eq!(words(&w.ctx()), "Not switched on");
        w.topics.set_helper("plugins", json!({"plugins": [{"id": "home-assistant", "state": "inert"}]}));
        assert_eq!(words(&w.ctx()), "Cannot run");
    }

    #[test]
    fn a_picker_lists_what_the_plugin_answered_marks_the_choice_and_writes_it_to_the_plugins_page() {
        let mut w = world("connected");
        w.docs.set("choices:home-assistant:doorbells", json!({"ok": true, "page": {"state": "ready", "rows": [{"id": "event.front", "label": "Front", "detail": "Hall"}, {"id": "event.back", "label": "Back"}, {"id": "event.side", "label": "Side"}], "more": true}}));
        let r = rows(&w.ctx());
        // an ordered set: the order is shown, a pick is added after the others, a second pick removes, the limit holds
        assert_eq!((row(&r, "doorbell:event.front").value.as_str(), row(&r, "doorbell:event.front").detail.as_str()), ("1", "Hall"));
        let add = (row(&r, "doorbell:event.back").act.as_ref().unwrap())(Arg::Press);
        assert!(matches!(&add[..], [Op::Owner { owner, key, value }] if owner == ID && key == "doorbell" && value == &json!(["event.front", "event.back"])));
        let drop = (row(&r, "doorbell:event.front").act.as_ref().unwrap())(Arg::Press);
        assert!(matches!(&drop[..], [Op::Owner { value, .. }] if value == &json!([])));
        assert!(rows(&w.ctx()).iter().any(|r| r.text == "First 3 shown"));
        assert!(row(&r, "notify_ha").on);
        // the At home card's room and presence settings are not drawn
        assert!(r.iter().all(|r| !r.id.starts_with("room") && r.id != "hold" && r.id != "presence"));
        assert_eq!(r.iter().map(|r| r.tab).max(), Some(2));
        w.topics.set_helper("plugin.home-assistant.facts", json!({"facts": {"link": "Connected"}}));
        assert_eq!(row(&rows(&w.ctx()), "state").value, "Connected");
    }

    #[test]
    fn a_list_not_yet_asked_says_loading_and_one_the_plugin_cannot_make_says_why() {
        let mut w = world("offline");
        assert!(rows(&w.ctx()).iter().any(|r| r.text == "Loading\u{2026}"));
        w.docs.set("choices:home-assistant:doorbells", json!({"ok": true, "page": {"state": "offline", "rows": [], "more": false}}));
        assert!(rows(&w.ctx()).iter().any(|r| r.text == "Offline"));
    }

    #[test]
    fn the_address_is_shown_not_typed_the_token_never_and_forgetting_asks_first() {
        let w = world("connected");
        let r = rows(&w.ctx());
        assert_eq!((row(&r, "address").value.as_str(), row(&r, "token").value.as_str()), ("http://ha.local:8123", "Saved"));
        assert!(r.iter().all(|r| !r.value.contains("secret")) && row(&r, "address").act.is_none());
        let forget = row(&r, "forget");
        assert!(forget.enabled && forget.danger);
        assert!(matches!(&(forget.act.as_ref().unwrap())(Arg::Press)[..], [Op::Ask(a)] if matches!(&a.answers[1].then[..], [Op::Send { path, .. }] if path.ends_with("/actions/lease.ha.forget"))));
        let mut w = world("unconfigured");
        w.topics.set_helper("ha.link", json!({"state": "unconfigured"}));
        assert!(!row(&rows(&w.ctx()), "forget").enabled, "nothing to forget");
    }

    #[test]
    fn without_the_plugins_page_only_the_connection_tab_has_rows_and_the_others_say_so() {
        let mut w = world("connected");
        w.owners.clear();
        let r = rows(&w.ctx());
        assert!(r.iter().filter(|r| r.tab == 0).all(|r| matches!(r.id.as_str(), "use" | "address" | "token" | "forget" | "onhome")));
        assert_eq!(r.iter().filter(|r| r.kind == crate::settings::row::Kind::Empty).count(), 2);
    }

    #[test]
    fn the_lists_are_asked_once_per_link_state_and_again_when_it_changes() {
        let mut w = world("connected");
        let first = answered(&w.ctx(), "owner:home-assistant", &Value::Null);
        let asked: Vec<&str> = first.iter().filter_map(|o| if let Op::Send { path, .. } = o { path.rsplit('/').next() } else { None }).collect();
        assert_eq!(asked, ["doorbells?limit=64"]);
        w.local.set("asked", json!("connected"));
        assert!(answered(&w.ctx(), "owner:home-assistant", &Value::Null).is_empty());
        w.topics.set_helper("ha.link", json!({"state": "offline"}));
        assert_eq!(answered(&w.ctx(), "owner:home-assistant", &Value::Null).len(), 2, "the key and the list");
        assert!(matches!(&answered(&w.ctx(), "topic:ha.link", &Value::Null)[..], [Op::Refresh]));
    }

    #[test]
    fn off_the_page_is_its_switch_that_asks_in_the_plugins_words_and_on_it_is_one_press_off() {
        let mut w = world("connected");
        let entry = json!({"id": ID, "name": "Home Assistant", "state": "off", "firstParty": true, "consent": "Shows what Home Assistant shares.", "approve": "c0de"});
        w.topics.set_helper("plugins", json!({"plugins": [], "firstParty": [entry]}));
        assert_eq!(chip(&w.ctx()), Some(("Not switched on".into(), "info")));
        let r = rows(&w.ctx());
        assert_eq!(r.iter().filter(|r| r.tab == 0).count(), 1, "the switch alone");
        assert!(r.iter().filter(|r| r.tab > 0).all(|r| r.kind == crate::settings::row::Kind::Empty && r.label == "Home Assistant is off"));
        let [Op::Ask(question)] = &(row(&r, "use").act.as_ref().unwrap())(Arg::Toggle(true))[..] else { panic!("it asks first") };
        assert_eq!(question.body, "Shows what Home Assistant shares.");
        assert!(matches!(&question.answers[1].then[..], [Op::Send { path, body: Some(b), .. }] if path == "/v1/plugins/home-assistant/switch" && b == &json!({"on": true, "approve": "c0de"})));
        assert_eq!(answered(&w.ctx(), SWITCH, &json!({"ok": false, "error": {"message": "enabled.json: denied"}})).len(), 1, "a refused switch says why");
        let r = rows(&world("connected").ctx());
        assert!(row(&r, "use").on);
        assert!(matches!(&(row(&r, "use").act.as_ref().unwrap())(Arg::Toggle(false))[..], [Op::Send { body: Some(b), .. }] if b == &json!({"on": false})));
    }
}
