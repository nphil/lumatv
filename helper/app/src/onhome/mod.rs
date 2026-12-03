//! On Home: the lights, switches, scenes, sensors, thermostats, covers and players of the owner's Home Assistant on LumaTV's Home, live, and
//! the OK key to run them.
//!
//! **The TV holds nothing of Home Assistant's.** It is one more LumaShow device to Home Assistant's `lumashow` integration (the TV's entry,
//! *LumaTV*): the integration dials the TV (TCP `onhome.port`, 6054, announced as `_lumashow._tcp`), encrypted with a key derived from the
//! TV's pairing key (`ble-link`: the Bluetooth proxy's), and pushes **what the owner shared with this TV** in Home Assistant (the entry's
//! *Configure*: pick by area, device, type or entity) and, for the entities marked controllable there, accepts the TV's calls. The TV has
//! no address, no token, no way to ask Home Assistant for anything that was not shared, and no way to widen what is. Which entities are shared,
//! and which of them the TV may call, are decided in Home Assistant; this module narrows further (nothing is called on a lock, an
//! alarm, a siren, a camera or a valve, a garage door or a gate, and a switch, script or scene that unlocks or disarms is refused: `tile::plan`).
//! Cameras are not carried (the `cameras` module is not offered): the TV's cameras come through Scrypted. Module `weather` is offered: when
//! the owner lets Home Assistant send a weather entity to the TV, it is the weather card's source (`ha_weather::Relay`).
//!
//! What the TV shows is the owner's choice among what is shared: all of it (until the owner chooses) or a list kept in
//! `<data dir>/onhome/picks.json`, written by Settings › Home & look › Home Assistant › On Home. How the Smart home card is arranged is
//! each person's: the room last looked at, pins per view, hidden cards and sizes (`arrange`, `profiles/<id>/onhome.json`), and the order the
//! rest is sorted in for them (`sorted`: just changed, then most used at this time of day, counted on the TV only).
//!
//! | Request | Answer |
//! |---|---|
//! | `GET /v1/onhome` | the same document as the `onhome` topic |
//! | `GET /v1/onhome/shared?q=&area=&group=&offset=&limit=` | what Home Assistant shares, for the picker: rows, the groups and areas with their counts |
//! | `GET /v1/onhome/history?id=&range=` | one sensor's history; an answer is kept 5 minutes (64 at most), so a card and a pop-up ask once |
//! | `POST /v1/onhome/picks` | the owner's list: `{"show": id}`, `{"hide": id}`, `{"all": true}` (owner only) |
//! | `POST /v1/onhome/arrange` | the signed-in profile's own arrangement, one change per call: `{"pin": id, "view": v}`, `{"unpin": id, "view": v}`, `{"place": id, "view": v, "at": n}`, `{"hide": id}`, `{"show": id}`, `{"size": id, "to": "small"\|"wide"\|"large"\|null}`, `{"view": v}`, and for the row of rooms `{"room_place": room, "at": n}`, `{"room_hide": room}` ("All" too), `{"room_show": room}`, `{"room_name": room, "to": name}` (empty: the area's own; at most 40 characters); `room_place` and `room_hide` may carry `"order": [room]`, the rooms as the screen shows them, which becomes the stored order first; 422 for an unknown id or field, a full list; any profile, with or without the Home Assistant plugin (cameras are cards too) |
//! | `POST /v1/onhome/act` | `{"id", "verb", "value"?}`: one control of one tile (`tile::plan` says which are possible); a success is a use of the tile for this profile |
//!
//! Topic `onhome`: `{state, words, detail, at, tiles, shared, controllable, paused, picked, revision}`; a tile is `{id, name, area, group,
//! words, tone, icon, available, can, verbs, sensitive, ctl, why?, changed}`, `changed` being Unix seconds of the last state change that is
//! not a number (null when none is known). Topic `onhome_arrange`: `{profile, rev, view, pins: {view: [id]}, hidden: [id], sizes: {id: size},
//! rooms: {order: [room], hidden: [room], names: {room: name}}, order: [id]}` of the active profile (`profile` is its id, empty before the profiles are up, so a switch shows in the document), replaced when the profile switches; `order` holds every camera and shown thing, best first, and is
//! republished when it differs at most once a minute. A card is a Home Assistant entity id or a camera's id (topic `cameras`, which gives
//! each camera its `room`). `tests/fixtures/onhome-r2.json` holds all three documents for every kind; a test fails when it and the code differ.
//!
//! It costs nothing until the Home Assistant plugin is switched on (`ha_plugin`) and a pairing key is there: no listener, no socket, no
//! announcement, and every route but `arrange` refuses. Off, the looker sleeps until the switch wakes it.

mod machine;
pub mod arrange;
pub mod history;
pub mod mirror;
pub mod sorted;
pub mod tile;

use crate::API_VERSION;
use crate::config::OnHomeConfig;
use crate::ctx::Ctx;
use crate::ha_plugin;
use crate::http::{Request, Response, error_response};
use crate::hub::Hub;
use crate::plugins::session::Shared;
use crate::sys;
use crate::timeutil::now_ms;
use ha_bridge::wire::{DeviceInfo, Display, Has};
use machine::{Bridge, Call, Config as BridgeConfig, KeySource};
use mirror::Mirror;
use parking_lot::{Condvar, Mutex};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io;
use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::thread::JoinHandle;
use std::time::Duration;
use arrange::Arrangement;
use sorted::{Stamps, Usage};
use tile::{GROUPS, Group, MAX_PICKS, Reach, Refused};

/// The retained topic.
pub const TOPIC: &str = "onhome";
/// The retained topic of the signed-in profile's arrangement.
pub const ARRANGE_TOPIC: &str = "onhome_arrange";

pub const ROUTES: &[(&str, &str, &str)] = &[
    ("GET", "/v1/onhome", "On Home: where the link to Home Assistant stands and the tiles, as the topic says"),
    ("GET", "/v1/onhome/shared?q=&area=&group=&offset=&limit=", "what Home Assistant shares with the TV, for the picker"),
    ("GET", "/v1/onhome/history?id=&range=", "the history of one shown sensor from Home Assistant's recorder (range 1h, 6h, 24h, 7d or 30d): a curve with its extremes and average, on/off bands, or the recent changes"),
    ("POST", "/v1/onhome/picks", "what Home shows: show, hide or all (the owner's profile only)"),
    ("POST", "/v1/onhome/arrange", "the signed-in profile's own arrangement of the card, one change per call: pin, unpin, place, hide, show, size, view, or a change of the row of rooms (room_place, room_hide, room_show, room_name)"),
    ("POST", "/v1/onhome/act", "one control of one tile: {id, verb, value?}; 409 says why not in words; a lock only locks here, never unlocks"),
    ("POST", "/v1/onhome/unlock", "unlock one lock: the TV's own shell only ({id, token}: the token is in a file only the shell reads, and the peer must be the loopback)"),
];

/// How often the looker looks at the switch, the key and the address when nothing happens.
const LOOK_EVERY: Duration = Duration::from_secs(10);
/// How long a history that was asked for is served again without asking Home Assistant: a card and a pop-up on the same sensor ask once.
const HISTORY_KEPT: Duration = Duration::from_secs(5 * 60);
/// The most histories kept (a card for each shown sensor and the ranges of a pop-up).
const HISTORY_MAX: usize = 64;
/// A new order of the cards waits this long after the last one.
const ORDER_EVERY_MS: u64 = 60 * 1000;
/// How often the follower looks at the arrangement when no profile or camera change wakes it.
const FOLLOW_EVERY: Duration = Duration::from_secs(30);
/// A profile's arrangement and counts, in its folder.
const ARRANGE_FILE: &str = "onhome.json";
const USAGE_FILE: &str = "onhome-use.json";
/// How long a control may take in all (the integration answers within 15 s).
const ACT_WITHIN: Duration = Duration::from_secs(17);

/// What the runner acts through; a test names the loopback and its own key.
pub struct Deps {
    pub key: KeySource,
    /// Where to listen. `None` is the TV's private LAN address.
    pub bind: Option<Ipv4Addr>,
    /// Whether to announce the listener with multicast DNS (a test does not).
    pub announce: bool,
    pub device: DeviceInfo,
    /// Where a sensor's history is asked: the saved Home Assistant link, the addresses it may be dialled at and the TLS helper.
    pub history: history::Source,
    /// Module `weather`, which the weather source reads (`ha_weather`).
    pub weather: Arc<crate::ha_weather::Relay>,
    /// Module `calendar`, which the `calendar` topic is made of (`calendar`).
    pub calendar: Arc<crate::calendar::Relay>,
}

impl Deps {
    pub fn real(ctx: &Ctx) -> Self {
        let data_dir = ctx.paths.data_dir.clone();
        // The pairing key is only read: the BLE proxy and the TV sensors own it and run on their own switches, whatever this plugin's.
        let key: KeySource = Arc::new(move || crate::ble_store::load(&data_dir).ok().flatten().map(|link| link.key));
        Self {
            key,
            bind: None,
            announce: true,
            device: device_info("LumaTV", "LG TV", env!("CARGO_PKG_VERSION")),
            history: history::Source::real(ctx),
            weather: Arc::default(),
            calendar: Arc::default(),
        }
    }
}

/// What the TV says it is to the integration (its device page there is made from it).
pub fn device_info(friendly: &str, model: &str, version: &str) -> DeviceInfo {
    DeviceInfo {
        name: "lumatv".to_owned(),
        friendly_name: friendly.to_owned(),
        mac: String::new(),
        manufacturer: "LumaTV".to_owned(),
        model: model.to_owned(),
        sw_version: version.to_owned(),
        display: Display { width: 1920, height: 1080 },
        has: Has { camera: false, microphone: false, speaker: true },
    }
}

/// The announcement: the TV by its MAC, listing the modules it speaks.
fn service_of(device: &DeviceInfo, mac: &str, port: u16) -> mdns::Service {
    let six: String = mac.chars().filter(char::is_ascii_hexdigit).collect::<String>().to_ascii_lowercase();
    let records = [
        ("mac", six.clone()),
        ("proto", ha_bridge::wire::PROTO.to_string()),
        ("friendly_name", device.friendly_name.clone()),
        ("project_name", format!("LumaShow.{}", device.model)),
        ("project_version", device.sw_version.clone()),
        ("modules", [ha_bridge::wire::module::STATES, ha_bridge::wire::module::ACTIONS, crate::ha_weather::MODULE, crate::calendar::MODULE].join(",")),
        ("api_encryption", "Noise_NNpsk0_25519_ChaChaPoly_SHA256".to_owned()),
    ];
    mdns::Service {
        instance: if six.len() >= 6 { format!("lumatv-{}", &six[six.len() - 6..]) } else { device.name.clone() },
        kind: ha_bridge::wire::SERVICE.into(),
        port,
        txt: records.into_iter().map(|(k, v)| (k.to_owned(), v)).collect(),
    }
}

// -- the owner's list ------------------------------------------------------------------------------------------------------------

/// What the owner chose for Home: which of the shared entities it shows and in what order (`None` is all of them, in the order of their
/// kinds; what is shared is already the owner's choice). Pins, hidden cards and sizes are each person's (`arrange`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Picks {
    pub list: Option<Vec<String>>,
}

fn picks_file(dir: &std::path::Path) -> PathBuf {
    dir.join("onhome").join("picks.json")
}

impl Picks {
    pub fn all() -> Self {
        Self::default()
    }

    pub fn load(dir: &std::path::Path) -> Self {
        let Ok(text) = std::fs::read_to_string(picks_file(dir)) else { return Self::all() };
        let doc = serde_json::from_str::<Value>(&text).ok();
        let list = doc.as_ref().and_then(|v| v.get("picks").and_then(Value::as_array).cloned());
        Self {
            list: list.map(|l| {
                let mut out: Vec<String> = Vec::new();
                for id in l.iter().filter_map(Value::as_str) {
                    if tile::domain_of(id).is_some() && !out.iter().any(|o| o == id) {
                        out.push(id.to_owned());
                    }
                }
                out.truncate(MAX_PICKS);
                out
            }),
        }
    }

    /// The sizes the owner gave before sizes were each person's, still in the file: `adopt_owner_sizes` takes them once.
    fn legacy_sizes(dir: &std::path::Path) -> BTreeMap<String, String> {
        let doc = std::fs::read_to_string(picks_file(dir)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
        doc.as_ref()
            .and_then(|v| v.get("sizes").and_then(Value::as_object))
            .map(|m| m.iter().filter(|(id, _)| tile::domain_of(id).is_some()).filter_map(|(id, s)| s.as_str().filter(|s| arrange::SIZES.contains(s)).map(|s| (id.clone(), s.to_owned()))).take(arrange::MAX_SIZED).collect())
            .unwrap_or_default()
    }

    fn save(&self, dir: &std::path::Path) -> io::Result<()> {
        let file = picks_file(dir);
        let Some(list) = &self.list else {
            return match std::fs::remove_file(&file) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            };
        };
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = file.with_extension("json.tmp");
        std::fs::write(&tmp, json!({"picks": list}).to_string())?;
        std::fs::rename(tmp, file)
    }

    /// The ids Home shows, in the order Home lists them: the owner's own order when there is a list, else by kind and inside a kind by area
    /// and name.
    pub fn shown(&self, mirror: &Mirror) -> Vec<String> {
        let group_of = |id: &str| tile::domain_of(id).and_then(Group::of_domain).unwrap_or(Group::Sensors);
        match &self.list {
            Some(list) => list.iter().take(MAX_PICKS).cloned().collect(),
            None => {
                let mut ids: Vec<(Group, String, String, String)> = mirror
                    .items()
                    .filter(|(_, item)| !item.minor)
                    .map(|(id, item)| (group_of(id), item.area.as_deref().and_then(|a| mirror.area_name(a)).unwrap_or("\u{10ffff}").to_lowercase(), item.name.to_lowercase(), id.clone()))
                    .collect();
                ids.sort();
                ids.into_iter().map(|(_, _, _, id)| id).take(MAX_PICKS).collect()
            }
        }
    }

    pub fn is_shown(&self, mirror: &Mirror, id: &str) -> bool {
        match &self.list {
            Some(list) => list.iter().any(|p| p == id),
            None => mirror.get(id).is_some_and(|i| !i.minor),
        }
    }

    /// The list made explicit (what is shown now), to be changed.
    fn explicit(&self, mirror: &Mirror) -> Vec<String> {
        match &self.list {
            Some(list) => list.clone(),
            None => self.shown(mirror),
        }
    }
}

// -- the state -----------------------------------------------------------------------------------------------------------------

struct State {
    bridge: Option<Arc<Bridge>>,
    announced: Option<(mdns::Mdns, Ipv4Addr)>,
    problem: Option<String>,
    picks: Picks,
    /// The names, areas and kinds of what was shared while the link was up, to say "not reachable" in the tiles' own names when it is not.
    known: BTreeMap<String, (String, Option<String>)>,
}

/// The Smart home card's per-person state of the profile that is active. Locked on its own and never while the listener's mirror is: the
/// order is made from a copy of what the mirror says.
struct Smart {
    /// The profile the rest belongs to (`""`: none, the profiles are not up).
    profile: String,
    arrangement: Arrangement,
    usage: Usage,
    usage_dirty: bool,
    usage_written_ms: u64,
    stamps: Stamps,
    /// The order last published and when (Unix ms); a new one waits a minute.
    order: Vec<String>,
    order_ms: u64,
}

impl Smart {
    fn new() -> Self {
        Self { profile: String::new(), arrangement: Arrangement::default(), usage: Usage::default(), usage_dirty: false, usage_written_ms: 0, stamps: Stamps::default(), order: Vec::new(), order_ms: 0 }
    }
}

struct Inner {
    hub: Arc<Hub>,
    config: OnHomeConfig,
    deps: Deps,
    data_dir: PathBuf,
    /// What the shell shows to unlock (`<data dir>/onhome/shell.json`, root-only, new at every start of the helper). A route, an assistant
    /// or a plugin has no way to read it, so none can unlock.
    unlock_token: String,
    state: Mutex<State>,
    /// The histories asked lately: (entity and range, when, what came back). A sheet that is flipped between ranges costs one dial a range in five minutes.
    histories: Mutex<Vec<(String, std::time::Instant, Value)>>,
    /// What each person has of the card: their arrangement, what they use and what just changed.
    smart: Mutex<Smart>,
    /// The plugin's switch.
    shared: Arc<Shared>,
    /// Set by [`OnHome::wake`]: the switch moved or the helper stops.
    woken: Mutex<bool>,
    wake: Condvar,
}

/// The handle the API and the looker share.
#[derive(Clone)]
pub struct OnHome {
    inner: Arc<Inner>,
}

impl OnHome {
    pub fn new(ctx: &Ctx, deps: Deps, shared: &Arc<Shared>) -> Self {
        let data_dir = ctx.paths.data_dir.clone();
        let unlock_token = new_token();
        if let Err(e) = write_shell_file(&data_dir, &unlock_token) {
            // without the file the shell cannot unlock: locks are shown and locked, and not unlocked
            crate::log_warn!("onhome: the shell's unlock token could not be written: {e}");
        }
        let inner = Arc::new(Inner {
            hub: ctx.hub.clone(),
            config: ctx.config.onhome.clone(),
            deps,
            unlock_token,
            state: Mutex::new(State { bridge: None, announced: None, problem: None, picks: Picks::load(&data_dir), known: BTreeMap::new() }),
            histories: Mutex::new(Vec::new()),
            smart: Mutex::new(Smart::new()),
            shared: shared.clone(),
            woken: Mutex::new(false),
            wake: Condvar::new(),
            data_dir,
        });
        let me = Self { inner };
        me.publish();
        me
    }

    /// Starts the looker, guarded as the Home Assistant plugin's: after a panic it looks again.
    pub fn spawn(&self, ctx: &Ctx) -> io::Result<JoinHandle<()>> {
        let me = self.clone();
        let stop = ctx.stop.clone();
        stop.on_stop(self.waker());
        crate::plugins::guard::spawn(
            "onhome",
            256 * 1024,
            self.inner.shared.clone(),
            &[crate::ha_plugin::ID],
            ctx.stop.clone(),
            move |_| {
                loop {
                    me.look();
                    if me.nap(&stop) {
                        break;
                    }
                }
                me.shut_down();
            },
        )
    }

    /// Has the looker look now: the plugin was switched, or the helper stops.
    fn wake(&self) {
        *self.inner.woken.lock() = true;
        self.inner.wake.notify_all();
    }

    /// What the plugin's switch wakes the looker with. It holds On Home weakly: the switch is kept by `Shared`, which On Home holds.
    pub fn waker(&self) -> impl Fn() + Send + Sync + 'static {
        let weak = Arc::downgrade(&self.inner);
        move || {
            if let Some(inner) = weak.upgrade() {
                Self { inner }.wake();
            }
        }
    }

    /// Sleeps until the next look: `LOOK_EVERY`, or, switched off, until the switch or the stop wakes it. True once the stop is asked.
    fn nap(&self, stop: &crate::control::Stop) -> bool {
        let on = self.on();
        let mut woken = self.inner.woken.lock();
        if !*woken && !stop.is_set() {
            if on {
                self.inner.wake.wait_for(&mut woken, LOOK_EVERY);
            } else {
                self.inner.wake.wait(&mut woken);
            }
        }
        *woken = false;
        stop.is_set()
    }

    /// Whether the Home Assistant plugin is switched on.
    fn on(&self) -> bool {
        self.inner.shared.switched_on(ha_plugin::ID)
    }

    /// One look: what should run runs, and the topic says where it stands.
    pub fn look(&self) {
        let inner = &self.inner;
        let key = (inner.deps.key)();
        let want = self.on() && key.is_some();
        // a listener that stops is told so after the lock is let go: its last word is a change of the topic, which reads the state
        let mut stopped = None;
        {
            let mut state = inner.state.lock();
            if !want {
                if state.bridge.is_some() || state.announced.is_some() {
                    crate::log_info!("onhome: the listener stops");
                }
                stopped = self.stop_bridge(&mut state);
                state.problem = None;
            } else if state.bridge.is_none() {
                match self.start_bridge() {
                    Ok(bridge) => {
                        crate::log_info!("onhome: listening at {}, announced at {:?}", bridge.local_addr(), self.addresses().first());
                        state.bridge = Some(bridge);
                        state.problem = None;
                    }
                    Err(why) => {
                        if state.problem.as_deref() != Some(why.as_str()) {
                            crate::log_warn!("onhome: {why}");
                        }
                        state.problem = Some(why);
                    }
                }
            }
            if let Some(bridge) = &state.bridge {
                // a session made with a key the TV no longer holds ends here, not at the listener's own next check
                bridge.recheck_key();
            }
            self.keep_announced(&mut state);
        }
        if let Some(bridge) = stopped {
            bridge.stop_and_wait();
        }
        self.publish();
    }

    fn start_bridge(&self) -> Result<Arc<Bridge>, String> {
        let inner = &self.inner;
        let ip = *self.addresses().first().ok_or_else(|| "the TV has no private network address".to_owned())?;
        let mut device = inner.deps.device.clone();
        if let Some(mac) = crate::ble::interface_mac(ip) {
            let six: String = mac.chars().filter(char::is_ascii_hexdigit).collect::<String>().to_ascii_lowercase();
            device.name = format!("lumatv-{}", &six[six.len().saturating_sub(6)..]);
            device.mac = mac;
        }
        let me = self.clone();
        let config = BridgeConfig {
            // every address of the TV: the TV has a wired and a wireless one at times, and the hub dials the one it knows. Only a private peer is let in.
            bind: format!("{}:{}", inner.deps.bind.unwrap_or(Ipv4Addr::UNSPECIFIED), inner.config.port),
            key: inner.deps.key.clone(),
            device,
            timing: ha_bridge::Timing::default(),
            log: Arc::new(|line: String| crate::log_info!("onhome: {line}")),
            changed: Arc::new(move || me.publish()),
            weather: inner.deps.weather.clone(),
            calendar: inner.deps.calendar.clone(),
        };
        let bridge = Bridge::start(config).map(Arc::new).map_err(|e| e.to_string())?;
        let weak = Arc::downgrade(&bridge);
        inner.deps.weather.attach(Some(Box::new(move |kind, fields| weak.upgrade().is_some_and(|b| b.say_weather(kind, fields)))));
        Ok(bridge)
    }

    /// Takes the listener out of the state; the caller stops it with the lock let go.
    fn stop_bridge(&self, state: &mut State) -> Option<Arc<Bridge>> {
        state.announced = None;
        self.inner.deps.weather.attach(None);
        state.bridge.take()
    }

    /// The TV's private addresses, the one to announce first: the one asked for in a test, else wired before wireless (`sys::rank_lan_addresses`).
    fn addresses(&self) -> Vec<Ipv4Addr> {
        match self.inner.deps.bind {
            Some(ip) => sys::lan_ipv4(Some(ip)).into_iter().collect(),
            None => sys::lan_ipv4_ranked(),
        }
    }

    /// Announces the listener at the TV's first address while it listens (the address can move: a changed one is announced anew, the
    /// listener stays).
    fn keep_announced(&self, state: &mut State) {
        let inner = &self.inner;
        let Some(bridge) = state.bridge.clone() else { return };
        if !inner.deps.announce {
            return;
        }
        let Some(ip) = self.addresses().first().copied() else {
            state.announced = None;
            return;
        };
        if state.announced.as_ref().is_some_and(|(_, at)| *at == ip) {
            return;
        }
        state.announced = None;
        let mac = crate::ble::interface_mac(ip).unwrap_or_default();
        let service = service_of(&inner.deps.device, &mac, bridge.local_addr().port());
        match mdns::Mdns::start_udp(ip) {
            Ok(mdns) => {
                mdns.add(service);
                state.announced = Some((mdns, ip));
            }
            Err(e) => {
                let why = format!("mDNS: {e}");
                if state.problem.as_deref() != Some(why.as_str()) {
                    crate::log_warn!("onhome: {why}");
                }
                state.problem = Some(why);
            }
        }
    }

    pub fn shut_down(&self) {
        let stopped = self.stop_bridge(&mut self.inner.state.lock());
        if let Some(bridge) = stopped {
            bridge.stop_and_wait();
        }
        self.flush_usage(now_ms(), true);
    }

    /// The listener's address, while it listens.
    pub fn local_addr(&self) -> Option<std::net::SocketAddr> {
        self.inner.state.lock().bridge.as_ref().map(|b| b.local_addr())
    }

    // -- what is said ----------------------------------------------------------------------------------------------------------

    /// The document of the `onhome` topic and of `GET /v1/onhome`.
    pub fn status(&self) -> Value {
        let inner = &self.inner;
        let key = (inner.deps.key)();
        let (_, changed) = self.things();
        let mut state = inner.state.lock();
        let bridge = state.bridge.clone();
        let picks = state.picks.clone();
        let problem = state.problem.clone();
        let (view, known) = view(self.on(), key.is_some(), bridge.as_deref(), &picks, &state.known, &changed, problem.as_deref());
        if let Some(known) = known {
            state.known = known;
        }
        view
    }

    /// Publishes the status. `at` moves on every look, every 10 s: alone it is no change, or a 24 KB document goes to every
    /// long poll and into the event ring each time.
    fn publish(&self) {
        let doc = self.status();
        self.inner.hub.set_ignoring(TOPIC, doc, &["at"]);
        self.inner.deps.calendar.publish(&self.inner.hub, self.on(), now_ms());
        self.publish_arrange();
    }

    // -- the Smart home card, per person ---------------------------------------------------------------------------------------

    /// The folder of a profile (`profiles/<id>/`, the profiles' own: it goes with the profile), when there is one. A profile that was
    /// removed, or no profile, has none and nothing is written for it.
    fn profile_dir(&self, pid: &str) -> Option<PathBuf> {
        let plain = !pid.is_empty() && pid.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
        let dir = self.inner.data_dir.join("profiles").join(pid);
        (plain && dir.is_dir()).then_some(dir)
    }

    /// The signed-in profile, as the `profiles` topic says; empty until the profiles are up.
    fn active_profile(&self) -> String {
        self.inner.hub.inspect_topics(|t| t.get("profiles").and_then(|v| v["active"].as_str().map(str::to_owned))).unwrap_or_default()
    }

    /// Makes `sm` the active profile's: when the person changed, the old one's counts are written and the new one's are read.
    fn follow_profile(&self, sm: &mut Smart, now_ms: u64) {
        let pid = self.active_profile();
        if pid == sm.profile {
            return;
        }
        self.write_usage(sm, now_ms);
        let dir = self.profile_dir(&pid);
        sm.arrangement = dir.as_ref().map_or_else(Arrangement::default, |d| Arrangement::load(&d.join(ARRANGE_FILE)));
        sm.usage = dir.as_ref().map_or_else(Usage::default, |d| Usage::load(&d.join(USAGE_FILE)));
        sm.usage_dirty = false;
        sm.usage_written_ms = now_ms;
        sm.order.clear();
        sm.order_ms = 0;
        sm.profile = pid;
    }

    fn write_usage(&self, sm: &mut Smart, now_ms: u64) {
        if !sm.usage_dirty {
            return;
        }
        sm.usage_written_ms = now_ms;
        match self.profile_dir(&sm.profile) {
            Some(dir) => match sm.usage.save(&dir.join(USAGE_FILE)) {
                Ok(()) => sm.usage_dirty = false,
                Err(e) => crate::log_warn!("onhome: the counts of {} could not be written: {e}", sm.profile),
            },
            None => sm.usage_dirty = false,
        }
    }

    /// Writes the counts when they changed and the last write was long enough ago (or `force`: the profile left, the helper stops).
    fn flush_usage(&self, now_ms: u64, force: bool) {
        let mut sm = self.inner.smart.lock();
        if force || now_ms.saturating_sub(sm.usage_written_ms) >= sorted::WRITE_EVERY_MS {
            self.write_usage(&mut sm, now_ms);
        }
    }

    /// The cameras' ids, as the `cameras` topic lists them.
    fn camera_ids(&self) -> Vec<String> {
        self.inner.hub.inspect_topics(|t| {
            let cameras = t.get(crate::scrypted::TOPIC).and_then(|v| v["cameras"].as_array());
            cameras.into_iter().flatten().filter_map(|c| c["id"].as_str().map(str::to_owned)).collect()
        })
    }

    /// The things Home shows from Home Assistant, in its order, and when each one's state last changed (Unix seconds). What the TV has
    /// not heard of (the link is down) is the tiles it remembers, with no stamps.
    fn things(&self) -> (Vec<String>, BTreeMap<String, f64>) {
        let (bridge, picks, known) = {
            let state = self.inner.state.lock();
            (state.bridge.clone(), state.picks.clone(), state.known.clone())
        };
        let Some(bridge) = bridge else { return (waiting_ids(&picks, &known), BTreeMap::new()) };
        bridge.with(|sh| {
            if sh.client.is_none() {
                return (waiting_ids(&picks, &known), BTreeMap::new());
            }
            let now = now_ms() as f64 / 1000.0;
            let mut sm = self.inner.smart.lock();
            let changed: BTreeMap<String, f64> = sh.mirror.items().filter_map(|(id, item)| sm.stamps.observe(id, &item.ent, item.changed, now).map(|at| (id.clone(), at))).collect();
            sm.stamps.keep_only(&|id| sh.mirror.get(id).is_some());
            (picks.shown(&sh.mirror), changed)
        })
    }

    /// Every card the person can have, in the base order: the cameras, then what Home shows.
    fn cards(&self) -> (Vec<String>, BTreeMap<String, f64>) {
        let (shown, changed) = self.things();
        let mut cards = self.camera_ids();
        for id in shown {
            if !cards.contains(&id) {
                cards.push(id);
            }
        }
        (cards, changed)
    }

    /// The document of topic `onhome_arrange` at `now_ms`: the active profile's arrangement and the order of every card for them. A new
    /// order waits a minute after the last, unless the cards themselves changed.
    pub fn arrange_at(&self, now_ms: u64) -> Value {
        let (cards, changed) = self.cards();
        let mut sm = self.inner.smart.lock();
        self.follow_profile(&mut sm, now_ms);
        let now_s = (now_ms / 1000) as i64;
        let slot = sorted::slot_at(now_s, crate::dnd::utc_offset_s(now_s).unwrap_or(0));
        let fresh = sorted::order(&cards, &|id| changed.get(id).copied(), &|id| sm.usage.score(id, slot, now_s), now_ms as f64 / 1000.0);
        let sorted_ids = |list: &[String]| {
            let mut ids = list.to_vec();
            ids.sort();
            ids
        };
        let new_cards = sorted_ids(&fresh) != sorted_ids(&sm.order);
        if new_cards || sm.order_ms == 0 || (fresh != sm.order && now_ms.saturating_sub(sm.order_ms) >= ORDER_EVERY_MS) {
            sm.order = fresh;
            sm.order_ms = now_ms;
        }
        let mut doc = sm.arrangement.doc(&sm.order);
        if let Some(map) = doc.as_object_mut() {
            map.insert("profile".into(), json!(sm.profile));
        }
        doc
    }

    /// Sets topic `onhome_arrange`; a document that did not change raises no event.
    pub fn publish_arrange(&self) {
        self.inner.hub.set(ARRANGE_TOPIC, self.arrange_at(now_ms()));
    }

    /// One change of the active profile's arrangement. Returns the new document.
    pub fn arrange(&self, body: &Value) -> Result<Value, String> {
        let now = now_ms();
        let (cards, _) = self.cards();
        let known: std::collections::BTreeSet<&str> = cards.iter().map(String::as_str).collect();
        {
            let mut sm = self.inner.smart.lock();
            self.follow_profile(&mut sm, now);
            let mut next = sm.arrangement.clone();
            if next.apply(body, &|id| known.contains(id))? {
                if let Some(dir) = self.profile_dir(&sm.profile) {
                    next.save(&dir.join(ARRANGE_FILE)).map_err(|e| format!("the arrangement could not be saved: {e}"))?;
                }
                sm.arrangement = next;
            }
        }
        let doc = self.arrange_at(now);
        self.inner.hub.set(ARRANGE_TOPIC, doc.clone());
        Ok(doc)
    }

    /// One use of a thing by the active profile, counted for its slot of local time. The clock is passed in.
    pub fn used_at(&self, id: &str, now_ms: u64) {
        let mut sm = self.inner.smart.lock();
        self.follow_profile(&mut sm, now_ms);
        let now_s = (now_ms / 1000) as i64;
        let slot = sorted::slot_at(now_s, crate::dnd::utc_offset_s(now_s).unwrap_or(0));
        sm.usage.record(id, slot, now_s);
        sm.usage_dirty = true;
    }

    /// Takes the sizes the owner set before sizes were each person's into every profile's arrangement, once, and drops them from the
    /// owner's list. Run when the profiles are up.
    pub fn adopt_owner_sizes(&self) {
        let dir = &self.inner.data_dir;
        let sizes = Picks::legacy_sizes(dir);
        if sizes.is_empty() {
            return;
        }
        let (mut profiles, mut whole) = (0, true);
        for entry in std::fs::read_dir(dir.join("profiles")).into_iter().flatten().flatten() {
            let folder = entry.path();
            if !folder.join("profile.json").is_file() {
                continue;
            }
            profiles += 1;
            let file = folder.join(ARRANGE_FILE);
            let mut arrangement = Arrangement::load(&file);
            if arrangement.adopt_sizes(&sizes) {
                if let Err(e) = arrangement.save(&file) {
                    crate::log_warn!("onhome: the sizes could not be given to {}: {e}", folder.display());
                    whole = false;
                }
            }
        }
        if profiles > 0 && whole {
            if let Err(e) = Picks::load(dir).save(dir) {
                crate::log_warn!("onhome: the old sizes could not be dropped from the list: {e}");
            }
        }
        let mut sm = self.inner.smart.lock();
        self.write_usage(&mut sm, now_ms());
        sm.profile.clear();
        drop(sm);
        self.publish_arrange();
    }

    /// Starts the thread that keeps the arrangement true to the signed-in profile and to the cameras, and writes the counts when due.
    pub fn follow(&self, ctx: &Ctx) -> io::Result<JoinHandle<()>> {
        let (me, hub, stop) = (self.clone(), ctx.hub.clone(), ctx.stop.clone());
        std::thread::Builder::new().name("onhome-follow".to_owned()).stack_size(256 * 1024).spawn(move || {
            let topics = ["profiles".to_owned(), crate::scrypted::TOPIC.to_owned()];
            let mut after = hub.events_after(None, None, None).seq;
            while !stop.is_set() {
                after = hub.wait_events(Some(after), None, Some(&topics), FOLLOW_EVERY).seq;
                me.publish_arrange();
                me.flush_usage(now_ms(), false);
            }
            me.flush_usage(now_ms(), true);
        })
    }

    /// What the picker lists: the shared entities, filtered, by kind and name.
    pub fn shared(&self, request: &Request) -> Value {
        let state = self.inner.state.lock();
        let Some(bridge) = state.bridge.clone() else {
            return json!({"state": "unavailable", "rows": [], "more": false, "total": 0, "groups": [], "areas": []});
        };
        let picks = state.picks.clone();
        drop(state);
        bridge.with(|sh| search(&sh.mirror, &picks, request))
    }

    /// Changes the owner's list. Returns the new status.
    pub fn pick(&self, body: &Value) -> Result<Value, String> {
        let inner = &self.inner;
        let bridge = inner.state.lock().bridge.clone();
        let mut state = inner.state.lock();
        let picks = state.picks.clone();
        let next = bridge
            .as_deref()
            .map_or_else(|| apply_pick(&picks, &Mirror::default(), body), |b| b.with(|sh| apply_pick(&picks, &sh.mirror, body)))?;
        if next != picks {
            next.save(&inner.data_dir).map_err(|e| format!("the list could not be saved: {e}"))?;
            state.picks = next;
        }
        drop(state);
        self.publish();
        Ok(self.status())
    }

    /// The history of one sensor that is shared and shown: the kind and the words of its tile decide what is asked, never the caller.
    pub fn history(&self, id: &str, range: &str) -> Result<Value, Failure> {
        let inner = &self.inner;
        let (bridge, picks) = {
            let state = inner.state.lock();
            (state.bridge.clone(), state.picks.clone())
        };
        let Some(bridge) = bridge else { return Err(Failure::unreachable()) };
        let found = bridge.with(|sh| sh.mirror.get(id).filter(|_| picks.is_shown(&sh.mirror, id)).and_then(|item| tile::history_of(id, &item.ent)));
        let Some((kind, unit, class)) = found else { return Err(Failure::from(Refused::NotShown)) };
        let kind = history::Kind::from_id(kind).ok_or_else(|| Failure::from(Refused::NotShown))?;
        let key = format!("{id}|{range}");
        if let Some((_, _, doc)) = inner.histories.lock().iter().find(|(k, at, _)| *k == key && at.elapsed() < HISTORY_KEPT) {
            return Ok(doc.clone());
        }
        let doc = inner.deps.history.ask(id, kind, range, &unit, &class, now_ms()).map_err(|w| Failure { code: w.code, words: w.words })?;
        let mut kept = inner.histories.lock();
        kept.retain(|(k, at, _)| *k != key && at.elapsed() < HISTORY_KEPT);
        kept.push((key, std::time::Instant::now(), doc.clone()));
        if kept.len() > HISTORY_MAX {
            kept.remove(0);
        }
        Ok(doc)
    }

    /// One control of one tile. Never an unlock: a lock only locks here (`tile::plan`), and a try to unlock or unlatch is refused and written down.
    pub fn act(&self, id: &str, verb: &str, value: &Value) -> Result<(), Failure> {
        let unit = |m: &Mirror| m.temp_unit();
        let result = self.carry_out(id, false, |item, mirror| tile::plan(id, &item.ent, &item.ctl, unit(mirror), verb, value));
        if id.starts_with("lock.") && matches!(verb, "unlock" | "open") {
            self.journal("refused", id, "the API asked for it; only the TV's own screen unlocks", false);
        }
        if result.is_ok() {
            self.used_at(id, now_ms());
        }
        result
    }

    /// Unlocks one lock, for the TV's own shell: the person pressed Unlock in the shell's question with the remote, and the shell shows the
    /// token that only it can read. Every try is written down, done or refused. Home Assistant decides last (its own PIN and confirmation rules).
    pub fn unlock(&self, id: &str, token: &str) -> Result<(), Failure> {
        if !same(token.as_bytes(), self.inner.unlock_token.as_bytes()) {
            self.journal("refused", id, "not from the TV's shell (wrong token)", true);
            return Err(Failure::from(Refused::NeedsShell));
        }
        let result = self.carry_out(id, true, |item, _| tile::plan_unlock(id, &item.ent, &item.ctl, &item.ctl_pin));
        match &result {
            Ok(()) => self.journal("done", id, "unlocked from the TV's remote", true),
            Err(f) => self.journal("failed", id, &f.words, true),
        }
        // Home Assistant's own words about its PIN say where the setting is
        result.map_err(|f| if f.words.contains("PIN") { Failure { code: f.code, words: "Home Assistant wants its PIN for this. Allow unlocking from the TV with a confirmation in its LumaTV entry".into() } } else { f })
    }

    /// The common path of a control: the thing must be shared and on Home, Home Assistant connected, and the plan the table makes.
    fn carry_out(&self, id: &str, touch: bool, plan: impl FnOnce(&mirror::Item, &Mirror) -> Result<tile::Call, Refused>) -> Result<(), Failure> {
        let inner = &self.inner;
        let (bridge, picks) = {
            let state = inner.state.lock();
            (state.bridge.clone(), state.picks.clone())
        };
        let Some(bridge) = bridge else { return Err(Failure::unreachable()) };
        let planned = bridge.with(|sh| {
            if sh.client.is_none() {
                return Err(Refused::Unavailable);
            }
            let Some(item) = sh.mirror.get(id).filter(|_| picks.is_shown(&sh.mirror, id)) else {
                return Err(Refused::NotShown);
            };
            plan(item, &sh.mirror)
        });
        let call = planned.map_err(Failure::from)?;
        let (tx, rx) = channel();
        bridge.call(
            Call { entity_ids: vec![id.to_owned()], verb: call.service.to_owned(), args: call.data, touch },
            Box::new(move |result| {
                let _ = tx.send(result);
            }),
        );
        match rx.recv_timeout(ACT_WITHIN) {
            Ok(Ok(())) => Ok(()),
            Ok(Err(why)) => Err(Failure { code: "failed", words: why }),
            Err(_) => Err(Failure { code: "timeout", words: "Home Assistant did not answer".into() }),
        }
    }

    /// A line of the unlock journal (`<data dir>/onhome/journal.jsonl`, and the helper's log): when, which lock, how it ended and who asked.
    /// The file keeps its last 256 KiB.
    fn journal(&self, result: &str, id: &str, why: &str, from_shell: bool) {
        let name = {
            let state = self.inner.state.lock();
            state.known.get(id).map(|k| k.0.clone())
        };
        let line = json!({"at": now_ms(), "what": "unlock", "id": id, "name": name, "result": result, "why": why, "viaShell": from_shell});
        crate::log_info!("onhome: unlock {result}: {id} ({why})");
        let dir = self.inner.data_dir.join("onhome");
        let file = dir.join("journal.jsonl");
        let _ = std::fs::create_dir_all(&dir);
        let mut text = std::fs::read_to_string(&file).unwrap_or_default();
        text.push_str(&line.to_string());
        text.push('\n');
        if text.len() > JOURNAL_KEEPS {
            let from = text.len() - JOURNAL_KEEPS / 2;
            text = text[from..].split_once('\n').map_or_else(String::new, |(_, rest)| rest.to_owned());
        }
        let _ = std::fs::write(&file, text);
    }
}

/// How much of the journal is kept.
const JOURNAL_KEEPS: usize = 256 * 1024;

/// A new random token, as hex.
fn new_token() -> String {
    let mut bytes = [0u8; 32];
    if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
        let _ = std::io::Read::read_exact(&mut f, &mut bytes);
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// `<data dir>/onhome/shell.json` for the shell to read (`Effect::Read`), mode 0600 in a directory of 0700.
fn write_shell_file(data_dir: &std::path::Path, token: &str) -> io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    let dir = data_dir.join("onhome");
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&dir)?;
    let tmp = dir.join("shell.json.tmp");
    let mut file = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp)?;
    io::Write::write_all(&mut file, json!({"token": token}).to_string().as_bytes())?;
    std::fs::rename(tmp, dir.join("shell.json"))
}

/// Equal, without stopping at the first difference.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

/// A refusal with its code and its words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    pub code: &'static str,
    pub words: String,
}

impl Failure {
    fn unreachable() -> Self {
        Self { code: "unavailable", words: "Home Assistant is not connected".into() }
    }
}

impl From<Refused> for Failure {
    fn from(r: Refused) -> Self {
        Self { code: r.code(), words: r.words() }
    }
}

/// Applies one change to the owner's list.
fn apply_pick(picks: &Picks, mirror: &Mirror, body: &Value) -> Result<Picks, String> {
    let id_of = |key: &str| body.get(key).and_then(Value::as_str);
    if body.get("all").and_then(Value::as_bool) == Some(true) {
        return Ok(Picks::all());
    }
    // with nothing shared (Home Assistant away) there is no "all of it" to take a thing out of: the list would come out empty
    if picks.list.is_none() && mirror.is_empty() {
        return Err("Home Assistant is not connected, so there is nothing to choose from".into());
    }
    let mut list = picks.explicit(mirror);
    if let Some(id) = id_of("show") {
        if tile::domain_of(id).is_none() {
            return Err("that is not something Home can show".into());
        }
        if !list.iter().any(|p| p == id) {
            if list.len() >= MAX_PICKS {
                return Err(format!("Home shows at most {MAX_PICKS}"));
            }
            // after the last of its own kind when the list has one (it keeps its company), else at the end
            let group = |i: &str| tile::domain_of(i).and_then(Group::of_domain);
            let after = list.iter().rposition(|p| group(p) == group(id)).map_or(list.len(), |i| i + 1);
            list.insert(after, id.to_owned());
        }
    } else if let Some(id) = id_of("hide") {
        list.retain(|p| p != id);
    } else {
        return Err("say show, hide or all".into());
    }
    Ok(Picks { list: Some(list) })
}

/// The things Home shows while Home Assistant is not heard: the owner's list, else all that was shared, of those it remembers.
fn waiting_ids(picks: &Picks, known: &Known) -> Vec<String> {
    let group_of = |id: &str| tile::domain_of(id).and_then(Group::of_domain).unwrap_or(Group::Sensors);
    let ids: Vec<&String> = match &picks.list {
        Some(list) => list.iter().collect(),
        None => {
            let mut all: Vec<(Group, &String)> = known.keys().map(|id| (group_of(id), id)).collect();
            all.sort();
            all.into_iter().map(|(_, id)| id).collect()
        }
    };
    ids.into_iter().filter(|id| known.contains_key(*id)).take(MAX_PICKS).cloned().collect()
}

type Known = BTreeMap<String, (String, Option<String>)>;

/// The document: pure over what the listener holds, so a test reads it without a socket. The second answer is the names to remember.
fn view(on: bool, paired: bool, bridge: Option<&Bridge>, picks: &Picks, known: &Known, changed: &BTreeMap<String, f64>, problem: Option<&str>) -> (Value, Option<Known>) {
    let doc = |state: &str, words: &str, detail: &str, extra: Value| {
        let mut d = json!({"state": state, "words": words, "detail": detail, "at": now_ms(), "tiles": [], "shared": 0, "controllable": 0, "paused": false, "picked": null});
        if let (Some(m), Some(e)) = (d.as_object_mut(), extra.as_object()) {
            m.extend(e.iter().map(|(k, v)| (k.clone(), v.clone())));
        }
        d
    };
    if !on {
        return (doc("off", "Not switched on", ha_plugin::off_words(), json!({})), None);
    }
    if !paired {
        return (doc("unpaired", "Not paired", "Pair the TV with Home Assistant first (lumatv-helper ble-link)", json!({})), None);
    }
    let Some(bridge) = bridge else {
        let why = problem.unwrap_or("Starting");
        return (doc("problem", "Can't listen", why, json!({})), None);
    };
    bridge.with(|sh| {
        let mirror = &sh.mirror;
        let picked = picks.list.clone().map(|l| json!(l));
        // when the state of a thing last changed, with the tile it belongs to: null while none is known or the thing is a number
        let stamped = |mut t: Value| {
            let id = t["id"].as_str().map(str::to_owned);
            if let (Some(m), Some(id)) = (t.as_object_mut(), id) {
                m.insert("changed".into(), changed.get(&id).map_or(Value::Null, |c| json!(c)));
            }
            t
        };
        if sh.client.is_none() {
            // Home Assistant is not connected: the tiles that were there say so, in their own names (the owner's list, else all that was shared)
            let reach = Reach::Waiting("Not reachable");
            let tiles: Vec<Value> = waiting_ids(picks, known)
                .iter()
                .filter_map(|id| known.get(id).map(|(name, area)| stamped(tile::tile(id, Some(name), area.as_deref(), None, &[], &[], "", reach))))
                .collect();
            let d = doc("waiting", "Waiting for Home Assistant", "Home Assistant's LumaShow integration has not connected", json!({"tiles": tiles, "picked": picked}));
            return (d, None);
        }
        let unit = mirror.temp_unit();
        let ids = picks.shown(mirror);
        let mut remember = Known::new();
        let mut tiles: Vec<Value> = Vec::with_capacity(ids.len());
        for id in &ids {
            let item = mirror.get(id);
            let area = item.and_then(|i| i.area.as_deref()).and_then(|a| mirror.area_name(a)).map(str::to_owned);
            let name = item.map(|i| i.name.clone());
            if let (Some(n), true) = (&name, item.is_some()) {
                remember.insert(id.clone(), (n.clone(), area.clone()));
            }
            let ctl: &[String] = if mirror.paused() { &[] } else { item.map_or(&[], |i| &i.ctl) };
            let ctl_pin: &[String] = if mirror.paused() { &[] } else { item.map_or(&[], |i| &i.ctl_pin) };
            tiles.push(stamped(tile::tile(id, name.as_deref().or_else(|| known.get(id).map(|k| k.0.as_str())), area.as_deref(), item.map(|i| &i.ent), ctl, ctl_pin, unit, Reach::Live)));
        }
        let shared = mirror.len();
        let (state, words) = match (shared, tiles.len()) {
            (0, _) => ("empty", "Nothing shared yet".to_owned()),
            (_, 0) => ("empty", "Nothing on Home".to_owned()),
            (_, n) => ("connected", if n == 1 { "1 thing".to_owned() } else { format!("{n} things") }),
        };
        let detail = match state {
            "empty" if shared == 0 => "Share some in Home Assistant: Settings, Devices & services, LumaShow, LumaTV, Configure",
            "empty" => "Choose what Home shows in Settings, Home & look, Home Assistant, On Home",
            _ if mirror.paused() => "Control is paused in Home Assistant",
            _ => "",
        };
        let d = doc(state, &words, detail, json!({"tiles": tiles, "shared": shared, "controllable": mirror.controllable(), "paused": mirror.paused(), "picked": picked, "revision": mirror.rev()}));
        (d, Some(remember))
    })
}

/// The picker: the shared entities that match, by kind and name.
fn search(mirror: &Mirror, picks: &Picks, request: &Request) -> Value {
    let q = request.param("q").unwrap_or("").trim().to_lowercase();
    let words: Vec<&str> = q.split_whitespace().collect();
    let area = request.param("area").filter(|a| !a.is_empty());
    let group = request.param("group").and_then(Group::of_id);
    let offset: usize = request.param("offset").and_then(|v| v.parse().ok()).unwrap_or(0);
    let limit: usize = request.param("limit").and_then(|v| v.parse().ok()).unwrap_or(30).clamp(1, 64);
    let unit = mirror.temp_unit();
    let shown: std::collections::BTreeSet<String> = picks.shown(mirror).into_iter().collect();
    let listed = |picks: &Picks, id: &str| match &picks.list {
        Some(l) => l.iter().any(|p| p == id),
        None => shown.contains(id),
    };
    // (group, area name, name, id) of what matches the words and the filters of the other axis
    struct Hit<'a> {
        id: &'a str,
        group: Group,
        area_id: Option<&'a str>,
        area: &'a str,
        item: &'a mirror::Item,
    }
    let mut hits: Vec<Hit> = Vec::new();
    for (id, item) in mirror.items() {
        let Some(g) = tile::domain_of(id).and_then(Group::of_domain) else { continue };
        let area_name = item.area.as_deref().and_then(|a| mirror.area_name(a)).unwrap_or("");
        if item.minor && words.is_empty() {
            continue;
        }
        let hay = format!("{} {} {}", item.name.to_lowercase(), id, area_name.to_lowercase());
        if !words.iter().all(|w| hay.contains(w)) {
            continue;
        }
        hits.push(Hit { id, group: g, area_id: item.area.as_deref(), area: area_name, item });
    }
    let count_by = |f: &dyn Fn(&Hit) -> bool| hits.iter().filter(|h| f(h)).count();
    let groups: Vec<Value> = GROUPS
        .iter()
        .map(|g| json!({"id": g.id(), "title": g.title(), "count": count_by(&|h| h.group == *g && area.is_none_or(|a| h.area_id == Some(a)))}))
        .filter(|g| g["count"].as_u64().unwrap_or(0) > 0)
        .collect();
    let areas: Vec<Value> = mirror
        .areas()
        .into_iter()
        .map(|(id, name)| {
            let n = count_by(&|h| h.area_id == Some(id.as_str()) && group.is_none_or(|g| h.group == g));
            json!({"id": id, "name": name, "count": n})
        })
        .filter(|a| a["count"].as_u64().unwrap_or(0) > 0)
        .collect();
    let mut matched: Vec<&Hit> = hits.iter().filter(|h| group.is_none_or(|g| h.group == g) && area.is_none_or(|a| h.area_id == Some(a))).collect();
    matched.sort_by(|a, b| (a.group, a.area.to_lowercase(), a.item.name.to_lowercase(), a.id).cmp(&(b.group, b.area.to_lowercase(), b.item.name.to_lowercase(), b.id)));
    let total = matched.len();
    let rows: Vec<Value> = matched
        .into_iter()
        .skip(offset)
        .take(limit)
        .map(|h| {
            json!({"id": h.id, "name": h.item.name, "area": if h.area.is_empty() { Value::Null } else { json!(h.area) }, "group": h.group.id(),
                   "words": tile::glance(h.id, &h.item.ent, unit), "icon": tile::icon_of(h.id, &h.item.ent, unit),
                   "controllable": !h.item.ctl.is_empty(), "shown": listed(picks, h.id)})
        })
        .collect();
    json!({"state": "ready", "rows": rows, "more": total > offset + limit, "total": total, "groups": groups, "areas": areas, "limit": MAX_PICKS})
}

// -- the routes ------------------------------------------------------------------------------------------------------------------

fn ok(mut body: Value) -> Response {
    if let Some(map) = body.as_object_mut() {
        map.insert("ok".into(), Value::Bool(true));
        map.insert("api".into(), json!(API_VERSION));
        map.insert("now".into(), json!(now_ms()));
    }
    Response::json(200, &body)
}

pub fn handle(onhome: &OnHome, request: &Request, rest: &[&str]) -> Response {
    let get = request.method == "GET";
    let post = request.method == "POST";
    let body = || serde_json::from_slice::<Value>(&request.body).ok().filter(Value::is_object);
    // the arrangement is the person's own and cameras are cards too: it does not wait for Home Assistant
    if !rest.is_empty() && rest != ["arrange"] && !onhome.on() {
        return error_response(409, "off", "the Home Assistant plugin is switched off");
    }
    match rest {
        [] if get => ok(json!({"onhome": onhome.status()})),
        ["shared"] if get => ok(onhome.shared(request)),
        ["history"] if get => {
            let (Some(id), range) = (request.param("id"), request.param("range").unwrap_or("24h")) else {
                return error_response(400, "bad_request", "id is needed");
            };
            match onhome.history(id, range) {
                Ok(doc) => ok(json!({"history": doc})),
                Err(r) => error_response(409, r.code, &r.words),
            }
        }
        ["picks"] if post => match body() {
            None => error_response(400, "bad_request", "the body is not a JSON object"),
            Some(b) => match onhome.pick(&b) {
                Ok(status) => ok(json!({"onhome": status})),
                Err(why) => error_response(422, "invalid", &why),
            },
        },
        ["arrange"] if post => match body() {
            None => error_response(400, "bad_request", "the body is not a JSON object"),
            Some(b) => match onhome.arrange(&b) {
                Ok(doc) => ok(json!({"arrange": doc})),
                Err(why) => error_response(422, "invalid", &why),
            },
        },
        ["act"] if post => {
            let Some(b) = body() else { return error_response(400, "bad_request", "the body is not a JSON object") };
            let (Some(id), Some(verb)) = (b.get("id").and_then(Value::as_str), b.get("verb").and_then(Value::as_str)) else {
                return error_response(400, "bad_request", "id and verb are needed");
            };
            match onhome.act(id, verb, b.get("value").unwrap_or(&Value::Null)) {
                Ok(()) => ok(json!({"done": true})),
                Err(r) => error_response(409, r.code, &r.words),
            }
        }
        ["unlock"] if post => {
            // Only the TV's own shell, on the loopback, with the token it alone can read. A request from another machine never gets as far as the token.
            if !request.peer.is_loopback() {
                return error_response(403, "needs_shell", &Refused::NeedsShell.words());
            }
            let Some(b) = body() else { return error_response(400, "bad_request", "the body is not a JSON object") };
            let (Some(id), Some(token)) = (b.get("id").and_then(Value::as_str), b.get("token").and_then(Value::as_str)) else {
                return error_response(400, "bad_request", "id and token are needed");
            };
            match onhome.unlock(id, token) {
                Ok(()) => ok(json!({"done": true})),
                Err(r) if r.code == "needs_shell" => error_response(403, r.code, &r.words),
                Err(r) => error_response(409, r.code, &r.words),
            }
        }
        [] | ["shared" | "history"] => error_response(405, "method_not_allowed", "that method is not served here").with_header("Allow", "GET"),
        ["picks" | "act" | "unlock" | "arrange"] => error_response(405, "method_not_allowed", "that method is not served here").with_header("Allow", "POST"),
        _ => error_response(404, "not_found", "no such endpoint"),
    }
}

/// What a test acts through: its own key, the loopback, no announcement.
pub mod testing {
    use super::*;

    pub fn deps() -> Deps {
        keyed_deps(None)
    }

    /// `GET /v1/onhome/shared?<query>` as the router would answer it.
    pub fn shared_of(onhome: &OnHome, query: &str) -> Value {
        let query = query.split('&').filter_map(|p| p.split_once('=')).map(|(k, v)| (k.to_owned(), v.to_owned())).collect();
        let request = Request { method: "GET".into(), path: "/v1/onhome/shared".into(), query, headers: vec![], body: vec![], peer: std::net::Ipv4Addr::LOCALHOST.into() };
        onhome.shared(&request)
    }

    /// `GET /v1/onhome/history?id=&range=` as the router would answer it: `(status, document)`.
    pub fn history_route(onhome: &OnHome, id: &str, range: &str) -> (u16, Value) {
        let query = vec![("id".to_owned(), id.to_owned()), ("range".to_owned(), range.to_owned())];
        let request = Request { method: "GET".into(), path: "/v1/onhome/history".into(), query, headers: vec![], body: vec![], peer: std::net::Ipv4Addr::LOCALHOST.into() };
        let response = handle(onhome, &request, &["history"]);
        (response.status, serde_json::from_slice(&response.body).unwrap_or(Value::Null))
    }

    /// A route as the router would hand it: `(status, document)`.
    pub fn route(onhome: &OnHome, method: &str, rest: &str, body: Value, peer: &str) -> (u16, Value) {
        let request = Request { method: method.into(), path: format!("/v1/onhome/{rest}"), query: vec![], headers: vec![], body: body.to_string().into_bytes(), peer: peer.parse().expect("an address") };
        let response = handle(onhome, &request, &[rest]);
        (response.status, serde_json::from_slice(&response.body).unwrap_or(Value::Null))
    }

    pub fn keyed_deps(key: Option<[u8; 32]>) -> Deps {
        Deps {
            key: Arc::new(move || key),
            bind: Some(Ipv4Addr::LOCALHOST),
            announce: false,
            device: device_info("LumaTV", "LG TV", "test"),
            history: history::Source { links: Vec::new(), policy: ha_link::endpoint::AddressPolicy::TESTING, tls: None },
            weather: Arc::default(),
            calendar: Arc::default(),
        }
    }
}
