//! Inputs & channels (`settings/PageInputs.qml`, `PageChannels.qml`, mocks `30-settings-inputs`), four tabs of the section table. Inputs:
//! each input shows the name its device gave itself over HDMI-CEC; the owner decides whether it is on Home's Inputs row and in the picker:
//! Auto (only while something is connected), Always, or Hidden. The choice is kept in theme.json (`inputs.<port>`), which the picker and
//! Home read. HDMI holds the TV's own HDMI switches. Live TV holds the keys of the settings service for the tuner: LG Channels, Channel
//! Scrolling Options, System Color (analog TV only: LG shows it while Live TV is in front), the Interactive Service switches (LG's own
//! switch writes `onByUser` and `offByUser`, and reads `on` and `onByUser` as on) and the broadcast-country services (HbbTV and the
//! like, shown only where the TV describes the key). Games opens the Game Optimizer.

use super::game_optimizer;
use super::receiver;
use super::util::{atsc3, atsc3_read, go, inputs, inputs_read};
use crate::host::inputs::{Switch, Tile, receiver_key};
use crate::settings::ctx::{Ctx, Spec, toast};
use crate::settings::names::{Table, help, plain};
use crate::settings::page::{Page, Read};
use crate::settings::row::{Arg, Op, Row, patch_of};
use serde_json::{Value, json};

pub fn page() -> Page {
    Page::new("inputs", "Inputs & channels", "cable").section("inputs").reads(reads).rows(rows).summary(summary).opened(opened).answered(answered)
}

const HDMI: usize = 1;
const LIVE: usize = 2;
const GAMES: usize = 3;

const PORTS: [&str; 4] = ["hdmi1", "hdmi2", "hdmi3", "hdmi4"];
const CHOICES: [&str; 3] = ["auto", "always", "hidden"];
const CHOICE_HELP: &str = "Auto shows it on Home and in the picker while something is connected. Always keeps it there. Hidden removes it.";

fn summary(c: &Ctx) -> String {
    inputs(c).current().map(|e| e.port.clone()).unwrap_or_default()
}

fn reads(c: &Ctx) -> Vec<Read> {
    let mut reads = vec![
        inputs_read(),
        Read::lg(
            "other",
            &["simplinkEnable", "simplinkAutoPowerOn", "qmsVrr", "uhdDeepColor", "444BypassHDMI1", "444BypassHDMI2", "444BypassHDMI3", "444BypassHDMI4", "enableDolbyVisionPC", "gameMode"],
        ),
        Read::lg("general", &["noSignalScreenSaver"]),
        Read::lg("channel", &["autoscanChannelGroup", "analogSystemColor"]),
        Read::lg("option", &["interactive-service", "interactive-service-hdmi", "hbbTV", "hbbTvDnt", "hbbTvDeviceId", "interactivity", "mhegGuide", "hybridCast"]),
        Read::Get { name: "lgchannels", path: "/v1/lgchannels" },
        atsc3_read(),
    ];
    if receiver::on(c) {
        reads.push(Read::Get { name: "receiver", path: "/v1/receiver/settings" });
    }
    reads
}

fn opened(_: &Ctx) -> Vec<Op> {
    vec![Op::Set("lgchannels.pending".into(), json!("refresh"))]
}

/// The owner's choice for an input: auto, always or hidden.
fn choice(c: &Ctx, key: &str) -> Option<usize> {
    let v = c.theme_str(&format!("inputs.{key}")).unwrap_or("auto");
    CHOICES.iter().position(|x| *x == v)
}

/// A row of three: Auto, Always, Hidden for one input.
fn visibility(c: &Ctx, key: &str, icon: &str, label: &str, help: &str) -> Row {
    let key = key.to_string();
    Row::seg(&key, &["Auto", "Always", "Hidden"]).tab(0).icon(icon).label(label).help(help).index(choice(c, &key)).admin().act(move |a| match a {
        Arg::Index(i) => CHOICES.get(i).map(|v| vec![Op::Patch(patch_of(&format!("inputs.{key}"), json!(v)))]).unwrap_or_default(),
        _ => Vec::new(),
    })
}

/// The receiver's last input list that the plugin gave: it stays on the page while a read comes back late, partial or failed.
const LAST: &str = "inputs.receiverLast";

/// The receiver's inputs: the helper's live word, else the last that it gave while the plugin is not known to be off. A live answer that
/// says the receiver is disabled leaves none.
fn switch(c: &Ctx) -> Option<Switch> {
    if receiver::off(c) {
        return None;
    }
    let last = || Switch::from_doc(c.local.get(LAST));
    match receiver::doc(c) {
        Some(d) if d.get("enabled").and_then(Value::as_bool) == Some(false) => None,
        Some(d) => Switch::from_doc(d).or_else(last),
        None => last(),
    }
}

/// What the page does with an answer: the receiver is asked again while the page is open (the report goes stale after a few seconds) and
/// what it last said of its inputs is kept for a moment when it does not answer; a change of LG Channels is read back.
fn answered(c: &Ctx, name: &str, doc: &Value) -> Vec<Op> {
    match name {
        "receiver" | "topic:receiver" => {
            let mut ops = Vec::new();
            if let Some((live, now)) = receiver::doc(c).and_then(|d| Switch::from_doc(d).map(|s| (d, s)))
                && Switch::from_doc(c.local.get(LAST)).as_ref() != Some(&now)
            {
                ops.push(Op::Set(LAST.into(), live.clone()));
            }
            if name == "receiver" && receiver::on(c) {
                ops.push(Op::RefreshIn(receiver::ASK_MS));
            }
            ops
        }
        "lgchannels.apply" => {
            let mut ops = vec![Op::Set("lgchannels.pending".into(), json!("refresh")), Op::Refresh];
            if doc.get("ok").and_then(Value::as_bool) != Some(true) {
                let reason = doc.pointer("/error/message").and_then(Value::as_str).unwrap_or("the TV did not answer");
                ops.push(toast(&format!("Not changed: {reason}")));
            }
            ops
        }
        "lgchannels" if c.local.text("lgchannels.pending") == "refresh" => vec![Op::Set("lgchannels.pending".into(), Value::Null)],
        _ => Vec::new(),
    }
}

/// What is plugged in behind the receiver, under its port: the receiver's own video inputs (a switch to hide each from the picker,
/// `inputs.receiver-<code>`) and the devices only LG's HDMI-CEC list names, each by its own icon and name, the one playing marked.
fn receiver_children(c: &Ctx, tile: &Tile) -> Vec<Row> {
    let last = tile.children.len().saturating_sub(1);
    tile.children
        .iter()
        .enumerate()
        .map(|(n, child)| {
            let row = match &child.source {
                Some(code) => {
                    let key = receiver_key(code);
                    let shown = c.theme_str(&format!("inputs.{key}")) != Some("hidden");
                    Row::toggle(&key).help("An input of the receiver, in the picker under its port.").on(shown).admin().act(move |a| match a {
                        Arg::Toggle(v) => vec![Op::Patch(patch_of(&format!("inputs.{key}"), json!(if v { "auto" } else { "hidden" })))],
                        _ => Vec::new(),
                    })
                }
                None => Row::info(&format!("{}:device:{n}", tile.key)),
            };
            let line = if child.active { format!("{} \u{b7} Playing now", child.line()) } else { child.line() };
            row.tab(0).icon(&child.icon).label(&line).accent(child.active).child(n == last)
        })
        .collect()
}

fn rows(c: &Ctx) -> Vec<Row> {
    let list = inputs(c);
    let tiles = list.tiles(&json!({}), false, switch(c).as_ref());
    let mut rows = vec![visibility(c, "livetv", "antenna", "Live TV", CHOICE_HELP)];
    for (n, port) in PORTS.iter().enumerate() {
        let entry = list.list().iter().find(|e| e.app_id == format!("com.webos.app.{port}"));
        let device = match entry {
            Some(e) if e.connected => {
                if e.label.is_empty() {
                    "Connected"
                } else {
                    e.label.as_str()
                }
            }
            _ => "Nothing connected",
        };
        rows.push(visibility(c, port, entry.map_or("unplug", |e| e.icon.as_str()), &format!("HDMI {} \u{b7} {device}", n + 1), ""));
        if entry.is_some_and(|e| e.holds_receiver())
            && let Some(tile) = tiles.iter().find(|t| entry.is_some_and(|e| e.app_id == t.app_id))
        {
            rows.extend(receiver_children(c, tile));
        }
    }
    rows.push(
        Row::toggle("banner")
            .tab(0)
            .icon("tv-minimal-play")
            .label("Input banner")
            .help("LumaTV draws its own banner over an input or Live TV, besides LG's. For when LG's is hidden.")
            .on(c.theme_flag("banners.own", false))
            .admin()
            .act(|a| match a {
                Arg::Toggle(v) => vec![Op::Patch(patch_of("banners.own", json!(v)))],
                _ => Vec::new(),
            }),
    );
    rows.push(
        Row::toggle("previews")
            .tab(0)
            .icon("image")
            .label("Show input previews")
            .help("The picker shows what is on each input: live for the one in front, the last picture for the others. Pictures stay on this TV, and turning this off deletes them.")
            .on(c.theme_flag("inputs.previews", true))
            .admin()
            .act(|a| match a {
                Arg::Toggle(v) => vec![Op::Patch(patch_of("inputs.previews", json!(v)))],
                _ => Vec::new(),
            }),
    );

    rows.push(
        c.toggle(
            Spec::new("other.simplinkEnable")
                .id("cec2")
                .tab(HDMI)
                .icon("cable")
                .label(plain("other.simplinkEnable"))
                .help(&help("other.simplinkEnable", "Devices turn on, switch and name themselves over the cable.")),
        ),
    );
    // LG's own CEC switch and what hangs off it: the TV and the devices turning on together
    let mut sync = c.toggle(
        Spec::new("other.simplinkAutoPowerOn")
            .tab(HDMI)
            .icon("power")
            .label(plain("other.simplinkAutoPowerOn"))
            .help(&help("other.simplinkAutoPowerOn", "The TV turns on with a device on HDMI-CEC, and the device turns on with the TV.")),
    );
    if !c.lg.is("other.simplinkEnable", "on") && c.lg.usable("other.simplinkAutoPowerOn") {
        sync.enabled = false;
        sync.detail = "Turn HDMI-CEC on".into();
    }
    rows.push(sync);
    rows.push(c.toggle(
        Spec::new("general.noSignalScreenSaver")
            .tab(HDMI)
            .icon("image")
            .label(plain("general.noSignalScreenSaver"))
            .help(&help("general.noSignalScreenSaver", "A picture from LG instead of a plain screen while an input has no signal.")),
    ));
    rows.push(
        c.toggle(
            Spec::new("other.qmsVrr")
                .tab(HDMI)
                .icon("fast-forward")
                .label(plain("other.qmsVrr"))
                .help(&help("other.qmsVrr", "Switches between a game and a video without a black screen. Only for the input in front.")),
        ),
    );
    rows.push(
        c.seg(
            Spec::new("other.uhdDeepColor")
                .tab(HDMI)
                .icon("palette")
                .label(plain("other.uhdDeepColor"))
                .options(&["Off", "4K"])
                .values(&["off", "4k"])
                .help(&help("other.uhdDeepColor", "Richer picture from a source that sends it, such as a PC or console. Only for the input in front.")),
        ),
    );
    for n in 1..=4 {
        let mut spec = Spec::new(&format!("other.444BypassHDMI{n}")).tab(HDMI).icon("monitor").label(&format!("{} on HDMI {n}", plain("other.444BypassHDMI")));
        if n == 1 {
            spec = spec.help(&help("other.444BypassHDMI", "Shows a PC or console picture with no processing, so text stays sharp. Only for the input in front."));
        }
        rows.push(c.toggle(spec));
    }
    rows.push(
        c.toggle(
            Spec::new("other.enableDolbyVisionPC")
                .tab(HDMI)
                .icon("monitor-cog")
                .label("Dolby Vision PC")
                .help("Lets a PC send Dolby Vision. Turn HDR on in the PC's display settings."),
        ),
    );

    rows.push(
        Row::link("gameopt")
            .tab(GAMES)
            .icon("gauge")
            .label("Game Optimizer")
            .help("VRR, ALLM, game picture and sound for each HDMI input.")
            .value(&game_optimizer::summary(c))
            .does(go("gameopt")),
    );
    live_tv_rows(c, &mut rows);
    rows
}

const SCROLLING: Table = &[("primary_channel", "Primary Channels"), ("all_channel", "All Channels")];
const SYSTEM_COLOR: Table = &[("multi", "Multi"), ("pal-m", "PAL-M"), ("pal-n", "PAL-N"), ("ntsc", "NTSC")];

fn lg_channels(c: &Ctx) -> Row {
    let doc = c.docs.get("lgchannels");
    let enabled = doc.get("enabled").and_then(Value::as_bool);
    let state = doc.get("state").and_then(Value::as_str).unwrap_or("unavailable");
    let pending = !c.local.text("lgchannels.pending").is_empty();
    let detail = if pending {
        if c.local.text("lgchannels.pending") == "apply" { "Changing…" } else { "Checking…" }
    } else if matches!(state, "partial" | "unavailable") {
        doc.get("reason").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or("Not available")
    } else {
        ""
    };
    Row::toggle("lgchannels")
        .tab(LIVE)
        .icon("tv")
        .label("LG Channels")
        .help("Turns LG Channels and its background preloading on or off. Antenna TV is unchanged.")
        .detail(detail)
        .on(enabled == Some(true))
        .enabled(!pending && enabled.is_some() && state != "unavailable" && doc.get("ok").and_then(Value::as_bool) == Some(true))
        .admin()
        .act(|a| match a {
            Arg::Toggle(v) => vec![
                Op::Set("lgchannels.pending".into(), json!("apply")),
                Op::Send { name: Some("lgchannels.apply".into()), method: "POST", path: "/v1/lgchannels".into(), body: Some(json!({"enabled": v})) },
            ],
            _ => Vec::new(),
        })
}


/// A switch that LG's Settings writes as `onByUser` or `offByUser` and reads `on` and `onByUser` as on. Shown only where the TV's
/// description of the key lists it, which is where the broadcast country has the service.
fn by_user(c: &Ctx, ds: &str, icon: &str, label: &str, help: &str, extra: bool) -> Row {
    let mut r = c.toggle(Spec::new(ds).tab(LIVE).icon(icon).label(label).help(help).on_off("onByUser", "offByUser"));
    r.on = matches!(c.lg.opt_text(ds).as_deref(), Some("on" | "onByUser"));
    r.visible = extra && c.lg.shown(ds);
    r
}

/// The plugin pages' summaries say "Off" or "Not available" when the plugin is not running; its row on this tab shows only while it is.
fn plugin_on(summary: &str) -> bool {
    !matches!(summary, "Off" | "Not available")
}

fn live_tv_rows(c: &Ctx, rows: &mut Vec<Row>) {
    let live = c.topics.channel("foreground").and_then(|f| f.get("app")).and_then(Value::as_str) == Some("com.webos.app.livetv");
    let mut colour = c.choice(
        Spec::new("channel.analogSystemColor").tab(LIVE).icon("palette").label("System Color").names(SYSTEM_COLOR).help("The colour system of an analog channel."),
    );
    colour.enabled = live && c.lg.usable("channel.analogSystemColor");
    colour.detail = if live { String::new() } else { "Live TV only".into() };
    rows.push(lg_channels(c));
    // after LG's own switch: at 200% text a disabled row below the first three could not be reached, and this switch is often disabled
    for link in super::channels::links() {
        rows.push(link.tab(LIVE));
    }
    rows.push(
        c.choice(
            Spec::new("channel.autoscanChannelGroup")
                .tab(LIVE)
                .icon("list-checks")
                .label("Channel Scrolling Options")
                .names(SCROLLING)
                .help("Which channels the channel keys step through."),
        ),
    );
    rows.push(colour);
    let nextgen = atsc3(c);
    rows.push(by_user(c, "option.interactive-service", "globe", "Interactive Service", "Content suggestions and ads that follow what Live TV is showing.", nextgen));
    rows.push(by_user(c, "option.interactive-service-hdmi", "globe", "Interactive Service (HDMI)", "The same for a broadcast signal on an HDMI input.", nextgen));
    rows.push(by_user(c, "option.hbbTV", "globe", "HbbTV auto start", "Opens the broadcaster's interactive page with a programme that offers one.", true));
    rows.push(c.toggle(Spec::new("option.hbbTvDnt").tab(LIVE).icon("shield").label("HbbTV: do not track").help("Asks HbbTV services not to track what is watched.").lg_shown()));
    rows.push(by_user(c, "option.hbbTvDeviceId", "shield", "HbbTV distinctive ID", "Lets HbbTV services recognise this TV from one visit to the next.", true));
    rows.push(c.toggle(Spec::new("option.interactivity").tab(LIVE).icon("globe").label("Interactivity (DTVi)").help("The interactive services of a digital broadcast.").lg_shown()));
    rows.push(c.toggle(Spec::new("option.mhegGuide").tab(LIVE).icon("tv-minimal").label("MHEG guide").help("The programme guide the broadcaster sends.").lg_shown()));
    rows.push(c.toggle(Spec::new("option.hybridCast").tab(LIVE).icon("globe").label("Hybridcast").help("Japan's interactive broadcast services.").lg_shown()));
    let tuner = super::tuner::summary(c);
    rows.push(
        Row::link("tuner")
            .tab(LIVE)
            .icon("antenna")
            .label("Live TV Tuner")
            .help("Shares the antenna tuner with Plex, Jellyfin, VLC and other players on the home network.")
            .value(&tuner)
            .visible(plugin_on(&tuner))
            .does(go("tuner")),
    );
    let guide = super::guide_data::summary(c);
    rows.push(
        Row::link("guidedata")
            .tab(LIVE)
            .icon("tv-minimal")
            .label("Guide data")
            .help("Fills the Live TV guide with online listings for a zip code, from Plex, Schedules Direct or free listings.")
            .value(&guide)
            .visible(plugin_on(&guide))
            .does(go("guidedata")),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::ctx::fixtures::{World, lg_with};

    fn by_id<'a>(rows: &'a [Row], id: &str) -> &'a Row {
        rows.iter().find(|r| r.id == id).unwrap_or_else(|| panic!("no row {id} in {:?}", rows.iter().map(|r| &r.id).collect::<Vec<_>>()))
    }

    fn world() -> World {
        let mut w = World::new(lg_with(
            &[("other", json!({"settings": {"simplinkEnable": "on", "qmsVrr": "off", "uhdDeepColor": "4k", "444BypassHDMI1": "on", "444BypassHDMI2": "off"}}))],
            &[],
        ));
        w.docs.set(
            "inputs",
            json!({"devices": [
                {"appId": "com.webos.app.hdmi1", "label": "Apple TV 4K", "connected": true},
                {"appId": "com.webos.app.hdmi2", "label": "Denon AVR", "connected": true},
                {"appId": "com.webos.app.hdmi3", "label": "", "connected": false}]}),
        );
        w.topics.set_channel("foreground", json!({"app": "com.webos.app.hdmi2"}));
        w
    }

    #[test]
    fn each_input_is_named_by_its_device_and_the_owners_choice_is_kept_in_the_theme() {
        let mut w = world();
        w.theme = json!({"inputs": {"hdmi2": "always", "hdmi3": "hidden"}});
        let r = rows(&w.ctx());
        assert_eq!(by_id(&r, "hdmi1").label, "HDMI 1 \u{b7} Apple TV 4K");
        assert_eq!(
            (by_id(&r, "hdmi1").icon.as_str(), by_id(&r, "hdmi3").icon.as_str(), by_id(&r, "hdmi4").icon.as_str()),
            ("tv-minimal-play", "unplug", "unplug")
        );
        assert_eq!(by_id(&r, "hdmi3").label, "HDMI 3 \u{b7} Nothing connected");
        assert_eq!(by_id(&r, "hdmi4").label, "HDMI 4 \u{b7} Nothing connected", "a port the TV does not list");
        assert_eq!(
            (by_id(&r, "livetv").index, by_id(&r, "hdmi1").index, by_id(&r, "hdmi2").index, by_id(&r, "hdmi3").index),
            (Some(0), Some(0), Some(1), Some(2))
        );
        let ops = (by_id(&r, "hdmi1").act.as_ref().unwrap())(Arg::Index(2));
        assert!(matches!(&ops[..], [Op::Patch(p)] if p == &json!({"inputs": {"hdmi1": "hidden"}})));
        assert_eq!(summary(&w.ctx()), "HDMI 2", "the input in front");
        w.topics.set_channel("foreground", json!({"app": "com.webos.app.livetv"}));
        assert_eq!(summary(&w.ctx()), "");
    }

    #[test]
    fn the_banner_switch_patches_the_theme_and_the_hdmi_tab_is_lgs_own_switches() {
        let w = world();
        let r = rows(&w.ctx());
        assert!(!by_id(&r, "banner").on);
        let ops = (by_id(&r, "banner").act.as_ref().unwrap())(Arg::Toggle(true));
        assert!(matches!(&ops[..], [Op::Patch(p)] if p == &json!({"banners": {"own": true}})));
        assert!(by_id(&r, "cec2").on && !by_id(&r, "other.qmsVrr").on);
        assert_eq!(by_id(&r, "other.uhdDeepColor").index, Some(1));
        assert_eq!(by_id(&r, "other.444BypassHDMI3").detail, "TV not answering");
        assert_eq!(r.iter().filter(|x| x.tab == 1).count(), 10, "LG's eight and the two that were in its hidden menu");
        let ops = (by_id(&r, "other.qmsVrr").act.as_ref().unwrap())(Arg::Toggle(true));
        assert!(matches!(&ops[..], [Op::Lg { ds, value, .. }] if ds == "other.qmsVrr" && value == "on"));
    }

    #[test]
    fn the_previews_switch_is_on_until_the_owner_turns_it_off_and_says_what_on_means() {
        let mut w = world();
        let r = rows(&w.ctx());
        let row = by_id(&r, "previews");
        assert!(row.on, "on by default");
        assert_eq!((row.tab, row.label.as_str()), (0, "Show input previews"));
        assert!(row.help.contains("stay on this TV") && row.help.contains("deletes"), "{}", row.help);
        let off = (row.act.as_ref().unwrap())(Arg::Toggle(false));
        assert!(matches!(&off[..], [Op::Patch(p)] if p == &json!({"inputs": {"previews": false}})));
        w.theme = json!({"inputs": {"previews": false}});
        assert!(!by_id(&rows(&w.ctx()), "previews").on);
        w.theme = json!({"inputs": {"hdmi1": "always"}});
        assert!(by_id(&rows(&w.ctx()), "previews").on, "a theme that says nothing of it is on");
    }

    #[test]
    fn auto_power_sync_and_the_no_signal_image_are_lgs_own_keys_and_the_sync_waits_for_cec() {
        let mut w = World::new(lg_with(&[("other", json!({"settings": {"simplinkEnable": "off", "simplinkAutoPowerOn": "on"}})), ("general", json!({"settings": {"noSignalScreenSaver": "off"}}))], &[]));
        let r = rows(&w.ctx());
        let sync = by_id(&r, "other.simplinkAutoPowerOn");
        assert_eq!((sync.tab, sync.label.as_str(), sync.on, sync.enabled, sync.detail.as_str()), (1, "Switch on with the device", true, false, "Turn HDMI-CEC on"));
        let image = by_id(&r, "general.noSignalScreenSaver");
        assert_eq!((image.tab, image.label.as_str(), image.on, image.enabled), (1, "When there is no signal", false, true));
        assert!(matches!(&(image.act.as_ref().unwrap())(Arg::Toggle(true))[..], [Op::Lg { ds, value, .. }] if ds == "general.noSignalScreenSaver" && value == "on"));
        // CEC on: the sync is the owner's to change, and writes LG's key
        w.lg = lg_with(&[("other", json!({"settings": {"simplinkEnable": "on", "simplinkAutoPowerOn": "on"}}))], &[]);
        let r = rows(&w.ctx());
        let sync = by_id(&r, "other.simplinkAutoPowerOn");
        assert!(sync.enabled && sync.detail.is_empty());
        assert!(matches!(&(sync.act.as_ref().unwrap())(Arg::Toggle(false))[..], [Op::Lg { ds, value, .. }] if ds == "other.simplinkAutoPowerOn" && value == "off"));
        // reads: the page asks for both keys
        let reads = reads(&w.ctx());
        assert!(reads.iter().any(|x| matches!(x, Read::Lg { category: "other", keys, .. } if keys.contains(&"simplinkAutoPowerOn"))));
        assert!(reads.iter().any(|x| matches!(x, Read::Lg { category: "general", keys, .. } if keys.contains(&"noSignalScreenSaver"))));
    }

    #[test]
    fn the_games_tab_opens_the_game_optimizer() {
        let w = world();
        let r = rows(&w.ctx());
        assert_eq!(by_id(&r, "gameopt").tab, GAMES);
        let game = (by_id(&r, "gameopt").act.as_ref().unwrap())(Arg::Press);
        assert!(matches!(&game[..], [Op::Open { page, .. }] if page == "gameopt"));
    }

    #[test]
    fn lg_channels_waits_for_confirmed_status_and_refreshes_after_a_change() {
        let mut w = world();
        w.docs.set("lgchannels", json!({"ok": true, "enabled": true, "state": "enabled", "reason": ""}));
        let row = lg_channels(&w.ctx());
        assert!(row.enabled && row.on);
        let ops = (row.act.as_ref().unwrap())(Arg::Toggle(false));
        assert!(matches!(&ops[..], [Op::Set(key, value), Op::Send { name: Some(name), method: "POST", path, body: Some(body) }] if key == "lgchannels.pending" && value == "apply" && name == "lgchannels.apply" && path == "/v1/lgchannels" && body == &json!({"enabled": false})));
        w.local.set("lgchannels.pending", json!("apply"));
        let row = lg_channels(&w.ctx());
        assert!(!row.enabled && row.on && row.detail == "Changing…");
        let ops = answered(&w.ctx(), "lgchannels.apply", &json!({"ok": false, "error": {"message": "failed"}}));
        assert!(matches!(&ops[..], [Op::Set(key, value), Op::Refresh, _] if key == "lgchannels.pending" && value == "refresh"));
        assert!(matches!(&opened(&w.ctx())[..], [Op::Set(key, value)] if key == "lgchannels.pending" && value == "refresh"));
        w.local.set("lgchannels.pending", json!("refresh"));
        assert!(!lg_channels(&w.ctx()).enabled);
        assert!(matches!(&answered(&w.ctx(), "lgchannels", &json!({}))[..], [Op::Set(key, value)] if key == "lgchannels.pending" && value.is_null()));
        w.local.set("lgchannels.pending", Value::Null);
        w.docs.set("lgchannels", json!({"ok": true, "enabled": false, "state": "partial", "reason": "Background service still running"}));
        let row = lg_channels(&w.ctx());
        assert!(!row.on && row.detail == "Background service still running");
    }

    #[test]
    fn the_live_tv_tab_waits_for_live_tv_and_the_broadcast_country() {
        let mut w = World::new(lg_with(
            &[
                ("channel", json!({"settings": {"autoscanChannelGroup": "all_channel", "analogSystemColor": "ntsc"}})),
                ("option", json!({"settings": {"interactive-service": "onByUser", "interactive-service-hdmi": "offByUser", "hbbTV": "offByUser", "hbbTvDnt": "on"}})),
            ],
            &[],
        ));
        w.topics.set_channel("foreground", json!({"app": "com.webos.app.hdmi1"}));
        let r = rows(&w.ctx());
        assert_eq!(by_id(&r, "channel.autoscanChannelGroup").value, "All Channels");
        assert!(!by_id(&r, "channel.analogSystemColor").enabled && by_id(&r, "channel.analogSystemColor").detail == "Live TV only");
        assert_eq!(by_id(&r, "channel.analogSystemColor").value, "NTSC");
        assert!(!by_id(&r, "option.interactive-service").visible, "no ATSC 3.0 tuner");
        for page in ["autotune", "chantune", "chanmanager"] {
            let ops = (by_id(&r, page).act.as_ref().unwrap())(Arg::Press);
            assert!(matches!(&ops[..], [Op::Open { page: to, .. }] if to == page), "{page} opens LumaTV's own page, not LG's");
        }
        assert!(!by_id(&r, "tuner").visible && !by_id(&r, "guidedata").visible, "the plugins are not running");
        w.docs.set("atsc3", json!({"configs": {"system.supportATSC3tuner": true}}));
        w.topics.set_channel("foreground", json!({"app": "com.webos.app.livetv"}));
        let r = rows(&w.ctx());
        assert!(by_id(&r, "channel.analogSystemColor").enabled);
        assert!(by_id(&r, "option.interactive-service").visible && by_id(&r, "option.interactive-service").on, "onByUser reads as on");
        assert!(!by_id(&r, "option.interactive-service-hdmi").on);
        let ops = (by_id(&r, "option.interactive-service-hdmi").act.as_ref().unwrap())(Arg::Toggle(true));
        assert!(matches!(&ops[..], [Op::Lg { value, .. }] if value == "onByUser"));
        let ops = (by_id(&r, "option.interactive-service").act.as_ref().unwrap())(Arg::Toggle(false));
        assert!(matches!(&ops[..], [Op::Lg { value, .. }] if value == "offByUser"));
        assert!(!by_id(&r, "option.hbbTV").on && by_id(&r, "option.hbbTvDnt").on);
        let ops = (by_id(&r, "option.hbbTV").act.as_ref().unwrap())(Arg::Toggle(true));
        assert!(matches!(&ops[..], [Op::Lg { ds, value, .. }] if ds == "option.hbbTV" && value == "onByUser"));
        let ops = (by_id(&r, "option.hbbTvDnt").act.as_ref().unwrap())(Arg::Toggle(false));
        assert!(matches!(&ops[..], [Op::Lg { ds, value, .. }] if ds == "option.hbbTvDnt" && value == "off"));
    }

    #[test]
    fn the_tabs_are_the_sections() {
        for (n, name) in [(HDMI, "HDMI"), (LIVE, "Live TV"), (GAMES, "Games")] {
            assert_eq!(crate::settings::pages::sections::tab("inputs", name), n);
        }
    }

    fn receiver_doc(reachable: bool) -> Value {
        let options = json!([{"value": "MPLAY", "label": "Apple TV"}, {"value": "BD", "label": "Magnavox"}, {"value": "GAME", "label": "PS4"}, {"value": "TV", "label": "TV Audio"}]);
        json!({"reachable": reachable, "fresh": reachable, "updatedAt": 1000, "settingsSession": "s1", "settings": {"input": {"support": "supported", "value": "MPLAY", "writable": true, "options": options}}})
    }

    /// The Denon plugin on, with the receiver answering.
    fn with_receiver() -> World {
        let mut w = world();
        w.now = 1000;
        w.topics.helper_up = true;
        w.topics.set_helper("plugins", json!({"firstParty": [{"id": "denon-receiver", "state": "connected"}]}));
        w.topics.set_helper("receiver", receiver_doc(true));
        w
    }

    fn apply(w: &mut World, ops: Vec<Op>) {
        for op in ops {
            if let Op::Set(k, v) = op {
                w.local.set(&k, v);
            }
        }
    }

    /// The ids and nesting of the rows between the HDMI 2 row and the next plain row.
    fn under_hdmi2(w: &World) -> Vec<(String, crate::settings::row::Nest, String, bool)> {
        let r = rows(&w.ctx());
        let at = r.iter().position(|x| x.id == "hdmi2").expect("the HDMI 2 row");
        r[at + 1..].iter().take_while(|x| x.nest != crate::settings::row::Nest::None).map(|x| (x.id.clone(), x.nest, x.icon.clone(), x.accent)).collect()
    }

    #[test]
    fn the_receivers_devices_stand_under_its_port_with_their_own_icon_and_the_playing_one_marked() {
        use crate::settings::row::Nest;
        let w = with_receiver();
        let kids = under_hdmi2(&w);
        assert_eq!(
            kids,
            [
                ("receiver-MPLAY".to_string(), Nest::Child, "tv-minimal-play".to_string(), true),
                ("receiver-BD".to_string(), Nest::Child, "disc-3".to_string(), false),
                ("receiver-GAME".to_string(), Nest::LastChild, "gamepad-2".to_string(), false),
            ],
            "sound-only inputs are not devices"
        );
        let r = rows(&w.ctx());
        assert_eq!(by_id(&r, "receiver-MPLAY").label, "Apple TV \u{b7} Playing now");
        assert_eq!(by_id(&r, "receiver-BD").label, "Magnavox");
        assert!(r.iter().filter(|x| x.nest == Nest::None).all(|x| !x.id.starts_with("receiver-")));
    }

    #[test]
    fn the_receivers_devices_stay_through_refreshes_and_reads_that_fail() {
        let mut w = with_receiver();
        let before = under_hdmi2(&w);
        assert_eq!(before.len(), 3);
        // the page asks again, and keeps what the receiver said
        let ops = answered(&w.ctx(), "receiver", &Value::Null);
        assert!(ops.iter().any(|o| matches!(o, Op::RefreshIn(ms) if *ms == receiver::ASK_MS)));
        apply(&mut w, ops);
        // an unchanged answer changes nothing and does not store it again
        let ops = answered(&w.ctx(), "receiver", &Value::Null);
        assert!(!ops.iter().any(|o| matches!(o, Op::Set(..))), "{ops:?}");
        assert_eq!(under_hdmi2(&w), before);
        // the report goes stale, then comes back without the inputs, then the receiver does not answer
        w.now = 30_000;
        assert_eq!(under_hdmi2(&w), before, "stale");
        w.now = 1000;
        w.topics.set_helper("receiver", json!({"reachable": true, "fresh": true, "updatedAt": 1000, "settingsSession": "s1", "settings": {}}));
        assert_eq!(under_hdmi2(&w), before, "partial");
        w.topics.set_helper("receiver", receiver_doc(false));
        assert_eq!(under_hdmi2(&w), before, "not answering");
        // the owner switching the plugin off takes them away
        w.topics.set_helper("plugins", json!({"firstParty": [{"id": "denon-receiver", "state": "off"}]}));
        assert!(under_hdmi2(&w).is_empty());
    }
}
