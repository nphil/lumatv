//! The TV's channel list and its tuner, for Settings' Auto tuning, Channel tuning and Channel Manager pages (`/v1/channels/...`).
//!
//! LG's scan replaces the whole list and takes its edits with it (`startAutoScan` has no merge or keep option), and a scan runs for
//! minutes. So the helper, not the page, runs it: it keeps going when Settings is left, a copy of the list's edits (hidden channels,
//! favourite groups) is written to disk before it starts, and when it ends the edits are put back by channel. A quick scan does not
//! rebuild anything: it tunes the RF channels the list already has, one by one, and saves each that locks (`saveAtscManualTuning` adds
//! that RF channel's services and leaves the rest), so the list is never emptied. One RF channel can also be tuned alone for a live
//! signal reading, and saved or removed.
//!
//! Which call to use, what it returns and which are destructive: `round2/design/tuner-api.md`. The parameters that file marks as inferred
//! (`?`) were not called on the TV; the first live run is read-only up to the confirm sheet.
//!
//! A scan or a tune holds a pipeline of the TV's broadcast service, which holds the tuner: it is closed on every way out, a tune session
//! nobody has asked about for [`TUNE_IDLE_MS`] is closed too, and a pipeline a dead run left is closed at the next start (its id is
//! on record in `channels-pipeline`). The tuner plugin's stream and these never run together.

use crate::ai::luna::{Held, LunaTv};
use crate::http::{Request, Response, error_response};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

pub const ROUTES: &[(&str, &str, &str)] = &[
    ("GET", "/v1/channels", "the TV's channel list with its favourite groups, the signal source and the copy kept before the last scan"),
    ("GET", "/v1/channels/status", "what a scan or a single-channel tune is doing now, with the live signal of a tune"),
    ("POST", "/v1/channels/scan", "start a scan: {kind: \"quick\"|\"full\"}"),
    ("POST", "/v1/channels/scan/stop", "stop the scan, keeping what it found"),
    ("POST", "/v1/channels/tune", "tune one RF channel to read its signal: {rf}"),
    ("POST", "/v1/channels/tune/save", "add the RF channel being tuned to the list"),
    ("POST", "/v1/channels/tune/delete", "remove the RF channel being tuned from the list"),
    ("POST", "/v1/channels/tune/stop", "let go of the tuner"),
    ("POST", "/v1/channels/edit", "change the list: {action: hide|show|favorite|unfavorite|move|favorite-move|delete, ...}"),
    ("POST", "/v1/channels/restore", "put back the hidden channels and favourites kept before the last scan"),
    ("POST", "/v1/channels/mode", "switch the signal source: {mode: \"antenna\"|\"cable\"}"),
];

const BROADCAST: &str = "luna://com.webos.service.utp.broadcast";
/// The pipeline's signal reading is LG's legacy broadcast service's, the one measured on the set (`helper/tuner/src/webos.rs`); `utp`
/// drives the same pipelines.
const LEGACY: &str = "luna://com.webos.service.legacybroadcast.broadcast";
const SCAN: &str = "luna://com.webos.service.utp.channel/scan";
const CHANNEL: &str = "luna://com.webos.service.utp.channel";
const IEPG: &str = "luna://com.webos.service.iepg";

/// How often a running scan is asked how far it is.
const POLL_MS: u64 = 1000;
/// How long the TV gets to say it started scanning.
const START_WAIT_MS: u64 = 15_000;
/// A scan that runs longer than this is stopped (an ATSC scan takes a few minutes).
const SCAN_MAX_MS: u64 = 30 * 60_000;
/// How long an RF channel gets to lock, and how often it is asked. Every channel that locks did within 0.35 s on the set; one that does
/// not reads strength 0 throughout (`helper/tuner/src/webos.rs`).
const LOCK_WAIT_MS: u64 = 3000;
const LOCK_POLL_MS: u64 = 100;
/// How long a locked RF channel gets to give its channel table before it is saved anyway, and how often it is asked.
const SETTLE_MS: u64 = 8000;
const SETTLE_POLL_MS: u64 = 500;
/// A tune nobody has asked about for this long is let go of: the page asks every second while it is open.
const TUNE_IDLE_MS: u64 = 10_000;
/// RF channels of a US antenna and of cable.
const ANTENNA_RF: std::ops::RangeInclusive<u16> = 2..=36;
const CABLE_RF: std::ops::RangeInclusive<u16> = 1..=135;
/// Consecutive RF channels the TV may refuse before a quick scan gives up.
const MAX_REFUSALS: usize = 3;
/// The copy of the list's edits is capped: more channels than any tuner holds are not kept.
const MAX_ENTRIES: usize = 5000;

/// A call's connection kept up; dropping it ends the connection.
trait Hold: Send {
    /// The process that holds the connection, for the record a dead run leaves.
    fn pid(&self) -> Option<u32>;
}

impl Hold for Held {
    fn pid(&self) -> Option<u32> {
        Some(Held::pid(self))
    }
}

trait Platform: Send + Sync {
    fn call(&self, uri: &str, payload: &Value) -> Result<Value, String>;
    /// A call whose connection stays up until the returned [`Hold`] is dropped.
    fn open_held(&self, uri: &str, payload: &Value) -> Result<(Value, Box<dyn Hold>), String>;
    /// Ends the connection a dead run left, by its pid.
    fn end_left(&self, pid: u32);
}

impl Platform for LunaTv {
    fn call(&self, uri: &str, payload: &Value) -> Result<Value, String> {
        LunaTv::call(self, uri, payload).map_err(|e| e.to_string())
    }
    fn open_held(&self, uri: &str, payload: &Value) -> Result<(Value, Box<dyn Hold>), String> {
        LunaTv::call_held(self, uri, payload).map(|(v, h)| (v, Box::new(h) as Box<dyn Hold>)).map_err(|e| e.to_string())
    }
    fn end_left(&self, pid: u32) {
        crate::ai::luna::end_held(pid);
    }
}

/// What the TV says when its tuner is taken, in words for the person at the page.
fn plain(error: String) -> String {
    if error.contains("No resource") {
        "Close the app that is using the tuner, then try again.".to_owned()
    } else {
        error
    }
}

trait Clock: Send + Sync {
    fn now(&self) -> u64;
    fn sleep(&self, ms: u64);
}

struct Real(Instant);

impl Clock for Real {
    fn now(&self) -> u64 {
        self.0.elapsed().as_millis() as u64
    }

    fn sleep(&self, ms: u64) {
        thread::sleep(Duration::from_millis(ms));
    }
}

/// One channel of the TV's list, as the pages need it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Entry {
    id: String,
    number: String,
    name: String,
    rf: Option<u16>,
    hidden: bool,
    #[serde(default)]
    favorites: Vec<String>,
}

impl Entry {
    /// What names the channel across a scan: the source, RF channel, major and minor number of LG's id (`1_32_2_4_0_0_0`). The rest of
    /// the id is not kept: a scan may write it differently.
    fn key(&self) -> String {
        key_of(&self.id)
    }
}

fn key_of(id: &str) -> String {
    id.splitn(5, '_').take(4).collect::<Vec<_>>().join("_")
}

fn rf_of(id: &str) -> Option<u16> {
    id.split('_').nth(1)?.parse().ok()
}

/// A favourite group, with the ids of its channels in the order the TV keeps them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Group {
    id: String,
    name: String,
    #[serde(default)]
    channels: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Listing {
    entries: Vec<Entry>,
    groups: Vec<Group>,
}

#[derive(Serialize, Deserialize)]
struct Backup {
    at: u64,
    list: Listing,
}

/// A channel the TV found on the RF channel: major number, minor number, name.
type Found = (u64, u64, String);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Phase {
    #[default]
    Idle,
    Running,
    Done,
    Failed,
}

#[derive(Clone, Debug, Default)]
struct Scan {
    phase: Phase,
    kind: &'static str,
    progress: u8,
    rf: Option<u16>,
    found: usize,
    stopping: bool,
    error: Option<String>,
    result: Option<Value>,
}

struct Tune {
    pipeline: String,
    rf: u16,
    source: &'static str,
    last_ask: u64,
    in_list: bool,
}

#[derive(Default)]
struct State {
    scan: Scan,
    tune: Option<Tune>,
}

struct Inner {
    bus: Box<dyn Platform>,
    clock: Box<dyn Clock>,
    dir: PathBuf,
    /// Why the tuner cannot be had now, when it cannot (the plugin's stream has it).
    busy: Box<dyn Fn() -> Option<String> + Send + Sync>,
    /// Whether a tune starts the thread that lets go of it when nobody asks (a test calls [`Inner::reap`] itself).
    spawn: bool,
    state: Mutex<State>,
    /// Calls that change the list or the tune go one at a time.
    one_at_a_time: Mutex<()>,
    /// The connection that opened each live pipeline, by id: the TV closes a pipeline when its opener goes.
    holds: Mutex<HashMap<String, Box<dyn Hold>>>,
}

pub struct Channels(Arc<Inner>);

impl Channels {
    pub fn new(data: PathBuf, luna: &str, busy: impl Fn() -> Option<String> + Send + Sync + 'static) -> Self {
        Self(Arc::new(Inner {
            bus: Box::new(LunaTv::new(luna)),
            clock: Box::new(Real(Instant::now())),
            dir: data,
            busy: Box::new(busy),
            spawn: true,
            state: Mutex::new(State::default()),
            one_at_a_time: Mutex::new(()),
            holds: Mutex::new(HashMap::new()),
        }))
    }

    pub fn handle(&self, request: &Request, rest: &[&str], can_admin: bool) -> Response {
        let inner = &self.0;
        let body: Value = if request.method == "POST" && !request.body.is_empty() {
            match serde_json::from_slice(&request.body) {
                Ok(v) => v,
                Err(_) => return error_response(400, "bad_request", "the body is not JSON"),
            }
        } else {
            json!({})
        };
        let answer = match (request.method.as_str(), rest) {
            ("GET", []) => return reply(inner.list_document()),
            ("GET", ["status"]) => return Response::json(200, &inner.status()),
            ("POST", _) if !can_admin => return error_response(403, "owner_only", "Only the TV's owner can change channels"),
            ("POST", ["scan"]) => Inner::start_scan(inner, body["kind"].as_str().unwrap_or("")),
            ("POST", ["scan", "stop"]) => Ok(inner.stop_scan()),
            ("POST", ["tune"]) => Inner::tune(inner, &body),
            ("POST", ["tune", "save"]) => inner.tune_save(),
            ("POST", ["tune", "delete"]) => inner.tune_delete(),
            ("POST", ["tune", "stop"]) => Ok(inner.tune_stop()),
            ("POST", ["edit"]) => inner.edit(&body),
            ("POST", ["restore"]) => inner.restore_backup(),
            ("POST", ["mode"]) => inner.set_mode(body["mode"].as_str().unwrap_or("")),
            ("GET" | "POST", _) => return error_response(404, "not_found", "no such channels route"),
            _ => return error_response(405, "method_not_allowed", "that method is not served here").with_header("Allow", "GET, POST"),
        };
        reply(answer)
    }
}

fn reply(answer: Result<Value, String>) -> Response {
    match answer {
        Ok(v) => Response::json(200, &v),
        Err(e) => error_response(409, "refused", &e),
    }
}

/// Whether `text` is an id LG could have made: digits, letters, underscores and hyphens.
fn id_ok(text: &str) -> bool {
    !text.is_empty() && text.len() <= 64 && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn ids_of(body: &Value) -> Result<Vec<String>, String> {
    let ids: Vec<String> = body["ids"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
    if ids.is_empty() || ids.len() > 200 || !ids.iter().all(|i| id_ok(i)) {
        return Err("name the channels".into());
    }
    Ok(ids)
}

impl Inner {
    fn call(&self, uri: &str, payload: Value) -> Result<Value, String> {
        self.bus.call(uri, &payload).map_err(plain)
    }

    // ----------------------------------------------------------------------------------------------------------- the list

    fn list_request(group: &str, fields: &[&str]) -> Value {
        json!({"dataType": 0, "sort": 0, "channelMode": ["Tuner"], "channelGroup": [group], "requestField": fields})
    }

    /// The favourite groups the TV has (`All` is not one). The reply's array is found by what its items are, as its name was not seen.
    fn groups(&self) -> Result<Vec<Group>, String> {
        let reply = self.call(&format!("{IEPG}/getChannelGroupList"), json!({}))?;
        let items = reply
            .as_object()
            .into_iter()
            .flat_map(|o| o.values())
            .filter_map(Value::as_array)
            .find(|a| a.iter().any(|g| g["channelGroupName"].is_string()));
        Ok(items
            .into_iter()
            .flatten()
            .filter(|g| g["isFavoriteGroup"].as_bool() != Some(false) && g["channelGroupName"].as_str().is_some_and(|n| n != "All"))
            .filter_map(|g| {
                let name = g["channelGroupName"].as_str()?;
                let id = g["channelGroupId"].as_i64().map(|i| i.to_string()).or_else(|| g["channelGroupId"].as_str().map(str::to_owned))?;
                Some(Group { id, name: name.to_owned(), channels: Vec::new() })
            })
            .collect())
    }

    /// Every channel with whether it is hidden and which favourite groups hold it, in the list's order.
    fn read_list(&self) -> Result<Listing, String> {
        let reply = self.call(
            &format!("{IEPG}/getChannelList"),
            Self::list_request("All", &["channelId", "channelNumber", "channelName", "skipped", "Invisible"]),
        )?;
        let mut entries: Vec<Entry> = reply["channelList"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| {
                let id = c["channelId"].as_str().filter(|i| id_ok(i))?.to_owned();
                Some(Entry {
                    rf: rf_of(&id),
                    number: c["channelNumber"].as_str().map(str::to_owned).or_else(|| c["channelNumber"].as_i64().map(|n| n.to_string())).unwrap_or_default(),
                    name: c["channelName"].as_str().unwrap_or("").trim().to_owned(),
                    hidden: c["skipped"].as_bool() == Some(true) || c["Invisible"].as_bool() == Some(true),
                    favorites: Vec::new(),
                    id,
                })
            })
            .take(MAX_ENTRIES)
            .collect();
        let mut groups = self.groups()?;
        for group in &mut groups {
            let reply = self.call(&format!("{IEPG}/getChannelList"), Self::list_request(&group.name, &["channelId"]))?;
            for id in reply["channelList"].as_array().into_iter().flatten().filter_map(|c| c["channelId"].as_str()) {
                if let Some(e) = entries.iter_mut().find(|e| e.id == id) {
                    e.favorites.push(group.name.clone());
                    group.channels.push(id.to_owned());
                }
            }
        }
        Ok(Listing { entries, groups })
    }

    fn count(&self) -> usize {
        self.call(&format!("{IEPG}/getChannelList"), Self::list_request("All", &["channelId"]))
            .map(|r| r["channelList"].as_array().map_or(0, Vec::len))
            .unwrap_or(0)
    }

    /// `antenna`, or `cable` when the TV's channel mode says so (the reply's shape was not seen: any of its words naming the cable counts).
    fn mode(&self) -> Result<&'static str, String> {
        let reply = self.call(&format!("{CHANNEL}/getChannelMode"), json!({}))?;
        let cable = reply.as_object().into_iter().flat_map(|o| o.iter()).any(|(k, v)| match v {
            Value::String(s) => s.to_ascii_lowercase().contains("cable"),
            Value::Number(n) => k.to_ascii_lowercase().contains("modeid") && n.as_i64() == Some(1),
            _ => false,
        });
        Ok(if cable { "cable" } else { "antenna" })
    }

    fn list_document(&self) -> Result<Value, String> {
        let list = self.read_list()?;
        Ok(json!({"mode": self.mode().ok(), "groups": list.groups, "channels": list.entries, "backup": self.backup_info()}))
    }

    fn set_mode(&self, mode: &str) -> Result<Value, String> {
        let id = match mode {
            "antenna" => 0,
            "cable" => 1,
            _ => return Err("the source is antenna or cable".into()),
        };
        let _one = self.one_at_a_time.lock();
        if self.state.lock().scan.phase == Phase::Running {
            return Err("a scan is running".into());
        }
        self.tune_stop_locked();
        self.call(&format!("{CHANNEL}/setChannelMode"), json!({"channelModeId": id}))?;
        Ok(json!({"mode": mode}))
    }

    // ----------------------------------------------------------------------------------------------------------- the copy

    fn backup_file(&self) -> PathBuf {
        self.dir.join("channels-backup.json")
    }

    fn pipeline_file(&self) -> PathBuf {
        self.dir.join("channels-pipeline")
    }

    fn read_backup(&self) -> Option<Backup> {
        serde_json::from_slice(&std::fs::read(self.backup_file()).ok()?).ok()
    }

    fn backup_info(&self) -> Option<Value> {
        self.read_backup().map(|b| json!({"at": b.at, "count": b.list.entries.len()}))
    }

    fn write_backup(&self, list: &Listing) -> Result<(), String> {
        let backup = Backup { at: unix_ms(), list: list.clone() };
        let bytes = serde_json::to_vec(&backup).map_err(|e| e.to_string())?;
        lumatv_feeds::cache::atomic_write(&self.backup_file(), &bytes).map_err(|e| format!("the list's edits could not be kept: {e}"))
    }

    /// Puts the hidden channels and favourite groups of `from` onto the channels of `now` that are the same channel, each group in its
    /// saved order. Returns (hidden, favourites put back, channels with an edit that are not in the list any more).
    fn reapply(&self, from: &Listing, now: &Listing) -> Result<(usize, usize, usize), String> {
        let find = |key: &str| now.entries.iter().find(|n| n.key() == key);
        let edited = |e: &Entry| e.hidden || !e.favorites.is_empty();
        let missing = from.entries.iter().filter(|e| edited(e) && find(&e.key()).is_none()).count();
        let hide: Vec<String> = from.entries.iter().filter(|e| e.hidden).filter_map(|e| find(&e.key())).filter(|n| !n.hidden).map(|n| n.id.clone()).collect();
        if !hide.is_empty() {
            self.call(&format!("{IEPG}/setChannelSkip"), json!({"channelId": hide}))?;
        }
        let mut favourites = 0;
        for group in &from.groups {
            for id in &group.channels {
                if let Some(n) = find(&key_of(id)).filter(|n| !n.favorites.contains(&group.name)) {
                    self.call(&format!("{IEPG}/setChannelFavoriteGroup"), json!({"channelId": [n.id], "favoriteGroup": [group.name]}))?;
                    favourites += 1;
                }
            }
        }
        Ok((hide.len(), favourites, missing))
    }

    fn restore_backup(&self) -> Result<Value, String> {
        let _one = self.one_at_a_time.lock();
        if self.state.lock().scan.phase == Phase::Running {
            return Err("a scan is running".into());
        }
        let backup = self.read_backup().ok_or("no copy of the list was kept")?;
        let (hidden, favorites, missing) = self.reapply(&backup.list, &self.read_list()?)?;
        Ok(json!({"hidden": hidden, "favorites": favorites, "missing": missing}))
    }

    // ----------------------------------------------------------------------------------------------------------- pipelines

    /// Opens the windowless scan pipeline and keeps the connection that opened it up until [`Inner::close_pipeline`]: the TV closes a
    /// pipeline when its opener goes. The id and the connection's pid go on record, after ending what a run that died left.
    fn open_pipeline(&self) -> Result<String, String> {
        if let Ok(left) = std::fs::read_to_string(self.pipeline_file()) {
            let mut parts = left.split_whitespace();
            let id = parts.next().unwrap_or_default();
            if let Some(pid) = parts.next().and_then(|p| p.parse().ok()) {
                self.bus.end_left(pid);
            }
            self.close_pipeline(id);
        }
        let (reply, hold) = self
            .bus
            .open_held(&format!("{BROADCAST}/open"), &json!({"options": {"appId": "com.webos.app.channelsetting", "windowId": "", "purpose": "SCAN"}}))
            .map_err(plain)?;
        let id = reply["broadcastId"].as_str().filter(|i| id_ok(i)).ok_or("the TV gave no tuner to scan with")?.to_owned();
        let record = match hold.pid() {
            Some(pid) => format!("{id} {pid}"),
            None => id.clone(),
        };
        let _ = lumatv_feeds::cache::atomic_write(&self.pipeline_file(), record.as_bytes());
        self.holds.lock().insert(id.clone(), hold);
        Ok(id)
    }

    /// Stops and closes the pipeline, then lets go of the connection that opened it.
    fn close_pipeline(&self, id: &str) {
        let both = json!({"broadcastId": id});
        let _ = self.call(&format!("{BROADCAST}/stop"), both.clone());
        let _ = self.call(&format!("{BROADCAST}/close"), both);
        self.holds.lock().remove(id);
        if std::fs::read_to_string(self.pipeline_file()).is_ok_and(|on| on.split_whitespace().next() == Some(id)) {
            let _ = std::fs::remove_file(self.pipeline_file());
        }
    }

    fn source(mode: &str) -> &'static str {
        if mode == "cable" { "INPUTSOURCE_CABLE_DIGITAL" } else { "INPUTSOURCE_TERRESTRIAL_DIGITAL" }
    }

    /// Tunes RF channel `rf` on pipeline `id`: the answer says whether the list has the RF channel already.
    fn tune_rf(&self, id: &str, source: &str, rf: u16) -> Result<bool, String> {
        let reply = self.call(&format!("{SCAN}/setAtscManualTuning"), json!({"broadcastId": id, "tune": {"sourceType": source, "physicalNumber": rf}}))?;
        Ok(reply["existChmap"].as_bool() == Some(true))
    }

    /// (locked, strength 0..100, quality 0..100 when the TV gives one).
    fn signal(&self, id: &str) -> Result<(bool, u8, Option<u8>), String> {
        let reply = self.call(&format!("{LEGACY}/getSignalStatus"), json!({"broadcastId": id}))?;
        let s = &reply["signal"];
        let strength = s["strength"].as_u64().unwrap_or(0).min(100) as u8;
        let locked = s["locked"].as_bool().unwrap_or(strength > 0);
        Ok((locked, strength, s["quality"].as_u64().map(|q| q.min(100) as u8)))
    }

    /// The TV's tuning state of the RF channel and the first channel it found on it.
    fn tuning(&self, id: &str) -> Option<(String, Option<Found>)> {
        let reply = self.call(&format!("{SCAN}/getAtscTuningStatus"), json!({"broadcastId": id})).ok()?;
        let info = &reply["tuneFullInfo"];
        let state = info["tuneState"].as_str()?.to_owned();
        let tune = &info["tune"];
        let found = match (tune["majorNumber"].as_u64(), tune["minorNumber"].as_u64()) {
            (Some(major), Some(minor)) if major > 0 => Some((major, minor, tune["channelName"].as_str().unwrap_or("").trim().to_owned())),
            _ => None,
        };
        Some((state, found))
    }

    /// Waits for the RF channel to lock; true when it did.
    fn wait_lock(&self, id: &str) -> bool {
        let end = self.clock.now() + LOCK_WAIT_MS;
        loop {
            if self.signal(id).is_ok_and(|(locked, ..)| locked) {
                return true;
            }
            if self.clock.now() >= end {
                return false;
            }
            self.clock.sleep(LOCK_POLL_MS);
        }
    }

    /// Waits for the TV to finish reading the locked RF channel's channels. A TV that does not say gets [`SETTLE_MS`] and is then taken
    /// as done, so that a state call that gives nothing does not stop every save.
    fn wait_tuned(&self, id: &str) -> bool {
        let end = self.clock.now() + SETTLE_MS;
        loop {
            match self.tuning(id) {
                Some((state, _)) if state == "TUNE_COMPLETED" => return true,
                Some((state, _)) if state == "TUNE_UNLOCK" => return false,
                _ => {}
            }
            if self.clock.now() >= end {
                return self.tuning(id).is_none();
            }
            self.clock.sleep(SETTLE_POLL_MS);
        }
    }

    // ----------------------------------------------------------------------------------------------------------- a scan

    fn start_scan(this: &Arc<Self>, kind: &str) -> Result<Value, String> {
        let kind: &'static str = match kind {
            "quick" => "quick",
            "full" => "full",
            _ => return Err("a scan is quick or full".into()),
        };
        this.begin(kind)?;
        let inner = this.clone();
        let spawned = thread::Builder::new().name("channel-scan".into()).spawn(move || inner.run(kind));
        if spawned.is_err() {
            this.state.lock().scan = Scan::default();
            return Err("the scan could not start".into());
        }
        Ok(this.status())
    }

    /// Marks the scan as running, unless the tuner is not free. A tune the page left open is let go of first.
    fn begin(&self, kind: &'static str) -> Result<(), String> {
        let _one = self.one_at_a_time.lock();
        if let Some(why) = (self.busy)() {
            return Err(why);
        }
        if self.state.lock().scan.phase == Phase::Running {
            return Err("a scan is already running".into());
        }
        if self.call(&format!("{SCAN}/getAutoScanStatus"), json!({}))?["autoScanning"].as_bool() == Some(true) {
            return Err("the TV is scanning already".into());
        }
        self.tune_stop_locked();
        self.state.lock().scan = Scan { phase: Phase::Running, kind, ..Scan::default() };
        Ok(())
    }

    fn running(&self, f: impl FnOnce(&mut Scan)) {
        f(&mut self.state.lock().scan);
    }

    fn stop_requested(&self) -> bool {
        self.state.lock().scan.stopping
    }

    fn run(&self, kind: &'static str) {
        let outcome = if kind == "full" { self.run_full() } else { self.run_quick() };
        self.running(|s| match outcome {
            Ok(result) => {
                s.phase = Phase::Done;
                s.progress = 100;
                s.result = Some(result);
            }
            Err(why) => {
                s.phase = Phase::Failed;
                s.error = Some(why);
            }
        });
    }

    fn run_full(&self) -> Result<Value, String> {
        let before = self.read_list()?;
        self.write_backup(&before)?;
        let id = self.open_pipeline()?;
        let scanned = self.scan_all(&id);
        self.close_pipeline(&id);
        let stopped = scanned?;
        // The list is the TV's new one from here: its edits go back whether the scan ran to its end or was stopped.
        let after = self.read_list()?;
        let (hidden, favorites, missing) = self.reapply(&before, &after)?;
        let (new, gone) = Self::difference(&before.entries, &after.entries);
        Ok(json!({"kind": "full", "stopped": stopped, "before": before.entries.len(), "found": after.entries.len(), "new": new, "gone": gone, "hidden": hidden, "favorites": favorites, "missing": missing}))
    }

    /// How many channels `after` has that `before` did not, and how many `before` had that are gone.
    fn difference(before: &[Entry], after: &[Entry]) -> (usize, usize) {
        let has = |list: &[Entry], e: &Entry| list.iter().any(|x| x.key() == e.key());
        (after.iter().filter(|a| !has(before, a)).count(), before.iter().filter(|b| !has(after, b)).count())
    }

    /// Runs the TV's own scan to its end; true when it was stopped.
    fn scan_all(&self, id: &str) -> Result<bool, String> {
        self.call(&format!("{SCAN}/startAutoScan"), json!({"broadcastId": id}))?;
        let start = self.clock.now();
        let mut running_seen = false;
        let mut counted = start;
        let mut quiet = 0;
        loop {
            if self.stop_requested() {
                let _ = self.call(&format!("{SCAN}/stopAutoScan"), json!({"broadcastId": id}));
                return Ok(true);
            }
            self.clock.sleep(POLL_MS);
            let now = self.clock.now();
            let progress = self.call(&format!("{SCAN}/getAutoScanProgress"), json!({"broadcastId": id})).ok().and_then(|r| r["progress"].as_u64()).map(|p| p.min(100) as u8);
            if let Some(p) = progress {
                self.running(|s| s.progress = s.progress.max(p.min(99)));
            }
            match self.call(&format!("{SCAN}/getAutoScanStatus"), json!({})) {
                Ok(r) if r["autoScanning"].as_bool() == Some(true) => {
                    running_seen = true;
                    quiet = 0;
                }
                Ok(_) if running_seen || progress.is_some_and(|p| p > 0) => return Ok(false),
                Ok(_) if now - start > START_WAIT_MS => return Err("the TV did not start scanning".into()),
                Ok(_) => {}
                // the TV may be busy answering; a scan that cannot be asked about for long is not followed
                Err(e) => {
                    quiet += 1;
                    if quiet >= MAX_REFUSALS * 2 {
                        let _ = self.call(&format!("{SCAN}/stopAutoScan"), json!({"broadcastId": id}));
                        return Err(format!("the TV stopped answering: {e}"));
                    }
                }
            }
            if now - counted >= 5000 {
                counted = now;
                let found = self.count();
                self.running(|s| s.found = found);
            }
            if now - start > SCAN_MAX_MS {
                let _ = self.call(&format!("{SCAN}/stopAutoScan"), json!({"broadcastId": id}));
                return Err("the scan took too long and was stopped".into());
            }
        }
    }

    fn run_quick(&self) -> Result<Value, String> {
        let mode = self.mode()?;
        let before = self.read_list()?.entries;
        let mut rfs: Vec<u16> = before.iter().filter_map(|e| e.rf).collect();
        rfs.sort_unstable();
        rfs.dedup();
        if rfs.is_empty() {
            if mode == "cable" {
                return Err("The list is empty. A full scan finds cable channels.".into());
            }
            rfs = ANTENNA_RF.collect();
        }
        let range = if mode == "cable" { CABLE_RF } else { ANTENNA_RF };
        rfs.retain(|rf| range.contains(rf));
        let id = self.open_pipeline()?;
        let checked = self.sweep(&id, Self::source(mode), &rfs);
        self.close_pipeline(&id);
        let (saved, silent, stopped) = checked?;
        let after = self.read_list()?.entries;
        let (new, _) = Self::difference(&before, &after);
        Ok(json!({"kind": "quick", "stopped": stopped, "checked": rfs.len(), "saved": saved, "silent": silent, "before": before.len(), "found": after.len(), "new": new}))
    }

    /// Tunes each RF channel and saves those that lock. Returns (saved, those with no signal, stopped).
    fn sweep(&self, id: &str, source: &str, rfs: &[u16]) -> Result<(usize, Vec<u16>, bool), String> {
        let (mut saved, mut silent, mut refused) = (0, Vec::new(), 0);
        for (i, &rf) in rfs.iter().enumerate() {
            if self.stop_requested() {
                return Ok((saved, silent, true));
            }
            self.running(|s| (s.rf, s.progress) = (Some(rf), (i * 100 / rfs.len()).min(99) as u8));
            match self.tune_rf(id, source, rf) {
                Err(e) => {
                    refused += 1;
                    if refused >= MAX_REFUSALS {
                        return Err(format!("the TV refused to tune: {e}"));
                    }
                    continue;
                }
                Ok(_) => refused = 0,
            }
            if self.wait_lock(id) && self.wait_tuned(id) {
                self.call(&format!("{SCAN}/saveAtscManualTuning"), json!({"broadcastId": id, "tune": {"sourceType": source, "physicalNumber": rf}}))?;
                saved += 1;
                let found = self.count();
                self.running(|s| s.found = found);
            } else {
                silent.push(rf);
            }
        }
        Ok((saved, silent, false))
    }

    fn stop_scan(&self) -> Value {
        self.running(|s| s.stopping = s.phase == Phase::Running);
        self.status()
    }

    // ----------------------------------------------------------------------------------------------------------- one RF channel

    fn tune(this: &Arc<Self>, body: &Value) -> Result<Value, String> {
        let rf = body["rf"].as_u64().and_then(|r| u16::try_from(r).ok()).ok_or("name the RF channel")?;
        let _one = this.one_at_a_time.lock();
        if let Some(why) = (this.busy)() {
            return Err(why);
        }
        if this.state.lock().scan.phase == Phase::Running {
            return Err("a scan is running".into());
        }
        let mode = this.mode()?;
        if !(if mode == "cable" { CABLE_RF } else { ANTENNA_RF }).contains(&rf) {
            return Err(format!("RF channel {rf} is not one this TV's {mode} has"));
        }
        let source = Self::source(mode);
        let held = this.state.lock().tune.take();
        let (pipeline, fresh) = match held {
            Some(t) => (t.pipeline, false),
            None => (this.open_pipeline()?, true),
        };
        let in_list = match this.tune_rf(&pipeline, source, rf) {
            Ok(in_list) => in_list,
            Err(e) => {
                this.close_pipeline(&pipeline);
                return Err(e);
            }
        };
        this.state.lock().tune = Some(Tune { pipeline, rf, source, last_ask: this.clock.now(), in_list });
        if fresh && this.spawn {
            let inner = this.clone();
            // 2 s granularity: the tune is let go of up to that much after its idle time
            let _ = thread::Builder::new().name("channel-tune".into()).spawn(move || {
                while inner.state.lock().tune.is_some() {
                    inner.clock.sleep(2000);
                    inner.reap();
                }
            });
        }
        Ok(this.status())
    }

    /// Lets go of a tune nobody has asked about.
    fn reap(&self) {
        let _one = self.one_at_a_time.lock();
        let idle = self.state.lock().tune.as_ref().is_some_and(|t| self.clock.now().saturating_sub(t.last_ask) >= TUNE_IDLE_MS);
        if idle {
            self.tune_stop_locked();
        }
    }

    fn tune_stop(&self) -> Value {
        let _one = self.one_at_a_time.lock();
        self.tune_stop_locked();
        self.status()
    }

    fn tune_stop_locked(&self) {
        let tune = self.state.lock().tune.take();
        if let Some(t) = tune {
            self.close_pipeline(&t.pipeline);
        }
    }

    /// The RF channel's tune as its save and delete need it: the pipeline and what it is tuned to.
    fn tuned(&self) -> Result<(String, u16, &'static str), String> {
        self.state.lock().tune.as_ref().map(|t| (t.pipeline.clone(), t.rf, t.source)).ok_or_else(|| "no RF channel is tuned".to_owned())
    }

    fn tune_save(&self) -> Result<Value, String> {
        let _one = self.one_at_a_time.lock();
        let (id, rf, source) = self.tuned()?;
        if !self.signal(&id).is_ok_and(|(locked, ..)| locked) {
            return Err("nothing comes in on this RF channel".into());
        }
        self.call(&format!("{SCAN}/saveAtscManualTuning"), json!({"broadcastId": id, "tune": {"sourceType": source, "physicalNumber": rf}}))?;
        if let Some(t) = self.state.lock().tune.as_mut() {
            t.in_list = true;
        }
        Ok(self.status())
    }

    fn tune_delete(&self) -> Result<Value, String> {
        let _one = self.one_at_a_time.lock();
        let (id, rf, source) = self.tuned()?;
        self.call(&format!("{SCAN}/deleteAtscManualTuning"), json!({"broadcastId": id, "tune": {"sourceType": source, "physicalNumber": rf}}))?;
        if let Some(t) = self.state.lock().tune.as_mut() {
            t.in_list = false;
        }
        Ok(self.status())
    }

    // ----------------------------------------------------------------------------------------------------------- the manager

    fn edit(&self, body: &Value) -> Result<Value, String> {
        let _one = self.one_at_a_time.lock();
        if self.state.lock().scan.phase == Phase::Running {
            return Err("a scan is running".into());
        }
        let action = body["action"].as_str().unwrap_or("");
        let group = || -> Result<String, String> {
            body["group"].as_str().filter(|g| !g.is_empty() && g.len() <= 16 && g.bytes().all(|b| b.is_ascii_alphanumeric() || b == b' ')).map(str::to_owned).ok_or_else(|| "name the group".to_owned())
        };
        match action {
            "hide" => self.call(&format!("{IEPG}/setChannelSkip"), json!({"channelId": ids_of(body)?}))?,
            "show" => self.call(&format!("{IEPG}/releaseChannelSkip"), json!({"channelId": ids_of(body)?}))?,
            "favorite" => self.call(&format!("{IEPG}/setChannelFavoriteGroup"), json!({"channelId": ids_of(body)?, "favoriteGroup": [group()?]}))?,
            "unfavorite" => self.call(&format!("{IEPG}/releaseChannelFavoriteGroup"), json!({"channelId": ids_of(body)?, "favoriteGroup": [group()?]}))?,
            "delete" => self.call(&format!("{IEPG}/deleteChannel"), json!({"channelId": ids_of(body)?}))?,
            "move" => {
                let (id, to) = Self::pair(body)?;
                let entries = self.read_list()?.entries;
                let at = |id: &str| entries.iter().position(|e| e.id == id);
                let (from, target) = (at(&id).ok_or("that channel is not in the list")?, at(&to).ok_or("that channel is not in the list")?);
                let number = &entries[target].number;
                if number.is_empty() {
                    return Err("the TV gave no number for that place".into());
                }
                self.call(
                    &format!("{IEPG}/moveChannel"),
                    json!({"channelId": id, "destinationChannelNumber": number, "direction": if from > target { "UP" } else { "DOWN" }}),
                )?
            }
            "favorite-move" => {
                let (id, to) = Self::pair(body)?;
                let name = group()?;
                let group = self.read_list()?.groups.into_iter().find(|g| g.name == name).ok_or("the TV has no such group")?;
                let at = |id: &str| group.channels.iter().position(|c| c == id);
                let (Some(from), Some(target)) = (at(&id), at(&to)) else { return Err("that channel is not in the group".into()) };
                self.call(
                    &format!("{IEPG}/moveChannelFavoritePriority"),
                    json!({"favoriteGroupId": group.id, "channelId": [id], "destinationChannelId": to, "direction": if from > target { "up" } else { "down" }}),
                )?
            }
            _ => return Err("not a change the list takes".into()),
        };
        self.list_document()
    }

    fn pair(body: &Value) -> Result<(String, String), String> {
        match (body["id"].as_str(), body["to"].as_str()) {
            (Some(id), Some(to)) if id_ok(id) && id_ok(to) && id != to => Ok((id.to_owned(), to.to_owned())),
            _ => Err("name the channel and the place".into()),
        }
    }

    // ----------------------------------------------------------------------------------------------------------- what the page reads

    fn status(&self) -> Value {
        let s = self.state.lock().scan.clone();
        let phase = match s.phase {
            Phase::Idle => "idle",
            Phase::Running => "running",
            Phase::Done => "done",
            Phase::Failed => "failed",
        };
        let tune = self.tune_status();
        json!({
            "scan": {"phase": phase, "kind": s.kind, "progress": s.progress, "rf": s.rf, "found": s.found, "stopping": s.stopping, "error": s.error, "result": s.result},
            "tune": tune,
            "backup": self.backup_info(),
            "busy": (self.busy)(),
        })
    }

    /// The tuned RF channel with a live reading; asking is what keeps the tune.
    fn tune_status(&self) -> Value {
        let now = self.clock.now();
        let Some((pipeline, rf, in_list)) = ({
            let mut state = self.state.lock();
            state.tune.as_mut().map(|t| {
                t.last_ask = now;
                (t.pipeline.clone(), t.rf, t.in_list)
            })
        }) else {
            return Value::Null;
        };
        let (locked, strength, quality) = self.signal(&pipeline).unwrap_or((false, 0, None));
        let tuning = if locked { self.tuning(&pipeline) } else { None };
        let (state, found) = match tuning {
            Some((state, found)) => (Some(state), found),
            None => (None, None),
        };
        json!({
            "rf": rf,
            "locked": locked,
            "strength": strength,
            "quality": quality,
            "state": state,
            "found": found.map(|(major, minor, name)| json!({"major": major, "minor": minor, "name": name})),
            "in_list": in_list,
        })
    }
}

/// Why the tuner is not free to scan with: a player's stream from the Live TV Tuner plugin has it.
pub fn tuner_busy(hub: &crate::hub::Hub) -> Option<String> {
    let streaming = hub.get(crate::tuner::USE_TOPIC).is_some_and(|t| t["streaming"].as_bool() == Some(true));
    streaming.then(|| "A player is streaming from the tuner. Try again when it stops.".to_owned())
}

fn unix_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::sync::atomic::{AtomicU64, Ordering};

    /// Time that only moves when a call sleeps.
    struct Fake(AtomicU64);
    impl Clock for Arc<Fake> {
        fn now(&self) -> u64 {
            self.0.load(Ordering::SeqCst)
        }
        fn sleep(&self, ms: u64) {
            self.0.fetch_add(ms, Ordering::SeqCst);
        }
    }

    /// What the TV holds: its list, the RF channels that lock, what a scan finds, the calls made in order.
    #[derive(Default)]
    struct Tv {
        list: Vec<(String, String, bool)>,
        groups: BTreeMap<String, Vec<String>>,
        locks: Vec<u16>,
        found_by_scan: Vec<(String, String)>,
        tuned: Option<u16>,
        scanning_polls: u32,
        scan_started: bool,
        calls: Vec<(String, Value)>,
        open: Vec<String>,
        opened: usize,
        mode_cable: bool,
        refuse_tune: bool,
    }

    struct Bus(Arc<Mutex<Tv>>);

    /// The connection that opened a pipeline: the TV closes the pipeline when it is dropped.
    struct Opener(Arc<Mutex<Tv>>, String);
    impl Hold for Opener {
        fn pid(&self) -> Option<u32> {
            Some(4242)
        }
    }
    impl Drop for Opener {
        fn drop(&mut self) {
            let mut tv = self.0.lock();
            tv.calls.push(("release".into(), json!({"broadcastId": self.1})));
            let id = self.1.clone();
            tv.open.retain(|o| *o != id);
        }
    }

    impl Platform for Bus {
        fn open_held(&self, _uri: &str, payload: &Value) -> Result<(Value, Box<dyn Hold>), String> {
            let mut tv = self.0.lock();
            tv.calls.push(("open".into(), payload.clone()));
            tv.opened += 1;
            let id = format!("0000004c-{}", tv.opened);
            tv.open.push(id.clone());
            Ok((json!({"returnValue": true, "broadcastId": id}), Box::new(Opener(self.0.clone(), id))))
        }

        fn end_left(&self, pid: u32) {
            self.0.lock().calls.push(("end_left".into(), json!({"pid": pid})));
        }

        fn call(&self, uri: &str, payload: &Value) -> Result<Value, String> {
            let mut tv = self.0.lock();
            let method = uri.rsplit('/').next().unwrap_or("").to_owned();
            tv.calls.push((method.clone(), payload.clone()));
            // a pipeline whose opener is gone is gone: every call on it is refused
            if let Some(id) = payload["broadcastId"].as_str()
                && !tv.open.iter().any(|o| o == id)
            {
                return Err(format!("failed: No resource: {id}"));
            }
            Ok(match method.as_str() {
                "getChannelList" => {
                    let group = payload["channelGroup"][0].as_str().unwrap_or("All");
                    // a group answers in its own order, the list in the list's
                    let in_order: Vec<&(String, String, bool)> = match tv.groups.get(group) {
                        Some(ids) => ids.iter().filter_map(|i| tv.list.iter().find(|e| e.0 == *i)).collect(),
                        None => tv.list.iter().collect(),
                    };
                    let items: Vec<Value> = in_order
                        .into_iter()
                        .map(|(id, name, hidden)| json!({"channelId": id, "channelNumber": id.split('_').skip(2).take(2).collect::<Vec<_>>().join("-"), "channelName": name, "skipped": hidden}))
                        .collect();
                    json!({"returnValue": true, "channelList": items})
                }
                "getChannelGroupList" => {
                    let mut items = vec![json!({"channelGroupName": "All", "channelGroupId": 0, "isFavoriteGroup": false})];
                    items.extend(tv.groups.keys().enumerate().map(|(i, g)| json!({"channelGroupName": g, "channelGroupId": 200 + i, "isFavoriteGroup": true})));
                    json!({"returnValue": true, "channelGroupList": items})
                }
                "getChannelMode" => json!({"returnValue": true, "channelMode": if tv.mode_cable { "Cable" } else { "Terrestrial" }}),
                "stop" => json!({"returnValue": true}),
                "close" => {
                    let id = payload["broadcastId"].as_str().unwrap_or("").to_owned();
                    tv.open.retain(|o| *o != id);
                    json!({"returnValue": true})
                }
                "getAutoScanStatus" => {
                    if tv.scan_started {
                        tv.scanning_polls += 1;
                    }
                    json!({"returnValue": true, "autoScanning": tv.scan_started && tv.scanning_polls <= 3})
                }
                "getAutoScanProgress" => json!({"returnValue": true, "progress": (tv.scanning_polls * 30).min(100)}),
                "startAutoScan" => {
                    tv.scan_started = true;
                    // the TV's scan replaces the list, edits included
                    let found = tv.found_by_scan.clone();
                    tv.list = found.into_iter().map(|(id, name)| (id, name, false)).collect();
                    tv.groups.values_mut().for_each(Vec::clear);
                    json!({"returnValue": true})
                }
                "stopAutoScan" => {
                    tv.scan_started = false;
                    json!({"returnValue": true})
                }
                "setAtscManualTuning" => {
                    if tv.refuse_tune {
                        return Err("refused".into());
                    }
                    let rf = payload["tune"]["physicalNumber"].as_u64().unwrap() as u16;
                    tv.tuned = Some(rf);
                    let known = tv.list.iter().any(|(id, ..)| rf_of(id) == Some(rf));
                    json!({"returnValue": true, "existChmap": known})
                }
                "getSignalStatus" => {
                    let on = tv.tuned.is_some_and(|rf| tv.locks.contains(&rf));
                    json!({"returnValue": true, "signal": {"locked": on, "strength": if on { 77 } else { 0 }}})
                }
                "getAtscTuningStatus" => {
                    let rf = tv.tuned.unwrap_or(0);
                    json!({"returnValue": true, "tuneFullInfo": {"tuneState": "TUNE_COMPLETED", "tune": {"physicalNumber": rf, "majorNumber": 7, "minorNumber": 1, "channelName": "SEVEN"}}})
                }
                "saveAtscManualTuning" => {
                    let rf = payload["tune"]["physicalNumber"].as_u64().unwrap() as u16;
                    if !tv.list.iter().any(|(id, ..)| rf_of(id) == Some(rf)) {
                        tv.list.push((format!("1_{rf}_{rf}_1_0_0_0"), format!("NEW{rf}"), false));
                    }
                    json!({"returnValue": true})
                }
                "deleteAtscManualTuning" => {
                    let rf = payload["tune"]["physicalNumber"].as_u64().unwrap() as u16;
                    tv.list.retain(|(id, ..)| rf_of(id) != Some(rf));
                    json!({"returnValue": true})
                }
                "setChannelSkip" | "releaseChannelSkip" => {
                    let hide = method == "setChannelSkip";
                    for id in payload["channelId"].as_array().unwrap() {
                        for e in tv.list.iter_mut().filter(|e| Some(e.0.as_str()) == id.as_str()) {
                            e.2 = hide;
                        }
                    }
                    json!({"returnValue": true})
                }
                "setChannelFavoriteGroup" => {
                    let group = payload["favoriteGroup"][0].as_str().unwrap().to_owned();
                    for id in payload["channelId"].as_array().unwrap() {
                        tv.groups.entry(group.clone()).or_default().push(id.as_str().unwrap().to_owned());
                    }
                    json!({"returnValue": true})
                }
                _ => json!({"returnValue": true}),
            })
        }
    }

    struct Rig {
        inner: Arc<Inner>,
        tv: Arc<Mutex<Tv>>,
        clock: Arc<Fake>,
        _dir: tempfile::TempDir,
    }

    fn rig(tv: Tv, busy: Option<&'static str>) -> Rig {
        let dir = tempfile::tempdir().unwrap();
        let tv = Arc::new(Mutex::new(tv));
        let clock = Arc::new(Fake(AtomicU64::new(0)));
        let inner = Arc::new(Inner {
            bus: Box::new(Bus(tv.clone())),
            clock: Box::new(clock.clone()),
            dir: dir.path().to_owned(),
            busy: Box::new(move || busy.map(str::to_owned)),
            spawn: false,
            state: Mutex::new(State::default()),
            one_at_a_time: Mutex::new(()),
            holds: Mutex::new(HashMap::new()),
        });
        Rig { inner, tv, clock, _dir: dir }
    }

    fn lineup() -> Tv {
        Tv {
            list: vec![("1_7_7_1_0_0_0".into(), "SEVEN".into(), false), ("1_7_7_2_0_0_0".into(), "SEVEN2".into(), true), ("1_29_2_1_0_0_0".into(), "TWO".into(), false)],
            groups: BTreeMap::from([("A".to_owned(), vec!["1_29_2_1_0_0_0".to_owned(), "1_7_7_1_0_0_0".to_owned()])]),
            locks: vec![7, 29],
            ..Tv::default()
        }
    }

    fn calls(rig: &Rig, method: &str) -> Vec<Value> {
        rig.tv.lock().calls.iter().filter(|(m, _)| m == method).map(|(_, p)| p.clone()).collect()
    }

    #[test]
    fn a_full_scan_keeps_a_copy_first_and_puts_the_edits_back_on_the_same_channels() {
        let mut tv = lineup();
        // the rescan finds the channels again, one of them under a different id tail, and one is gone, one is new
        tv.found_by_scan = vec![
            ("1_7_7_1_0_0_5".into(), "SEVEN".into()),
            ("1_7_7_2_0_0_5".into(), "SEVEN2".into()),
            ("1_29_2_1_0_0_5".into(), "TWO".into()),
            ("1_33_9_1_0_0_5".into(), "NINE".into()),
        ];
        let r = rig(tv, None);
        r.inner.begin("full").unwrap();
        r.inner.run("full");
        let status = r.inner.status();
        assert_eq!(status["scan"]["phase"], "done");
        let result = &status["scan"]["result"];
        assert_eq!((result["before"].as_u64(), result["found"].as_u64(), result["new"].as_u64(), result["gone"].as_u64()), (Some(3), Some(4), Some(1), Some(0)));
        assert_eq!((result["hidden"].as_u64(), result["favorites"].as_u64(), result["missing"].as_u64()), (Some(1), Some(2), Some(0)));
        let tv = r.tv.lock();
        assert!(tv.list.iter().any(|(id, _, hidden)| id == "1_7_7_2_0_0_5" && *hidden), "the hidden channel is hidden again under its new id");
        assert_eq!(tv.groups["A"], ["1_29_2_1_0_0_5", "1_7_7_1_0_0_5"], "favourites in their saved order");
        assert!(tv.open.is_empty(), "the pipeline is closed");
        // the copy was written before the scan began, and the scan did not start before it
        let order: Vec<&str> = tv.calls.iter().map(|(m, _)| m.as_str()).collect();
        assert!(order.iter().position(|m| *m == "startAutoScan").unwrap() > order.iter().position(|m| *m == "open").unwrap());
        drop(tv);
        assert_eq!(r.inner.read_backup().unwrap().list.entries.len(), 3);
        assert!(!r.inner.pipeline_file().exists(), "the pipeline's record is gone with it");
    }

    #[test]
    fn a_stopped_scan_stops_the_tv_closes_the_pipeline_and_still_restores() {
        let mut tv = lineup();
        tv.found_by_scan = vec![("1_7_7_1_0_0_5".into(), "SEVEN".into())];
        let r = rig(tv, None);
        r.inner.begin("full").unwrap();
        r.inner.stop_scan();
        r.inner.run("full");
        assert_eq!(calls(&r, "stopAutoScan").len(), 1);
        let status = r.inner.status();
        assert_eq!(status["scan"]["result"]["stopped"], true);
        assert!(r.tv.lock().open.is_empty());
        assert_eq!(status["scan"]["result"]["missing"], 2, "a hidden and a favourite channel the stopped scan did not find");
    }

    #[test]
    fn a_scan_that_cannot_start_leaves_nothing_open() {
        let r = rig(lineup(), None);
        r.tv.lock().scan_started = false;
        // the TV answers the start but never says it is scanning and gives no progress
        struct Quiet(Arc<Mutex<Tv>>);
        impl Platform for Quiet {
            fn open_held(&self, uri: &str, payload: &Value) -> Result<(Value, Box<dyn Hold>), String> {
                Bus(self.0.clone()).open_held(uri, payload)
            }
            fn end_left(&self, pid: u32) {
                Bus(self.0.clone()).end_left(pid);
            }
            fn call(&self, uri: &str, payload: &Value) -> Result<Value, String> {
                match uri.rsplit('/').next().unwrap() {
                    "getAutoScanProgress" => Ok(json!({"returnValue": true, "progress": 0})),
                    "getAutoScanStatus" => Ok(json!({"returnValue": true, "autoScanning": false})),
                    _ => Bus(self.0.clone()).call(uri, payload),
                }
            }
        }
        let inner = Arc::new(Inner {
            bus: Box::new(Quiet(r.tv.clone())),
            clock: Box::new(r.clock.clone()),
            dir: r.inner.dir.clone(),
            busy: Box::new(|| None),
            spawn: false,
            state: Mutex::new(State::default()),
            one_at_a_time: Mutex::new(()),
            holds: Mutex::new(HashMap::new()),
        });
        inner.begin("full").unwrap();
        inner.run("full");
        assert_eq!(inner.status()["scan"]["phase"], "failed");
        assert_eq!(inner.status()["scan"]["error"], "the TV did not start scanning");
        assert!(r.tv.lock().open.is_empty());
    }

    #[test]
    fn the_tuner_in_use_or_a_scan_under_way_refuses_a_second_scan() {
        let r = rig(lineup(), Some("A player is streaming from the tuner"));
        assert_eq!(r.inner.begin("quick"), Err("A player is streaming from the tuner".into()));
        let r = rig(lineup(), None);
        r.inner.begin("quick").unwrap();
        assert_eq!(r.inner.begin("full"), Err("a scan is already running".into()));
        assert!(calls(&r, "startAutoScan").is_empty(), "nothing was sent to the TV");
    }

    #[test]
    fn a_quick_scan_tunes_the_known_rf_channels_saves_the_ones_that_lock_and_never_rebuilds_the_list() {
        let mut tv = lineup();
        tv.locks = vec![7];
        let r = rig(tv, None);
        r.inner.begin("quick").unwrap();
        r.inner.run("quick");
        let status = r.inner.status();
        let result = &status["scan"]["result"];
        assert_eq!(status["scan"]["phase"], "done");
        assert_eq!((result["checked"].as_u64(), result["saved"].as_u64()), (Some(2), Some(1)));
        assert_eq!(result["silent"], json!([29]));
        assert!(calls(&r, "startAutoScan").is_empty() && calls(&r, "deleteAtscManualTuning").is_empty());
        let tuned: Vec<u64> = calls(&r, "setAtscManualTuning").iter().map(|p| p["tune"]["physicalNumber"].as_u64().unwrap()).collect();
        assert_eq!(tuned, [7, 29]);
        assert_eq!(r.tv.lock().list.len(), 3, "the channels on RF 29 stay when it is silent today");
        assert!(r.tv.lock().open.is_empty());
    }

    #[test]
    fn a_quick_scan_of_an_empty_antenna_list_sweeps_every_rf_channel_and_a_refusing_tv_ends_it() {
        let r = rig(Tv { locks: vec![14], ..Tv::default() }, None);
        r.inner.begin("quick").unwrap();
        r.inner.run("quick");
        assert_eq!(calls(&r, "setAtscManualTuning").len(), 35);
        assert_eq!(r.inner.status()["scan"]["result"]["saved"], 1);
        let r = rig(Tv { refuse_tune: true, ..Tv::default() }, None);
        r.inner.begin("quick").unwrap();
        r.inner.run("quick");
        assert_eq!(calls(&r, "setAtscManualTuning").len(), MAX_REFUSALS);
        assert_eq!(r.inner.status()["scan"]["phase"], "failed");
        assert!(r.tv.lock().open.is_empty(), "a refusal still closes the pipeline");
        let r = rig(Tv { mode_cable: true, ..Tv::default() }, None);
        r.inner.begin("quick").unwrap();
        r.inner.run("quick");
        assert_eq!(r.inner.status()["scan"]["phase"], "failed", "cable has nothing known to re-check");
        assert!(calls(&r, "setAtscManualTuning").is_empty());
    }

    #[test]
    fn a_tune_reads_the_signal_saves_only_when_locked_and_lets_go_when_nobody_asks() {
        let r = rig(lineup(), None);
        Inner::tune(&r.inner, &json!({"rf": 14})).unwrap();
        let status = r.inner.status();
        assert_eq!((status["tune"]["rf"].as_u64(), status["tune"]["locked"].as_bool()), (Some(14), Some(false)));
        assert_eq!(r.inner.tune_save().unwrap_err(), "nothing comes in on this RF channel");
        assert!(calls(&r, "saveAtscManualTuning").is_empty());
        Inner::tune(&r.inner, &json!({"rf": 29})).unwrap();
        let tune = &r.inner.status()["tune"];
        assert_eq!((tune["locked"].as_bool(), tune["strength"].as_u64(), tune["in_list"].as_bool()), (Some(true), Some(77), Some(true)));
        assert_eq!(tune["found"]["name"], "SEVEN");
        assert_eq!(r.tv.lock().open.len(), 1, "the retune used the pipeline it had");
        assert!(Inner::tune(&r.inner, &json!({"rf": 99})).is_err(), "not an antenna channel");
        r.clock.sleep(TUNE_IDLE_MS - 1);
        r.inner.reap();
        assert!(r.inner.status()["tune"].is_object(), "asked about a moment ago");
        r.clock.sleep(TUNE_IDLE_MS);
        r.inner.reap();
        assert!(r.inner.status()["tune"].is_null() && r.tv.lock().open.is_empty());
    }

    #[test]
    fn deleting_an_rf_channel_removes_only_that_one() {
        let r = rig(lineup(), None);
        Inner::tune(&r.inner, &json!({"rf": 7})).unwrap();
        r.inner.tune_delete().unwrap();
        let ids: Vec<String> = r.tv.lock().list.iter().map(|e| e.0.clone()).collect();
        assert_eq!(ids, ["1_29_2_1_0_0_0"]);
        assert_eq!(r.inner.status()["tune"]["in_list"], false);
        assert!(r.inner.tune_delete().is_ok() && r.inner.tune_stop()["tune"].is_null());
        assert!(r.inner.tune_delete().is_err(), "nothing tuned");
    }

    #[test]
    fn a_scan_closes_the_pipeline_a_dead_run_left() {
        let r = rig(lineup(), None);
        r.tv.lock().open.push("old-1".into());
        std::fs::write(r.inner.pipeline_file(), "old-1 777").unwrap();
        let id = r.inner.open_pipeline().unwrap();
        assert_eq!(r.tv.lock().open, std::slice::from_ref(&id));
        assert_eq!(calls(&r, "end_left"), [json!({"pid": 777})], "the dead run's connection is ended, not just its pipeline closed");
        assert_eq!(std::fs::read_to_string(r.inner.pipeline_file()).unwrap(), format!("{id} 4242"));
    }

    /// The method names of the calls on the pipeline, in the order the TV saw them.
    fn lifecycle(r: &Rig) -> Vec<String> {
        const WANTED: [&str; 8] = ["open", "startAutoScan", "setAtscManualTuning", "saveAtscManualTuning", "stopAutoScan", "stop", "close", "release"];
        r.tv.lock().calls.iter().map(|(m, _)| m.clone()).filter(|m| WANTED.contains(&m.as_str())).collect()
    }

    #[test]
    fn every_call_on_a_pipeline_comes_between_its_open_and_its_release() {
        // the fake TV refuses a call on a pipeline whose opener is gone, as the real one does ("No resource")
        let full = rig(lineup(), None);
        full.tv.lock().found_by_scan = vec![("1_7_7_1_0_0_0".into(), "SEVEN".into())];
        full.inner.begin("full").unwrap();
        full.inner.run("full");
        assert_eq!(full.inner.status()["scan"]["phase"], "done");
        assert_eq!(lifecycle(&full), ["open", "startAutoScan", "stop", "close", "release"]);

        let quick = rig(lineup(), None);
        quick.inner.begin("quick").unwrap();
        quick.inner.run("quick");
        assert_eq!(quick.inner.status()["scan"]["phase"], "done");
        let order = lifecycle(&quick);
        assert_eq!((order.first().map(String::as_str), order.iter().filter(|m| *m == "open").count()), (Some("open"), 1));
        assert_eq!(order[order.len() - 3..], ["stop", "close", "release"]);
        assert!(order.iter().any(|m| m == "setAtscManualTuning"));

        let tune = rig(lineup(), None);
        Inner::tune(&tune.inner, &json!({"rf": 7})).unwrap();
        assert_eq!(lifecycle(&tune), ["open", "setAtscManualTuning"], "the tune keeps its pipeline, and its connection, open");
        tune.inner.tune_stop();
        assert_eq!(lifecycle(&tune), ["open", "setAtscManualTuning", "stop", "close", "release"]);
    }

    #[test]
    fn a_taken_tuner_is_said_in_plain_words_and_nothing_is_left() {
        struct Taken(Bus);
        impl Platform for Taken {
            fn call(&self, uri: &str, payload: &Value) -> Result<Value, String> {
                self.0.call(uri, payload)
            }
            fn open_held(&self, _: &str, _: &Value) -> Result<(Value, Box<dyn Hold>), String> {
                Err("failed: No resource: 0000000f-5f80-0d07-b516-4e011b8cb7d7".into())
            }
            fn end_left(&self, _: u32) {}
        }
        let r = rig(lineup(), None);
        let inner = Arc::new(Inner {
            bus: Box::new(Taken(Bus(r.tv.clone()))),
            clock: Box::new(r.clock.clone()),
            dir: r.inner.dir.clone(),
            busy: Box::new(|| None),
            spawn: false,
            state: Mutex::new(State::default()),
            one_at_a_time: Mutex::new(()),
            holds: Mutex::new(HashMap::new()),
        });
        inner.begin("quick").unwrap();
        inner.run("quick");
        let scan = inner.status()["scan"].clone();
        assert_eq!(scan["phase"], "failed");
        assert_eq!(scan["error"], "Close the app that is using the tuner, then try again.");
        assert!(Inner::tune(&inner, &json!({"rf": 7})).is_err_and(|e| e.starts_with("Close the app")));
        assert!(inner.holds.lock().is_empty());
    }

    #[test]
    fn edits_name_channels_by_id_and_refuse_what_the_tv_would_not_understand() {
        let r = rig(lineup(), None);
        r.inner.edit(&json!({"action": "hide", "ids": ["1_29_2_1_0_0_0"]})).unwrap();
        assert!(r.tv.lock().list[2].2);
        r.inner.edit(&json!({"action": "show", "ids": ["1_29_2_1_0_0_0"]})).unwrap();
        assert!(!r.tv.lock().list[2].2);
        for bad in [json!({"action": "hide"}), json!({"action": "hide", "ids": ["x y"]}), json!({"action": "favorite", "ids": ["1_7_7_1_0_0_0"], "group": "a;b"}), json!({"action": "nope"})] {
            assert!(r.inner.edit(&bad).is_err(), "{bad}");
        }
        let doc = r.inner.edit(&json!({"action": "move", "id": "1_29_2_1_0_0_0", "to": "1_7_7_1_0_0_0"})).unwrap();
        assert_eq!(doc["channels"].as_array().unwrap().len(), 3, "the edit answers with the list as it is");
        let moved = calls(&r, "moveChannel");
        assert_eq!((moved[0]["destinationChannelNumber"].as_str(), moved[0]["direction"].as_str()), (Some("7-1"), Some("UP")));
        r.inner.edit(&json!({"action": "favorite-move", "group": "A", "id": "1_7_7_1_0_0_0", "to": "1_29_2_1_0_0_0"})).unwrap();
        let fav = calls(&r, "moveChannelFavoritePriority");
        assert_eq!((fav[0]["favoriteGroupId"].as_str(), fav[0]["direction"].as_str()), (Some("200"), Some("up")));
    }

    #[test]
    fn a_scan_refuses_while_the_tv_says_it_is_scanning_and_changing_the_source_waits_for_it() {
        let r = rig(lineup(), None);
        r.tv.lock().scan_started = true;
        assert_eq!(r.inner.begin("full"), Err("the TV is scanning already".into()));
        r.inner.begin("quick").unwrap_err();
        let r = rig(lineup(), None);
        r.inner.begin("quick").unwrap();
        assert_eq!(r.inner.set_mode("cable"), Err("a scan is running".into()));
        let r = rig(lineup(), None);
        assert_eq!(r.inner.set_mode("cable").unwrap()["mode"], "cable");
        assert_eq!(calls(&r, "setChannelMode"), [json!({"channelModeId": 1})]);
        assert!(r.inner.set_mode("satellite").is_err());
    }
}
