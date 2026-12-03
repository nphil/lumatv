//! The owner's locks at the one place every launch and input switch of LumaTV passes (`Shell::carry`): Home's dock, library and search,
//! the app switcher, the quick panel, the input picker, alerts and Settings. While the helper's `profiles` topic says anything is locked, a
//! launch (or a switch to a running app) is held and `POST /v1/profiles/locks/check` is asked; the helper decides what is locked (it owns the
//! age table). `200` lets the held call go, `403 pin_required` opens the owner's PIN pad, and the call goes once the PIN is right. With nothing
//! locked a launch goes at once and no question is asked.

use crate::kit::screen::Effect;
use crate::panels::env::tags;
use serde_json::{Value, json};

/// The input apps: a lock on an input names the port's app id.
const INPUT_PREFIX: &str = "com.webos.app.hdmi";

/// A call held until the check or the PIN lets it go.
#[derive(Debug, PartialEq)]
pub struct Held {
    pub effect: Effect,
    pub kind: &'static str,
    pub id: String,
}

#[derive(Debug, Default)]
pub struct Gate {
    any: bool,
    held: Option<Held>,
}

/// What a call becomes at the gate.
#[derive(Debug, PartialEq)]
pub enum Screened {
    /// Nothing is locked, or this is not a launch: it goes as it is.
    Pass(Effect),
    /// Held: this is the question to ask in its place.
    Ask(Effect),
}

/// The app or input a call opens: a launch by the app manager, or the app switcher bringing a running app forward.
fn target(effect: &Effect) -> Option<(&'static str, &str)> {
    let id = match effect {
        Effect::Luna { uri, payload, .. } if uri.to_ascii_lowercase().contains("applicationmanager/") && uri.ends_with("/launch") => payload.get("id")?.as_str()?,
        Effect::Channel { path, body } | Effect::ChannelRequest { path, body, .. } if path == "/v1/switcher" && body.get("op")?.as_str()? == "activate" => body.get("id")?.as_str()?,
        _ => return None,
    };
    Some((if id.starts_with(INPUT_PREFIX) { "input" } else { "app" }, id))
}

impl Gate {
    /// The `locks` of the helper's `profiles` topic: whether the owner has set any.
    pub fn set(&mut self, locks: Option<&Value>) {
        let named = |k: &str| locks.and_then(|l| l.get(k)).and_then(Value::as_array).is_some_and(|a| !a.is_empty());
        self.any = locks.and_then(|l| l.get("maxAge")).is_some_and(|a| !a.is_null()) || named("apps") || named("inputs");
    }

    pub fn screen(&mut self, effect: Effect) -> Screened {
        let Some((kind, id)) = target(&effect).filter(|_| self.any) else { return Screened::Pass(effect) };
        let (id, ask) = (id.to_owned(), Effect::Request { tag: tags::LOCK_CHECK, method: "POST".into(), path: "/v1/profiles/locks/check".into(), body: Some(json!({"kind": kind, "id": id})) });
        self.held = Some(Held { effect, kind, id });
        Screened::Ask(ask)
    }

    pub fn held(&self) -> Option<&Held> {
        self.held.as_ref()
    }

    pub fn take(&mut self) -> Option<Held> {
        self.held.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn launch(id: &str) -> Effect {
        Effect::Luna { tag: 1, uri: "luna://com.webos.applicationManager/launch".into(), payload: json!({"id": id}), subscribe: false }
    }

    #[test]
    fn nothing_is_asked_while_nothing_is_locked_and_a_launch_is_held_once_something_is() {
        let mut g = Gate::default();
        assert_eq!(g.screen(launch("netflix")), Screened::Pass(launch("netflix")));
        g.set(Some(&json!({"maxAge": null, "apps": [], "inputs": []})));
        assert_eq!(g.screen(launch("netflix")), Screened::Pass(launch("netflix")));
        g.set(Some(&json!({"maxAge": 12, "apps": [], "inputs": []})));
        let Screened::Ask(Effect::Request { path, body, .. }) = g.screen(launch("netflix")) else { panic!("held") };
        assert_eq!((path.as_str(), body), ("/v1/profiles/locks/check", Some(json!({"kind": "app", "id": "netflix"}))));
        assert_eq!(g.take().map(|h| h.effect), Some(launch("netflix")));
        assert!(g.take().is_none());
    }

    #[test]
    fn ports_are_inputs_the_switchers_activate_is_a_launch_and_other_calls_go() {
        let mut g = Gate::default();
        g.set(Some(&json!({"apps": ["x"]})));
        g.screen(launch("com.webos.app.hdmi2"));
        assert_eq!(g.held().map(|h| h.kind), Some("input"));
        let activate = Effect::Channel { path: "/v1/switcher".into(), body: json!({"op": "activate", "id": "youtube"}) };
        assert!(matches!(g.screen(activate), Screened::Ask(_)));
        assert_eq!(g.held().map(|h| (h.kind, h.id.as_str())), Some(("app", "youtube")));
        let quit = Effect::Channel { path: "/v1/switcher".into(), body: json!({"op": "quit", "id": "youtube"}) };
        assert!(matches!(g.screen(quit), Screened::Pass(_)));
        let home = Effect::Luna { tag: 1, uri: "luna://com.webos.applicationManager/launchDefaultApp".into(), payload: json!({"category": "home"}), subscribe: false };
        assert!(matches!(g.screen(home), Screened::Pass(_)));
    }
}
