//! The items of the card: what each tile of the helper's `onhome` topic, and each camera, is as something to look at and press.
//!
//! The helper says everything in words (a name, a line of status, a glyph, a tone, what OK does: `helper/app/src/onhome/tile.rs`); an item is
//! that, read once into what the card draws and the keys decide on. Nothing here knows Home Assistant's attributes.

use super::layout::{Face, Size};
use serde_json::Value;

/// What an item is: it decides how it is drawn and what a press does with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Light,
    /// A switch, a plug, a fan: a thing that is on or off.
    Switch,
    /// A scene or a script.
    Scene,
    /// A sensor that reads a number or words.
    Sensor,
    /// A sensor that is on or off (a door, a motion sensor).
    Binary,
    Climate,
    Cover,
    Lock,
    Media,
    Camera,
    /// The quiet entry "Hidden · N" at the end of All: OK lists what this profile has hidden.
    Hidden,
}

/// What OK does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// Switches it, at once: a light, a switch, a fan.
    Toggle,
    /// Runs it: a scene, a script.
    Run,
    /// Locks it, at once.
    Lock,
    /// Asks whether to unlock it.
    Unlock,
    /// Says why it does nothing: a lamp, a switch, a fan or a scene that Home Assistant lets the TV do nothing to. A press on it opens no sheet,
    /// which would hold nothing.
    Refused,
    /// Opens its pop-up: everything that does not switch, run or lock (a thermostat, a cover, a sensor, a camera, a thing that is only shown).
    Popup,
}

/// What a held OK does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    Nothing,
    /// The colour sheet of a lamp.
    Colour,
    /// The controls of a thing that has finer ones than its press (a fan's speed).
    Controls,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// The entity's id, or `camera:<id>` for a camera.
    pub id: String,
    pub kind: Kind,
    pub name: String,
    pub area: String,
    /// The status in words ("On · 60%", "21.4°C", "Open").
    pub words: String,
    pub icon: String,
    pub tone: String,
    /// Switched on, lit, open: what the glyph and the switch show.
    pub on: bool,
    /// Home Assistant cannot reach it, or no longer shares it: it looks unavailable and offers nothing.
    pub gone: bool,
    /// The kind's own size; the profile's arrangement may give it another.
    pub size: Size,
    /// When its state last changed other than by a number (Unix seconds).
    pub changed: Option<f64>,
    pub ctl: Ctl,
    pub press: Press,
    pub hold: Hold,
    /// The colour a lit lamp shows.
    pub rgb: Option<[u8; 3]>,
    /// How bright it is, 0 to 1: the strength of a lamp's glow.
    pub level: f32,
    /// Why the TV may do nothing to it, in the helper's words (empty when it may).
    pub why: String,
    /// The helper offers it both `turn_on` and `turn_off`: a press sends the state it wants, never a toggle that inverts whatever the lamp is by then.
    pub sets: bool,
}

/// What the helper's `ctl` says in numbers and words: what the read-outs of wide and large cards show and what the pop-up's controls set.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ctl {
    /// A lamp's level, percent; none while it is off.
    pub brightness: Option<u8>,
    pub dimmable: bool,
    pub colour: bool,
    /// A lamp's white now, and the ends of its range, in kelvin.
    pub kelvin: Option<u32>,
    pub kelvin_range: Option<(u32, u32)>,
    pub effects: Vec<String>,
    /// A fan's speeds in percent (none where there are more than twelve), and the one it is at, from 1 (0: off).
    pub steps: Vec<u32>,
    pub speed: u32,
    /// A thermostat's target and the room's temperature and humidity now, the range it holds in heat-cool, its mode and the modes it has, the
    /// ends and the step of its target.
    pub target: Option<f64>,
    pub current: Option<f64>,
    pub humidity: Option<f64>,
    pub low: Option<f64>,
    pub high: Option<f64>,
    pub mode: String,
    pub modes: Vec<String>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: Option<f64>,
    pub unit: String,
    /// A sensor that reads a number: the number, its unit above, and its class (temperature, humidity, ...).
    pub number: bool,
    pub value: Option<f64>,
    pub class: String,
}

impl Ctl {
    fn of(ctl: &Value) -> Self {
        let num = |k: &str| ctl.get(k).and_then(Value::as_f64);
        let list = |k: &str| ctl.get(k).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect()).unwrap_or_default();
        let kelvin = ctl.get("kelvin").filter(|k| k.is_object());
        let kel = |k: &str| kelvin.and_then(|o| o.get(k)).and_then(Value::as_f64).map(|v| v.round() as u32);
        Self {
            brightness: num("brightness").map(|b| b.clamp(0.0, 100.0).round() as u8),
            dimmable: ctl.get("dimmable").and_then(Value::as_bool) == Some(true),
            colour: ctl.get("colour").and_then(Value::as_bool) == Some(true),
            kelvin: kel("now"),
            kelvin_range: kel("min").zip(kel("max")),
            effects: list("effects"),
            steps: ctl.get("steps").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_f64).map(|v| v.round() as u32).collect()).unwrap_or_default(),
            speed: num("speed").map_or(0, |v| v.max(0.0) as u32),
            target: num("target"),
            current: num("current"),
            humidity: num("humidity"),
            low: num("low"),
            high: num("high"),
            mode: ctl.get("mode").and_then(Value::as_str).unwrap_or("").to_owned(),
            modes: list("modes"),
            min: num("min"),
            max: num("max"),
            step: num("step"),
            unit: ctl.get("unit").and_then(Value::as_str).unwrap_or("").to_owned(),
            number: ctl.get("kind").and_then(Value::as_str) == Some("number"),
            value: num("value"),
            class: ctl.get("class").and_then(Value::as_str).unwrap_or("").to_owned(),
        }
    }
}

/// The id of the entry "Hidden · N".
pub const HIDDEN_ID: &str = "hidden";

impl Item {
    /// The id the helper knows the card by: an entity's id, or a camera's own.
    pub fn card_id(&self) -> &str {
        camera_of(&self.id).unwrap_or(&self.id)
    }

    /// The verb of a press that wants the item `on` or off: that state, not a toggle.
    pub fn power_verb(&self, on: bool) -> &'static str {
        match (self.sets, on) {
            (true, true) => "on",
            (true, false) => "off",
            (false, _) => "toggle",
        }
    }

    /// What the item shows and offers by size: a fan is not a plug, a sensor that reads a number is not one that says words.
    pub fn face(&self) -> Face {
        match self.kind {
            Kind::Light => Face::Light,
            Kind::Switch if self.id.starts_with("fan.") => Face::Fan,
            Kind::Switch => Face::Plug,
            Kind::Climate => Face::Thermostat,
            Kind::Sensor if self.ctl.number => Face::Number,
            Kind::Camera => Face::Camera,
            Kind::Cover => Face::Cover,
            Kind::Lock => Face::Lock,
            Kind::Media => Face::Media,
            Kind::Scene | Kind::Binary | Kind::Sensor | Kind::Hidden => Face::Plain,
        }
    }

    /// Whether the status words are what the item is for (a reading, a state) and the name is the line under it.
    pub fn headline(&self) -> bool {
        matches!(self.kind, Kind::Sensor | Kind::Binary | Kind::Climate | Kind::Cover | Kind::Lock | Kind::Media)
    }

    /// Whether the item is a switch that is drawn as one: a control with a track and a thumb.
    pub fn has_switch(&self) -> bool {
        self.kind == Kind::Switch && self.press == Press::Toggle
    }

    /// Whether it is a thing of the house that can be lit (a lamp).
    pub fn is_lamp(&self) -> bool {
        self.kind == Kind::Light
    }

    /// The name the card shows: Home Assistant's own "name without area", since the card says the room beside the glyph.
    pub fn title(&self) -> String {
        without_area(&self.name, &self.area)
    }
}

/// `name` less the room it starts with, as a whole word, and with its first letter capital ("Kitchen light" in the Kitchen is "Light"). A name
/// that is only the room, or that does not start with it, is kept as it is.
pub fn without_area(name: &str, area: &str) -> String {
    let (name, area) = (name.trim(), area.trim());
    let n = area.len();
    if n == 0 || name.len() <= n || !name.is_char_boundary(n) || name[..n].to_lowercase() != area.to_lowercase() {
        return name.to_owned();
    }
    let rest = &name[n..];
    if !rest.starts_with(|c: char| c.is_whitespace() || matches!(c, '-' | ':' | '\u{b7}' | '\u{2013}' | '\u{2014}' | '_')) {
        return name.to_owned();
    }
    let rest = rest.trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '-' | ':' | '\u{b7}' | '\u{2013}' | '\u{2014}' | '_'));
    let mut chars = rest.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => name.to_owned(),
    }
}

fn text(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_owned()
}

fn strings(v: &Value, k: &str) -> Vec<String> {
    v.get(k).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect()).unwrap_or_default()
}

/// The item of one tile of the topic.
pub fn of_tile(tile: &Value) -> Option<Item> {
    let id = text(tile, "id");
    if id.is_empty() {
        return None;
    }
    let group = text(tile, "group");
    let domain = id.split('.').next().unwrap_or("");
    let ctl = tile.get("ctl").cloned().unwrap_or(Value::Null);
    let can = strings(tile, "can");
    let verbs = strings(tile, "verbs");
    let why = text(tile, "why");
    let gone = tile.get("available").and_then(Value::as_bool) == Some(false);
    let has = |v: &str| can.iter().any(|c| c == v);
    let kind = match (group.as_str(), domain) {
        ("lights", _) => Kind::Light,
        ("switches", _) => Kind::Switch,
        ("scenes", _) => Kind::Scene,
        ("climate", _) => Kind::Climate,
        ("covers", _) => Kind::Cover,
        ("locks", _) => Kind::Lock,
        ("media", _) => Kind::Media,
        ("sensors", "binary_sensor") => Kind::Binary,
        ("sensors", _) => Kind::Sensor,
        _ => Kind::Sensor,
    };
    let on = match kind {
        Kind::Light | Kind::Switch | Kind::Binary => ctl.get("on").and_then(Value::as_bool).unwrap_or(false),
        Kind::Media => text(tile, "tone") == "on",
        _ => false,
    };
    let press = if gone {
        Press::Popup
    } else if has("toggle") {
        Press::Toggle
    } else if has("run") {
        Press::Run
    } else if has("lock") {
        Press::Lock
    } else if has("unlock") {
        Press::Unlock
    } else if matches!(kind, Kind::Light | Kind::Switch | Kind::Scene) && !why.is_empty() {
        Press::Refused
    } else {
        Press::Popup
    };
    // a lamp with a level, a colour, a white or an effect to set has a sheet for them; a fan has its speed; the rest has nothing under a hold
    let dimmable = ctl.get("dimmable").and_then(Value::as_bool) == Some(true);
    let colour = ctl.get("colour").and_then(Value::as_bool) == Some(true);
    let kelvin = ctl.get("kelvin").is_some_and(|k| !k.is_null());
    let effects = ctl.get("effects").and_then(Value::as_array).is_some_and(|e| !e.is_empty());
    let may = verbs.iter().any(|v| v == "turn_on");
    let hold = match kind {
        Kind::Light if !gone && may && (dimmable || colour || kelvin || effects) => Hold::Colour,
        Kind::Switch if !gone && domain == "fan" && verbs.iter().any(|v| v == "set_percentage") => Hold::Controls,
        _ => Hold::Nothing,
    };
    let rgb = ctl.get("rgb").and_then(Value::as_array).and_then(|a| {
        let c: Vec<u8> = a.iter().filter_map(Value::as_f64).map(|v| v.clamp(0.0, 255.0).round() as u8).collect();
        (c.len() == 3).then(|| [c[0], c[1], c[2]])
    });
    let level = ctl.get("brightness").and_then(Value::as_f64).map_or(1.0, |b| (b / 100.0).clamp(0.05, 1.0)) as f32;
    let ctl = Ctl::of(&ctl);
    let mut item = Item {
        id,
        kind,
        name: text(tile, "name"),
        area: text(tile, "area"),
        words: text(tile, "words"),
        icon: text(tile, "icon"),
        tone: text(tile, "tone"),
        on: on && !gone,
        gone,
        size: Size::Small,
        changed: tile.get("changed").and_then(Value::as_f64),
        ctl,
        press,
        hold,
        rgb: rgb.filter(|_| on && !gone),
        level,
        why,
        sets: verbs.iter().any(|v| v == "turn_on") && verbs.iter().any(|v| v == "turn_off"),
    };
    item.size = item.face().default_size();
    Some(item)
}

/// A room's name as a camera's room is compared to an area: case and spacing ignored.
fn plain(name: &str) -> String {
    name.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_lowercase).collect()
}

/// The camera `cam` of the cameras topic as an item (a still, a name; OK opens the pop-up on its full view). Its room is the Scrypted room, in
/// the spelling of the area of the same name when one of `areas` matches.
pub fn of_camera(cam: &Value, areas: &[&str]) -> Option<Item> {
    let id = cam.get("id").and_then(Value::as_str).filter(|i| !i.is_empty())?;
    let online = cam.get("online").and_then(Value::as_bool) == Some(true);
    let name = cam.get("name").and_then(Value::as_str).filter(|n| !n.is_empty()).unwrap_or(id).to_owned();
    let room = cam.get("room").and_then(Value::as_str).map(str::trim).unwrap_or("");
    let area = areas.iter().find(|a| plain(a) == plain(room)).map_or(room, |a| *a);
    let mut item = Item {
        id: format!("camera:{id}"),
        kind: Kind::Camera,
        name,
        area: area.to_owned(),
        words: if online { "Live".into() } else { "Offline".into() },
        icon: "camera".into(),
        tone: if online { "info".into() } else { "muted".into() },
        on: false,
        gone: !online,
        size: Size::Small,
        changed: None,
        ctl: Ctl::default(),
        press: Press::Popup,
        hold: Hold::Nothing,
        rgb: None,
        level: 1.0,
        why: String::new(),
        sets: false,
    };
    item.size = item.face().default_size();
    Some(item)
}

/// The entry "Hidden · N" for `n` things this profile has hidden.
pub fn of_hidden(n: usize) -> Item {
    Item {
        id: HIDDEN_ID.into(),
        kind: Kind::Hidden,
        name: format!("Hidden \u{b7} {n}"),
        area: String::new(),
        words: String::new(),
        icon: "eye-off".into(),
        tone: "muted".into(),
        on: false,
        gone: false,
        size: Size::Small,
        changed: None,
        ctl: Ctl::default(),
        press: Press::Popup,
        hold: Hold::Nothing,
        rgb: None,
        level: 1.0,
        why: String::new(),
        sets: false,
    }
}

/// The stand-in item of a room button's pop-up (`id` is the pop-up's, `name` the button's).
pub fn of_room(id: &str, name: &str) -> Item {
    Item { id: id.into(), name: name.into(), icon: "house".into(), ..of_hidden(0) }
}

/// The items of the card, in the base order: every camera of the topic, then the tiles as the helper lists them.
pub fn of_topics(onhome: &Value, cameras: &Value) -> Vec<Item> {
    let tiles: Vec<Item> = onhome.get("tiles").and_then(Value::as_array).into_iter().flatten().filter_map(of_tile).collect();
    let areas: Vec<&str> = tiles.iter().map(|t| t.area.as_str()).filter(|a| !a.is_empty()).collect();
    let cams: Vec<Item> = cameras.get("cameras").and_then(Value::as_array).into_iter().flatten().filter_map(|c| of_camera(c, &areas)).collect();
    cams.into_iter().chain(tiles).collect()
}

/// The id of the camera of an item, if it is one.
pub fn camera_of(id: &str) -> Option<&str> {
    id.strip_prefix("camera:")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn lamp() -> Value {
        json!({"id": "light.lamp", "name": "Lamp", "group": "lights", "words": "On \u{b7} 60%", "tone": "on", "icon": "lightbulb", "available": true, "can": ["toggle"],
               "verbs": ["turn_on", "turn_off", "toggle"], "ctl": {"on": true, "dimmable": true, "brightness": 60, "colour": true, "rgb": [255, 0, 128], "effects": ["Rainbow"], "kelvin": null}})
    }

    #[test]
    fn a_lamp_is_lit_in_its_own_colour_at_its_own_level_and_a_hold_opens_its_sheet() {
        let i = of_tile(&lamp()).unwrap();
        assert_eq!((i.kind, i.on, i.rgb, i.press, i.hold, i.size), (Kind::Light, true, Some([255, 0, 128]), Press::Toggle, Hold::Colour, Size::Small));
        assert!((i.level - 0.6).abs() < 1e-6);
        let mut off = lamp();
        off["ctl"]["on"] = json!(false);
        off["ctl"]["rgb"] = Value::Null;
        let i = of_tile(&off).unwrap();
        assert_eq!((i.on, i.rgb), (false, None), "off is not lit");
        // a plain on/off lamp has nothing to hold for; one the integration does not let the TV switch is only shown
        let mut plain = lamp();
        plain["ctl"] = json!({"on": true, "dimmable": false, "colour": false, "kelvin": null, "effects": []});
        assert_eq!(of_tile(&plain).unwrap().hold, Hold::Nothing);
        let mut shown = lamp();
        shown["can"] = json!([]);
        shown["verbs"] = json!([]);
        let i = of_tile(&shown).unwrap();
        assert_eq!((i.press, i.hold), (Press::Popup, Hold::Nothing));
    }

    #[test]
    fn what_a_press_does_follows_what_the_tile_can_do_and_a_sensor_opens_its_history() {
        let sensor = json!({"id": "sensor.t", "name": "Hall", "group": "sensors", "words": "21.4\u{b0}C", "tone": "info", "icon": "thermometer", "available": true, "can": [], "verbs": [], "ctl": {"kind": "number", "value": 21.4, "unit": "\u{b0}C", "class": "temperature"}});
        let i = of_tile(&sensor).unwrap();
        assert_eq!((i.kind, i.press, i.headline(), i.face()), (Kind::Sensor, Press::Popup, true, Face::Number));
        let door = json!({"id": "binary_sensor.d", "name": "Door", "group": "sensors", "words": "Open", "tone": "on", "icon": "door-open", "available": true, "can": [], "verbs": [], "ctl": {"kind": "binary", "on": true}});
        let i = of_tile(&door).unwrap();
        assert_eq!((i.kind, i.press, i.on, i.face()), (Kind::Binary, Press::Popup, true, Face::Plain));
        let scene = json!({"id": "scene.movie", "name": "Movie", "group": "scenes", "words": "Scene", "tone": "muted", "icon": "sparkles", "available": true, "can": ["run"], "verbs": ["turn_on"], "ctl": {}});
        assert_eq!(of_tile(&scene).unwrap().press, Press::Run);
        let lock = json!({"id": "lock.f", "name": "Front", "group": "locks", "words": "Locked", "tone": "ok", "icon": "lock", "available": true, "can": ["unlock"], "verbs": ["lock"], "ctl": {"state": "locked"}});
        assert_eq!(of_tile(&lock).unwrap().press, Press::Unlock);
        let climate = json!({"id": "climate.t", "name": "Thermostat", "group": "climate", "words": "68\u{b0}", "tone": "off", "icon": "thermometer", "available": true, "can": ["sheet"], "verbs": ["set_temperature"], "ctl": {}});
        let i = of_tile(&climate).unwrap();
        assert_eq!((i.press, i.size), (Press::Popup, Size::Wide), "a thermostat has more to say: wide unless the profile says otherwise");
        // a thing that is gone offers nothing, whatever it could do
        let mut gone = lamp();
        gone["available"] = json!(false);
        let i = of_tile(&gone).unwrap();
        assert_eq!((i.gone, i.on, i.press, i.hold, i.rgb), (true, false, Press::Popup, Hold::Nothing, None));
    }

    #[test]
    fn every_camera_comes_first_with_the_area_of_its_room_and_opens_the_pop_up() {
        let cams = json!({"cameras": [{"id": "front", "name": "Front door", "online": true, "room": "living  ROOM"}, {"id": "back", "online": false, "room": "Shed"}, {"id": "side", "online": true, "room": null}]});
        let mut lamp = lamp();
        lamp["area"] = json!("Living Room");
        let items = of_topics(&json!({"tiles": [lamp]}), &cams);
        assert_eq!(items.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), ["camera:front", "camera:back", "camera:side", "light.lamp"], "no cap on cameras");
        assert_eq!((items[0].press, items[0].gone, items[0].size, camera_of(&items[0].id), items[0].card_id()), (Press::Popup, false, Size::Wide, Some("front"), "front"));
        assert_eq!((items[0].area.as_str(), items[1].area.as_str(), items[2].area.as_str()), ("Living Room", "Shed", ""), "the area's own spelling, else the camera's room, else none");
        assert_eq!((items[1].name.as_str(), items[1].gone, items[1].words.as_str()), ("back", true, "Offline"));
        assert_eq!((camera_of("light.lamp"), items[3].card_id()), (None, "light.lamp"));
    }

    #[test]
    fn each_kind_shows_the_face_that_has_its_sizes_and_the_helpers_numbers_are_read() {
        let fixture: Value = serde_json::from_str(include_str!("../../../../../tests/fixtures/onhome-r2.json")).unwrap();
        let items = of_topics(&fixture["onhome"], &fixture["cameras"]);
        let face = |id: &str| items.iter().find(|i| i.card_id() == id).unwrap_or_else(|| panic!("{id}")).face();
        assert_eq!(
            ["light.kitchen_color", "switch.coffee", "fan.bedroom", "climate.hall", "sensor.hall_temperature", "binary_sensor.front_door", "scene.movie", "cover.blinds", "lock.front_door", "media_player.tv", "273"].map(face),
            [Face::Light, Face::Plug, Face::Fan, Face::Thermostat, Face::Number, Face::Plain, Face::Plain, Face::Cover, Face::Lock, Face::Media, Face::Camera]
        );
        let get = |id: &str| items.iter().find(|i| i.card_id() == id).unwrap();
        let lamp = get("light.kitchen_color");
        assert_eq!((lamp.ctl.brightness, lamp.ctl.kelvin_range, lamp.ctl.kelvin, lamp.ctl.effects.len(), lamp.changed), (Some(78), Some((2000, 6500)), None, 2, Some(1799999940.0)));
        let fan = get("fan.bedroom");
        assert_eq!((fan.ctl.steps.clone(), fan.ctl.speed), (vec![33, 67, 100], 2));
        let hall = get("climate.hall");
        assert_eq!((hall.ctl.current, hall.ctl.target, hall.ctl.modes.clone(), hall.ctl.min, hall.ctl.step, hall.ctl.unit.as_str()), (Some(70.0), None, vec!["off".to_owned(), "heat_cool".to_owned()], Some(55.0), Some(0.5), "\u{b0}C"));
        let t = get("sensor.hall_temperature");
        assert_eq!((t.ctl.number, t.ctl.value, t.ctl.class.as_str()), (true, Some(21.4), "temperature"));
        assert_eq!(get("273").area, "Entry", "a camera whose room is no area keeps its room");
    }

    #[test]
    fn a_name_starting_with_its_room_drops_it_and_any_other_name_is_kept() {
        assert_eq!(without_area("Kitchen lights", "Kitchen"), "Lights");
        assert_eq!(without_area("living room - floor lamp", "Living Room"), "Floor lamp");
        assert_eq!(without_area("Kitchen", "Kitchen"), "Kitchen", "a name that is only the room stays");
        assert_eq!(without_area("Kitchenette light", "Kitchen"), "Kitchenette light", "only a whole word is the room");
        assert_eq!(without_area("Front Door Light", "Front Yard"), "Front Door Light");
        assert_eq!(without_area("Lights", ""), "Lights", "no room, no change");
        assert_eq!(without_area("\u{c9}tage lampe", "\u{c9}tage"), "Lampe");
        let mut t = lamp();
        t["name"] = json!("Hall lamp");
        t["area"] = json!("Hall");
        let i = of_tile(&t).unwrap();
        assert_eq!((i.area.as_str(), i.name.as_str(), i.title().as_str()), ("Hall", "Hall lamp", "Lamp"));
    }
}
