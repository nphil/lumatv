//! `lumatv-ui`: the shell's logic process. On the set the compositor starts it with the engine's socket (`LUMATV_UI_FD`), the key
//! socket (`LUMATV_UI_KEYS_FD`), the UI channel (`LUMATV_SHELL_PORT`, `LUMATV_SHELL_TOKEN_FILE`) and the kinds it answers
//! (`LUMATV_UI_KINDS`); on a workstation `--host` runs the same shell against the engine in this process on Mesa (the renderer as
//! the compositor runs it) and renders what it draws to PNG, against the compositor's stand-in channel (`--port`, as
//! `tests/qmlhost/channel.py` serves it) or a script of pushes of its own.
//!
//!   lumatv-ui [--kinds osd,toast] [--data-dir DIR] [--module-dir DIR] [--shm DIR] [--system-z N] [--text-scale 1..2] [--mode dark|light]
//!   lumatv-ui --host [--port N --token-file F] [--helper-port N] [--wait MS] [--push MS:topic:JSON] [--luna MS:TAG:JSON]
//!             [--helper MS:topic:JSON] [--key MS:name[:up|:repeat]] [--pointer MS:x:y[:buttons[:hidden]]]
//!             [--eval MS:state|geometry|report] [--snap MS:FILE.png] [--frames MS:LABEL] [--backdrop FILE.png]
//!             [--theme JSON] [--log FILE] [--reference] [--refresh HZ] [--virtual]
//!
//! The host's engine draws its pages the way the compositor on the set does: two stacks split at `--system-z` (Home under it,
//! the system layer over it), stack 0 from its floor, a page copying from the last what it owes from the frames before and drawing
//! what changed, at the panel's refresh (`--refresh`, 60). With `--virtual` the harness keeps its own time, one refresh a frame
//! however long a frame takes to draw here: each frame is then what one refresh of the set draws, which is what a measurement of a
//! frame's layers needs (`tests/host_budget.py`).
//!
//! Host output lines: `[report] <json>` (what went to `POST /v1/ui`), `[luna] <json>`, `[helper] <json>`, `[eval] <json>`,
//! `[frames] LABEL N`, `shot FILE`, `[frame] ...` per frame with `--log`, and `RESULT frames N gpu mean/max us ...` at the end.

use compositor_protocol::Event as SceneEvent;
use lumatv_render::host::{Engine, HostConfig};
use lumatv_render::{Demand, Gles};
use lumatv_tokens::Tokens;
use lumatv_ui::host::chatter::Chatter;
use lumatv_ui::host::http::{Event, Feed, Outbound};
use lumatv_ui::host::keys::{self, KeyEvent};
use lumatv_ui::host::now_ms;
use lumatv_ui::kit::Kit;
use lumatv_ui::shell::{Act, Kinds, Shell};
use serde_json::{Value, json};
use std::io::{self, Write};
use std::os::fd::RawFd;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};
use ui::lucent::material::MaterialTier;
use ui::lucent::palette::Mode;
use ui::scene::{Scene, SceneOptions};

/// The helper's topics the shell follows besides its plugins' (`kit/Helper.qml` `subscribed`, and the sheets of the cameras).
const HELPER_TOPICS: &str =
    "screen,prewarm,weather,weather.more,news,receiver,ai,ai.prompt,plugins,ha.link,updateblock,openapps,panel,cameras,cameras.popup,cameras.live,cameras.events,onhome,onhome_arrange,profiles,voice,voice.assistant,saver,plex.account,dnd,clock,calendar,phone-remote,media.audio,picture,autobright";

struct Options {
    host: bool,
    kinds: String,
    data_dir: PathBuf,
    module_dir: PathBuf,
    shm: PathBuf,
    system_z: i32,
    text_scale: f32,
    mode: Option<Mode>,
    port: Option<u16>,
    token_file: Option<PathBuf>,
    helper_port: u16,
    wait_ms: u64,
    pushes: Vec<(u64, String, Value)>,
    lunas: Vec<(u64, u64, Value)>,
    helpers: Vec<(u64, String, Value)>,
    fetches: Vec<(u64, u64, u16, Value)>,
    keys: Vec<(u64, KeyEvent)>,
    evals: Vec<(u64, String)>,
    snaps: Vec<(u64, PathBuf)>,
    frames: Vec<(u64, String)>,
    backdrop: Option<PathBuf>,
    /// Host runs: the channel guide's calls of LG's services are answered with a make-believe set of channels (the PNGs of this folder are the logos).
    guide_fixture: Option<PathBuf>,
    theme: Option<Value>,
    log: Option<PathBuf>,
    clock: Option<u64>,
    /// Every frame drawn whole as well and compared with the one drawn into the ring (`--reference`).
    reference: bool,
    /// The panel's refresh the engine announces and the host paces its frames to (`--refresh`).
    refresh_hz: f32,
    /// The harness keeps its own time, one refresh a turn of the loop (`--virtual`).
    virtual_clock: bool,
}

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from)
}

fn parse() -> Result<Options, String> {
    let mut o = Options {
        host: false,
        kinds: std::env::var("LUMATV_UI_KINDS").unwrap_or_else(|_| "home,osd,settings,toast,cameras,quick,picker,drawer,menu,confirm,switcher,entry,keyboard,alert,saver,capture,cards,popup,layout,ai,banner,displaylab,guide".into()),
        data_dir: env_path("LUMATV_DATA_DIR").unwrap_or_else(|| PathBuf::from("/var/lib/lumatv")),
        module_dir: env_path("LUMATV_MODULE_DIR").unwrap_or_else(|| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../compositor/assets/ui"))),
        shm: env_path("LUMATV_UI_SHM").unwrap_or_else(|| std::env::temp_dir().join("lumatv-ui-shm")),
        system_z: std::env::var("LUMATV_UI_SYSTEM_Z").ok().and_then(|s| s.parse().ok()).unwrap_or(1000),
        text_scale: 1.0,
        mode: None,
        port: std::env::var("LUMATV_SHELL_PORT").ok().and_then(|s| s.parse().ok()),
        token_file: env_path("LUMATV_SHELL_TOKEN_FILE"),
        helper_port: 18731,
        wait_ms: 6000,
        pushes: Vec::new(),
        lunas: Vec::new(),
        helpers: Vec::new(),
        fetches: Vec::new(),
        keys: Vec::new(),
        evals: Vec::new(),
        snaps: Vec::new(),
        frames: Vec::new(),
        backdrop: None,
        guide_fixture: None,
        theme: None,
        log: None,
        clock: None,
        reference: false,
        refresh_hz: 60.0,
        virtual_clock: false,
    };
    let mut args = std::env::args().skip(1);
    let value = |args: &mut std::iter::Skip<std::env::Args>, flag: &str| args.next().ok_or_else(|| format!("{flag} needs a value"));
    while let Some(a) = args.next() {
        match a.as_str() {
            "--host" => o.host = true,
            "--reference" => o.reference = true,
            "--kinds" => o.kinds = value(&mut args, "--kinds")?,
            "--data-dir" => o.data_dir = PathBuf::from(value(&mut args, "--data-dir")?),
            "--module-dir" => o.module_dir = PathBuf::from(value(&mut args, "--module-dir")?),
            "--shm" => o.shm = PathBuf::from(value(&mut args, "--shm")?),
            "--system-z" => o.system_z = value(&mut args, "--system-z")?.parse().map_err(|_| "--system-z")?,
            "--text-scale" => o.text_scale = value(&mut args, "--text-scale")?.parse().map_err(|_| "--text-scale")?,
            "--mode" => {
                o.mode = Some(match value(&mut args, "--mode")?.as_str() {
                    "light" => Mode::Light,
                    _ => Mode::Dark,
                })
            }
            "--port" => o.port = Some(value(&mut args, "--port")?.parse().map_err(|_| "--port")?),
            "--token-file" => o.token_file = Some(PathBuf::from(value(&mut args, "--token-file")?)),
            "--helper-port" => o.helper_port = value(&mut args, "--helper-port")?.parse().map_err(|_| "--helper-port")?,
            "--wait" => o.wait_ms = value(&mut args, "--wait")?.parse().map_err(|_| "--wait")?,
            "--push" | "--helper" => {
                let spec = value(&mut args, &a)?;
                let mut parts = spec.splitn(3, ':');
                let ms: u64 = parts.next().and_then(|s| s.parse().ok()).ok_or_else(|| format!("{a} MS:topic:JSON"))?;
                let topic = parts.next().ok_or_else(|| format!("{a} MS:topic:JSON"))?.to_string();
                let doc: Value = serde_json::from_str(parts.next().unwrap_or("null")).map_err(|e| format!("{a}: {e}"))?;
                if a == "--push" { o.pushes.push((ms, topic, doc)) } else { o.helpers.push((ms, topic, doc)) }
            }
            "--luna" => {
                let spec = value(&mut args, "--luna")?;
                let mut parts = spec.splitn(3, ':');
                let ms: u64 = parts.next().and_then(|s| s.parse().ok()).ok_or("--luna MS:TAG:JSON")?;
                let tag: u64 = parts.next().and_then(|s| s.parse().ok()).ok_or("--luna MS:TAG:JSON")?;
                let doc: Value = serde_json::from_str(parts.next().unwrap_or("null")).map_err(|e| format!("--luna: {e}"))?;
                o.lunas.push((ms, tag, doc));
            }
            "--fetch" => {
                let spec = value(&mut args, "--fetch")?;
                let mut parts = spec.splitn(4, ':');
                let format = "--fetch MS:TAG:STATUS:JSON";
                let ms = parts.next().and_then(|s| s.parse().ok()).ok_or(format)?;
                let tag = parts.next().and_then(|s| s.parse().ok()).ok_or(format)?;
                let status = parts.next().and_then(|s| s.parse().ok()).ok_or(format)?;
                let body = serde_json::from_str(parts.next().ok_or(format)?).map_err(|e| format!("--fetch: {e}"))?;
                o.fetches.push((ms, tag, status, body));
            }
            "--key" => {
                // MS:name, MS:name:up (a release), MS:name:repeat
                let spec = value(&mut args, "--key")?;
                let mut parts = spec.splitn(3, ':');
                let ms: u64 = parts.next().and_then(|s| s.parse().ok()).ok_or("--key MS:name[:up|:repeat]")?;
                let name = parts.next().filter(|n| !n.is_empty()).ok_or("--key MS:name[:up|:repeat]")?.to_string();
                let how = parts.next().unwrap_or("");
                o.keys.push((ms, KeyEvent::Key { name, down: how != "up", repeat: how == "repeat", seat: 0 }));
            }
            "--pointer" => {
                // MS:x:y, MS:x:y:buttons, MS:x:y:buttons:hidden
                let spec = value(&mut args, "--pointer")?;
                let mut parts = spec.splitn(5, ':');
                let bad = || "--pointer MS:x:y[:buttons[:hidden]]";
                let ms: u64 = parts.next().and_then(|s| s.parse().ok()).ok_or_else(bad)?;
                let x: f32 = parts.next().and_then(|s| s.parse().ok()).ok_or_else(bad)?;
                let y: f32 = parts.next().and_then(|s| s.parse().ok()).ok_or_else(bad)?;
                let buttons: u32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
                let visible = parts.next() != Some("hidden");
                o.keys.push((ms, KeyEvent::Pointer { x, y, buttons, visible }));
            }
            "--eval" | "--snap" | "--frames" => {
                let spec = value(&mut args, &a)?;
                let (ms, rest) = spec.split_once(':').ok_or_else(|| format!("{a} MS:VALUE"))?;
                let ms: u64 = ms.parse().map_err(|_| format!("{a} MS:VALUE"))?;
                match a.as_str() {
                    "--eval" => o.evals.push((ms, rest.to_string())),
                    "--snap" => o.snaps.push((ms, PathBuf::from(rest))),
                    _ => o.frames.push((ms, rest.to_string())),
                }
            }
            "--backdrop" => o.backdrop = Some(PathBuf::from(value(&mut args, "--backdrop")?)),
            "--guide-fixture" => o.guide_fixture = Some(PathBuf::from(value(&mut args, "--guide-fixture")?)),
            "--theme" => o.theme = Some(serde_json::from_str(&value(&mut args, "--theme")?).map_err(|e| format!("--theme: {e}"))?),
            "--log" => o.log = Some(PathBuf::from(value(&mut args, "--log")?)),
            "--refresh" => o.refresh_hz = value(&mut args, "--refresh")?.parse::<f32>().ok().filter(|hz| (24.0..=240.0).contains(hz)).ok_or("--refresh HZ (24 to 240)")?,
            "--virtual" => o.virtual_clock = true,
            "--clock" => {
                let text = value(&mut args, "--clock")?;
                o.clock = Some(lumatv_ui::host::clock::parse_local(&text).ok_or("--clock YYYY-MM-DDTHH:MM[:SS]")?);
            }
            _ => return Err("unknown option".into()),
        }
    }
    Ok(o)
}

/// One step of the harness's script: what it does to the shell, the engine and the log at its time.
type Step = Box<dyn FnOnce(&mut Shell, &mut Engine, &mut Log) -> Vec<Act>>;

/// Everything the loop waits for, on one channel.
enum Msg {
    Channel(Event),
    Helper(Event),
    Key(KeyEvent),
    Scene(SceneEvent),
}

/// The CPU time this thread has used, in microseconds: what a step cost, without the time a loaded host kept it off the CPU.
fn thread_cpu_us() -> u64 {
    let mut ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: `ts` is a valid timespec and the thread clock exists on Linux.
    unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut ts) };
    ts.tv_sec as u64 * 1_000_000 + ts.tv_nsec as u64 / 1000
}

/// Runs `f` and adds the CPU time it took to `us`.
fn timed<T>(us: &mut u64, f: impl FnOnce() -> T) -> T {
    let start = thread_cpu_us();
    let out = f();
    *us += thread_cpu_us() - start;
    out
}

/// Moves a feed's events onto the loop's channel. The helper's forwarder runs where the helper's feed does (`host::priority`).
fn forward<T: Send + 'static>(rx: Receiver<T>, tx: Sender<Msg>, wrap: fn(T) -> Msg, background: bool) {
    std::thread::spawn(move || {
        if background {
            lumatv_ui::host::priority::background();
        }
        for ev in rx {
            if tx.send(wrap(ev)).is_err() {
                break;
            }
        }
    });
}

const LOG_SOCKET: &str = "/tmp/lumatv-log.sock";

struct Packet { bytes: [u8; 4096], len: usize }

impl std::fmt::Write for Packet {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        let mut end = text.len().min(self.bytes.len() - self.len);
        while !text.is_char_boundary(end) { end -= 1; }
        self.bytes[self.len..self.len + end].copy_from_slice(&text.as_bytes()[..end]);
        self.len += end;
        if end < text.len() { Err(std::fmt::Error) } else { Ok(()) }
    }
}

fn diagnostic(priority: u8, args: std::fmt::Arguments<'_>) {
    use std::fmt::Write as _;
    use std::os::unix::net::UnixDatagram;
    use std::sync::OnceLock;
    static SOCKET: OnceLock<Option<UnixDatagram>> = OnceLock::new();
    let socket = SOCKET.get_or_init(|| {
        let socket = UnixDatagram::unbound().ok()?;
        socket.set_nonblocking(true).ok()?;
        Some(socket)
    });
    if let Some(socket) = socket {
        let mut packet = Packet { bytes: [0; 4096], len: 0 };
        let _ = write!(packet, "<{priority}>lumatv-shell-rust: {args}");
        let _ = socket.send_to(&packet.bytes[..packet.len], LOG_SOCKET);
    }
}

struct Log {
    host: bool,
    file: Option<std::fs::File>,
    chatter: Chatter,
}

impl Log {
    fn host_line(&mut self, text: std::fmt::Arguments<'_>) {
        println!("{text}");
        let _ = io::stdout().flush();
        if let Some(f) = &mut self.file { let _ = writeln!(f, "{text}"); }
    }

    fn line(&mut self, text: std::fmt::Arguments<'_>) {
        if self.host { self.host_line(text); }
        diagnostic(14, text);
    }

    /// A request that repeats: the host's output has every one, the set's RAM log the first few of a minute and a count of the rest.
    fn repeated(&mut self, key: &str, text: std::fmt::Arguments<'_>) {
        if self.host { self.host_line(text); }
        match self.chatter.allow(key, now_ms()) {
            Some(0) => diagnostic(14, text),
            Some(held) => diagnostic(14, format_args!("{text} (+{held} not logged)")),
            None => {}
        }
    }
}

fn route(path: &str) -> &str {
    path.split('?').next().unwrap_or("")
}
fn answer(log: &mut Log, source: &str, event: &Event) {
    if let Event::Answer { tag, status, .. } = event {
        log.line(format_args!("[{source}] answer tag={tag} status={status}"));
    }
}

/// A request the compositor refused: what is on the screen may be missing a part. Refusals of one kind come in runs, so they are
/// counted under their text with the numbers taken out.
fn refused(log: &mut Log, event: &SceneEvent) {
    let SceneEvent::Error { message } = event else {
        return;
    };
    let mut kind = String::with_capacity(message.len());
    for c in message.chars() {
        if !c.is_ascii_digit() {
            kind.push(c);
        } else if !kind.ends_with('#') {
            kind.push('#');
        }
    }
    log.repeated(&kind, format_args!("compositor refused: {message}"));
}

/// The theme and Home's layout from the data directory, with `--theme` merged over.
fn theme_and_layout(o: &Options) -> (Tokens, Value, Option<Value>) {
    let mut user = std::fs::read(o.data_dir.join("theme/theme.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
    if let Some(t) = &o.theme {
        if user.is_null() {
            user = t.clone();
        } else {
            lumatv_tokens::merge(&mut user, t);
        }
    }
    let tokens = Tokens::from_json(&user);
    let theme = tokens.json().clone();
    let layout = std::fs::read(o.data_dir.join("theme/layout.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok());
    (tokens, theme, layout)
}

fn make_shell(o: &Options, scene: Scene) -> io::Result<Shell> {
    let (tokens, theme, layout) = theme_and_layout(o);
    let mode = o.mode.unwrap_or_else(|| tokens.mode(None));
    let kit = Kit::new(scene, tokens, mode, MaterialTier::T1, o.text_scale)?;
    let mut shell = Shell::new(kit, Kinds::parse(&o.kinds), o.system_z, &o.module_dir.join("icons/audio"), &theme, layout.as_ref())?;
    shell.dirs(&o.module_dir, &o.data_dir);
    if let Some(logos) = &o.guide_fixture {
        shell.guide_fixture(Some(logos));
    }
    Ok(shell)
}

/// Carries out what the shell asked: the channel's and the helper's requests, the log.
fn carry(acts: Vec<Act>, channel: Option<&Feed>, helper: Option<&Feed>, log: &mut Log, mut engine: Option<&mut Engine>) {
    for act in acts {
        match act {
            Act::Channel(out) => {
                if out.path == "/v1/ui" {
                    if let (Some(engine), Some(state)) = (engine.as_deref_mut(), out.body.as_ref().and_then(|body| body.get("state"))) {
                        lumatv_render::silk_report::apply(engine, state);
                    }
                }
                if out.path == "/v1/ui" && log.host {
                    log.host_line(format_args!("[report] {}", out.body.as_ref().unwrap_or(&Value::Null)));
                }
                if out.path == "/v1/luna" {
                    let uri = out.body.as_ref().and_then(|v| v.get("uri")).and_then(Value::as_str).unwrap_or("");
                    let tag = out.body.as_ref().and_then(|v| v.get("tag")).and_then(Value::as_u64);
                    log.line(format_args!("[luna] {} tag={tag:?}", route(uri)));
                } else {
                    log.repeated(&format!("channel {} {}", out.method, route(&out.path)), format_args!("[channel] {} {}", out.method, route(&out.path)));
                }
                if let Some(c) = channel {
                    c.request(out);
                }
            }
            Act::Helper(out) => {
                log.repeated(&format!("helper {} {}", out.method, route(&out.path)), format_args!("[helper] {} {} tag={:?}", out.method, route(&out.path), out.tag));
                if let Some(h) = helper {
                    h.request(out);
                }
            }
            Act::Log(line) => log.line(format_args!("[log] {line}")),
        }
    }
}

#[cfg(feature = "heap-audit")]
#[global_allocator]
static HEAP_AUDIT: lumatv_ui::host::heapaudit::Audit = lumatv_ui::host::heapaudit::Audit;

fn main() {
    #[cfg(feature = "heap-audit")]
    lumatv_ui::host::heapaudit::arm();
    // Lowering a limit cannot fail.
    let _ = lumatv_ui::host::memory::no_core_dumps();
    lumatv_ui::host::memory::tune();
    let o = match parse() {
        Ok(o) => o,
        Err(e) => {
            diagnostic(11, format_args!("lumatv-ui: {e}"));
            std::process::exit(2);
        }
    };
    let result = if o.host { run_host(o) } else { run_set(o) };
    if let Err(e) = result {
        diagnostic(11, format_args!("lumatv-ui: {e}"));
        std::process::exit(1);
    }
}

/// While the engine's socket holds back part of a commit, the loop wakes this often to push it: nothing else wakes it for that.
/// Under load the compositor reads late: the apps grid's first frame took 112 to 524 ms (6 to 10 ms without load), sent only once
/// an unrelated message woke the loop.
const BACKLOG_PUSH: Duration = Duration::from_millis(2);

/// How long the loop may wait for its next message: until the shell's next timer, or a moment while a commit is held back.
fn wait_for(scene: &Scene, due: Option<u64>, now: u64) -> Duration {
    let timer = due.map_or(Duration::from_secs(5), |due| Duration::from_millis(due.saturating_sub(now).clamp(1, 5000)));
    if scene.wants_writable() { timer.min(BACKLOG_PUSH) } else { timer }
}

fn confirms_first_commit(first: Option<u64>, event: &SceneEvent) -> bool {
    matches!(event, SceneEvent::Frame { tag, .. } if first.is_some_and(|first| *tag >= first))
}

/// On the set: the engine's socket from the compositor, the channel and the helper over the loopback, the keys over the key socket.
fn run_set(o: Options) -> io::Result<()> {
    let mut log = Log { host: false, file: None, chatter: Chatter::default() };
    let fd: RawFd =
        std::env::var("LUMATV_UI_FD").ok().and_then(|s| s.parse().ok()).ok_or_else(|| io::Error::other("LUMATV_UI_FD names the engine's socket"))?;
    // SAFETY: the compositor handed this process the descriptor at its start and nothing else holds it.
    let stream = unsafe { <UnixStream as std::os::fd::FromRawFd>::from_raw_fd(fd) };
    std::fs::create_dir_all(&o.shm)?;
    let (scene, welcome, scene_events) = Scene::over_with(stream, SceneOptions { shm_dir: Some(o.shm.clone()), ..SceneOptions::default() })?;
    log.line(format_args!("engine: {}x{} at {} Hz", welcome.panel_width, welcome.panel_height, welcome.refresh_hz));
    let token = o.token_file.as_ref().and_then(|p| std::fs::read_to_string(p).ok()).map(|t| t.trim().to_string());
    let port = o.port.ok_or_else(|| io::Error::other("LUMATV_SHELL_PORT names the UI channel"))?;
    let (channel, channel_events) = Feed::start("channel", port, token, None)?;
    let (helper, helper_events) = Feed::start_following("helper", o.helper_port, None, HELPER_TOPICS)?;
    let (tx, rx) = mpsc::channel::<Msg>();
    forward(scene_events, tx.clone(), Msg::Scene, false);
    forward(channel_events, tx.clone(), Msg::Channel, false);
    forward(helper_events, tx.clone(), Msg::Helper, true);
    if let Some(kfd) = std::env::var("LUMATV_UI_KEYS_FD").ok().and_then(|s| s.parse::<RawFd>().ok()) {
        // SAFETY: as for the engine's socket.
        let keys = unsafe { keys::listen(kfd) }?;
        forward(keys, tx.clone(), Msg::Key, false);
    }
    for line in lumatv_ui::host::buttons::migrate(&o.data_dir) {
        log.line(format_args!("[buttons] {line}"));
    }
    let mut shell = make_shell(&o, scene)?;
    carry(shell.start(), Some(&channel), Some(&helper), &mut log, None);
    let mut first_commit = None;
    let mut frame_ready = false;
    const FRAME_READY_TAG: u64 = u64::MAX;
    let mut frame_acknowledged = false;
    let mut frame_in_flight = false;
    let mut frame_retry_at = Instant::now();
    // a message taken while looking for more of the helper's events: it is next
    let mut carried: Option<Msg> = None;
    loop {
        let now = now_ms();
        let timeout = wait_for(&shell.kit.ui.scene, shell.due_at(), now);
        match carried.take().map_or_else(|| rx.recv_timeout(timeout), Ok) {
            Ok(Msg::Scene(ev)) => {
                if !frame_ready && confirms_first_commit(first_commit, &ev) {
                    frame_ready = true;
                }
                shell.kit.ui.scene.observe(&ev);
                refused(&mut log, &ev);
            }
            Ok(Msg::Channel(ev)) => {
                if matches!(&ev, Event::Up(true)) {
                    frame_acknowledged = false;
                }
                if let Event::Answer { tag: FRAME_READY_TAG, status, .. } = &ev {
                    frame_in_flight = false;
                    frame_acknowledged = *status == 200;
                    frame_retry_at = Instant::now() + Duration::from_secs(5);
                    continue;
                }
                answer(&mut log, "channel", &ev);
                carry(shell.channel(&ev, now_ms()), Some(&channel), Some(&helper), &mut log, None);
            }
            Ok(Msg::Helper(ev)) => {
                // the helper's events that are waiting come with it, its topics as their latest values, and are drawn once (`Shell::helper_all`)
                let mut events = Vec::new();
                helper.expand(ev, &mut events);
                while let Ok(next) = rx.try_recv() {
                    match next {
                        Msg::Helper(more) => helper.expand(more, &mut events),
                        other => {
                            carried = Some(other);
                            break;
                        }
                    }
                }
                for ev in &events {
                    answer(&mut log, "helper", ev);
                }
                carry(shell.helper_all(&events, now_ms()), Some(&channel), Some(&helper), &mut log, None);
            }
            Ok(Msg::Key(KeyEvent::Closed)) => return Err(io::Error::other("the compositor closed the key socket")),
            Ok(Msg::Key(ev)) => carry(shell.key(&ev, now_ms()), Some(&channel), Some(&helper), &mut log, None),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return Err(io::Error::other("every feed ended")),
        }
        if frame_ready && !frame_acknowledged && !frame_in_flight && Instant::now() >= frame_retry_at {
            channel.request(Outbound { method: "POST", path: "/v1/frame-ready".into(), body: Some(json!({})), tag: Some(FRAME_READY_TAG), beside: false });
            frame_in_flight = true;
        }
        if shell.due_at().is_some_and(|due| now_ms() >= due) {
            carry(shell.tick(now_ms()), Some(&channel), Some(&helper), &mut log, None);
        }
        if let Some(atlas) = shell.kit.ui.text_atlas() {
            atlas.pump();
        }
        if shell.kit.ui.scene.wants_writable() {
            shell.kit.ui.scene.writer_ready().map_err(|e| io::Error::other(format!("the engine's socket: {e}")))?;
        }
        if shell.kit.ui.scene.has_pending() {
            match shell.kit.ui.try_commit() {
                Ok(Some(tag)) => { if first_commit.is_none() { first_commit = Some(tag); } }
                Ok(None) => {}
                Err(e) => return Err(io::Error::other(format!("the engine's socket: {e}"))),
            }
        }
        let now_ns = shell.kit.ui.scene.now_ns();
        shell.tidy(now_ns);
    }
}

/// `rows` are RGBA from the bottom row up, premultiplied: written top row first, over black, which is what the screen shows.
fn write_png(path: &std::path::Path, width: u32, height: u32, rows: &[u8]) -> io::Result<()> {
    let mut rgba = Vec::with_capacity(rows.len());
    for y in (0..height as usize).rev() {
        let row = &rows[y * width as usize * 4..(y + 1) * width as usize * 4];
        for px in row.chunks_exact(4) {
            rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
        }
    }
    let file = std::fs::File::create(path)?;
    let mut encoder = png::Encoder::new(io::BufWriter::new(file), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().and_then(|mut w| w.write_image_data(&rgba)).map_err(io::Error::other)
}

fn read_png(path: &std::path::Path) -> io::Result<(u32, u32, Vec<u8>)> {
    let decoder = png::Decoder::new(io::BufReader::new(std::fs::File::open(path)?));
    let mut reader = decoder.read_info().map_err(io::Error::other)?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).map_err(io::Error::other)?;
    let bytes = &buf[..info.buffer_size()];
    let rgba: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => bytes.to_vec(),
        png::ColorType::Rgb => bytes.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        png::ColorType::Grayscale => bytes.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::GrayscaleAlpha => bytes.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        other => return Err(io::Error::other(format!("png colour type {other:?}"))),
    };
    Ok((info.width, info.height, rgba))
}

/// A host run: the engine in this process on Mesa, the shell against the stand-in channel or a script, PNGs on demand.
fn run_host(o: Options) -> io::Result<()> {
    // SAFETY: nothing else in this process reads the environment while it is set.
    unsafe { std::env::set_var("LIBGL_ALWAYS_SOFTWARE", "1") };
    if let Some(ms) = o.clock {
        lumatv_ui::host::set_clock(ms);
    }
    let mut log = Log { host: true, file: o.log.as_ref().and_then(|p| std::fs::File::create(p).ok()), chatter: Chatter::default() };
    std::fs::create_dir_all(&o.shm)?;
    let (width, height) = (1920u32, 1080u32);
    let gles = Gles::software_pbuffer(c"libEGL.so.1", width, height)?;
    log.line(format_args!("GL: {}", gles.describe()));
    let (mut engine, app_end) = Engine::new(
        gles,
        HostConfig {
            width,
            height,
            refresh_hz: o.refresh_hz,
            shm_dir: o.shm.clone(),
            direct: false,
            gpu_sync: false,
            idle_trim: false,
            pages: 3,
            reference: o.reference,
            blit: true,
            external: false,
            system_z: o.system_z,
        },
    )?;
    let (scene, _welcome, scene_events) = Scene::over_with(app_end, SceneOptions { shm_dir: Some(o.shm.clone()), ..SceneOptions::default() })?;
    engine.finish_handshake()?;
    let mut shell = make_shell(&o, scene)?;
    // a still of video (or Home) behind everything: what the system layer is drawn over
    let _backdrop = match &o.backdrop {
        Some(path) => {
            let (w, h, rgba) = read_png(path)?;
            let mut layer = shell.kit.ui.scene.image(w, h, 0, compositor_protocol::Props::at(0.0, 0.0))?;
            let pixels = layer.pixels_mut();
            for (dst, src) in pixels.chunks_exact_mut(4).zip(rgba.chunks_exact(4)) {
                let a = u32::from(src[3]);
                dst[0] = (u32::from(src[0]) * a / 255) as u8;
                dst[1] = (u32::from(src[1]) * a / 255) as u8;
                dst[2] = (u32::from(src[2]) * a / 255) as u8;
                dst[3] = src[3];
            }
            layer.damage(None);
            Some(layer)
        }
        None => None,
    };
    let (tx, rx) = mpsc::channel::<Msg>();
    forward(scene_events, tx.clone(), Msg::Scene, false);
    let channel = match o.port {
        Some(port) => {
            let token = o.token_file.as_ref().and_then(|p| std::fs::read_to_string(p).ok()).map(|t| t.trim().to_string());
            let (feed, events) = Feed::start("channel", port, token, None)?;
            forward(events, tx.clone(), Msg::Channel, false);
            Some(feed)
        }
        None => None,
    };
    let helper = match o.port {
        Some(_) => {
            let (feed, events) = Feed::start_following("helper", o.helper_port, None, HELPER_TOPICS)?;
            forward(events, tx.clone(), Msg::Helper, true);
            Some(feed)
        }
        None => None,
    };
    carry(shell.start(), channel.as_ref(), helper.as_ref(), &mut log, Some(&mut engine));

    // The harness's own time (`--virtual`): a turn of the loop is one refresh, whatever the host's speed. A loaded host (or Mesa at 120 Hz)
    // otherwise folds several refreshes' motion into one frame, which draws more than any frame of the set does.
    let refresh_ns = (1e9 / f64::from(o.refresh_hz)) as u64;
    let virtual_ns = o.virtual_clock.then(|| std::rc::Rc::new(std::cell::Cell::new(lumatv_render::now_ns())));
    let epoch = (now_ms(), virtual_ns.as_ref().map_or(0, |v| v.get()));
    if let Some(vt) = &virtual_ns {
        lumatv_ui::host::set_virtual_ms(epoch.0);
        let vt = std::rc::Rc::clone(vt);
        shell.kit.ui.scene.set_clock(move || vt.get(), 0);
    }
    let clock_ns = || virtual_ns.as_ref().map_or_else(lumatv_render::now_ns, |v| v.get());

    let started = Instant::now();
    // A scripted step is given its own time (`t0 + ms`), not the clock's: on a loaded host a long frame lets several steps pile up and
    // run back to back, and a hold (OK down, then up 900 ms later by the script) must still be a hold to the models.
    let t0 = now_ms();
    let elapsed = |t0: u64| now_ms().saturating_sub(t0);
    let mut script: Vec<(u64, Step)> = Vec::new();
    for (ms, topic, doc) in o.pushes.clone() {
        script.push((ms, Box::new(move |s, _, _| s.channel(&Event::Topic { topic, data: doc }, t0 + ms))));
    }
    for (ms, tag, doc) in o.lunas.clone() {
        script.push((ms, Box::new(move |s, _, _| s.channel(&Event::Topic { topic: "luna".into(), data: json!({"tag": tag, "payload": doc}) }, t0 + ms))));
    }
    for (ms, topic, doc) in o.helpers.clone() {
        script.push((
            ms,
            Box::new(move |s, _, _| {
                let mut acts = s.helper(&Event::Up(true), t0 + ms);
                acts.extend(s.helper(&Event::Topic { topic, data: doc }, t0 + ms));
                acts
            }),
        ));
    }
    for (ms, tag, status, body) in o.fetches {
        script.push((ms, Box::new(move |s, _, _| s.helper(&Event::Answer { tag, status, body }, t0 + ms))));
    }
    for (ms, what) in o.evals.clone() {
        #[cfg(feature = "heap-audit")]
        let shm = o.shm.clone();
        script.push((ms, Box::new(move |s, _engine, log| {
            #[cfg(feature = "heap-audit")]
            if let Some(label) = what.strip_prefix("heap-") {
                // `heap-LABEL`: the live bytes by stack (`host/heapaudit.rs`), with what the engine holds on the GPU.
                // the layers' pixel files (tmpfs on the set): how many, their sizes, and what the file system has allocated to them
                let layers = std::fs::read_dir(&shm).into_iter().flatten().flatten().filter_map(|e| e.metadata().ok()).fold((0u64, 0u64, 0u64), |(n, len, blocks), m| {
                    (n + 1, len + m.len(), blocks + std::os::unix::fs::MetadataExt::blocks(&m) * 512)
                });
                let extra = format!("# gpu_bytes {}\n# gpu_census {}\n# shm_files {} {} {}\n", _engine.gpu_bytes(), _engine.gpu_census(), layers.0, layers.1, layers.2);
                if let Err(e) = lumatv_ui::host::heapaudit::dump(label, &extra) {
                    log.host_line(format_args!("[heap] {label}: {e}"));
                }
                return Vec::new();
            }
            let v = match what.as_str() {
                "geometry" => s.geometry(),
                "lint" => s.lint(),
                "report" => s.report(),
                "volume" => s.debug(),
                "home" => s.home().state(),
                "atlas" => json!({"settled": s.kit.ui.glyph_text_settled(), "crowded": s.kit.ui.text_atlas_crowded(), "pictures": s.kit.ui.text_pictures, "fallbacks": s.kit.ui.glyph_text_fallbacks}),
                _ => s.state(),
            };
            log.host_line(format_args!("[eval] {v}"));
            Vec::new()
        })));
    }
    for (ms, event) in o.keys.clone() {
        script.push((ms, Box::new(move |s, _, _| s.key(&event, t0 + ms))));
    }
    for (ms, path) in o.snaps.clone() {
        script.push((
            ms,
            Box::new(move |_, engine, log| {
                let rows = engine.read_window();
                match write_png(&path, width, height, &rows) {
                    Ok(()) => log.line(format_args!("shot {}", path.display())),
                    Err(e) => log.line(format_args!("shot {} failed: {e}", path.display())),
                }
                Vec::new()
            }),
        ));
    }
    script.sort_by_key(|(ms, _)| *ms);
    let mut frames_marks = o.frames.clone();
    frames_marks.sort_by_key(|(ms, _)| *ms);

    let mut drawn: u64 = 0;
    let mut gpu_total: u64 = 0;
    let mut gpu_max: u32 = 0;
    let mut px_total: u64 = 0;
    let mut mismatched: u64 = 0;
    let mut cpu_total: u64 = 0;
    let mut first_frame_ms: Option<u64> = None;
    let mut last_present_ns: u64 = 0;
    let mut pending_frame = true;
    // what the shell did since the last frame (the keys, pushes and ticks it took in, and the commit it made of them): the UI process's side of a frame
    let mut ui_us: u64 = 0;
    while elapsed(t0) < o.wait_ms {
        let now = elapsed(t0);
        // the script's next step, the shell's timers and the next frame decide how long to wait
        let mut deadline = o.wait_ms.min(script.first().map_or(u64::MAX, |(ms, _)| *ms));
        if let Some(due) = shell.due_at() {
            deadline = deadline.min(due.saturating_sub(t0));
        }
        if let Some((ms, _)) = frames_marks.first() {
            deadline = deadline.min(*ms);
        }
        let demand = engine.demand();
        let animating = matches!(demand, Demand::EveryRefresh) || pending_frame || engine.has_commits() || engine.redraw_wanted();
        let timeout = if animating { Duration::from_millis(1) } else { Duration::from_millis(deadline.saturating_sub(now).clamp(1, 50)) };
        // On the harness's own time the loop does not wait: it takes what the engine and the feeds sent in the turn before.
        let mut inbox = Vec::new();
        let wait = if virtual_ns.is_some() { Duration::from_micros(300) } else { timeout };
        let mut closed = false;
        loop {
            match rx.recv_timeout(wait) {
                Ok(msg) => inbox.push(msg),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => break,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    closed = true;
                    break;
                }
            }
            if virtual_ns.is_none() {
                break;
            }
        }
        // the helper's events that follow one another go to the shell together and are drawn once (`Shell::helper_all`); the rest come in their order
        let mut helpers: Vec<Event> = Vec::new();
        for msg in inbox.into_iter().map(Some).chain([None]) {
            if let Some(Msg::Helper(ev)) = msg {
                match &helper {
                    Some(feed) => feed.expand(ev, &mut helpers),
                    None => helpers.push(ev),
                }
                continue;
            }
            if !helpers.is_empty() {
                let events = std::mem::take(&mut helpers);
                for ev in &events {
                    answer(&mut log, "helper", ev);
                }
                carry(timed(&mut ui_us, || shell.helper_all(&events, now_ms())), channel.as_ref(), helper.as_ref(), &mut log, Some(&mut engine));
            }
            match msg {
                Some(Msg::Scene(ev)) => {
                    shell.kit.ui.scene.observe(&ev);
                    refused(&mut log, &ev);
                }
                Some(Msg::Channel(ev)) => { answer(&mut log, "channel", &ev); carry(timed(&mut ui_us, || shell.channel(&ev, now_ms())), channel.as_ref(), helper.as_ref(), &mut log, Some(&mut engine)); }
                Some(Msg::Key(ev)) => carry(timed(&mut ui_us, || shell.key(&ev, now_ms())), channel.as_ref(), helper.as_ref(), &mut log, Some(&mut engine)),
                Some(Msg::Helper(_)) | None => {}
            }
        }
        if closed {
            break;
        }
        while script.first().is_some_and(|(ms, _)| elapsed(t0) >= *ms) {
            let (_, step) = script.remove(0);
            let acts = timed(&mut ui_us, || step(&mut shell, &mut engine, &mut log));
            carry(acts, channel.as_ref(), helper.as_ref(), &mut log, Some(&mut engine));
        }
        while frames_marks.first().is_some_and(|(ms, _)| elapsed(t0) >= *ms) {
            let (_, label) = frames_marks.remove(0);
            log.line(format_args!("[frames] {label} {drawn}"));
        }
        if shell.due_at().is_some_and(|due| now_ms() >= due) {
            carry(timed(&mut ui_us, || shell.tick(now_ms())), channel.as_ref(), helper.as_ref(), &mut log, Some(&mut engine));
        }
        if let Some(atlas) = shell.kit.ui.text_atlas() {
            timed(&mut ui_us, || atlas.pump());
        }
        if shell.kit.ui.scene.has_pending() {
            timed(&mut ui_us, || shell.kit.ui.try_commit())?;
        }
        if engine.pump()?.closed {
            return Err(io::Error::other("the scene closed"));
        }
        let now_ns = clock_ns();
        // as the compositor does: a large commit is taken in as it arrives, not in the frame that shows it
        engine.take_in_ahead(now_ns);
        let due = match engine.demand() {
            Demand::EveryRefresh => true,
            Demand::At(at) => now_ns >= at,
            Demand::Idle => false,
        };
        if pending_frame || engine.has_commits() || engine.redraw_wanted() || due {
            let why = if pending_frame { "first".to_string() } else if engine.has_commits() { format!("commit[{}]", engine.waiting_summary()) } else if engine.redraw_wanted() { "redraw".to_string() } else if matches!(engine.demand(), Demand::EveryRefresh) { "animation".to_string() } else { "step".to_string() };
            pending_frame = false;
            let cost = engine.draw(now_ns);
            engine.gles().finish();
            // a window's swap waits for the next refresh: so does this, to the panel's grid (on the harness's own time it is the turn's)
            if virtual_ns.is_none() {
                let next = last_present_ns + refresh_ns;
                if next > lumatv_render::now_ns() {
                    std::thread::sleep(Duration::from_nanos(next - lumatv_render::now_ns()));
                }
            }
            let presented = clock_ns();
            last_present_ns = presented;
            engine.frame_done(presented, &cost);
            drawn += 1;
            gpu_total += u64::from(cost.gpu_us);
            cpu_total += u64::from(cost.cpu_us);
            gpu_max = gpu_max.max(cost.gpu_us);
            px_total += cost.region_px;
            if cost.mismatch_px > 0 {
                mismatched += 1;
                log.line(format_args!("[mismatch] frame {drawn} at {} ms: {} px differ from the frame drawn whole", elapsed(t0), cost.mismatch_px));
            }
            if first_frame_ms.is_none() && drawn > 1 {
                first_frame_ms = Some(elapsed(t0));
            }
            if o.log.is_some() {
                log.line(format_args!("[frame] {drawn} at {} ms: damage {} px, drew {} px in {} rects ({:.1} %), layers {} culled {} cpu {} us gpu {} us backdrops {} ({} us) floor {} px apply {} us ui {ui_us} us place {} us plan {} us draw {} us damage {} us step {} us finish {} us scope {} us x{} calls {}/{}/{}/{}/{}/{} why {why} scene {}{}{}{}",
                elapsed(t0),
                cost.damage_px,
                cost.region_px,
                cost.rects,
                cost.region_px as f64 / 20736.0,
                cost.layers,
                cost.culled,
                cost.cpu_us,
                cost.gpu_us,
                cost.backdrops,
                cost.backdrop_us,
                cost.floor_px,
                cost.apply_us,
                cost.place_us,
                cost.plan_us,
                cost.draw_us,
                cost.damage_us,
                cost.step_us,
                cost.finish_us,
                cost.scope_us,
                cost.scopes,
                cost.calls.draws,
                cost.calls.uniforms,
                cost.calls.programs,
                cost.calls.binds,
                cost.calls.states,
                cost.calls.skipped,
                engine.layers(),
                cost.gl_error.map_or(String::new(), |e| format!(" GL error {e:#x}")),
                if cost.kept { " kept" } else { "" },
                if cost.moving { " moving" } else { "" }));
            }
            ui_us = 0;
            engine.tidy();
            shell.tidy(now_ns);
        } else {
            // Commits that show nothing by themselves (atlas chunks, layers made ahead) are applied without a frame, and the upload
            // work they leave is done now: `tidy_more` only says what the last tidy left over.
            let had = engine.has_waiting();
            engine.apply_waiting(now_ns);
            if had || engine.tidy_more() {
                engine.tidy();
            }
        }
        if let Some(vt) = &virtual_ns {
            vt.set(vt.get() + refresh_ns);
            lumatv_ui::host::set_virtual_ms(epoch.0 + (vt.get() - epoch.1) / 1_000_000);
        }
    }
    log.line(format_args!("RESULT frames {drawn} in {:.1} s, gpu mean {} us max {} us, cpu mean {} us, drew {:.1} % of the panel per frame, text pictures {}, glyph fallbacks {}, frames differing from whole {mismatched}",
    started.elapsed().as_secs_f64(),
    gpu_total.checked_div(drawn).unwrap_or(0),
    gpu_max,
    cpu_total.checked_div(drawn).unwrap_or(0),
    (px_total as f64 / drawn.max(1) as f64) / 20736.0,
    shell.kit.ui.text_pictures,
    shell.kit.ui.glyph_text_fallbacks));
    Ok(())
}

#[cfg(test)]
mod readiness_tests {
    use super::*;

    #[test]
    fn receipt_must_cover_a_successfully_submitted_commit() {
        let frame = |tag| SceneEvent::Frame { tag, presented_ns: 1, render_us: 0, missed: 0, backdrops: 0, gpu_mhz: 0, captures: 0, uploaded_bytes: 0, quality: 0 };
        assert!(!confirms_first_commit(None, &frame(10)));
        assert!(!confirms_first_commit(Some(11), &frame(10)));
        assert!(confirms_first_commit(Some(11), &frame(11)));
        assert!(confirms_first_commit(Some(11), &frame(12)));
    }

    #[test]
    fn a_commit_the_socket_holds_back_keeps_the_wait_short_until_it_has_gone_out() {
        use compositor_protocol::{PROTOCOL_VERSION, Props, Request, Rgba, read_frame, write_frame};
        use std::os::fd::AsRawFd;
        let (app, mut comp) = UnixStream::pair().unwrap();
        // a small send buffer, so that one commit fills it while the compositor is not reading
        let small: libc::c_int = 4096;
        // SAFETY: a socket this test owns and an int option of the right size.
        let set = unsafe {
            libc::setsockopt(app.as_raw_fd(), libc::SOL_SOCKET, libc::SO_SNDBUF, (&raw const small).cast(), size_of::<libc::c_int>() as libc::socklen_t)
        };
        assert_eq!(set, 0);
        let server = std::thread::spawn(move || {
            read_frame::<Request>(&mut comp, &mut Vec::new()).unwrap();
            let welcome = SceneEvent::Welcome { version: PROTOCOL_VERSION, panel_width: 1920, panel_height: 1080, refresh_hz: 120.0, smooth_first_full: true, clip_radius: true };
            write_frame(&mut comp, &welcome).unwrap();
            comp
        });
        let (scene, _, _events) = Scene::over(app).unwrap();
        let mut comp = server.join().unwrap();
        let _shapes: Vec<_> =
            (0..400).map(|z| scene.shape(8, 8, z, ui::components::plate::solid(Rgba(1, 2, 3, 255), 0.0), Props::at(0.0, 0.0))).collect();
        scene.try_commit().unwrap();
        assert!(scene.wants_writable());
        assert_eq!(wait_for(&scene, None, 0), BACKLOG_PUSH);
        let compositor = std::thread::spawn(move || {
            let mut buf = Vec::new();
            while !matches!(read_frame::<Request>(&mut comp, &mut buf).unwrap(), Some(Request::Commit { .. })) {}
            comp
        });
        while scene.wants_writable() {
            scene.writer_ready().unwrap();
            std::thread::yield_now();
        }
        compositor.join().unwrap();
        assert_eq!(wait_for(&scene, Some(40), 0), Duration::from_millis(40));
    }
}
