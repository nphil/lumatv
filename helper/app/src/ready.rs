//! Ready to watch: a notice on the TV when a title someone asked for in Marquee has finished downloading, as a plugin of the helper's own
//! that asks first (`plugins/local.rs`'s `OptIn`).
//!
//! **Where it comes from.** The LumaTV server on the home network (`lumatv-server`, `GET /api/ready`) watches Plex and Seerr and holds
//! what is ready, with its poster, until the TV takes it. While the plugin is on and the screen is lit, one thread asks the server
//! what is new (a long poll, 20 s); with the screen off it does nothing but wait for the screen to light, and then asks at once.
//! Nothing is asked of the server while the plugin is off.
//!
//! **What it does with it.** Each title goes through the Do Not Disturb gate ([`crate::dnd::admit_ready`]): one that is held is kept
//! in the notification drawer with what opens it in Marquee. A title that passes is put in the `ready` topic, with its poster and
//! backdrop saved under `ready/art` (the TV draws them from the files), and the server is told it was taken. The cards on the TV draw
//! the topic (`rustui/ui/src/system/ready.rs`); the plugin never decides how it looks.
//!
//! The topic `ready`: `{chip, items: [{id, rev, seq, kind, title, year, tmdb, ratingKey, runtime, score, cert, genres, by, season?,
//! seasonTo?, epFrom?, epTo?, episodes?, at, pubAt, poster?, backdrop?, test?}]}`, oldest first, at most [`MAX_ITEMS`] and none older
//! than [`KEEP_MS`]. `chip` is the page's "over full-screen video" switch.

use crate::ctx::Ctx;
use crate::fetcher::{CurlFetch, Exchange};
use crate::hub::Hub;
use crate::plugins::local::{Handler, Local, OptIn, Spec};
use crate::plugins::session::{MAX_FACT_LINE, Shared};
use crate::timeutil::now_ms;
use fetch::FetchLimits;
use parking_lot::Mutex;
use plugin_api::wire::ToPlugin;
use serde_json::{Map, Value as Json, json};
use settings_schema::{Value as Setting, Values};
use std::net::{IpAddr, SocketAddrV4};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

/// The plugin's id, which is also its settings owner.
pub const ID: &str = "ready";
/// The hub topic the cards draw.
pub const TOPIC: &str = "ready";
pub const OPT_IN: OptIn = OptIn {
    spec: Spec { id: ID, name: "Ready to watch", version: "1", permissions: &["settings"] },
    consent: "Shows a notice on this TV when a movie or show someone asked for in Marquee has finished downloading. While this is on and the \
              screen is lit, the TV asks the LumaTV server on your home network, at the address on its page, what is ready, and saves the \
              poster of each title it announces on the TV.",
};

const SERVER: &str = "server";
const CHIP: &str = "chip";
const TEST: &str = "test";
const DEFAULT_SERVER: &str = "http://192.168.1.69:8795";
/// How long the server may hold a question that has no answer yet.
const WAIT_S: u64 = 20;
/// A question's whole time: the wait and the answer.
const ASK_TOTAL: Duration = Duration::from_secs(30);
/// What the plugin keeps in the topic: a title that was ready longer ago is in the drawer or gone.
const KEEP_MS: u64 = 10 * 60_000;
const MAX_ITEMS: usize = 6;
/// The largest poster or backdrop taken (the server's are about 30 kB).
const MAX_ART: usize = 1 << 20;
/// How often the plugin's thread looks at how things stand when nothing happened.
const LOOK: Duration = Duration::from_secs(30);
/// The first and the longest pause before asking again after a failure.
const FIRST_PAUSE: u64 = 5;
const LAST_PAUSE: u64 = 60;
/// What Marquee is started with to open a title (`docs/marquee/agent-guide.md`).
const MARQUEE: &str = "com.beb.plxnative";

/// How the server is reached: one call, whatever the method; the status and the body come back, or why not.
trait Net: Send + Sync {
    fn call(&self, method: &str, url: &str, body: Option<&[u8]>, total: Duration, max: usize) -> Result<(u16, Vec<u8>), String>;
}

struct Curl(CurlFetch);

impl Net for Curl {
    fn call(&self, method: &str, url: &str, body: Option<&[u8]>, total: Duration, max: usize) -> Result<(u16, Vec<u8>), String> {
        let x = Exchange { method, url, headers: &[("Content-Type", "application/json")], body };
        self.0.exchange(&x, FetchLimits { total, max_bytes: max }).map_err(|e| e.to_string())
    }
}

/// The server's address as the plugin uses it: plain http to an IPv4 address of the home network (`http://192.168.1.69:8795`).
fn origin(address: &str) -> Option<String> {
    let rest = address.trim().strip_prefix("http://")?.trim_end_matches('/');
    let addr: SocketAddrV4 = if rest.contains(':') { rest.parse().ok()? } else { format!("{rest}:80").parse().ok()? };
    ha_link::AddressPolicy::HOME.allows(IpAddr::V4(*addr.ip())).then(|| format!("http://{addr}"))
}

fn text_of(values: &Values, key: &str) -> String {
    match values.get(key) {
        Some(Setting::Text(t)) => t.trim().to_owned(),
        _ => String::new(),
    }
}

fn flag_of(values: &Values, key: &str, default: bool) -> bool {
    match values.get(key) {
        Some(Setting::Bool(b)) => *b,
        _ => default,
    }
}

/// The page, as the schema format writes it.
fn schema_json() -> Json {
    let fact = |key: &str, label: &str| {
        json!({"key": key, "label": label, "kind": {"type": "read-only", "value": {"capability": format!("plugin.{ID}.{key}")}},
               "apply": "on-commit"})
    };
    json!({"format": 1, "owner": ID, "revision": 1, "title": OPT_IN.spec.name, "sections": [
        {"id": "ready", "title": "Ready to watch", "fields": [
            fact("status", "Connection"),
            fact("snooze", "Snoozed"),
            {"key": SERVER, "label": "Server address", "help": "The LumaTV server on your home network, as http://192.168.1.69:8795.",
             "kind": {"type": "text", "max_chars": 100, "secret": false},
             "default": {"type": "text", "value": DEFAULT_SERVER}, "apply": "on-commit"},
            {"key": CHIP, "label": "Over full-screen video",
             "help": "A small dim chip for 6 seconds. Off: the notice waits until the video ends.",
             "kind": {"type": "bool"}, "default": {"type": "bool", "value": true}, "apply": "on-commit"},
            {"key": TEST, "label": "Send a test", "help": "Shows a notice now, as a title that finished downloading would.",
             "kind": {"type": "action", "action": TEST, "confirmation": "none", "verb": "Send"}, "apply": "on-commit"}]}]})
}

fn register() -> Json {
    json!({"title": OPT_IN.spec.name, "settings": schema_json()})
}

/// What the plugin's thread is told.
enum Event {
    /// The owner's switch may have changed: [`Shared::switched_on`] says how it stands.
    Switch,
    Settings(Values),
    Test,
    /// The poller has something new to say about how it stands.
    Look,
    Stop,
}

/// How the link to the server stands.
#[derive(Clone, Debug, PartialEq)]
enum Link {
    Starting,
    Asleep,
    /// Reached; whether the server hears Plex.
    Up { listening: bool },
    Down(String),
}

struct Live {
    server: Option<String>,
    chip: bool,
    items: Vec<Json>,
    link: Link,
}

/// What the plugin's thread and its poller share.
struct Core {
    hub: Arc<Hub>,
    dir: PathBuf,
    net: Arc<dyn Net>,
    tx: Mutex<Sender<Event>>,
    /// Which poller is wanted: one that finds another number (or 0) ends. Starts at 0.
    wanted: AtomicU64,
    live: Mutex<Live>,
}

fn screen_on(hub: &Hub) -> bool {
    hub.get(crate::screen::TOPIC).and_then(|v| v["on"].as_bool()).unwrap_or(true)
}

fn strings(v: &Json) -> Vec<String> {
    v.as_array().map(|a| a.iter().filter_map(|s| s.as_str().map(str::to_owned)).collect()).unwrap_or_default()
}

/// What an item says about what is ready: "Season 2 · Episodes 5\u{2013}10", or the year.
fn what(item: &Json) -> String {
    let n = |k: &str| item[k].as_u64().unwrap_or(0);
    if item["kind"] == "show" && n("season") > 0 {
        let (from, to) = (n("epFrom"), n("epTo"));
        let eps = match (from, to) {
            (0, _) => String::new(),
            (a, b) if a == b || b == 0 => format!(" \u{b7} Episode {a}"),
            (a, b) => format!(" \u{b7} Episodes {a}\u{2013}{b}"),
        };
        format!("Season {}{eps}", n("season"))
    } else if n("year") > 0 {
        n("year").to_string()
    } else {
        String::new()
    }
}

/// What opens the title in Marquee.
fn open_of(item: &Json) -> Json {
    json!({"label": "Open in Marquee", "app": MARQUEE,
           "params": {"open": {"plex": {"ratingKey": item["ratingKey"]}, "tmdb": item["tmdb"], "kind": item["kind"], "from": "lumatv-ready"}}})
}

/// A file name part that cannot leave the art directory.
fn safe(part: &str) -> bool {
    !part.is_empty() && part.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// The item as the topic carries it: what the cards draw, with the art as files.
fn shaped(item: &Json, poster: Option<&Path>, backdrop: Option<&Path>, now: u64) -> Json {
    let mut out = Map::new();
    for key in [
        "id", "rev", "seq", "kind", "title", "year", "tmdb", "ratingKey", "runtime", "score", "cert", "genres", "by", "season", "seasonTo", "epFrom",
        "epTo", "episodes", "at", "test",
    ] {
        if let Some(v) = item.get(key).filter(|v| !v.is_null()) {
            out.insert(key.into(), v.clone());
        }
    }
    out.insert("pubAt".into(), json!(now));
    if let Some(p) = poster {
        out.insert("poster".into(), json!(p.display().to_string()));
    }
    if let Some(p) = backdrop {
        out.insert("backdrop".into(), json!(p.display().to_string()));
    }
    Json::Object(out)
}

impl Core {
    fn look(&self) {
        let _ = self.tx.lock().send(Event::Look);
    }

    fn set_link(&self, link: Link) {
        let mut live = self.live.lock();
        if live.link != link {
            live.link = link;
            drop(live);
            self.look();
        }
    }

    fn art_dir(&self) -> PathBuf {
        self.dir.join("art")
    }

    /// Saves one picture of a title (`/api/ready/art/<key>/<poster|backdrop>.jpg` on the server) and returns where; the one already
    /// saved is kept.
    fn fetch_art(&self, origin: &str, path: &str) -> Option<PathBuf> {
        let (key, file) = path.strip_prefix("/api/ready/art/")?.split_once('/')?;
        let which = file.strip_suffix(".jpg")?;
        if !safe(key) || !safe(which) {
            return None;
        }
        let dir = self.art_dir();
        let to = dir.join(format!("{key}-{which}.jpg"));
        if to.is_file() {
            return Some(to);
        }
        let (status, body) = self.net.call("GET", &format!("{origin}{path}"), None, Duration::from_secs(10), MAX_ART).ok()?;
        if status != 200 || !body.starts_with(&[0xff, 0xd8]) {
            return None;
        }
        std::fs::create_dir_all(&dir).ok()?;
        let tmp = dir.join(format!("{key}-{which}.tmp"));
        let kept = std::fs::write(&tmp, &body).and_then(|()| {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o644))?;
            std::fs::rename(&tmp, &to)
        });
        if kept.is_err() {
            let _ = std::fs::remove_file(&tmp);
            return None;
        }
        Some(to)
    }

    /// Puts the topic as the items stand, after taking away what is too old, and deletes the art nothing in it uses.
    fn publish(&self, now: u64) {
        let (chip, items) = {
            let mut live = self.live.lock();
            live.items.retain(|i| now.saturating_sub(i["pubAt"].as_u64().unwrap_or(0)) < KEEP_MS);
            let extra = live.items.len().saturating_sub(MAX_ITEMS);
            live.items.drain(..extra);
            (live.chip, live.items.clone())
        };
        self.hub.set(TOPIC, json!({"chip": chip, "items": items}));
        let used: Vec<String> = items.iter().flat_map(|i| [i["poster"].as_str(), i["backdrop"].as_str()]).flatten().map(str::to_owned).collect();
        if let Ok(files) = std::fs::read_dir(self.art_dir()) {
            for f in files.flatten() {
                if !used.iter().any(|u| Path::new(u) == f.path()) {
                    let _ = std::fs::remove_file(f.path());
                }
            }
        }
    }

    /// Takes what the server answered: each title past `cursor` through the gate and into the topic, then the server is told.
    /// Returns the new cursor.
    fn take(&self, origin: &str, answer: &Json, cursor: u64, now: u64) -> u64 {
        let mut top = cursor;
        let mut changed = false;
        for item in answer["items"].as_array().map(Vec::as_slice).unwrap_or_default() {
            let seq = item["seq"].as_u64().unwrap_or(0);
            if seq <= cursor {
                continue;
            }
            top = top.max(seq);
            let by = strings(&item["by"]);
            let title = item["title"].as_str().unwrap_or("").to_owned();
            if title.is_empty() {
                continue;
            }
            let said = [what(item), if by.is_empty() { String::new() } else { format!("Requested by {}", by.join(", ")) }];
            let said: Vec<&str> = said.iter().map(String::as_str).filter(|s| !s.is_empty()).collect();
            if !crate::dnd::admit_ready(&self.hub, &by, &format!("{title} is ready to watch"), &said.join(" \u{b7} "), open_of(item)) {
                continue;
            }
            let poster = item["poster"].as_str().and_then(|p| self.fetch_art(origin, p));
            let backdrop = item["backdrop"].as_str().and_then(|p| self.fetch_art(origin, p));
            let shown = shaped(item, poster.as_deref(), backdrop.as_deref(), now);
            let mut live = self.live.lock();
            live.items.retain(|i| i["id"] != shown["id"]);
            live.items.push(shown);
            changed = true;
        }
        if changed {
            self.publish(now);
        }
        if top > cursor {
            let body = json!({"upTo": top}).to_string();
            match self.net.call("POST", &format!("{origin}/api/ready/ack"), Some(body.as_bytes()), Duration::from_secs(10), 4096) {
                Ok((200, _)) => {}
                other => crate::log_warn!("ready: the server was not told what was taken: {}", describe(&other)),
            }
        }
        top
    }

    /// The poller: asks the server while this is the wanted one and the screen is lit.
    fn poll(&self, id: u64, stop: &crate::control::Stop) {
        let mut cursor = 0;
        let mut first = true;
        let mut failures = 0u32;
        let screen = [crate::screen::TOPIC.to_owned()];
        while self.wanted.load(Ordering::SeqCst) == id && !stop.is_set() {
            if !screen_on(&self.hub) {
                self.set_link(Link::Asleep);
                first = true;
                let (seq, _) = self.hub.topic_at(crate::screen::TOPIC);
                self.hub.wait_events(Some(seq), None, Some(&screen), Duration::from_secs(5));
                continue;
            }
            let Some(server) = self.live.lock().server.clone() else {
                self.set_link(Link::Down("the server address is not an address on the home network".into()));
                self.pause(id, stop, LAST_PAUSE);
                continue;
            };
            let wait = if first { 0 } else { WAIT_S };
            let asked = self.net.call("GET", &format!("{server}/api/ready?after={cursor}&wait={wait}"), None, ASK_TOTAL, 256 * 1024);
            if self.wanted.load(Ordering::SeqCst) != id {
                break;
            }
            let answer = match &asked {
                Ok((200, body)) => serde_json::from_slice::<Json>(body).ok().filter(|a| a["ok"] == true),
                _ => None,
            };
            match answer {
                Some(answer) => {
                    first = false;
                    failures = 0;
                    cursor = self.take(&server, &answer, cursor, now_ms());
                    self.set_link(Link::Up { listening: answer["listening"].as_bool().unwrap_or(false) });
                }
                None => {
                    let why = describe(&asked);
                    if failures == 0 {
                        crate::log_warn!("ready: the server did not answer: {why}");
                    }
                    self.set_link(Link::Down(why));
                    failures = failures.saturating_add(1);
                    self.pause(id, stop, (FIRST_PAUSE << failures.saturating_sub(1).min(4)).min(LAST_PAUSE));
                }
            }
        }
    }

    /// Waits `seconds`, ending early when this poller is no longer wanted.
    fn pause(&self, id: u64, stop: &crate::control::Stop, seconds: u64) {
        for _ in 0..seconds.div_ceil(2) {
            if self.wanted.load(Ordering::SeqCst) != id || stop.is_set() {
                return;
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    }
}

/// An answer that is not the server's, in words.
fn describe(asked: &Result<(u16, Vec<u8>), String>) -> String {
    match asked {
        Err(e) => e.clone(),
        Ok((503, _)) => "Ready to watch is not set up on the server".into(),
        Ok((403, _)) => "the server only answers the home network".into(),
        Ok((status, _)) => format!("the server answered {status}"),
    }
}

/// Offers the plugin (off until the owner switches it on) and starts its thread.
pub fn spawn(ctx: &Ctx, shared: Arc<Shared>) -> std::io::Result<JoinHandle<()>> {
    spawn_with(ctx, shared, Arc::new(Curl(CurlFetch::of(&ctx.config.fetch, false))))
}

fn spawn_with(ctx: &Ctx, shared: Arc<Shared>, net: Arc<dyn Net>) -> std::io::Result<JoinHandle<()>> {
    let (tx, rx) = mpsc::channel();
    {
        let tx = tx.clone();
        ctx.stop.on_stop(move || {
            let _ = tx.send(Event::Stop);
        });
    }
    let core = Arc::new(Core {
        hub: ctx.hub.clone(),
        dir: ctx.paths.data_dir.join("ready"),
        net,
        tx: Mutex::new(tx.clone()),
        wanted: AtomicU64::new(0),
        live: Mutex::new(Live { server: origin(DEFAULT_SERVER), chip: true, items: Vec::new(), link: Link::Starting }),
    });
    let mut plugin = Plugin { ctx: ctx.clone(), shared: shared.clone(), core, tx: tx.clone(), page: None, on: false, said: Json::Null, next_id: 0 };
    shared.offer(
        &OPT_IN,
        Arc::new(move || {
            let _ = tx.send(Event::Switch);
        }),
    );
    crate::plugins::guard::spawn("ready", 256 * 1024, shared, &[ID], ctx.stop.clone(), move |again| {
        crate::sys::bulk_thread();
        if again {
            plugin.on = !plugin.shared.switched_on(ID);
            plugin.switch();
        }
        plugin.run(&rx)
    })
}

struct Plugin {
    ctx: Ctx,
    shared: Arc<Shared>,
    core: Arc<Core>,
    tx: Sender<Event>,
    /// Its conversation with the broker's session while it is on: its page and its facts.
    page: Option<Arc<Local>>,
    on: bool,
    /// The facts last put: unchanged ones are not put again.
    said: Json,
    next_id: u64,
}

impl Plugin {
    fn run(&mut self, rx: &Receiver<Event>) {
        loop {
            match rx.recv_timeout(LOOK) {
                Ok(Event::Stop) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(Event::Switch) => self.switch(),
                Ok(Event::Settings(values)) if self.on => self.configure(&values),
                Ok(Event::Test) if self.on => self.test(),
                Ok(Event::Settings(_) | Event::Test | Event::Look) | Err(RecvTimeoutError::Timeout) => {}
            }
            if self.ctx.stop.is_set() {
                break;
            }
            if self.on {
                self.core.publish(now_ms());
            }
            self.publish();
        }
        self.core.wanted.store(0, Ordering::SeqCst);
        self.page = None;
    }

    /// Follows the owner's switch: on registers the page and starts asking the server; off stops, and takes the page, the topic and
    /// the saved art away.
    fn switch(&mut self) {
        let on = self.shared.switched_on(ID);
        if on == self.on {
            return;
        }
        self.on = on;
        if on {
            match Local::start(&self.shared, &OPT_IN.spec, register(), handler(self.tx.clone())) {
                Ok(page) => self.page = Some(page),
                Err(e) => crate::log_warn!("ready: the plugin's page was not registered: {e}"),
            }
            let values = self.ctx.settings.effective(ID).unwrap_or_default();
            self.configure(&values);
        } else {
            self.core.wanted.store(0, Ordering::SeqCst);
            self.page = None;
            self.said = Json::Null;
            {
                let mut live = self.core.live.lock();
                live.items.clear();
                live.link = Link::Starting;
            }
            self.ctx.hub.set(TOPIC, json!({"chip": false, "items": []}));
            let _ = std::fs::remove_dir_all(&self.core.dir);
        }
    }

    /// The page's values: the server asked and whether the chip shows; a new server is asked from the start.
    fn configure(&mut self, values: &Values) {
        let server = origin(&{
            let t = text_of(values, SERVER);
            if t.is_empty() { DEFAULT_SERVER.to_owned() } else { t }
        });
        let moved = {
            let mut live = self.core.live.lock();
            let moved = live.server != server || self.core.wanted.load(Ordering::SeqCst) == 0;
            live.server = server;
            live.chip = flag_of(values, CHIP, true);
            if moved {
                live.link = Link::Starting;
            }
            moved
        };
        if moved {
            self.next_id += 1;
            let id = self.next_id;
            self.core.wanted.store(id, Ordering::SeqCst);
            let (core, stop) = (self.core.clone(), self.ctx.stop.clone());
            let started = std::thread::Builder::new().name("ready-poll".into()).stack_size(256 * 1024).spawn(move || {
                crate::sys::bulk_thread();
                core.poll(id, &stop);
            });
            if let Err(e) = started {
                crate::log_warn!("ready: the poller did not start: {e}");
                self.core.set_link(Link::Down("it could not start".into()));
            }
        }
        self.core.publish(now_ms());
    }

    /// A title that was not asked for, shown as one that finished downloading (past Do Not Disturb: it is for looking at).
    fn test(&mut self) {
        let now = now_ms();
        let item = json!({"id": format!("test-{now}"), "rev": 1, "seq": 0, "kind": "movie", "title": "Ready to watch", "year": 2026,
                          "tmdb": 0, "ratingKey": "", "genres": ["Test"], "by": ["Settings"], "at": now, "test": true});
        self.core.live.lock().items.push(shaped(&item, None, None, now));
        self.core.publish(now);
    }

    fn facts(&self) -> Map<String, Json> {
        let live = self.core.live.lock();
        let status = match &live.link {
            Link::Starting => "Connecting".to_owned(),
            Link::Asleep => "Waiting for the screen to come on".to_owned(),
            Link::Up { listening: true } => format!("Connected to {}", live.server.as_deref().map_or("", host)),
            Link::Up { listening: false } => "Connected, but the server is not hearing Plex".to_owned(),
            Link::Down(why) => format!("Not connected: {why}"),
        };
        let mut facts = Map::new();
        facts.insert("status".into(), json!(crate::plugins::firstparty::clip(&status.replace(char::is_control, " "), MAX_FACT_LINE)));
        facts.insert("snooze".into(), json!(snooze_words(self.ctx.hub.get(crate::dnd::TOPIC).as_ref(), now_ms())));
        facts
    }

    /// Puts the page's facts when they changed.
    fn publish(&mut self) {
        let Some(page) = &self.page else { return };
        let said = json!({"t": "facts.put", "facts": self.facts()});
        if said != self.said {
            if let Err(e) = page.say(said.clone()) {
                crate::log_warn!("ready: the page's facts were not put: {e}");
            }
            self.said = said;
        }
    }
}

fn host(origin: &str) -> &str {
    origin.strip_prefix("http://").unwrap_or(origin)
}

/// How long is left, in words: "45 min", "2 h 5 min".
fn left(ms: u64) -> String {
    let minutes = ms.div_ceil(60_000);
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// What is snoozed for Ready to watch, from the `dnd` topic: "Not snoozed", "Do Not Disturb is on", or who is snoozed and for how long.
fn snooze_words(dnd: Option<&Json>, now: u64) -> String {
    let Some(dnd) = dnd else { return "Not snoozed".into() };
    let mut parts: Vec<String> = Vec::new();
    for s in dnd["snoozes"].as_array().map(Vec::as_slice).unwrap_or_default() {
        let until = s["until"].as_u64().unwrap_or(0);
        if s["kind"] != crate::dnd::READY || until <= now {
            continue;
        }
        let who = match s["source"].as_str() {
            Some(name) => name.to_owned(),
            None => "Everyone".to_owned(),
        };
        parts.push(format!("{who}, {} left", left(until - now)));
    }
    if dnd["on"] == true {
        parts.insert(0, "Do Not Disturb is on".into());
    }
    if parts.is_empty() { "Not snoozed".into() } else { parts.join("; ") }
}

/// Takes what the base says to the thread: the page's values and its action, answered at once.
fn handler(tx: Sender<Event>) -> Handler {
    Arc::new(move |local: &Local, message: ToPlugin| match message {
        ToPlugin::ActionInvoke { op, action, .. } => {
            let outcome = if action == TEST {
                let _ = tx.send(Event::Test);
                Ok(())
            } else {
                Err("no such action")
            };
            let _ = local.answer(op, outcome);
        }
        ToPlugin::SettingsApply { txn, values, .. } => {
            let applied = json!({"t": "settings.result", "txn": txn, "outcome": {"type": "applied", "values": values}});
            let _ = tx.send(Event::Settings(values));
            let _ = local.say(applied);
        }
        _ => {}
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control::Stop;

    const NOW: u64 = 1_800_000_000_000;
    const JPEG: &[u8] = &[0xff, 0xd8, 0xff, 0xe0, 1, 2, 3];

    /// A server that answers what it was told to and notes what it was asked.
    #[derive(Default)]
    struct Fake {
        asked: Mutex<Vec<(String, String, String)>>,
    }

    impl Net for Fake {
        fn call(&self, method: &str, url: &str, body: Option<&[u8]>, _: Duration, _: usize) -> Result<(u16, Vec<u8>), String> {
            self.asked.lock().push((method.into(), url.into(), String::from_utf8_lossy(body.unwrap_or_default()).into_owned()));
            if url.contains("/art/") {
                return Ok((200, JPEG.to_vec()));
            }
            Ok((200, b"{}".to_vec()))
        }
    }

    fn core(dir: &Path, hub: Arc<Hub>, net: Arc<dyn Net>) -> Core {
        let (tx, _rx) = mpsc::channel();
        Core {
            hub,
            dir: dir.join("ready"),
            net,
            tx: Mutex::new(tx),
            wanted: AtomicU64::new(1),
            live: Mutex::new(Live { server: origin(DEFAULT_SERVER), chip: true, items: Vec::new(), link: Link::Starting }),
        }
    }

    fn item(seq: u64, id: &str, by: &[&str]) -> Json {
        json!({"id": id, "seq": seq, "rev": 1, "kind": "show", "title": "Severance", "year": 2022, "tmdb": 95396, "ratingKey": 23400,
               "season": 2, "epFrom": 5, "epTo": 10, "episodes": 6, "by": by, "at": NOW,
               "poster": "/api/ready/art/tv-95396/poster.jpg", "backdrop": "/api/ready/art/tv-95396/backdrop.jpg"})
    }

    #[test]
    fn a_server_address_is_plain_http_to_a_home_network_address_only() {
        assert_eq!(origin("http://192.168.1.69:8795").as_deref(), Some("http://192.168.1.69:8795"));
        assert_eq!(origin(" http://10.0.0.5/ ").as_deref(), Some("http://10.0.0.5:80"));
        for bad in ["https://192.168.1.69:8795", "http://8.8.8.8:8795", "http://lumatv.nateshome.net", "192.168.1.69", ""] {
            assert_eq!(origin(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_title_that_passes_is_in_the_topic_with_its_art_saved_and_the_server_is_told() {
        let dir = tempfile::tempdir().unwrap();
        let (hub, net) = (Arc::new(Hub::new(1)), Arc::new(Fake::default()));
        let core = core(dir.path(), hub.clone(), net.clone());
        let answer = json!({"ok": true, "items": [item(4, "tv-95396", &["sam"]), item(5, "tv-1", &[])]});
        // the second has no poster in the answer's words but shares the first's: both are taken once
        let top = core.take("http://192.168.1.69:8795", &answer, 3, NOW);
        assert_eq!(top, 5);
        let topic = hub.get(TOPIC).unwrap();
        assert_eq!(topic["items"].as_array().map(Vec::len), Some(2), "{topic}");
        let first = &topic["items"][0];
        assert_eq!((first["title"].as_str(), first["by"][0].as_str(), first["pubAt"].as_u64()), (Some("Severance"), Some("sam"), Some(NOW)));
        let poster = first["poster"].as_str().unwrap();
        assert!(Path::new(poster).starts_with(dir.path().join("ready/art")) && std::fs::read(poster).unwrap() == JPEG);
        let asked = net.asked.lock();
        assert_eq!(asked.iter().filter(|a| a.1.contains("/art/")).count(), 2, "each picture once: {asked:?}");
        let ack = asked.last().unwrap();
        assert_eq!((ack.0.as_str(), ack.1.as_str(), ack.2.as_str()), ("POST", "http://192.168.1.69:8795/api/ready/ack", r#"{"upTo":5}"#));
    }

    #[test]
    fn what_was_taken_before_is_not_shown_again_and_a_newer_revision_replaces_its_card() {
        let dir = tempfile::tempdir().unwrap();
        let (hub, net) = (Arc::new(Hub::new(1)), Arc::new(Fake::default()));
        let core = core(dir.path(), hub.clone(), net.clone());
        let o = "http://192.168.1.69:8795";
        assert_eq!(core.take(o, &json!({"items": [item(4, "tv-1", &["sam"])]}), 0, NOW), 4);
        assert_eq!(core.take(o, &json!({"items": [item(4, "tv-1", &["sam"])]}), 4, NOW), 4, "nothing past the cursor");
        let mut newer = item(6, "tv-1", &["sam"]);
        newer["rev"] = json!(2);
        newer["epTo"] = json!(11);
        assert_eq!(core.take(o, &json!({"items": [newer]}), 4, NOW + 1), 6);
        let items = hub.get(TOPIC).unwrap()["items"].clone();
        assert_eq!((items.as_array().map(Vec::len), items[0]["rev"].as_u64(), items[0]["epTo"].as_u64()), (Some(1), Some(2), Some(11)));
    }

    #[test]
    fn the_topic_holds_six_and_nothing_older_than_ten_minutes_and_keeps_only_the_art_it_uses() {
        let dir = tempfile::tempdir().unwrap();
        let (hub, net) = (Arc::new(Hub::new(1)), Arc::new(Fake::default()));
        let core = core(dir.path(), hub.clone(), net);
        let items: Vec<Json> = (1..=8).map(|n| item(n, &format!("tv-{n}"), &["sam"])).collect();
        core.take("http://192.168.1.69:8795", &json!({"items": items}), 0, NOW);
        let topic = hub.get(TOPIC).unwrap();
        assert_eq!(topic["items"].as_array().map(Vec::len), Some(MAX_ITEMS));
        assert_eq!(topic["items"][0]["id"], "tv-3", "the oldest go first");
        core.publish(NOW + KEEP_MS);
        assert_eq!(hub.get(TOPIC).unwrap()["items"], json!([]));
        assert_eq!(std::fs::read_dir(dir.path().join("ready/art")).unwrap().count(), 0, "no art is left behind");
    }

    #[test]
    fn a_picture_that_is_not_a_jpeg_or_names_a_path_outside_the_art_directory_is_not_saved() {
        struct Html;
        impl Net for Html {
            fn call(&self, _: &str, _: &str, _: Option<&[u8]>, _: Duration, _: usize) -> Result<(u16, Vec<u8>), String> {
                Ok((200, b"<html>".to_vec()))
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let core = core(dir.path(), Arc::new(Hub::new(1)), Arc::new(Html));
        let o = "http://192.168.1.69:8795";
        assert_eq!(core.fetch_art(o, "/api/ready/art/tv-1/poster.jpg"), None);
        assert_eq!(core.fetch_art(o, "/api/ready/art/../../x/poster.jpg"), None);
        assert_eq!(core.fetch_art(o, "/api/other/tv-1/poster.jpg"), None);
    }

    #[test]
    fn the_page_says_who_is_snoozed_and_for_how_long() {
        let dnd = json!({"on": false, "snoozes": [
            {"kind": "plugin:ready", "source": "sam", "until": NOW + 45 * 60_000},
            {"kind": "camera", "source": "door", "until": NOW + 60_000},
            {"kind": "plugin:ready", "until": NOW + 125 * 60_000}]});
        assert_eq!(snooze_words(Some(&dnd), NOW), "sam, 45 min left; Everyone, 2 h 5 min left");
        assert_eq!(snooze_words(Some(&json!({"on": true, "snoozes": []})), NOW), "Do Not Disturb is on");
        assert_eq!(snooze_words(None, NOW), "Not snoozed");
        assert_eq!(what(&item(1, "x", &[])), "Season 2 \u{b7} Episodes 5\u{2013}10");
    }

    /// A server with one title ready, which it hands over once.
    struct Ready(Fake);

    impl Net for Ready {
        fn call(&self, method: &str, url: &str, body: Option<&[u8]>, total: Duration, max: usize) -> Result<(u16, Vec<u8>), String> {
            let answer = self.0.call(method, url, body, total, max)?;
            if url.contains("/api/ready?") {
                std::thread::sleep(Duration::from_millis(20));
                let items = if url.contains("after=0") { vec![item(1, "tv-95396", &["sam"])] } else { Vec::new() };
                return Ok((200, json!({"ok": true, "listening": true, "items": items}).to_string().into_bytes()));
            }
            Ok(answer)
        }
    }

    fn soon(what: &str, done: impl Fn() -> bool) {
        let end = std::time::Instant::now() + Duration::from_secs(5);
        while !done() {
            assert!(std::time::Instant::now() < end, "{what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn the_plugin_asks_nothing_until_switched_on_then_shows_titles_and_a_test_and_clears_up_when_off() {
        use crate::config::Config;
        use crate::plugins::Plugins;
        use crate::settings::SettingsStore;
        let dir = tempfile::tempdir().unwrap();
        let hub = Arc::new(Hub::new(1));
        let paths = crate::config::Paths::new(dir.path());
        let settings = Arc::new(SettingsStore::new(paths.settings_dir(), hub.clone()));
        settings.register_builtin().unwrap();
        let ctx = Ctx { config: Arc::new(Config::default()), paths, hub: hub.clone(), settings, stop: Stop::new() };
        let plugins = Plugins::new(&ctx);
        let net = Arc::new(Ready(Fake::default()));
        let threads = [plugins.spawn(&ctx).unwrap(), spawn_with(&ctx, plugins.shared().clone(), net.clone()).unwrap()];
        let approve = || plugins.shared().approval_of(ID);
        soon("offered, off", || approve().is_some());
        assert!(net.0.asked.lock().is_empty(), "off: nothing is asked");

        plugins.switch(ID, true, approve().as_deref()).unwrap();
        let facts = || hub.get(&format!("plugin.{ID}.facts")).unwrap_or_default()["facts"].clone();
        soon("connected", || facts()["status"] == "Connected to 192.168.1.69:8795");
        assert_eq!(facts()["snooze"], "Not snoozed");
        let items = || hub.get(TOPIC).map(|t| t["items"].clone()).unwrap_or_default();
        assert_eq!(items()[0]["title"], "Severance");
        assert_eq!(hub.get(TOPIC).unwrap()["chip"], true);
        let art = dir.path().join("ready/art");
        assert!(art.exists());

        plugins.shared().invoke_action(ID, TEST, None).unwrap();
        soon("the test", || items().as_array().is_some_and(|a| a.iter().any(|i| i["test"] == true)));

        plugins.switch(ID, false, None).unwrap();
        soon("cleared", || items() == json!([]) && !art.exists());
        ctx.stop.request();
        for t in threads {
            t.join().unwrap();
        }
    }
}
