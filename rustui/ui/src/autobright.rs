//! Auto brightness as the helper publishes it (the `autobright` topic, `helper/app/src/autobright.rs`): what Quick Settings' tiles and
//! Settings › Picture show beside OLED pixel brightness, and where a slider sends the owner's value while it is on.
//!
//! While it is on, a slider's value goes to the helper rather than to LG's service, as Android's and iOS's auto brightness take it: the
//! value chosen is the level wanted in the room's light at that moment, and the helper's curve follows it from then on. The helper
//! writes it at once and publishes it, so the slider shows the topic's `level`, the value on the panel, and never jumps back.

use serde_json::{Value, json};

pub const TOPIC: &str = "autobright";
/// The owner's switch in theme.json, as Settings names it and as a pointer into the document.
pub const SWITCH: &str = "system.autoBrightness";
pub const POINTER: &str = "/system/autoBrightness";
pub const LEVEL: &str = "/v1/autobright/level";
pub const RESET: &str = "/v1/autobright/reset";
pub const LABEL: &str = "Auto brightness";
pub const ICON: &str = "sun-medium";
pub const HELP: &str = "Adjusts OLED pixel brightness, not picture black level. In SDR, including games, it learns this profile’s choices from the room light, time of day and what’s on screen.";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// The owner's switch.
    pub on: bool,
    /// The helper drives the value of the picture in force.
    pub active: bool,
    /// The value on the panel, as the helper last read or wrote it.
    pub level: Option<f64>,
    /// What a row says under its name.
    pub detail: &'static str,
    /// The corrections the helper has learned from since the last reset; known only while it is on.
    pub learned: Option<u64>,
    /// The apps among them.
    pub apps: u64,
    /// The room's light as 0-100 on the helper's dark-to-lit scale ([`room_percent`]); known only while the helper follows the room and says its scale.
    pub room: Option<u8>,
    /// A manual dimming the helper keeps for now and does not learn from (the topic's `temporary`): Auto is on but is not driving the level.
    pub paused: bool,
}

/// The room's light as a percentage of the helper's dark-to-lit scale (its `reach`): `dark` lux and below is 0, `bright` lux and above is 100,
/// logarithmic between, as the eye takes light. Both ends come from the helper's topic, so the reading follows the scale it learns on.
pub fn room_percent(lux: f64, dark: f64, bright: f64) -> Option<u8> {
    if bright <= dark {
        return None;
    }
    let x = (lux - dark).max(0.0);
    Some((100.0 * (1.0 + x).ln() / (1.0 + bright - dark).ln()).clamp(0.0, 100.0).round() as u8)
}

/// The owner's switch as the theme holds it (at [`SWITCH`]): off unless it says `true`.
pub fn switched_on(switch: Option<&Value>) -> bool {
    switch.and_then(Value::as_bool) == Some(true)
}

/// The state from the owner's switch and the helper's topic.
pub fn state(on: bool, topic: Option<&Value>) -> State {
    let t = topic.unwrap_or(&Value::Null);
    let active = on && t.get("active").and_then(Value::as_bool) == Some(true);
    let detail = if !on {
        ""
    } else if active {
        "Following the room"
    } else {
        match t.get("hold").and_then(Value::as_str) {
            Some("hdr") => "Paused for HDR",
            Some("range") => "Waiting for the picture format",
            Some("profile") => "Waiting for the active profile",
            Some("panel dim") => "Paused while Home dims the screen",
            Some("error") => "The light sensor is not answering",
            _ => "Starting",
        }
    };
    let learned = if on { t.get("learned").and_then(Value::as_u64) } else { None };
    let apps = if on { t.get("apps").and_then(Value::as_u64).unwrap_or(0) } else { 0 };
    let num = |k: &str| t.get(k).and_then(Value::as_f64);
    let room = if active { num("lux").zip(num("darkLux")).zip(num("brightLux")).and_then(|((lux, dark), bright)| room_percent(lux, dark, bright)) } else { None };
    let paused = on && t.get("temporary").is_some_and(|v| v.is_object());
    State { on, active, level: active.then(|| t.get("level").and_then(Value::as_f64)).flatten(), detail, learned, apps, room, paused }
}

/// The line under Settings › Picture's auto brightness switch.
pub fn learned_line(n: u64, apps: u64) -> String {
    let adjustments = format!("Learned from {n} {}", if n == 1 { "adjustment" } else { "adjustments" });
    if n == 0 { adjustments } else { format!("{adjustments} across {apps} {}", if apps == 1 { "app" } else { "apps" }) }
}

/// The theme patch of the switch.
pub fn patch(on: bool) -> Value {
    json!({"system": {"autoBrightness": on}})
}

/// The body of `POST /v1/autobright/level`.
pub fn level_body(v: f64) -> Value {
    json!({"value": v.round().clamp(0.0, 100.0)})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_room_reads_dark_to_lit_on_a_log_scale() {
        assert_eq!([0.0, 1.0, 2.0, 7.0, 30.0, 400.0].map(|lux| room_percent(lux, 1.0, 30.0)), [Some(0), Some(0), Some(20), Some(57), Some(100), Some(100)]);
        assert_eq!(room_percent(7.0, 1.0, 150.0), Some(39), "the scale's ends are the helper's");
        assert_eq!(room_percent(7.0, 30.0, 30.0), None);
    }

    #[test]
    fn the_level_is_the_helpers_only_while_it_drives_the_picture() {
        let s = state(switched_on(patch(true).pointer(POINTER)), Some(&json!({"active": true, "level": 42, "hold": null})));
        assert_eq!((s.on, s.active, s.level, s.detail), (true, true, Some(42.0), "Following the room"));
        let s = state(true, Some(&json!({"active": false, "level": 100, "hold": "hdr"})));
        assert_eq!((s.active, s.level, s.detail), (false, None, "Paused for HDR"));
        assert!(!switched_on(None) && !switched_on(Some(&json!("on"))), "off unless the switch says true");
        assert_eq!(state(false, Some(&json!({"active": true, "level": 42, "learned": 3}))), State::default());
        assert_eq!(state(true, Some(&json!({"learned": 3}))).learned, Some(3));
        assert_eq!(state(true, Some(&json!({"learned": 3, "apps": 2}))).apps, 2);
        let seen = json!({"active": true, "lux": 7.0, "darkLux": 1.0, "brightLux": 30.0});
        assert_eq!(state(true, Some(&seen)).room, Some(57));
        assert_eq!(state(true, Some(&json!({"active": false, "lux": 7.0, "darkLux": 1.0, "brightLux": 30.0}))).room, None, "no reading while the helper is not following the room");
        assert_eq!(state(true, Some(&json!({"active": true, "lux": null, "darkLux": 1.0, "brightLux": 30.0}))).room, None);
        assert_eq!(state(true, Some(&json!({"active": true, "lux": 7.0}))).room, None, "no % without the scale's ends");
        let dim = json!({"active": true, "temporary": {"level": 5, "until": 1}});
        assert!(state(true, Some(&dim)).paused && !state(false, Some(&dim)).paused, "paused only while Auto is on");
        assert!(!state(true, Some(&json!({"active": true, "temporary": null}))).paused);
        assert_eq!(
            (learned_line(0, 0), learned_line(1, 1), learned_line(12, 3)),
            ("Learned from 0 adjustments".to_owned(), "Learned from 1 adjustment across 1 app".to_owned(), "Learned from 12 adjustments across 3 apps".to_owned())
        );
    }
}
