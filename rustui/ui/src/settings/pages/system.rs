//! System: the TV-wide settings in six tabs (`settings/pages/sections.rs`). Power & speed holds the timers and what makes the TV start
//! and stop quickly; Panel care shows the panel protections LumaTV keeps on (state only: the repo's panel rule) and LumaTV's own, with
//! when an idle Home dims (the theme's `oledcare` keys, read by the compositor within two seconds; the care and the panel dim are on,
//! the rest are off until their TV checks have passed); Language & time folds in the language page and the clock; About & updates is
//! the TV's information and its update state (`support.rs`); Tools & reset has the screenshot page, the memory clean-up, the picture and
//! sound reset and, for the owner only, logging. Keys and categories are the ones LG's own Settings app uses. The screensaver's wait is
//! on Home & look's Screensaver tab.

use super::util::{DIM_AFTER_MIN, atsc3, atsc3_read, idle_wait, idle_wait_row, idle_wait_text, panel_hours, panel_reads, panel_shown, saver_wait, waits};
use super::{language, support};
use crate::host::power::SLEEP_LABELS;
use crate::settings::calendar::{self, Field, MONTHS};
use crate::settings::ctx::{Ctx, Spec};
use crate::settings::names;
use crate::settings::page::{Page, Read};
use crate::settings::row::{Arg, Op, PageArg, Pick, Row, ChoiceSpec, patch_of, settings};
use serde_json::{Value, json};
use std::rc::Rc;

/// The tabs of the section, by the index a row names.
const POWER: usize = 0;
const PANEL: usize = 1;
const LANGUAGE: usize = 2;
const ACCESS: usize = 3;
const ABOUT: usize = 4;
const TOOLS: usize = 5;

pub fn page() -> Page {
    Page::new("system", "System", "settings").section("system").reads(reads).rows(rows).answered(language::answered).summary(summary)
}

fn summary(c: &Ctx) -> String {
    c.power.sleep_left()
}

fn reads(_: &Ctx) -> Vec<Read> {
    let mut r = vec![
        Read::lg(
            "time",
            &["timeZone", "noOperationAutoOff", "autoOff15Min", "autoOff2HourOnTimer", "automaticStandBy", "onTimerEnable", "onTimerHour", "onTimerMinute", "offTimerEnable", "offTimerHour", "offTimerMinute"],
        ),
        Read::lg(
            "option",
            &["quickStartMode", "audioGuidance", "highContrast", "focusEmphasis", "screenMagnification", "adjustments", "emergencyInformationAtsc30", "emergencyInformationLanguageAtsc30", "screenOff"],
        ),
        Read::lg("picture", &["screenShift", "logoLuminanceAdjust", "scheduledPixelCleaning"]),
        Read::lg("other", &["oledCareMode", "oledCareRecommendation"]),
        Read::lg("caption", &["captionEnable"]),
        Read::lg("sound", &["audioDescription"]),
        Read::Sleep,
        atsc3_read(),
    ];
    r.extend(panel_reads());
    r.extend(language::reads());
    r.extend(support::reads());
    merged(r)
}

/// One call per LG category: the tabs read overlapping categories, and a category asked twice is two round trips.
fn merged(reads: Vec<Read>) -> Vec<Read> {
    let mut out: Vec<Read> = Vec::with_capacity(reads.len());
    for read in reads {
        if let Read::Lg { category, keys, app: None } = &read {
            if let Some(Read::Lg { keys: have, .. }) = out.iter_mut().find(|o| matches!(o, Read::Lg { category: c, app: None, .. } if c == category)) {
                let add: Vec<&'static str> = keys.iter().copied().filter(|k| !have.contains(k)).collect();
                have.extend(add);
                continue;
            }
        }
        out.push(read);
    }
    out
}

/// The time of a timer as its row shows it: "Off" or "7:30 AM".
fn timer_text(c: &Ctx, which: &str) -> String {
    if c.lg.opt_text(&format!("time.{which}TimerEnable")).as_deref() != Some("on") {
        return "Off".into();
    }
    calendar::clock_text(c.lg.num(&format!("time.{which}TimerHour"), 0.0) as u32, c.lg.num(&format!("time.{which}TimerMinute"), 0.0) as u32)
}

/// The switches of `oledcare` that are on when the theme does not say (the compositor's own defaults, `paneldim::Settings`).
const CARE_ON_BY_DEFAULT: &[&str] = &["enabled", "panelDim", "refreshGuard"];

/// Whether one of LumaTV's panel-care switches (the theme's `oledcare`) is on.
fn care_on(c: &Ctx, key: &str) -> bool {
    c.theme_at("oledcare").and_then(|o| o.get(key)).and_then(Value::as_bool).unwrap_or(CARE_ON_BY_DEFAULT.contains(&key))
}

/// One of LumaTV's panel-care switches.
fn care(c: &Ctx, key: &str, icon: &str, label: &str, help: &str) -> Row {
    let on = care_on(c, key);
    let key = key.to_string();
    Row::toggle(&format!("care:{key}")).tab(PANEL).icon(icon).label(label).help(help).on(on).admin().act(move |a| match a {
        Arg::Toggle(v) => vec![Op::Patch(patch_of(&format!("oledcare.{key}"), json!(v)))],
        _ => Vec::new(),
    })
}

/// When an idle Home dims (`oledcare.dimAfterMin`): with the care on, and before the screensaver; set at or after the screensaver's wait,
/// the screensaver comes first and Home does not dim.
fn dim_after(c: &Ctx) -> Row {
    let help = "An idle Home dims a little after this long without a key. Any key brings it back.";
    let row = idle_wait_row(c, ("care:dimAfterMin", PANEL, "timer", "Dim the screen after", help), "oledcare.dimAfterMin", DIM_AFTER_MIN);
    let mut row = waits(row, care_on(c, "enabled"), "Turn Protect LumaTV screens on");
    let (dim, saver) = (idle_wait(c, "oledcare.dimAfterMin", DIM_AFTER_MIN), saver_wait(c));
    if row.enabled && dim > 0 && saver > 0 && dim >= saver {
        row.detail = format!("The screensaver comes first, after {}", idle_wait_text(saver));
    }
    row
}

/// Game mode (the theme's `system.gameMode`, read by the helper): on unless the theme says `false`.
fn game_mode(c: &Ctx) -> Row {
    let on = c.theme_at("system.gameMode").and_then(Value::as_bool).unwrap_or(true);
    Row::toggle("gamemode")
        .tab(0)
        .icon("gamepad-2")
        .label("Game mode")
        .help("While a game is on screen, closes apps left in the background and frees memory for it. Going back to Home takes a moment longer.")
        .on(on)
        .admin()
        .act(|a| match a {
            Arg::Toggle(v) => vec![Op::Patch(patch_of("system.gameMode", json!(v)))],
            _ => Vec::new(),
        })
}

fn go(page: &str) -> Vec<Op> {
    vec![Op::Open { page: page.into(), arg: PageArg::None }]
}

/// A panel protection LumaTV keeps on: the TV's own state, no switch (a bright still picture wears an OLED, and the owner keeps this panel
/// for years). `on` is what LG's setting says now.
fn kept_on(id: &str, icon: &str, label: &str, help: &str, on: bool) -> Row {
    let mut r = Row::info(id).tab(PANEL).icon(icon).label(label).help(help).value(if on { "On, kept on" } else { "Off" });
    r.chevron = false;
    r
}

fn rows(c: &Ctx) -> Vec<Row> {
    let mut rows = Vec::new();
    // ---- Power & speed
    let labels: Vec<String> = SLEEP_LABELS.iter().map(|s| (*s).to_string()).collect();
    let mut sleep = Row::stepper("sleep", &labels).tab(POWER).icon("hourglass").label("Sleep Timer").help("The TV turns itself off after this long.").detail(&c.power.sleep_left()).index(Some(c.power.sleep_index()));
    sleep = sleep.act(|a| match a {
        Arg::Index(i) => vec![Op::Sleep(i)],
        _ => Vec::new(),
    });
    rows.push(sleep);
    rows.push(Row::link("poweron").tab(POWER).icon("power").label("Power On Timer").enabled(c.lg.has("time.onTimerEnable")).value(&timer_text(c, "on")).does(go("poweron")));
    rows.push(Row::link("poweroff").tab(POWER).icon("power").label("Power Off Timer").enabled(c.lg.has("time.offTimerEnable")).value(&timer_text(c, "off")).does(go("poweroff")));
    let key = "time.noOperationAutoOff";
    rows.push(c.seg(Spec::new(key).tab(POWER).icon("power").label(names::plain(key)).help(&names::help(key, "No key for this long turns the TV off.")).options(&["Off", "3 h", "6 h", "12 h", "24 h"]).values(&["off", "3", "6", "12", "24"]).lg_shown()));
    let key = "time.autoOff15Min";
    rows.push(c.toggle(Spec::new(key).tab(POWER).icon("power").label(names::plain(key)).help(&names::help(key, "Switches off after 15 minutes without a picture.")).lg_shown()));
    let key = "time.autoOff2HourOnTimer";
    rows.push(c.toggle(Spec::new(key).tab(POWER).icon("hourglass").label(names::plain(key)).help(&names::help(key, "Turns the TV off after 4 hours without a key press when it was turned on by a timer.")).lg_shown()));
    rows.push(c.choice(Spec::new("time.automaticStandBy").tab(POWER).icon("hourglass").label("Auto Power Off").names(names::AUTOMATIC_STAND_BY)));
    let mut off = Row::action("screenoff", "Turn off").tab(POWER).icon("monitor").label("Screen Off").help("Turns the picture off and keeps the sound. Any key brings it back.");
    off.enabled = c.lg.usable("option.screenOff");
    off.visible = c.lg.shown("option.screenOff");
    rows.push(off.does(vec![Op::Lg { ds: "option.screenOff".into(), value: json!("on"), app: None }]));
    let key = "option.quickStartMode";
    rows.push(c.toggle(Spec::new(key).tab(POWER).icon("zap").label(names::plain(key)).help(&names::help(key, "Wakes in about 2 s from standby. Uses a little power while off."))));
    rows.push(game_mode(c));
    rows.push(
        Row::link("prewarm")
            .tab(POWER)
            .icon("zap")
            .label("Keep apps ready")
            .help("Marquee, Netflix, Prime Video, Apple TV and Live TV wait in the background so they open faster, in the order you pick.")
            .value(&super::prewarm::page_summary(c))
            .does(go("prewarm")),
    );

    // ---- Panel care
    let hours = panel_hours(c);
    let mut panel = Row::info("panelhours").tab(PANEL).icon("clock").label("Panel hours").help("How long the panel has been on, as LG counts it. It does not reset.").value(if hours.is_empty() { "Not read" } else { &hours });
    panel.chevron = false;
    panel.visible = panel_shown(c);
    rows.push(panel);
    rows.push(Row::head("Always on", PANEL));
    rows.push(kept_on("picture.screenShift", "scan-eye", "Shift the picture slightly", "Moves the picture a pixel now and then so the panel wears evenly. LumaTV keeps it on.", !c.lg.is("picture.screenShift", "off")));
    rows.push(kept_on("picture.logoLuminanceAdjust", "contrast", "Dim logos and subtitles", "Lowers the brightness of static logos and subtitles so they do not burn in. LumaTV keeps it on.", !c.lg.is("picture.logoLuminanceAdjust", "off")));
    let mut pixel = kept_on("pixelcleaning", "sparkles", "Clean pixels when the TV is turned off", "The panel runs a cleaning the next time the TV is turned off, and the TV stays off for about an hour. LumaTV keeps it on.", !c.lg.is("picture.scheduledPixelCleaning", "off"));
    pixel.visible = c.lg.shown("picture.scheduledPixelCleaning");
    rows.push(pixel);
    let refresh = panel_refresh(c);
    let mut pr = Row::info("panelrefresh").tab(PANEL).icon("history").label("Panel refresh").help("LG refreshes the panel by itself, about 10 minutes after the TV is turned off, each time the panel has run a few hours. Turning the TV on in that time cuts it short.").value(&refresh);
    pr.chevron = false;
    pr.visible = !refresh.is_empty();
    rows.push(pr);
    rows.push(Row::head("Picture", PANEL));
    rows.push(c.choice(Spec::new("other.oledCareMode").tab(PANEL).icon("shield-check").label("Care Picture Settings").names(names::OLED_CARE).help("A picture set for the eyes or for the room: comfort, theater or kids. It replaces the energy saving step.")));
    rows.push(c.toggle(Spec::new("other.oledCareRecommendation").tab(PANEL).icon("lightbulb").label("Suggest picture care settings").help("Suggests a picture setting for eye strain or the room, from how the TV is watched.").lg_shown()));
    rows.push(Row::head("LumaTV panel care", PANEL));
    rows.push(care(c, "enabled", "shield-check", "Protect LumaTV screens", "Moves LumaTV's own screens a pixel now and then and dims Home when it sits idle."));
    rows.push(dim_after(c));
    rows.push(care(c, "appDim", "sun-medium", "Dim still apps", "Dims an app a little when its picture has not changed for a few minutes. Video and any key bring it back."));
    rows.push(care(c, "appShift", "waves", "Shift still apps", "Slowly moves an app's picture a few pixels while it sits still. A key or video puts it back."));
    rows.push(care(c, "boxDim", "sun-dim", "Dim bright still areas", "Dims only the bright parts of a picture that stays still, such as menu boxes. Video is never touched."));
    rows.push(care(c, "panelDim", "sun", "Dim with the panel", "The screensaver and an idle Home dim the panel's own light instead of drawing darker. Any key puts it back."));
    rows.push(care(c, "refreshGuard", "rotate-ccw", "Protect panel refresh", "Keeps LG's panel refresh from being cut short when the TV is turned on just after it turns off."));

    // ---- Language & time
    rows.push(Row::head("Time", LANGUAGE));
    let now = calendar::local((c.now / 1000) as i64);
    rows.push(Row::link("clock").tab(LANGUAGE).icon("clock").label("Time & Date").value(&calendar::clock_text(now.hour, now.minute)).does(go("clock")));
    rows.extend(language::rows_in(c, LANGUAGE));

    // ---- Accessibility
    rows.push(Row::head("Vision", ACCESS));
    let guide = c.lg.opt_text("option.audioGuidance").map(|v| names::name_or(names::ONOFF, &v, "")).unwrap_or_default();
    rows.push(Row::link("audioguide").tab(ACCESS).icon("audio-lines").label("Audio Guidance").enabled(c.lg.has("option.audioGuidance")).value(&guide).does(go("audioguide")));
    rows.push(c.display("highContrast", Spec::new("").tab(ACCESS).icon("contrast").label("Text with High Contrast").help("Shows the menus' text in a stronger colour.")));
    rows.push(c.display("focusEmphasis", Spec::new("").tab(ACCESS).icon("scan-eye").label("Focus with High Contrast").help("Marks the selected item more strongly.")));
    rows.push(c.display("blackAndWhite", Spec::new("").tab(ACCESS).icon("moon").label("Grayscale").help("Turns every screen black and white.")));
    rows.push(c.display("colorInversion", Spec::new("").tab(ACCESS).icon("blend").label("Invert Colors").help("Inverts the colour of every screen.")));
    rows.push(c.display("screenMagnification", Spec::new("").tab(ACCESS).icon("search").label("Screen Zoom").help("Zooms the whole screen.")));
    rows.push(Row::head("Hearing", ACCESS));
    let cc = c.lg.opt_text("caption.captionEnable").map(|v| names::name_or(names::ONOFF, &v, "")).unwrap_or_default();
    rows.push(Row::link("captions").tab(ACCESS).icon("type").label("Closed Caption").enabled(c.lg.has("caption.captionEnable")).value(&cc).does(go("captions")));
    rows.push(c.toggle(Spec::new("sound.audioDescription").tab(ACCESS).icon("audio-lines").label("Audio Description").lg_shown()));
    rows.push(Row::link("audiooptions").tab(ACCESS).icon("headphones").label("Audio options").does(go("audiooptions")));
    let mut emergency = Row::link("emergency").tab(ACCESS).icon("octagon-alert").label("Emergency Information").help("The emergency alert of NEXTGEN TV, and the language it is spoken in.").does(go("emergency"));
    emergency.visible = atsc3(c) && (c.lg.shown("option.emergencyInformationAtsc30") || c.lg.shown("option.emergencyInformationLanguageAtsc30"));
    rows.push(emergency);

    // ---- About & updates
    let name = if c.lg.has("network.deviceName") { c.lg.opt_text("network.deviceName").unwrap_or_default() } else { "This TV".into() };
    let mut tv = Row::info("tvname").tab(ABOUT).icon("tv").label(&name).help("The name on the network and in Home Assistant.");
    tv.chevron = false;
    rows.push(tv);
    let mut helper = Row::info("helper").tab(ABOUT).icon("sparkles").label("LumaTV").value(if c.topics.helper_up { "Helper running" } else { "Helper stopped" });
    helper.chevron = false;
    rows.push(helper);
    rows.extend(support::about_rows(c, ABOUT));

    // ---- Tools & reset
    rows.push(Row::head("Tools", TOOLS));
    rows.push(Row::link("capture").tab(TOOLS).icon("camera").label("Screenshots & recording").does(go("capture")));
    rows.extend(support::tool_rows(c, TOOLS));
    // owner only, and hidden rather than locked from everyone else
    if c.who().can_admin {
        rows.push(Row::head("Developer", TOOLS));
        rows.push(Row::link("logging").tab(TOOLS).icon("server").label("Logging").help("Send TV logs to a server.").does(go("logging")));
    }
    rows
}

/// "last run 3 h ago, 12 runs" from the helper's panel topic; nothing until LG has answered.
fn panel_refresh(c: &Ctx) -> String {
    let Some(p) = c.helper("panel").filter(|p| p.get("read").and_then(Value::as_bool) == Some(true)) else { return String::new() };
    let hours = p.get("usageHours").and_then(Value::as_f64).unwrap_or(0.0);
    let last = p.get("lastRunHours").and_then(Value::as_f64).unwrap_or(0.0);
    let runs = p.get("offrsCount").and_then(Value::as_i64).unwrap_or(0);
    format!("last run {} h ago, {} {}", (hours - last).round().max(0.0) as i64, runs, if runs == 1 { "run" } else { "runs" })
}

// ------------------------------------------------------------------------------------------------------------ Time & Date

pub fn clock() -> Page {
    Page::new("clock", "Time & Date", "clock").parent("system").hidden_from_search().reads(clock_reads).rows(clock_rows).summary(clock_summary)
}

fn clock_reads(_: &Ctx) -> Vec<Read> {
    vec![
        Read::lg("time", &["autoClock", "timeZone"]),
        Read::Watch { name: "prefs", uri: "luna://com.palm.systemservice/getPreferences", payload: json!({"keys": ["useNetworkTime", "timeZone"]}) },
        Read::call("zones", "luna://com.palm.systemservice/getPreferenceValues", json!({"key": "timeZone"})),
        Read::call("time", "luna://com.palm.systemservice/time/getEffectiveBroadcastTime", json!({})),
    ]
}

/// The clock as it is shown while it is being set: the draft of the press, else the TV's own time when the page opened, else now.
fn draft(c: &Ctx) -> i64 {
    c.local.get("draft").as_i64().or_else(|| c.docs.field("time", "adjustedUtc").as_i64()).unwrap_or((c.now / 1000) as i64)
}

fn clock_summary(c: &Ctx) -> String {
    let l = calendar::local(draft(c));
    calendar::clock_text(l.hour, l.minute)
}

fn automatic(c: &Ctx) -> bool {
    c.local.get("auto").as_bool().or_else(|| c.docs.field("prefs", "useNetworkTime").as_bool()).unwrap_or(true)
}

/// The zone in force: the pick just made, else the preference.
fn zone(c: &Ctx) -> Value {
    let z = c.local.get("zone");
    if z.is_object() { z.clone() } else { c.docs.field("prefs", "timeZone").clone() }
}

fn zone_name(z: &Value) -> String {
    ["City", "Description", "ZoneID"].iter().find_map(|k| z.get(k).and_then(Value::as_str).filter(|s| !s.is_empty())).unwrap_or("").to_string()
}

fn zones_of_country(c: &Ctx) -> Vec<Value> {
    let cc = zone(c).get("CountryCode").and_then(Value::as_str).unwrap_or("").to_string();
    c.docs.field("zones", "timeZone").as_array().map(|l| l.iter().filter(|z| cc.is_empty() || z.get("CountryCode").and_then(Value::as_str) == Some(cc.as_str())).cloned().collect()).unwrap_or_default()
}

fn clock_rows(c: &Ctx) -> Vec<Row> {
    let auto = automatic(c);
    let mut rows = vec![Row::toggle("auto").icon("clock").label("Set Automatically").on(auto).act(|a| match a {
        Arg::Toggle(v) => vec![
            Op::Set("auto".into(), json!(v)),
            Op::Lg { ds: "time.autoClock".into(), value: json!(if v { "on" } else { "off" }), app: None },
            Op::Act { uri: "luna://com.palm.systemservice/setPreferences".into(), payload: json!({"useNetworkTime": v}) },
        ],
        _ => Vec::new(),
    })];
    // the zone row opens the picker on the TV's zones for the country of the one in force
    let zones = zones_of_country(c);
    let current = zone(c).get("ZoneID").and_then(Value::as_str).unwrap_or("").to_string();
    let options: Vec<Pick> = zones.iter().map(|z| Pick::new(z.get("ZoneID").and_then(Value::as_str).unwrap_or(""), &zone_name(z))).collect();
    let by_id: Vec<(String, Value)> = zones.iter().map(|z| (z.get("ZoneID").and_then(Value::as_str).unwrap_or("").to_string(), z.clone())).collect();
    rows.push(Row::link("zone").icon("globe").label("Time Zone").value(&zone_name(&zone(c))).enabled(!options.is_empty()).does(vec![Op::Pick(Rc::new(ChoiceSpec {
        title: "Time Zone".into(),
        options,
        current,
        write: Box::new(move |id| match by_id.iter().find(|(i, _)| i == id) {
            Some((_, z)) => vec![
                Op::Act { uri: "luna://com.palm.systemservice/setPreferences".into(), payload: json!({"timeZone": z}) },
                Op::LgMany { category: "time".into(), settings: settings(&[("timeZone", z.clone())]), app: None },
                Op::Set("zone".into(), z.clone()),
            ],
            None => Vec::new(),
        }),
    }))]));
    let l = calendar::local(draft(c));
    let fields: [(Field, &str, &str, String); 5] = [
        (Field::Hour, "Hour", "clock", calendar::hour_text(l.hour)),
        (Field::Minute, "Minute", "clock", format!("{:02}", l.minute)),
        (Field::Year, "Year", "history", l.year.to_string()),
        (Field::Month, "Month", "history", MONTHS[l.month as usize].to_string()),
        (Field::Day, "Day", "history", l.day.to_string()),
    ];
    let base = draft(c);
    for (field, label, icon, text) in fields {
        let mut r = Row::nudge(&format!("{field:?}").to_lowercase()).icon(icon).label(label).value(&text).enabled(!auto);
        if auto {
            r.detail = "Set Automatically is on".into();
        }
        rows.push(r.act(move |a| match a {
            Arg::Nudge(d) => {
                let next = calendar::step(base, field, d);
                vec![
                    Op::Set("draft".into(), json!(next)),
                    // sent a second after the last press, as LG's is, so holding a key does not send every step
                    Op::Later { key: "settime".into(), ms: 1000, then: vec![Op::Act { uri: "luna://com.palm.systemservice/time/setSystemTime".into(), payload: json!({"utc": next}) }] },
                ]
            }
            _ => Vec::new(),
        }));
    }
    rows
}

// ------------------------------------------------------------------------------------------------------------ the timers

pub fn timer_on() -> Page {
    Page::new("poweron", "Power On Timer", "power").parent("system").hidden_from_search().tabs(&["Time", "Days"]).reads(|_| timer_reads("on")).rows(|c| timer_rows(c, "on"))
}

pub fn timer_off() -> Page {
    Page::new("poweroff", "Power Off Timer", "power").parent("system").hidden_from_search().tabs(&["Time", "Days"]).reads(|_| timer_reads("off")).rows(|c| timer_rows(c, "off"))
}

fn timer_reads(which: &'static str) -> Vec<Read> {
    let mut keys: Vec<&'static str> = match which {
        "on" => vec!["onTimerEnable", "onTimerHour", "onTimerMinute", "onTimerWeekday", "onTimerSource", "onTimerVolume"],
        _ => vec!["offTimerEnable", "offTimerHour", "offTimerMinute", "offTimerWeekday"],
    };
    keys.shrink_to_fit();
    vec![Read::lg("time", &keys)]
}

const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

fn timer_rows(c: &Ctx, which: &str) -> Vec<Row> {
    let pre = format!("time.{which}Timer");
    let mut rows = vec![c.toggle(Spec::new(&format!("{pre}Enable")).tab(0).icon("power").label("Timer"))];
    let nudge = |ds: String, label: &str, max: i64, text: fn(i64) -> String| {
        let mut r = Row::nudge(&ds).tab(0).icon("clock").label(label);
        r.visible = c.lg.shown(&ds);
        r.enabled = c.lg.usable(&ds);
        r.value = if c.lg.has(&ds) { text(c.lg.num(&ds, 0.0) as i64) } else { String::new() };
        let cur = c.lg.num(&ds, 0.0) as i64;
        r.act(move |a| match a {
            Arg::Nudge(d) => vec![Op::Lg { ds: ds.clone(), value: json!((cur + i64::from(d)).rem_euclid(max)), app: None }],
            _ => Vec::new(),
        })
    };
    rows.push(nudge(format!("{pre}Hour"), "Hour", 24, |h| calendar::hour_text(h as u32)));
    rows.push(nudge(format!("{pre}Minute"), "Minute", 60, |m| format!("{m:02}")));
    if which == "on" {
        let mut input = c.choice(Spec::new("time.onTimerSource").tab(0).icon("cable").label("Input").names(names::TIMER_INPUT).values(&["hdmi1", "hdmi2", "hdmi3", "hdmi4"]));
        input.visible = c.lg.shown("time.onTimerSource");
        rows.push(input);
        let mut vol = c.slider(Spec::new("time.onTimerVolume").tab(0).icon("volume-2").label("Volume").range(0.0, 100.0, 1.0));
        vol.visible = c.lg.shown("time.onTimerVolume");
        rows.push(vol);
    }
    let mask = c.lg.num(&format!("{pre}Weekday"), 0.0).max(0.0) as i64;
    for (i, day) in DAYS.iter().enumerate() {
        let ds = format!("{pre}Weekday");
        let mut r = Row::toggle(&format!("day{i}")).tab(1).icon("clock").label(day).on(mask & (1 << i) != 0);
        r.enabled = c.lg.usable(&ds);
        rows.push(r.act(move |a| match a {
            Arg::Toggle(v) => vec![Op::Lg { ds: ds.clone(), value: json!(if v { mask | (1 << i) } else { mask & !(1 << i) }), app: None }],
            _ => Vec::new(),
        }));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::ctx::fixtures::{World, lg_with};

    fn world() -> World {
        let mut w = World::new(lg_with(
            &[
                ("time", json!({"settings": {"noOperationAutoOff": "off", "onTimerEnable": "on", "onTimerHour": 18, "onTimerMinute": 5, "offTimerEnable": "off", "autoOff15Min": "on", "autoOff2HourOnTimer": "off", "automaticStandBy": "4", "onTimerWeekday": 5, "onTimerSource": "hdmi2", "onTimerVolume": 20}})),
                ("option", json!({"settings": {"quickStartMode": "on", "audioGuidance": "off", "screenOff": "off", "highContrast": "off", "focusEmphasis": "off", "screenMagnification": "off", "adjustments": {"blackAndWhite": "on", "colorInversion": "off"}}})),
                ("picture", json!({"settings": {"screenShift": "on", "logoLuminanceAdjust": "light", "scheduledPixelCleaning": "on"}})),
                ("other", json!({"settings": {"oledCareMode": "off", "oledCareRecommendation": "on"}})),
                ("caption", json!({"settings": {"captionEnable": "on"}})),
                ("sound", json!({"settings": {"audioDescription": "off"}})),
                ("network", json!({"settings": {"deviceName": "Living room"}})),
                ("", json!({"settings": {"localeInfo": {"locales": {"UI": "en-US", "AUD": "en-US"}, "keyboards": ["en"]}}})),
            ],
            &[],
        ));
        w.theme = json!({"oledcare": {"enabled": true, "appDim": false}});
        w.now = 1_760_000_000_000;
        w
    }

    fn by_id<'a>(rows: &'a [Row], id: &str) -> &'a Row {
        rows.iter().find(|r| r.id == id).unwrap_or_else(|| panic!("no row {id} in {:?}", rows.iter().map(|r| &r.id).collect::<Vec<_>>()))
    }

    #[test]
    fn power_and_speed_wears_plain_names_with_lgs_in_the_help_and_nothing_hands_over_to_lg() {
        let w = world();
        let r = rows(&w.ctx());
        let row = by_id(&r, "time.noOperationAutoOff");
        assert_eq!((row.label.as_str(), row.tab, row.index), ("Turn off when nothing is pressed", 0, Some(0)));
        assert!(row.help.contains("LG calls this \u{201c}No Operation Auto Off\u{201d}"));
        assert_eq!(by_id(&r, "option.quickStartMode").label, "Fast start");
        for gone in ["lg", "safety", "support", "about", "language", "beszel", "ready", "ssgw", "gaming"] {
            assert!(r.iter().all(|x| x.id != gone), "{gone} is not a row of System");
        }
        assert!(by_id(&r, "poweron").tab == 0 && by_id(&r, "prewarm").tab == 0 && by_id(&r, "clock").tab == 2);
    }

    #[test]
    fn language_and_location_is_groups_of_one_tab_with_the_clock_first() {
        let w = world();
        let r = rows(&w.ctx());
        let tab: Vec<&str> = r.iter().filter(|x| x.tab == 2 && x.id.starts_with("head:")).map(|x| x.id.as_str()).collect();
        assert_eq!(tab, ["head:Time", "head:Language", "head:Location"], "Keyboards waits for the TV's list");
        assert!(r.iter().position(|x| x.id == "clock") < r.iter().position(|x| x.id == "head:Language"));
        assert!(r.iter().any(|x| x.tab == 2 && x.id == "country" && x.kind == crate::settings::row::Kind::Value));
    }

    #[test]
    fn the_tabs_read_one_call_per_lg_category() {
        let w = world();
        let reads = reads(&w.ctx());
        let option: Vec<&Vec<&str>> = reads.iter().filter_map(|r| if let Read::Lg { category: "option", keys, app: None } = r { Some(keys) } else { None }).collect();
        assert_eq!(option.len(), 1);
        for key in ["quickStartMode", "country", "vsn"] {
            assert!(option[0].contains(&key), "{key}");
        }
    }

    #[test]
    fn game_mode_is_on_until_the_theme_says_otherwise_and_writes_the_theme() {
        let mut w = world();
        let r = rows(&w.ctx());
        let row = by_id(&r, "gamemode");
        assert!(row.on && row.tab == 0);
        let ops = (row.act.as_ref().unwrap())(Arg::Toggle(false));
        assert!(matches!(&ops[..], [Op::Patch(p)] if p == &json!({"system": {"gameMode": false}})));
        w.theme = json!({"system": {"gameMode": false}});
        assert!(!by_id(&rows(&w.ctx()), "gamemode").on);
    }

    #[test]
    fn the_sleep_timer_is_a_stepper_on_lgs_list_and_the_timers_say_when() {
        let mut w = world();
        let r = rows(&w.ctx());
        let sleep = by_id(&r, "sleep");
        assert_eq!((sleep.index, sleep.options.len()), (Some(0), 9));
        assert_eq!(sleep.detail, "");
        assert!(matches!(&(sleep.act.as_ref().unwrap())(Arg::Index(4))[..], [Op::Sleep(4)]));
        assert_eq!(by_id(&r, "poweron").value, "6:05 PM");
        assert_eq!(by_id(&r, "poweroff").value, "Off");
        w.power.set(3, 0);
        assert_eq!(summary(&w.ctx()), "Off in 30 min");
    }

    #[test]
    fn panel_care_has_the_always_on_state_then_lumatvs_under_a_head_each_writing_one_key_of_the_theme() {
        let mut w = world();
        let r = rows(&w.ctx());
        let tab1: Vec<&str> = r.iter().filter(|x| x.tab == 1).map(|x| x.id.as_str()).collect();
        assert_eq!(tab1, vec!["panelhours", "head:Always on", "picture.screenShift", "picture.logoLuminanceAdjust", "pixelcleaning", "panelrefresh", "head:Picture", "other.oledCareMode", "other.oledCareRecommendation", "head:LumaTV panel care", "care:enabled", "care:dimAfterMin", "care:appDim", "care:appShift", "care:boxDim", "care:panelDim", "care:refreshGuard"]);
        assert!(by_id(&r, "care:enabled").on && !by_id(&r, "care:appDim").on && !by_id(&r, "care:appShift").on, "an absent key is off");
        assert!(by_id(&r, "care:panelDim").on, "but the panel dim is on while the theme says nothing: the compositor's own default");
        let ops = (by_id(&r, "care:panelDim").act.as_ref().unwrap())(Arg::Toggle(false));
        assert!(matches!(&ops[..], [Op::Patch(p)] if p == &json!({"oledcare": {"panelDim": false}})));
        let ops = (by_id(&r, "care:appShift").act.as_ref().unwrap())(Arg::Toggle(true));
        assert!(matches!(&ops[..], [Op::Patch(p)] if p == &json!({"oledcare": {"appShift": true}})));
        assert_eq!(by_id(&r, "panelhours").value, "Not read");
        assert!(!by_id(&r, "panelrefresh").visible, "nothing until LG has answered");
        w.docs.set("panel", json!({"panelUsageTime": 600}));
        w.topics.set_helper("panel", json!({"read": true, "usageHours": 120.0, "lastRunHours": 117.0, "offrsCount": 12}));
        let r = rows(&w.ctx());
        assert_eq!(by_id(&r, "panelhours").value, "100 h");
        assert_eq!(by_id(&r, "panelrefresh").value, "last run 3 h ago, 12 runs");
        assert!(by_id(&r, "panelrefresh").visible);
    }

    #[test]
    fn homes_dim_comes_before_the_screensaver_or_not_at_all_and_is_kept_apart_from_lgs_auto_power_off() {
        let mut w = world();
        let r = rows(&w.ctx());
        let dim = by_id(&r, "care:dimAfterMin");
        assert_eq!((dim.label.as_str(), dim.value.as_str(), dim.detail.as_str(), dim.enabled), ("Dim the screen after", "3 minutes", "", true));
        let ops = (dim.act.as_ref().unwrap())(Arg::Press);
        let [Op::Pick(spec)] = &ops[..] else { panic!("{ops:?}") };
        assert!(matches!(&(spec.write)("10")[..], [Op::Patch(p)] if p == &json!({"oledcare": {"dimAfterMin": 10}})));
        // LG's auto power off is Power & speed's, on LG's keys; the idle timers write the theme only
        assert_eq!((by_id(&r, "time.automaticStandBy").tab, by_id(&r, "care:dimAfterMin").tab), (0, 1));
        w.theme = json!({"oledcare": {"enabled": true, "dimAfterMin": 10}, "screensaver": {"afterMin": 5}});
        assert_eq!(by_id(&rows(&w.ctx()), "care:dimAfterMin").detail, "The screensaver comes first, after 5 minutes");
        for saver in [json!({"afterMin": 0}), json!({"afterMin": 5, "style": "off"})] {
            w.theme = json!({"oledcare": {"enabled": true, "dimAfterMin": 10}, "screensaver": saver});
            assert_eq!(by_id(&rows(&w.ctx()), "care:dimAfterMin").detail, "", "no screensaver: the dim comes");
        }
        w.theme = json!({"oledcare": {"enabled": true, "dimAfterMin": 0}});
        assert_eq!(by_id(&rows(&w.ctx()), "care:dimAfterMin").value, "Off");
        w.theme = json!({"oledcare": {"enabled": false}});
        let r = rows(&w.ctx());
        let dim = by_id(&r, "care:dimAfterMin");
        assert_eq!((dim.enabled, dim.detail.as_str()), (false, "Turn Protect LumaTV screens on"));
    }

    #[test]
    fn the_panel_protections_are_state_only_so_nothing_here_can_switch_them_off() {
        let mut w = world();
        let r = rows(&w.ctx());
        for id in ["picture.screenShift", "picture.logoLuminanceAdjust", "pixelcleaning"] {
            let row = by_id(&r, id);
            assert!(row.kind == crate::settings::row::Kind::Value && !row.chevron && row.act.is_none() && row.tab == 1, "{id}");
        }
        assert_eq!(by_id(&r, "pixelcleaning").value, "On, kept on");
        w.lg.learn("picture", &json!({"settings": {"screenShift": "off"}}));
        assert_eq!(by_id(&rows(&w.ctx()), "picture.screenShift").value, "Off", "the state is LG's, as it is");
    }

    #[test]
    fn accessibility_has_the_five_display_switches_that_exclude_each_other_and_the_nextgen_row_waits_for_the_tuner() {
        let mut w = world();
        let r = rows(&w.ctx());
        assert!(by_id(&r, "option.adjustments.blackAndWhite").on, "Grayscale reads the adjustments' own key");
        assert!(!by_id(&r, "option.highContrast").on);
        assert!(!by_id(&r, "emergency").visible, "no ATSC 3.0 tuner on this TV");
        w.docs.set("atsc3", json!({"configs": {"system.supportATSC3tuner": "true"}}));
        w.lg.learn("option", &json!({"settings": {"emergencyInformationAtsc30": "on"}}));
        w.lg.learn_desc("option", &json!({"results": [{"key": "emergencyInformationAtsc30", "ui": {"visible": true, "active": true}}]}));
        assert!(by_id(&rows(&w.ctx()), "emergency").visible);
        assert_eq!(by_id(&r, "audioguide").value, "Off");
        assert_eq!(by_id(&r, "captions").value, "On");
    }

    #[test]
    fn the_about_tab_names_the_tv_and_the_helper_and_holds_the_information_and_the_update_state() {
        let mut w = world();
        let r = rows(&w.ctx());
        assert_eq!(by_id(&r, "tvname").label, "Living room");
        assert_eq!(by_id(&r, "helper").value, "Helper stopped");
        w.topics.helper_up = true;
        assert_eq!(by_id(&rows(&w.ctx()), "helper").value, "Helper running");
        assert!(["i:Model", "updatestate", "blockupdates", "openapps"].iter().all(|id| by_id(&r, id).tab == 4));
    }

    #[test]
    fn tools_and_reset_has_logging_for_the_owner_only_and_no_factory_reset() {
        let mut w = world();
        let r = rows(&w.ctx());
        assert!(["capture", "memory", "avreset", "logging"].iter().all(|id| by_id(&r, id).tab == 5));
        assert!(r.iter().all(|x| x.id != "resetall" && x.id != "screentest" && x.id != "soundtest"));
        w.topics.set_helper("profiles", json!({"active": "isabel", "owner": "nitin", "canAdmin": false, "profiles": [{"id": "nitin", "name": "Nitin", "owner": true}, {"id": "isabel", "name": "Isabel"}]}));
        let r = rows(&w.ctx());
        assert!(r.iter().all(|x| x.id != "logging" && x.id != "head:Developer"), "hidden, not locked, for everyone else");
        assert!(r.iter().any(|x| x.id == "avreset"));
    }

    #[test]
    fn time_and_date_sets_the_clock_a_second_after_the_last_press_and_only_while_the_tv_is_not_setting_it_by_itself() {
        let mut w = world();
        w.docs.set("time", json!({"adjustedUtc": 1_760_000_000_i64}));
        w.docs.set("prefs", json!({"useNetworkTime": true, "timeZone": {"ZoneID": "America/New_York", "City": "New York", "CountryCode": "US"}}));
        w.docs.set("zones", json!({"timeZone": [{"ZoneID": "America/New_York", "City": "New York", "CountryCode": "US"}, {"ZoneID": "America/Chicago", "City": "Chicago", "CountryCode": "US"}, {"ZoneID": "Europe/Paris", "City": "Paris", "CountryCode": "FR"}]}));
        let r = clock_rows(&w.ctx());
        assert!(by_id(&r, "auto").on);
        assert!(!by_id(&r, "hour").enabled && by_id(&r, "hour").detail == "Set Automatically is on");
        assert_eq!(by_id(&r, "zone").value, "New York");
        let ops = (by_id(&r, "zone").act.as_ref().unwrap())(Arg::Press);
        let [Op::Pick(spec)] = &ops[..] else { panic!() };
        assert_eq!(spec.options.iter().map(|o| o.label.as_str()).collect::<Vec<_>>(), vec!["New York", "Chicago"], "the zones of the country in force");
        assert_eq!(spec.current, "America/New_York");
        let w2 = (spec.write)("America/Chicago");
        assert!(matches!(&w2[0], Op::Act { payload, .. } if payload["timeZone"]["City"] == "Chicago"));
        // turning it off sets the manual state at once, in LG's two places
        let off = (by_id(&r, "auto").act.as_ref().unwrap())(Arg::Toggle(false));
        assert!(matches!(&off[..], [Op::Set(k, v), Op::Lg { ds, value, .. }, Op::Act { payload, .. }] if k == "auto" && v == &json!(false) && ds == "time.autoClock" && value == "off" && payload["useNetworkTime"] == false));
        w.local.set("auto", json!(false));
        let r = clock_rows(&w.ctx());
        assert!(by_id(&r, "minute").enabled);
        let ops = (by_id(&r, "minute").act.as_ref().unwrap())(Arg::Nudge(1));
        let [Op::Set(k, Value::Number(n)), Op::Later { key, ms, then }] = &ops[..] else { panic!("{ops:?}") };
        assert_eq!((k.as_str(), key.as_str(), *ms), ("draft", "settime", 1000));
        let sent = n.as_i64().unwrap();
        assert!(matches!(&then[..], [Op::Act { uri, payload }] if uri.ends_with("/time/setSystemTime") && payload["utc"] == sent));
        assert_eq!(calendar::local(sent).minute, (calendar::local(1_760_000_000).minute + 1) % 60, "one minute on the field");
    }

    #[test]
    fn a_timer_page_has_lgs_keys_for_its_side_and_a_toggle_for_each_day_of_the_weekday_mask() {
        let w = world();
        let on = timer_rows(&w.ctx(), "on");
        assert_eq!(by_id(&on, "time.onTimerHour").value, "6 PM");
        assert_eq!(by_id(&on, "time.onTimerMinute").value, "05");
        assert!(on.iter().any(|r| r.id == "time.onTimerSource") && on.iter().any(|r| r.id == "time.onTimerVolume"));
        let days: Vec<(bool, &str)> = on.iter().filter(|r| r.tab == 1).map(|r| (r.on, r.label.as_str())).collect();
        assert_eq!(days, vec![(true, "Sunday"), (false, "Monday"), (true, "Tuesday"), (false, "Wednesday"), (false, "Thursday"), (false, "Friday"), (false, "Saturday")], "5 is Sunday and Tuesday");
        let ops = (by_id(&on, "day1").act.as_ref().unwrap())(Arg::Toggle(true));
        assert!(matches!(&ops[..], [Op::Lg { ds, value, .. }] if ds == "time.onTimerWeekday" && value == &json!(7)));
        let ops = (by_id(&on, "day0").act.as_ref().unwrap())(Arg::Toggle(false));
        assert!(matches!(&ops[..], [Op::Lg { value, .. }] if value == &json!(4)));
        let ops = (by_id(&on, "time.onTimerHour").act.as_ref().unwrap())(Arg::Nudge(1));
        assert!(matches!(&ops[..], [Op::Lg { value, .. }] if value == &json!(19)));
        let off = timer_rows(&w.ctx(), "off");
        assert!(!off.iter().any(|r| r.id == "time.onTimerSource") && by_id(&off, "time.offTimerEnable").label == "Timer");
    }
}
