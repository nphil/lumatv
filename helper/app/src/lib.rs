//! LumaTV's native helper: a static aarch64 daemon beside LG's compositor.
//!
//! It serves QML (and anything else on the TV) over a loopback JSON API: what the helper knows is a set of topics on the
//! [`hub`], change is announced by events a client long-polls, and settings live in a schema-checked store. Components:
//!
//! | Module | What |
//! |---|---|
//! | [`screen`] | whether the panel is lit (`tvpower` through `luna-send`); gates all network work |
//! | [`receiver`] | the Denon AVR's volume, mute, input and power, polled only while the screen is on |
//! | [`homefeeds`], [`fetcher`] | Home's weather and news: saved first, fetched while the screen is on; the HTTPS transport |
//! | [`settings`] | the data layer on LumaShow's `settings-schema` |
//! | [`api`], [`http`] | the v1 API and the loopback server it runs on |
//! | [`ai`] | the MCP server: AI assistants on the LAN, every permission held on the TV and changed only with the physical remote |
//! | [`plugins`] | the plugin broker: LumaShow's plugin API level 1 for settings pages, cards, tiles and notifications |
//! | [`device`] | what this device is (screen class, how a person drives it): the facts plugins get in `welcome`, and `/v1/device` |
//! | [`ambient`] | ambient light: the Settings page's values as the engine's plan, the picture from the capture helper, DDP to the strip |
//! | [`ambient_audio`], [`ambient_audio_capture`] | ambient light's sound mode: the TV's own sound mix reduced to loudness, bass and beats, and what they do to the colours |
//! | [`hue`], [`hue_rest`], [`hue_store`] | ambient light's Hue Entertainment output: the stream thread, the bridge's HTTPS, the saved link |
//! | [`ambient_z2m`], [`ambient_z2m_frame`], [`ambient_z2m_mqtt`], [`ambient_z2m_store`] | ambient light's Zigbee2MQTT output: Hue entertainment frames over MQTT, no bridge |
//! | [`ha_store`] | the saved address and token of a Home Assistant link, one private file (voice search's and the plugin lease's) |
//! | [`ha_weather`] | weather from a Home Assistant weather entity: the reading and forecasts from the LumaShow integration's `weather` module, else through the saved link, mapped once into the card's and the view's documents |
//! | [`calendar`] | the calendar events Home Assistant shares with the TV (the integration's `calendar` module), kept with a size cap and published as the `calendar` topic in the shape of [`schedule`]; nothing while the plugin is off |
//! | [`schedule`] | the records the clock and calendar surfaces share (events, alarms, timers), one file with the UI (`rustui/ui/src/schedule.rs`) |
//! | [`scrypted`], [`live`] | cameras through Scrypted's LumaShow bridge: the link (`scrypted-link`), pinned HTTPS, stills, push events and pop-ups, the Cameras page, the timeline routes; the full view's RTSP stream on the video plane through the GFN feeder |
//! | [`onhome`] | On Home: what Home Assistant's LumaShow integration shares with the TV (it dials the TV, which holds no token) as tiles on Home, and the controls of those tiles, narrowed to what the TV may do |
//! | [`voice`] | voice search: the mic key's words as text for the search box, through Home Assistant's Assist pipeline |
//! | [`tuner`] | Live TV Tuner: the antenna tuner on the home network as an HDHomeRun with a playlist and the TV's guide (the `lumatuner` engine), a plugin of the helper's own that is off until the owner switches it on in Settings; the TV's own Live TV comes first |
//! | [`xcode`] | the Live TV Tuner's H.264 for `?transcode=`: the `lumaxcode` engine over the TV's own decoder and encoder, its child program built into the helper, and the gate that closes it while an app needs the video hardware; off until the tuner's setting is on |
//! | [`profiles`] | local profiles (Nitin, Isabel): each person's Home kept apart from the household's settings, the switch, the PINs, the `profiles` topic; the working copy `theme/` stays what the Home layer reads |
//! | [`prewarm`] | the apps behind the remote's buttons (Marquee, Netflix, Prime Video, Apple TV, Live TV) kept preloaded in the background in the owner's order, while memory allows and nothing else needs the TV; closed last to first under pressure, behind `system.prewarm` (on) |
//! | [`preload`] | keeps the apps the owner switched off from preloading, at each switch-on (webOS forgets the policy) |
//! | [`ble`], [`ble_proxy`], [`ble_scan`], [`ble_duty`], [`ble_store`] | the TV's ESPHome device: a Home Assistant Bluetooth proxy (ESPHome native API) for presence and BLE sensors, through LG's `bluetooth2` scan with the radio's duty limits, a plugin of the helper's own that is off until the owner switches it on |
//! | [`tvsensors`] | TV sensors: power, screen, the app in front, its input, picture mode, the Live TV Tuner and its signal, temperature, load and memory as sensors of that device, a plugin of the helper's own, off until switched on |
//! | [`refreshguard`] | LG's panel refresh (the `panel` topic) and the guard that keeps an assistant's wake from cutting a run short, behind `theme.oledcare.refreshGuard` |
//! | [`paneldim`] | the net under the compositor's panel dim: a journal left by a compositor that died puts the panel's OLED pixel brightness back |
//! | [`updateblock`] | whether LG's system updates are blocked (the Homebrew Channel's flag and its `/etc/hosts` block), read only |
//! | [`openapps`] | open apps without updating: LG's list of apps that must be updated before they open, kept empty while the owner has it on, and put back when off |
//! | [`crash`] | the crash notice Settings shows: what the supervisor saved when LumaTV's compositor was put out of the way (reason, time, last log and trace lines), read when the page opens |
//! | [`capture`] | screenshots and screen recordings: the door to the compositor's capture, behind `capture.enabled` (off by default) |
//! | [`previews`] | the picker's input pictures: LG's capture service asked for the video plane, kept small, behind Settings' `inputs.previews` (on) |
//! | [`gfn_boost`] | the GeForce NOW app's pad reader thread at real-time priority (FIFO 10, off CPU 0), the one privilege its jail cannot give itself |
//! | [`app_priority`] | foreground priority after Android's process states: cached apps ranked by `oom_score_adj`, a low-weight CPU group, frozen after 10 s, reclaimed and, at lmkd's pressure, closed oldest first; core, always on, everything put back by every way out. Game mode on top: a native game in front gets background apps closed, feeds paused and memory reclaimed (`/v1/gamemode`) |
//! | [`autobright`] | auto brightness: OLED pixel brightness follows the TV's light sensor between the owner's floor and his level, in place of LG's Energy saving Auto, behind `system.autoBrightness` (off by default); everything put back by every way out |
//! | [`dvroom`] | Dolby Vision room mode: while Dolby Vision plays, LG's Cinema for a dark or a bright room from the light sensor and the time of day, held steady through a video and left alone once the owner picks a mode, behind `system.dolbyVisionRoom` (on by default) |
//! | [`displaylab`] | the display lab: the shell's guided look at the OSD sharpener, dimming and a cut-out window, written through one hard list, journaled, read back and put back by every way out (the dead-man, the helper's stop, the next start); the TV's own shell only |
//! | [`service`], [`cli`] | start and stop, the lock, the command line |
//! | [`limits`], [`tidy`] | the process's core limit (no core dumps for it or its children), and what the data directory must not keep: retired logs and old rollback copies |

pub mod ai;
pub mod ambient;
pub mod ambient_audio;
pub mod ambient_audio_capture;
pub mod ambient_z2m;
pub mod ambient_z2m_frame;
pub mod ambient_z2m_mqtt;
pub mod ambient_z2m_store;
pub mod api;
pub mod app_priority;
pub mod audio_passthrough;
pub mod autobright;
pub mod beszel;
pub mod ble;
pub mod ble_cli;
pub mod ble_duty;
pub mod ble_proxy;
pub mod ble_scan;
pub mod ble_store;
pub mod capture;
pub mod clock_ring;
pub mod clock_store;
pub mod cli;
pub mod config;
pub mod control;
pub mod crash;
pub mod ctx;
pub mod device;
pub mod displaylab;
pub mod dnd;
pub mod calendar;
#[path = "../../../rustui/ui/src/schedule.rs"]
pub mod schedule;
pub mod dvroom;
pub mod fetcher;
pub mod gamesir;
pub mod gaming;
pub mod leadjoy;
pub mod limits;
pub mod gfn_boost;
pub mod guidedata;
pub mod ha_plugin;
pub mod ha_store;
pub mod ha_weather;
pub mod homefeeds;
pub mod http;
pub mod hub;
pub mod hue;
pub mod hue_rest;
pub mod hue_store;
pub mod images;
pub mod live;
pub mod channels;
pub mod lgchannels;
pub mod log;
pub mod luna;
pub mod lsbridge;
pub mod logging;
pub mod logging_native;
pub mod media_audio;
pub mod multi_link;
pub mod placement;
pub mod phone_remote;
pub mod plex;
pub mod plugins;
pub mod preload;
pub mod prewarm;
pub mod previews;
pub mod paneldim;
pub mod picture;
pub mod privacy;
pub mod profiles;
pub mod receiver;
pub mod receiver_plugin;
mod receiver_settings;
pub mod receiver_sync;
pub mod receiver_telnet;
pub mod receiver_volume;
pub mod refreshguard;
pub mod screen;
pub mod saver;
#[path = "../../../rustui/ui/src/schedule.rs"]
pub mod schedule;
pub mod scrypted;
pub mod service;
pub mod settings;
pub mod ssgw;
pub mod sys;
pub mod timeutil;
pub mod tidy;
pub mod tuner;
pub mod tvsensors;
pub mod voice;
pub mod voice_assistant;
pub mod wxcache;
pub mod wxmap;
pub mod wxpic;
pub mod wxradar;
pub mod wxvector;
pub mod wxview;
pub mod onhome;
pub mod openapps;
pub mod updateblock;
pub mod voice_store;
pub mod voice_ws;
pub mod xcode;

/// How the library's tests put a program on disk to run; the integration tests share the file (`tests/support`).
#[cfg(test)]
#[path = "../tests/support/executable.rs"]
mod executable;

/// The version of the API paths and documents: `/v1/...`. A change that breaks a client is `/v2`.
pub const API_VERSION: u32 = 1;
/// The helper's own version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
