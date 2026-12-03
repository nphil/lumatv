//! Home & look (`settings/PageLook.qml`, `docs/mocks/30-settings-home`): the theme's few knobs a person changes from the sofa
//! (`theme.json`, the file `lumatv theme set` and Home's popovers write: a row writes a patch that applies at once and is saved), in four
//! tabs; the rows that are the TV's own settings (Power On Screen on Home, Always Ready on Standby) go through LG's service on LG's keys.
//! LG's ad and tip switches live in People & access. Where the pop-ups appear has its own page, the screensaver's sources too.

use crate::settings::ctx::{Ctx, Spec, ask, toast};
use crate::settings::names;
use super::util::{SAVER_AFTER_MIN, idle_wait_row};
use super::weather_source;
use crate::settings::page::{Page, Read};
use crate::home::clock_card::{Face, MAX_PLACES, places_listed};
use crate::settings::row::{Arg, Ask, ChoiceSpec, Op, Pick, Row, ShellRequest, patch_of, settings};
use lumatv_tokens::CardGlass;
use serde_json::{Value, json};
use std::rc::Rc;

pub fn page() -> Page {
    Page::new("look", "Home & look", "house").section("look").reads(reads).rows(rows).opened(|_| weather_source::opened()).answered(|c, name, _| weather_source::answered(c, name))
}

fn reads(_: &Ctx) -> Vec<Read> {
    vec![
        Read::owner("base.weather"),
        Read::lg("general", &["lifeOnScreenMode", "homeAutoLaunch"]),
        Read::lg("option", &["lifeOnScreenEnergySaving", "lifeOnScreenNotification", "lifeOnScreenUsingMotionSensor"]),
        Read::lg("other", &["lgLogoDisplay"]),
    ]
}

/// A switch on one key of the theme, in the row `row` (id, tab, icon, label, help), on where the key reads `default` when it is not written.
fn theme_toggle(c: &Ctx, row: (&str, usize, &str, &str, &str), path: &str, default: bool) -> Row {
    let (id, tab, icon, label, help) = row;
    let path = path.to_string();
    Row::toggle(id).tab(tab).icon(icon).label(label).help(help).on(c.theme_flag(&path, default)).act(move |a| match a {
        Arg::Toggle(v) => vec![Op::Patch(patch_of(&path, json!(v)))],
        _ => Vec::new(),
    })
}

/// A few exclusive options on the theme, each option's patch given by `patch`.
fn theme_seg(id: &str, tab: usize, icon: &str, label: &str, options: &[&str], index: Option<usize>, patch: impl Fn(usize) -> Value + 'static) -> Row {
    Row::seg(id, options).tab(tab).icon(icon).label(label).index(index).act(move |a| match a {
        Arg::Index(i) => vec![Op::Patch(patch(i))],
        _ => Vec::new(),
    })
}

const MATERIALS: [&str; 3] = ["dark", "light", "auto"];
const DEPTHS: [&str; 3] = ["flat", "normal", "deep"];
const CARD_GLASS: [CardGlass; 4] = [CardGlass::Clear, CardGlass::Frosted, CardGlass::Liquid, CardGlass::Glazed];
const STYLES: [&str; 3] = ["clock", "art", "off"];
const ART_EVERY: [u64; 3] = [5, 15, 60];
const STANDBY_HOURS: [u64; 4] = [0, 2, 4, 8];

fn rows(c: &Ctx) -> Vec<Row> {
    let mut rows = Vec::new();
    // ---- Look
    let material = c.theme_str("material").unwrap_or("auto");
    let mut appearance = theme_seg("material", 0, "moon", "Appearance", &["Dark", "Light", "Auto"], MATERIALS.iter().position(|m| *m == material), |i| json!({"material": MATERIALS[i]}));
    appearance.help = "Auto follows the wallpaper's brightness.".into();
    if material == "auto" {
        appearance.detail = if c.light { "Light now" } else { "Dark now" }.into();
    }
    rows.push(appearance);
    rows.push(Row::link("themes").tab(0).icon("palette").label("Themes").does(vec![Op::Open { page: "themes".into(), arg: Default::default() }]));
    let face = if c.theme_at("clock.enabled").and_then(Value::as_bool) == Some(false) { None } else { Some(Face::of(c.theme_str("clock.style"))) };
    rows.push(clock_row(face));
    rows.push(Row::link("wallpaper").tab(0).icon("wallpaper").label("Wallpaper").does(vec![Op::Shell(ShellRequest::Wallpaper)]));
    let depth = c.theme_str("depth.level").unwrap_or("normal");
    rows.push(theme_seg("depth", 0, "blend", "Glass depth", &["Flat", "Normal", "Deep"], DEPTHS.iter().position(|m| *m == depth), |i| json!({"depth": {"level": DEPTHS[i]}})));
    let glass = CARD_GLASS.iter().copied().find(|style| Some(style.id()) == c.theme_str("cardGlass")).unwrap_or(CardGlass::Clear);
    let labels = CARD_GLASS.map(|style| style.label());
    rows.push(
        theme_seg("cardglass", 0, "layers", "Glass type", &labels, Some(glass.index()), |i| json!({"cardGlass": CARD_GLASS[i].id()}))
            .help("Choose the material used by glass surfaces."),
    );
    let strength = c.theme_num(&format!("glassStrength.{}", glass.id()), 1.0).clamp(0.0, 1.0);
    rows.push(
        Row::slider("glassstrength", 0.0, 100.0, 1.0).tab(0).icon("sliders-vertical").label("Glass strength")
            .help("Adjust the selected glass material. Each material remembers its own strength.")
            .num((strength * 100.0).round()).unit("%")
            .act(move |a| match a {
                Arg::Value(v) => vec![Op::Patch(json!({"glassStrength": {(glass.id()): v.clamp(0.0, 100.0) / 100.0}}))],
                _ => Vec::new(),
            }),
    );
    rows.push(theme_toggle(c, ("transitions", 0, "sparkles", "Smooth transitions", "Apps grow out of their tile and shrink back."), "motion.transitions", false));
    rows.push(popups_row(c));
    let dnd = crate::dnd::Dnd::from_json(c.helper(crate::dnd::TOPIC).unwrap_or(&Value::Null));
    rows.push(Row::toggle("dnddoorbell").tab(0).icon("bell").label("Let doorbell through").help("A doorbell's pop-up still shows while Do Not Disturb is on.").on(dnd.let_doorbell).act(|a| match a {
        Arg::Toggle(v) => vec![Op::Send { name: None, method: "POST", path: "/v1/dnd/settings".into(), body: Some(json!({"letDoorbell": v})) }],
        _ => Vec::new(),
    }));

    // ---- Home
    let shown = c.layout.get("widgets").and_then(Value::as_array).map_or(0, |l| l.iter().filter(|e| e.get("type").and_then(Value::as_str) != Some("dock") && e.get("hidden").and_then(Value::as_bool) != Some(true)).count());
    rows.push(Row::link("widgets").tab(1).icon("layout-grid").label("Home widgets").value(&format!("{shown} shown")).does(vec![Op::Open { page: "widgets".into(), arg: Default::default() }]));
    // a profile's own key (`layout` is in profile-scope.json): saved to the active profile and gone with a switch to another
    let left = c.theme_str("layout.statusBar.profile") == Some("left");
    let mut profile_button = theme_seg("profilebutton", 1, "user", "Profile button", &["Left", "Right"], Some(usize::from(!left)), |i| json!({"layout": {"statusBar": {"profile": if i == 0 { "left" } else { "right" }}}}));
    profile_button.help = "Which end of the top bar has your profile; the other buttons take the other end.".into();
    rows.push(profile_button);
    use crate::tuner_use::Place;
    let place = Place::of(c.theme_str("layout.statusBar.tuner"));
    let mut tuner = theme_seg("tunerglyphs", 1, "antenna", "Tuner glyphs", &Place::WORDS, Place::CHOICES.iter().position(|p| *p == place), |i| json!({"layout": {"statusBar": {crate::tuner_use::PLACE_KEY: Place::CHOICES[i].key()}}}));
    tuner.help = "An antenna in the top bar while a player streams from the tuner, and a chip beside it while the stream is made into H.264. Which end of the bar has them, or off.".into();
    rows.push(tuner);
    use crate::home::bar_date::Place as DatePlace;
    let date_place = DatePlace::of(c.theme_str("layout.statusBar.date"));
    let mut date = theme_seg("datepos", 1, "calendar", "Date in the top bar", &DatePlace::WORDS, DatePlace::CHOICES.iter().position(|p| *p == date_place), |i| json!({"layout": {"statusBar": {DatePlace::KEY: DatePlace::CHOICES[i].key()}}}));
    date.help = "The weekday and date in the top bar: in the middle, at either end, or hidden; or under the time in the clock card.".into();
    rows.push(date);
    rows.push(theme_toggle(c, ("appnames", 1, "eye", "Show app names", "The focused app in the dock shows its name across its tile. The apps library always shows names."), "apps.showNames", false));
    rows.push(theme_toggle(c, ("twelvehour", 1, "clock", "12-hour clock", ""), "clock.twelveHour", true));
    let places = places_listed(c.theme);
    rows.push(
        Row::link("clockplaces").tab(1).icon("globe").label("World clock places").visible(face == Some(Face::World))
            .value(&if places.is_empty() { "Home only".to_string() } else { places.iter().map(|p| p.0.as_str()).collect::<Vec<_>>().join(", ") })
            .does(vec![Op::Open { page: "clockplaces".into(), arg: Default::default() }]),
    );
    let monday = crate::home::clock::WeekStart::of(c.theme_str("clock.weekStart")) == crate::home::clock::WeekStart::Monday;
    let mut week_start = theme_seg("weekstart", 1, "clock", "Week starts on", &["Monday", "Sunday"], Some(usize::from(!monday)), |i| json!({"clock": {"weekStart": if i == 0 { "monday" } else { "sunday" }}}));
    week_start.help = "The first day of the clock's week and months. Until one is chosen, the TV's region decides.".into();
    rows.push(week_start);
    rows.push(theme_toggle(c, ("greeting", 1, "sunrise", "Greeting", "Good morning, afternoon or evening under the digital clock."), "clock.greeting", true));
    rows.extend(weather_source::rows(c));
    // LG's Home Settings: Power On Screen writes what LG's row writes with it, the input app stays off and the choice is marked the owner's
    let mut power = c.seg(Spec::new("general.homeAutoLaunch").id("poweronscreen").tab(1).icon("power").label("Power On Screen").help("What the TV shows when it is turned on: Home, or the input it was last on.").options(&["Home", "Recent Input"]).values(&["on", "off"]).lg_shown());
    power.act = Some(Rc::new(|a| match a {
        Arg::Index(i) => vec![Op::LgMany { category: "general".into(), settings: settings(&[("homeAutoLaunch", json!(if i == 0 { "on" } else { "off" })), ("selectedInputApp", json!("off")), ("checkHomeAutoLaunchValue", json!("user"))]), app: None }],
        _ => Vec::new(),
    }));
    rows.push(power);

    // ---- Screensaver
    let style = c.theme_str("screensaver.style").unwrap_or("clock").to_string();
    let mut saver = theme_seg("saver", 2, "moon", "Screensaver", &["Clock", "Art", "Off"], STYLES.iter().position(|s| *s == style), |i| json!({"screensaver": {"style": STYLES[i]}}));
    saver.help = "Starts after a while with no key. It moves, so the panel never holds one picture.".into();
    rows.push(saver);
    let on = style != "off";
    // no key for this long brings the screensaver: the compositor runs LG's screen-saver timer at this wait (`nooperation`), as LG's own
    // choice offers only 3, 10, 20 or 30 minutes
    let mut after = idle_wait_row(c, ("saverafter", 2, "timer", "Screensaver after", "How long without a key before the screensaver starts."), "screensaver.afterMin", SAVER_AFTER_MIN);
    after.enabled = on;
    rows.push(after);
    let mut dim = theme_seg("dim", 2, "gauge", "Dim over time", &["On", "Off"], Some(usize::from(c.theme_at("screensaver.dim").and_then(Value::as_bool) == Some(false))), |i| json!({"screensaver": {"dim": i == 0}}));
    dim.help = "Dims to 60 % over the first hour, gentle on the panel.".into();
    dim.enabled = on;
    dim.admin = true;
    rows.push(dim);
    rows.push(theme_toggle(c, ("glance", 2, "house-wifi", "Weather and home fact", "Under the clock: the temperature and one thing about the house, such as a door locked."), "screensaver.glance", true).visible(style == "clock"));
    let art = c.theme_at("screensaver.art").cloned().unwrap_or(Value::Null);
    let art_patch = {
        let (every, order, caption) = (art.get("everyMin").and_then(Value::as_u64).unwrap_or(15), art.get("order").and_then(Value::as_str).unwrap_or("shuffle").to_string(), art.get("caption").and_then(Value::as_bool) != Some(false));
        Rc::new(move |field: &str, v: Value| {
            let mut a = json!({"everyMin": every, "order": order, "caption": caption});
            a[field] = v;
            json!({"screensaver": {"art": a}})
        })
    };
    let every = art.get("everyMin").and_then(Value::as_u64).unwrap_or(15);
    let ap = art_patch.clone();
    rows.push(theme_seg("artevery", 2, "timer", "Change the art every", &["5 min", "15 min", "1 hour"], Some(if every <= 5 { 0 } else if every <= 15 { 1 } else { 2 }), move |i| ap("everyMin", json!(ART_EVERY[i]))).visible(style == "art"));
    let ap = art_patch.clone();
    rows.push(theme_seg("artorder", 2, "list-video", "Order", &["Shuffle", "In order"], Some(usize::from(art.get("order").and_then(Value::as_str) == Some("sequence"))), move |i| ap("order", json!(if i == 1 { "sequence" } else { "shuffle" }))).visible(style == "art"));
    let ap = art_patch;
    let caption_on = art.get("caption").and_then(Value::as_bool) != Some(false);
    rows.push(Row::toggle("artcaption").tab(2).icon("type").label("Artist and title").on(caption_on).visible(style == "art").act(move |a| match a {
        Arg::Toggle(v) => vec![Op::Patch(ap("caption", json!(v)))],
        _ => Vec::new(),
    }));
    let hours = c.theme_at("screensaver.standbyHours").and_then(Value::as_f64);
    let hi = match hours { None => 2, Some(0.0) => 0, Some(h) if h <= 2.0 => 1, Some(h) if h <= 4.0 => 2, _ => 3 };
    let mut standby = theme_seg("standbyhours", 2, "power", "Then go to standby", &["Never", "2 h", "4 h", "8 h"], Some(hi), |i| json!({"screensaver": {"standbyHours": STANDBY_HOURS[i]}}));
    standby.help = "The panel turns off after this long in the screensaver.".into();
    standby.enabled = on;
    standby.admin = true;
    rows.push(standby);
    rows.push(Row::link("during").tab(2).icon("bell").label("During the screensaver").does(vec![Op::Open { page: "duringsaver".into(), arg: Default::default() }]));

    // ---- Standby
    rows.push(c.toggle(Spec::new("other.lgLogoDisplay").tab(3).icon("tv").label("LG logo").help("LG's own logo, shown by the TV when it turns off.")));
    let ready = c.lg.has("general.lifeOnScreenMode") && !c.lg.is("general.lifeOnScreenMode", "off");
    let mut always = Row::toggle("alwaysready").tab(3).icon("moon-star").label("Always Ready").help("LG's standby: a wallpaper, the voice and music from a phone while the TV is off. It uses more power than a dark panel.").on(ready).admin();
    always.detail = c.unavailable("general.lifeOnScreenMode", "");
    always.enabled = c.lg.usable("general.lifeOnScreenMode");
    always.visible = c.lg.shown("general.lifeOnScreenMode");
    rows.push(always.act(|a| match a {
        Arg::Toggle(true) => vec![Op::Lg { ds: "general.lifeOnScreenMode".into(), value: json!("allEnabled"), app: None }],
        Arg::Toggle(false) => vec![Op::Lg { ds: "general.lifeOnScreenMode".into(), value: json!("off"), app: None }, toast("Always Ready off: in standby the TV goes dark")],
        _ => Vec::new(),
    }));
    let when_ready = |mut r: Row, ds: &str| {
        r.enabled = ready && c.lg.usable(ds);
        r.detail = if !c.lg.has(ds) { "TV not answering".into() } else if ready { String::new() } else { "Turn Always Ready on".into() };
        r
    };
    rows.push(when_ready(c.seg_tv(Spec::new("option.lifeOnScreenEnergySaving").tab(3).icon("leaf").label("Always Ready energy saving").names(AUTO_OFF).help("Lets Always Ready dim and rest when nobody is near.")), "option.lifeOnScreenEnergySaving"));
    rows.push(when_ready(c.toggle(Spec::new("option.lifeOnScreenNotification").tab(3).icon("bell").label("Always Ready notifications").help("Shows LG's notices on the Always Ready screen.").on_off("true", "false").lg_shown()), "option.lifeOnScreenNotification"));
    rows.push(when_ready(c.toggle(Spec::new("option.lifeOnScreenUsingMotionSensor").tab(3).icon("scan-eye").label("Always Ready motion sensor").help("Wakes the screen when someone walks by.").on_off("true", "false").lg_shown()), "option.lifeOnScreenUsingMotionSensor"));
    rows
}

const AUTO_OFF: names::Table = &[("auto", "Auto"), ("off", "Off")];

/// Where the pop-ups sit (`placement`): the volume bar, the mute mark, the camera window, the cards and the toasts, placed by the owner on
/// a picture of the screen. The row says how many are moved; OK opens the page of them.
fn popups_row(c: &Ctx) -> Row {
    let reg = lumatv_placement::Registry::shipped();
    let user = reg.user_from_json(c.theme_at("layout.overlays").unwrap_or(&Value::Null));
    let moved = user.customised();
    Row::link("popups").tab(0).icon("layout-grid").label(names::plain("popups")).value(if moved == 0 { "Default".to_string() } else { format!("{moved} moved") }.as_str()).does(vec![Op::Open { page: "popups".into(), arg: Default::default() }])
}

/// The face of the clock on Home, or none: a choice of eight, so a list and not a slider.
fn clock_row(face: Option<Face>) -> Row {
    let current = face.map_or("off", Face::id);
    Row::link("clock").tab(0).icon("clock").label("Clock on Home").value(face.map_or("Off", Face::name)).act(move |_| {
        let options = Face::ALL.iter().map(|f| Pick::new(f.id(), f.name())).chain([Pick::new("off", "Off")]).collect();
        vec![Op::Pick(Rc::new(ChoiceSpec {
            title: "Clock on Home".into(),
            options,
            current: current.into(),
            write: Box::new(|v| vec![Op::Patch(if v == "off" { json!({"clock": {"enabled": false}}) } else { json!({"clock": {"enabled": true, "style": v}}) })]),
        }))]
    })
}

/// The places of the World clocks card: each can be removed, and one added until the card is full.
pub fn clock_places() -> Page {
    Page::new("clockplaces", "World clock places", "globe").parent("look").hidden_from_search().rows(place_rows)
}

fn places_patch(list: &[(String, String)]) -> Value {
    json!({"clock": {"places": list.iter().map(|(name, zone)| json!({"name": name, "zone": zone})).collect::<Vec<_>>()}})
}

fn place_rows(c: &Ctx) -> Vec<Row> {
    let list = places_listed(c.theme);
    let mut rows = vec![Row::note("Home is always first. The card shows up to three more places.", 0)];
    for (i, (name, zone)) in list.iter().enumerate() {
        let (name, rest) = (name.clone(), list.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, p)| p.clone()).collect::<Vec<_>>());
        rows.push(Row::link(&format!("place:{i}")).icon("globe").label(&name).value(zone).act(move |_| {
            vec![Op::Ask(Ask::yes_no("globe", &format!("Remove {name}?"), "It leaves the World clocks card.", "Remove", "Keep", true, vec![Op::Patch(places_patch(&rest))]))]
        }));
    }
    if list.len() < MAX_PLACES {
        rows.push(Row::action("addplace", "Add").icon("plus").label("Add a place").act(move |_| ask_place(list.clone())));
    }
    rows
}

/// The name, then the zone (`Europe/Paris`); a zone the TV does not have asks again.
fn ask_place(list: Vec<(String, String)>) -> Vec<Op> {
    vec![Op::Entry {
        prompt: "Name of the place".into(),
        text: String::new(),
        secret: false,
        purpose: crate::panels::ime::PURPOSE_NAME,
        then: Rc::new(move |name| {
            let name = name.trim().to_string();
            if name.is_empty() {
                return Vec::new();
            }
            ask_zone(list.clone(), name, String::new())
        }),
    }]
}

fn ask_zone(list: Vec<(String, String)>, name: String, tried: String) -> Vec<Op> {
    let prompt = if tried.is_empty() { "Zone, like Europe/Paris".to_string() } else { format!("{tried} is not a zone here. Try like Europe/Paris") };
    vec![Op::Entry {
        prompt,
        text: tried,
        secret: false,
        purpose: crate::panels::ime::PURPOSE_NORMAL,
        then: Rc::new(move |zone| {
            let zone = zone.trim().to_string();
            if zone.is_empty() {
                return Vec::new();
            }
            if crate::home::zones::Zone::load(&zone).is_none() {
                return ask_zone(list.clone(), name.clone(), zone);
            }
            let mut next = list.clone();
            next.push((name.clone(), zone));
            vec![Op::Patch(places_patch(&next))]
        }),
    }]
}

pub fn popups() -> Page {
    Page::new("popups", names::plain("popups"), "layout-grid").parent("look").hidden_from_search().rows(popup_rows)
}

/// One row for each item the registry places, valued with where it sits; "Edit in preview" opens the editor (kind `layout`) on a picture of
/// the screen; "Reset all" puts every item back where it was.
fn popup_rows(c: &Ctx) -> Vec<Row> {
    let reg = lumatv_placement::Registry::shipped();
    let user = reg.user_from_json(c.theme_at("layout.overlays").unwrap_or(&Value::Null));
    let mut rows = vec![Row::action("edit", "Edit").icon("layout-grid").label("Edit in preview").does(vec![Op::Shell(ShellRequest::Layout { item: None })])];
    for it in reg.items() {
        let id = it.id.to_string();
        rows.push(Row::link(&format!("item:{id}")).icon(it.icon).label(it.title).value(&reg.words(it.id, &user)).does(vec![Op::Shell(ShellRequest::Layout { item: Some(id) })]));
    }
    let any = user.customised() > 0;
    let mut reset = Row::action("reset", "Reset").icon("rotate-ccw").label("Reset all").danger().enabled(any);
    if !any {
        reset.detail = "Nothing is moved".into();
    }
    rows.push(reset.does(ask("rotate-ccw", "Put every pop-up back?", "They return to where they were.", "Reset", "Cancel", true, vec![Op::Patch(json!({"layout": {"overlays": {}}}))])));
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::ctx::fixtures::{World, lg_with};

    fn world() -> World {
        let mut w = World::new(lg_with(
            &[
                ("general", json!({"settings": {"homeAutoLaunch": "on", "lifeOnScreenMode": "off"}})),
                ("option", json!({"settings": {"lifeOnScreenEnergySaving": "auto", "lifeOnScreenNotification": "true", "lifeOnScreenUsingMotionSensor": "true"}, "errorKey": []})),
                ("other", json!({"settings": {"lgLogoDisplay": "on"}})),
            ],
            &[],
        ));
        w.theme = json!({"material": "auto", "clock": {"style": "digital", "enabled": true, "twelveHour": true}, "screensaver": {"style": "art", "art": {"everyMin": 5, "order": "sequence", "caption": true}, "standbyHours": 4}, "logo": {"on": 2, "off": 3}, "depth": {"level": "deep"}});
        w.layout = json!({"widgets": [{"type": "clock"}, {"type": "weather", "hidden": true}, {"type": "dock"}, {"type": "news"}]});
        w
    }

    fn by_id<'a>(rows: &'a [Row], id: &str) -> &'a Row {
        rows.iter().find(|r| r.id == id).unwrap_or_else(|| panic!("no row {id}"))
    }

    fn only_patch(ops: Vec<Op>) -> Value {
        match &ops[..] {
            [Op::Patch(p)] => p.clone(),
            other => panic!("one patch: {other:?}"),
        }
    }

    fn patch_of_row(r: &Row, a: Arg) -> Value {
        match &(r.act.as_ref().unwrap())(a)[..] {
            [Op::Patch(p)] => p.clone(),
            other => panic!("one patch: {other:?}"),
        }
    }

    #[test]
    fn the_look_tab_reads_the_theme_and_a_row_writes_a_patch_of_one_key() {
        let w = world();
        let r = rows(&w.ctx());
        let look = by_id(&r, "material");
        assert_eq!((look.index, look.detail.as_str()), (Some(2), "Dark now"), "Auto says what it resolved to");
        assert_eq!(patch_of_row(look, Arg::Index(1)), json!({"material": "light"}));
        let clock = by_id(&r, "clock");
        assert_eq!(clock.value, "Big digital");
        let ops = (clock.act.as_ref().unwrap())(Arg::Press);
        let [Op::Pick(spec)] = &ops[..] else { panic!("{ops:?}") };
        assert_eq!(spec.options.len(), 8, "the seven faces and Off");
        assert_eq!(spec.current, "digital");
        assert_eq!(only_patch((spec.write)("off")), json!({"clock": {"enabled": false}}));
        assert_eq!(only_patch((spec.write)("flip")), json!({"clock": {"enabled": true, "style": "flip"}}));
        assert!(!by_id(&r, "clockplaces").visible, "places are for the World clocks face");
        assert!(matches!(&(by_id(&r, "wallpaper").act.as_ref().unwrap())(Arg::Press)[..], [Op::Shell(ShellRequest::Wallpaper)]));
        assert_eq!(by_id(&r, "depth").index, Some(2));
        assert_eq!(patch_of_row(by_id(&r, "transitions"), Arg::Toggle(true)), json!({"motion": {"transitions": true}}));
    }

    #[test]
    fn world_clock_places_start_as_three_cities_and_one_is_removed_or_added_by_name_and_a_real_zone() {
        let mut w = world();
        w.theme["clock"]["style"] = json!("world");
        assert_eq!(by_id(&rows(&w.ctx()), "clockplaces").value, "New York, London, Tokyo");
        assert!(by_id(&rows(&w.ctx()), "clockplaces").visible);
        let r = place_rows(&w.ctx());
        assert!(!r.iter().any(|x| x.id == "addplace"), "three places fill the card");
        let ops = (by_id(&r, "place:1").act.as_ref().unwrap())(Arg::Press);
        let [Op::Ask(ask)] = &ops[..] else { panic!("{ops:?}") };
        assert_eq!(
            only_patch(ask.answers[1].then.clone()),
            json!({"clock": {"places": [{"name": "New York", "zone": "America/New_York"}, {"name": "Tokyo", "zone": "Asia/Tokyo"}]}})
        );
        w.theme["clock"]["places"] = json!([{"name": "Paris", "zone": "Europe/Paris"}]);
        let r = place_rows(&w.ctx());
        let ops = (by_id(&r, "addplace").act.as_ref().unwrap())(Arg::Press);
        let [Op::Entry { then, .. }] = &ops[..] else { panic!("{ops:?}") };
        let [Op::Entry { then: zone, .. }] = &then("Rome".into())[..] else { panic!("the zone is asked next") };
        let [Op::Entry { prompt, text, .. }] = &zone("Nowhere/Land".into())[..] else { panic!("a zone the TV lacks asks again") };
        assert!(prompt.contains("not a zone") && text == "Nowhere/Land");
        if std::path::Path::new("/usr/share/zoneinfo/UTC").exists() {
            assert_eq!(only_patch(zone("UTC".into())), json!({"clock": {"places": [{"name": "Paris", "zone": "Europe/Paris"}, {"name": "Rome", "zone": "UTC"}]}}));
        }
    }

    #[test]
    fn the_doorbell_switch_reads_and_writes_do_not_disturbs_setting_and_is_on_until_turned_off() {
        let mut w = world();
        assert!(by_id(&rows(&w.ctx()), "dnddoorbell").on);
        w.topics.set_helper(crate::dnd::TOPIC, json!({"on": true, "letDoorbell": false}));
        let r = rows(&w.ctx());
        let row = by_id(&r, "dnddoorbell");
        assert!(!row.on);
        assert!(matches!(&(row.act.as_ref().unwrap())(Arg::Toggle(true))[..], [Op::Send { method: "POST", path, body: Some(b), .. }] if path == "/v1/dnd/settings" && b == &json!({"letDoorbell": true})));
    }

    #[test]
    fn the_profile_button_row_reads_the_themes_key_and_writes_only_that_key() {
        let mut w = world();
        let r = rows(&w.ctx());
        let row = by_id(&r, "profilebutton");
        assert_eq!((row.tab, row.index), (1, Some(1)), "on the right until it is set");
        assert_eq!(patch_of_row(row, Arg::Index(0)), json!({"layout": {"statusBar": {"profile": "left"}}}));
        w.theme["layout"] = json!({"statusBar": {"profile": "left"}});
        assert_eq!(by_id(&rows(&w.ctx()), "profilebutton").index, Some(0));
    }

    #[test]
    fn the_app_names_row_is_off_until_chosen_and_writes_only_its_key_under_apps() {
        let mut w = world();
        let r = rows(&w.ctx());
        let row = by_id(&r, "appnames");
        assert!(!row.on, "off by default");
        assert_eq!(patch_of_row(row, Arg::Toggle(true)), json!({"apps": {"showNames": true}}));
        w.theme["apps"] = json!({"showNames": true});
        assert!(by_id(&rows(&w.ctx()), "appnames").on);
    }

    #[test]
    fn the_tuner_glyph_row_defaults_to_the_right_and_writes_only_its_key() {
        let mut w = world();
        let r = rows(&w.ctx());
        let row = by_id(&r, "tunerglyphs");
        assert_eq!((row.tab, row.index), (1, Some(0)));
        assert_eq!(patch_of_row(row, Arg::Index(2)), json!({"layout": {"statusBar": {"tuner": "off"}}}));
        w.theme["layout"] = json!({"statusBar": {"tuner": "left"}});
        assert_eq!(by_id(&rows(&w.ctx()), "tunerglyphs").index, Some(1));
    }

    #[test]
    fn card_materials_keep_independent_strengths() {
        let mut w = world();
        w.theme["glassStrength"] = json!({"clear": 0.2, "frosted": 0.4, "liquid": 0.6, "glazed": 0.8});
        for (i, style) in CARD_GLASS.iter().copied().enumerate() {
            w.theme["cardGlass"] = json!(style.id());
            let r = rows(&w.ctx());
            let choice = by_id(&r, "cardglass");
            assert_eq!(choice.index, Some(i));
            assert_eq!(patch_of_row(choice, Arg::Index(i)), json!({"cardGlass": style.id()}));
            let slider = by_id(&r, "glassstrength");
            assert_eq!(slider.num, (i + 1) as f64 * 20.0);
            let patch = patch_of_row(slider, Arg::Value(35.0));
            assert_eq!(patch, json!({"glassStrength": {(style.id()): 0.35}}));
            lumatv_tokens::merge(&mut w.theme, &patch);
        }
        assert_eq!(w.theme["glassStrength"], json!({"clear": 0.35, "frosted": 0.35, "liquid": 0.35, "glazed": 0.35}));
        w.theme["glassStrength"] = json!({});
        assert_eq!(by_id(&rows(&w.ctx()), "glassstrength").num, 100.0);
    }

    #[test]
    fn the_home_tab_counts_the_widgets_shown_and_writes_lgs_power_on_screen_with_its_two_marks() {
        let w = world();
        let r = rows(&w.ctx());
        assert_eq!(by_id(&r, "widgets").value, "2 shown", "the dock and a hidden card are not counted");
        let power = by_id(&r, "poweronscreen");
        assert_eq!(power.index, Some(0));
        let ops = (power.act.as_ref().unwrap())(Arg::Index(1));
        let [Op::LgMany { category, settings, .. }] = &ops[..] else { panic!() };
        assert_eq!(category, "general");
        assert_eq!((settings["homeAutoLaunch"].as_str(), settings["selectedInputApp"].as_str(), settings["checkHomeAutoLaunchValue"].as_str()), (Some("off"), Some("off"), Some("user")));
        assert!(!r.iter().any(|x| x.id.starts_with("general.homePromotion") || x.id == "general.aiNudge" || x.id == "general.screenSaverAd"), "LG's ad and tip switches are People & access's now");
        assert!(!r.iter().any(|x| x.id == "homeassistant" || x.id == "cameras"), "the plugins' pages are linked from Plugins");
    }

    #[test]
    fn the_screensaver_tab_shows_the_art_rows_only_with_the_art_style_and_an_art_option_carries_the_whole_block() {
        let mut w = world();
        let r = rows(&w.ctx());
        assert!(by_id(&r, "artevery").visible && !by_id(&r, "glance").visible);
        assert_eq!(by_id(&r, "artevery").index, Some(0));
        assert_eq!(patch_of_row(by_id(&r, "artevery"), Arg::Index(2)), json!({"screensaver": {"art": {"everyMin": 60, "order": "sequence", "caption": true}}}));
        assert_eq!(patch_of_row(by_id(&r, "artorder"), Arg::Index(0)), json!({"screensaver": {"art": {"everyMin": 5, "order": "shuffle", "caption": true}}}));
        assert_eq!(patch_of_row(by_id(&r, "artcaption"), Arg::Toggle(false)), json!({"screensaver": {"art": {"everyMin": 5, "order": "sequence", "caption": false}}}));
        assert_eq!(by_id(&r, "standbyhours").index, Some(2));
        w.theme["screensaver"]["style"] = json!("off");
        let r = rows(&w.ctx());
        assert!(!by_id(&r, "dim").enabled && !by_id(&r, "standbyhours").enabled && !by_id(&r, "saverafter").enabled, "nothing to dim, wait for or stand by with no saver");
        assert_eq!(by_id(&r, "during").label, "During the screensaver");
        // the wait is LumaTV's, on the theme: LG's own choice (3 to 30 minutes) is not shown
        let after = by_id(&r, "saverafter");
        assert_eq!((after.tab, after.label.as_str(), after.value.as_str()), (2, "Screensaver after", "5 minutes"));
        assert!(!r.iter().any(|x| x.id == "option.screenSaverTimer"));
        let [Op::Pick(spec)] = &(after.act.as_ref().unwrap())(Arg::Press)[..] else { panic!() };
        assert!(matches!(&(spec.write)("15")[..], [Op::Patch(p)] if p == &json!({"screensaver": {"afterMin": 15}})));
    }

    #[test]
    fn the_look_and_the_savers_style_are_every_profiles_and_its_timing_and_dim_are_the_owners() {
        let w = world();
        let r = rows(&w.ctx());
        for id in ["material", "themes", "clock", "wallpaper", "depth", "cardglass", "glassstrength", "transitions", "saver", "glance", "artevery", "twelvehour"] {
            assert!(!by_id(&r, id).admin, "{id} is the signed-in profile's own");
        }
        for id in ["saverafter", "dim", "standbyhours"] {
            assert!(by_id(&r, id).admin, "{id} is the household's panel care");
        }
    }

    #[test]
    fn the_standby_tab_has_always_ready_whose_rows_wait_for_it_and_whose_off_flips_in_place() {
        let w = world();
        let r = rows(&w.ctx());
        let always = by_id(&r, "alwaysready");
        assert!(!always.on && always.admin);
        let on = (always.act.as_ref().unwrap())(Arg::Toggle(true));
        assert!(matches!(&on[..], [Op::Lg { value, .. }] if value == "allEnabled"));
        let off = (always.act.as_ref().unwrap())(Arg::Toggle(false));
        assert!(matches!(&off[0], Op::Lg { value, .. } if value == "off") && !off.iter().any(|o| matches!(o, Op::Ask(_))), "a switch opens no question");
        assert!(off.iter().any(|o| matches!(o, Op::Act { uri, .. } if uri.ends_with("/createToast"))), "it says what it did");
        let sensor = by_id(&r, "option.lifeOnScreenUsingMotionSensor");
        assert!(!sensor.enabled && sensor.detail == "Turn Always Ready on");
    }

    #[test]
    fn lgs_logo_is_the_only_logo_control_and_writes_lgs_key() {
        let w = world();
        let r = rows(&w.ctx());
        let lg = by_id(&r, "other.lgLogoDisplay");
        assert_eq!((lg.tab, lg.label.as_str(), lg.on), (3, "LG logo", true));
        assert!(lg.help.contains("LG's own"), "it says whose logo it is: {}", lg.help);
        assert!(matches!(&(lg.act.as_ref().unwrap())(Arg::Toggle(false))[..], [Op::Lg { ds, value, .. }] if ds == "other.lgLogoDisplay" && value == "off"));
        assert_eq!(r.iter().filter(|x| x.label.to_lowercase().contains("logo")).count(), 1, "only LG's logo control remains");
    }

    #[test]
    fn the_layout_of_the_popups_is_a_row_with_the_count_of_what_is_moved_and_a_page_with_a_row_for_each_item() {
        let mut w = world();
        let r = rows(&w.ctx());
        assert_eq!((by_id(&r, "popups").label.as_str(), by_id(&r, "popups").value.as_str()), ("Where pop-ups appear", "Default"));
        w.theme["layout"] = json!({"overlays": {"volume": {"anchor": "left", "dx": 0, "dy": 0.5}}});
        assert_eq!(by_id(&rows(&w.ctx()), "popups").value, "1 moved");
        let p = popup_rows(&w.ctx());
        assert_eq!(p[0].label, "Edit in preview");
        assert!(matches!(&(p[0].act.as_ref().unwrap())(Arg::Press)[..], [Op::Shell(ShellRequest::Layout { item: None })]));
        let ids: Vec<&str> = p.iter().filter(|x| x.id.starts_with("item:")).map(|x| x.id.as_str()).collect();
        assert_eq!(ids, vec!["item:volume", "item:mute", "item:popup", "item:cards", "item:toast", "item:format", "item:statusbar"]);
        let volume = by_id(&p, "item:volume");
        assert!(volume.value.contains("moved") || volume.value.contains("Left"), "{}", volume.value);
        assert!(matches!(&(volume.act.as_ref().unwrap())(Arg::Press)[..], [Op::Shell(ShellRequest::Layout { item: Some(i) })] if i == "volume"));
        let reset = by_id(&p, "reset");
        assert!(reset.danger && reset.enabled);
        let ops = (reset.act.as_ref().unwrap())(Arg::Press);
        let [Op::Ask(a)] = &ops[..] else { panic!() };
        assert!(matches!(&a.answers[1].then[..], [Op::Patch(p)] if p == &json!({"layout": {"overlays": {}}})));
        w.theme["layout"] = json!({});
        assert!(!by_id(&popup_rows(&w.ctx()), "reset").enabled, "nothing moved: nothing to reset");
        w.theme["layout"] = json!({"overlays": {"statusbar": {"anchor": "top", "dx": 0, "dy": 0, "full": true}}});
        let bar = popup_rows(&w.ctx());
        assert_eq!(by_id(&bar, "item:statusbar").value, "Top, full width", "the row names where the buttons sit and that the glass spans the row");
        assert!(by_id(&bar, "reset").enabled, "Full width at the default place is still the owner's to reset");
    }
}
