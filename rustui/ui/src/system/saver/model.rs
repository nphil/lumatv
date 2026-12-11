//! The screensaver's model: when it is up, what tvpower asks it, when it moves and dims, and what it does on a key (`Screensaver.qml` and
//! `SaverVote.qml`, case for case).
//!
//! **When it is up.** `active` is the owner's saver not being off and either a preview (`forced`), LG's power state `Screen Saver` (LG's saver
//! was started anyway, before the vote was taken: this one is drawn above it) or `owned`: tvpower asked whether LG's saver may start, the
//! answer was no (the power state stays `Active`, LG's saver is never started) and nothing on the screen forbids drawing (`can_draw`: a video
//! that plays in any app, LumaTV's live view, a cover over Home). A video that is paused is a picture that stays still and does not forbid it: an
//! app left paused gets the saver at the next question, and the first key ends it with the app still on its paused frame. It is up over Home and
//! over any app alike. Ownership ends on a key, a pointer that moves more than a few pixels, another app (or Home) coming to the front, a video
//! starting (or a paused one playing again), the TV switched off or the owner turning the saver off.
//!
//! **The vote.** While the shell runs, the model is on tvpower's two screen-saver lists, `/power2` and `/power`, with
//! `registerScreenSaverRequest {clientName, subscribe: true}`, asks again when a list has not taken it (3 s, five times, then once a minute)
//! and answers every question no: LG's saver never starts under LumaTV, and LumaTV's saver decides for itself. tvpower asks when LG's
//! screen-saver idle timer runs out, which the compositor runs at the owner's Screensaver after (`screensaver.afterMin`). Nothing here is a setting of the TV: the subscription is the
//! client's connection, so a shell that is not running (LumaTV stopped, the Home-hold escape) leaves LG's saver as it always was.
//!
//! **A key.** Any key while it is up asks the TV to turn the screen on when LG's state is `Screen Saver` (or a preview), and ends the saver when
//! it is the only one; the key does nothing else. **Standby** after `standbyHours` up, counted from the last time anything was heard (never a
//! wake from standby: the panel is not left on a picture overnight, and it is not lit again by the saver). **Sound** keeps the TV on: while
//! the media server lists a pipeline of an app that holds an audio decoder or a sound output (`getActivePipelines`, asked every
//! [`SOUND_MS`] while the saver is up, the same test as the helper's `app_priority`) the saver stays but the countdown starts again, so
//! that music behind the saver is not cut. Not an app that the media server says is paused (`getForegroundAppInfo`, asked with it, as the
//! compositor reads it for the panel): a player left paused keeps its decoder loaded and would otherwise hold the TV on for good. An app it
//! does not list (it names the foreground app's pipelines only) counts as before. An answer that does not come or is not a list is no
//! information, and the countdown runs as if nothing sounded.
//!
//! **A hold of Up or Down** while it is up is not a key that wakes it: it changes the pace of the glide for as long as it is held (faster for
//! Up, slower for Down), and the pace stays where it was left until the saver ends. A tap of either, and any other key, wakes it as always.
//! The hold does not count as anything heard, so the standby countdown is not started again by it: a held key cannot keep the TV on all night.
//!
//! The block's own timeline is here too, so that it is a model and a test: the glide that bounces it off the screen's edges ([`look::Glide`])
//! as one straight run at a time, and the dim.

use super::look::{self, Config, Rng};
use crate::kit::screen::{Effect, Input};
use serde_json::{Value, json};

const TVPOWER: &str = "luna://com.webos.service.tvpower";
const LISTS: [&str; 2] = ["/power2", "/power"];
const TAG_SUB: [u64; 2] = [0x5359_0010, 0x5359_0011];
const TAG_WAKE: u64 = 0x5359_0020;
const TAG_STANDBY: u64 = 0x5359_0021;
const TAG_SOUND: u64 = 0x5359_0022;
const TAG_MEDIA: u64 = 0x5359_0023;
const PIPELINES: &str = "luna://com.webos.media/getActivePipelines";
const MEDIA: &str = "luna://com.webos.media/getForegroundAppInfo";
/// How often the media server is asked whether an app holds sound while the saver is up and a standby is waiting.
pub const SOUND_MS: u64 = 30_000;
/// The answers to tvpower's questions: one tag each, in a ring.
const TAG_ANSWER: u64 = 0x5359_0100;
const ANSWER_RING: u64 = 64;
/// A list that has not taken the subscription is asked again after this long, this many times, then once in `RETRY_SLOW_MS`.
pub const RETRY_MS: u64 = 3000;
pub const RETRY_FAST: u32 = 5;
pub const RETRY_SLOW_MS: u64 = 60_000;
/// A pointer that moves more than this many pixels from where it was when the saver came up wakes it.
pub const POINTER_MOVE: f32 = 12.0;
/// How often the dim is looked at (it changes in steps far smaller than this).
pub const LOOK_MS: u64 = 5000;
/// A hold that has not been heard of (no repeat) for this long, when repeats were coming, is taken as released (the remote slept, the focus
/// went): the pace is kept and no more is changed.
pub const LOST_MS: u64 = 2000;
/// The longest a hold changes the pace for, from the press, whatever else.
pub const HOLD_CAP_MS: u64 = 30_000;
/// The pointer does not wake the saver while Up or Down is held and for this long after: a hand that holds the Magic Remote shakes it.
pub const POINTER_QUIET_MS: u64 = 500;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Sub {
    tag: Option<u64>,
    live: bool,
    fails: u32,
}

/// The straight run the block is on, between two bounces: the compositor flies it from `from` to `to` at a steady pace and the surface looks
/// again at `until` (ms, on the clock of `update`), by when the block is `level` bright.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Run {
    pub from: (f32, f32),
    pub to: (f32, f32),
    pub until: u64,
    pub level: f32,
}

/// Where an Up or Down held while the saver is up has got to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hold {
    /// Down, and not yet for as long as a hold takes: released before that it is a tap, and wakes.
    Pending,
    /// A hold: the pace changes at `next`, and again every [`look::STEP_MS`].
    Ramping { next: u64 },
    /// A hold that no longer changes the pace (the cap, or no repeat for a while).
    Spent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Held {
    /// Up (faster) or Down (slower).
    faster: bool,
    since: u64,
    /// The press, or the last repeat of it.
    last: u64,
    /// Whether the remote's repeats are coming (they are not on every remote).
    repeats: bool,
    state: Hold,
}

/// What the surface draws.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub up: bool,
    /// The block's brightness of its first, from the dim.
    pub level: f32,
    /// The block's top-left corner now, between pixels.
    pub pos: (f32, f32),
    /// When the glide begins: until the black has come in the block holds still.
    pub glide_at: u64,
    /// The run the block is on, once the glide has begun (none for a block with no room to move in).
    pub run: Option<Run>,
    /// The panel carries the dim, so the block is drawn at its first brightness.
    pub carry: bool,
    /// Counts the changes of the glide's pace: a run in the air is sent again when it moves.
    pub pace: u32,
    pub cap: f32,
    pub glance: bool,
    pub reduced: bool,
}

pub struct Saver {
    cfg: Config,
    client: String,
    // what the channel and the helper say
    home_front: bool,
    /// The foreground app as the channel last said: a different one ends an owned saver.
    front: String,
    /// Something full screen is over Home (the `covered` of the foreground topic; with an app in front it is always true).
    covered: bool,
    /// A video is moving on the display (the compositor's `playing` topic: an app's pipeline the media server says plays, a sink of `videooutputd` of
    /// an app it does not list, one of LumaTV's own windows). A paused one is not: it is a picture that stays still, and the saver covers it.
    video: bool,
    /// The shell's own live view is up (the Cameras viewer, the camera pop-up): its picture is not the compositor's to see.
    live_view: bool,
    power_state: String,
    tv_on: bool,
    forced: bool,
    owned: bool,
    // the vote
    subs: [Sub; 2],
    voting: bool,
    retry_at: Option<u64>,
    asked: u32,
    answers: u64,
    last_refusal: String,
    // the timeline
    up_since: Option<u64>,
    /// Where on its path the block starts, as fractions of a cycle of each axis.
    phase: (f32, f32),
    /// The glide's speed as a multiple of the default; Up and Down held change it, and it is the default again for each time up.
    pace: f64,
    pace_changes: u32,
    held: Option<Held>,
    /// The pointer does not wake the saver before this time (after a hold).
    quiet_until: u64,
    rng: Rng,
    look_at: u64,
    standby_sent: bool,
    /// When the media server last listed an app holding sound that it does not say is paused, while the saver was up; the standby countdown runs
    /// from it.
    sound_at: Option<u64>,
    /// When the media server is next asked.
    sound_poll_at: u64,
    /// What this poll's two questions have answered: the apps holding sound, and the apps whose pipelines are all paused.
    sound_holders: Option<Vec<String>>,
    sound_still: Option<Vec<String>>,
    screen: (f32, f32),
    block: (f32, f32),
    pointer: Option<(f32, f32)>,
    /// The helper's count of requests to wake the screen; `None` until the first document.
    wake_seen: Option<u64>,
    /// The volume and mute as the `audio` topic last said: a change while the saver is up is a volume key (the compositor takes those keys
    /// itself), and the bar it shows is under the saver, so the saver ends.
    audio: Option<(Option<i64>, Option<bool>)>,
    redraw: bool,
    /// The compositor says the panel's own light carries the dim (`paneldim` topic, `carry`): the block is drawn at its first brightness and the
    /// dim over time is [`Saver::state`]'s `level`, which the compositor asks of the panel. Without it the saver dims its own picture.
    panel_carry: bool,
    /// The dim's level as last looked at (every [`LOOK_MS`]), of the first brightness.
    level: f32,
}

/// The apps the media server's `getActivePipelines` lists holding an audio decoder (`ADEC`) or a sound output (`MAIN_SOUND`, `SUB_SOUND`): the
/// helper's test for a perceptible app (`app_priority/lg.rs` `playing`). Empty when the answer is not a list (the call was refused).
fn sound_holders(reply: &Value) -> Vec<String> {
    let Some(list) = reply.as_array() else {
        return Vec::new();
    };
    list.iter()
        .filter(|p| {
            p.get("resource").and_then(Value::as_array).is_some_and(|rs| {
                rs.iter().filter_map(|r| r.get("resource")?.as_str()).any(|r| r == "ADEC" || r.ends_with("_SOUND"))
            })
        })
        .filter_map(|p| p.get("currentAppId")?.as_str().filter(|id| !id.is_empty()).map(str::to_string))
        .collect()
}

/// The apps the media server's `getForegroundAppInfo` lists with every media pipeline paused, loaded without being started or unloaded: what the
/// compositor reads for the panel (`vwin::Media`; TV 2026-12-10, Marquee). Any other state, or one not known, is playing. Empty when the answer has
/// no list (the call was refused), and for an app it does not list (it lists the foreground app's pipelines only).
fn still_apps(reply: &Value) -> Vec<String> {
    let Some(list) = reply.get("foregroundAppInfo").and_then(Value::as_array) else {
        return Vec::new();
    };
    let media = || list.iter().filter(|e| e.get("type").and_then(Value::as_str) == Some("media")).filter_map(|e| Some((e.get("appId")?.as_str()?, e)));
    let moving = |e: &Value| !matches!(e.get("playState").and_then(Value::as_str), Some("paused" | "loaded" | "unloaded"));
    let mut still: Vec<String> = Vec::new();
    for (app, _) in media() {
        if !still.iter().any(|s| s == app) && media().filter(|(a, _)| *a == app).all(|(_, e)| !moving(e)) {
            still.push(app.to_string());
        }
    }
    still
}

impl Saver {
    pub fn new(cfg: Config, client: &str, seed: u64) -> Self {
        Self {
            cfg,
            client: client.to_string(),
            home_front: false,
            front: String::new(),
            covered: false,
            video: false,
            live_view: false,
            power_state: String::new(),
            tv_on: true,
            forced: false,
            owned: false,
            subs: [Sub::default(); 2],
            voting: false,
            retry_at: None,
            asked: 0,
            answers: 0,
            last_refusal: String::new(),
            up_since: None,
            phase: (0.36, 0.58),
            pace: 1.0,
            pace_changes: 0,
            held: None,
            quiet_until: 0,
            rng: Rng::new(seed),
            look_at: 0,
            standby_sent: false,
            sound_at: None,
            sound_poll_at: 0,
            sound_holders: None,
            sound_still: None,
            screen: (1920.0, 1080.0),
            block: (900.0, 540.0),
            pointer: None,
            wake_seen: None,
            audio: None,
            redraw: false,
            panel_carry: false,
            level: 1.0,
        }
    }

    pub fn config(&self) -> &Config {
        &self.cfg
    }

    /// A new theme: the owner may have turned the saver off or taken LG's back.
    pub fn set_config(&mut self, cfg: Config, now: u64) -> Vec<Effect> {
        self.cfg = cfg;
        let mut out = Vec::new();
        self.settle(now, &mut out);
        out
    }

    /// The screen and the block it moves (the tight bounds of what is drawn), in pixels. `shift` is how far the block's corner moved in the
    /// picture since the last time (the words changed): it keeps its place and its way, kept inside the screen, and does not jump.
    pub fn set_geometry(&mut self, screen: (f32, f32), block: (f32, f32), shift: (f32, f32), now: u64) {
        if let Some(since) = self.up_since {
            let t = now.saturating_sub(since + u64::from(look::FADE_IN_MS)) as f64;
            self.phase = look::Glide::new(self.screen, self.block, self.phase).paced(self.pace).phase_after(t, screen, block, shift, self.pace);
        }
        self.screen = screen;
        self.block = block;
    }

    /// A preview: shown without LG's power state (Settings' button, the harness).
    pub fn force(&mut self, on: bool, now: u64) -> Vec<Effect> {
        self.forced = on;
        let mut out = Vec::new();
        self.settle(now, &mut out);
        out
    }

    // ---- what is true now -----------------------------------------------------------------------------------------------------------

    /// The owner's saver is on (`style` is not off).
    fn takes_over(&self) -> bool {
        !self.cfg.off
    }

    /// Whether this saver may draw over what is on the screen: not over a video that plays (of any app or of LumaTV's), not over a live view of LumaTV's,
    /// and not over Home under a cover. tvpower's question is answered no there all the same; nothing takes the screen. LG's confirmed
    /// `Screen Saver` state is drawn whatever this says.
    fn can_draw(&self) -> bool {
        !self.video && !self.live_view && !(self.home_front && self.covered)
    }

    fn active(&self) -> bool {
        !self.cfg.off && (self.forced || self.power_state == "Screen Saver" || self.owned)
    }

    pub fn up(&self) -> bool {
        self.tv_on && self.active()
    }

    /// LG's own state is the saver's (a key must ask the TV to turn the screen on), or this is a preview.
    fn lg(&self) -> bool {
        self.power_state == "Screen Saver" || self.forced
    }

    /// The saver is up with a standby still to come (and the media server still to be asked about sound).
    fn standby_waits(&self) -> bool {
        self.up_since.is_some() && self.cfg.standby_ms > 0 && !self.standby_sent
    }

    /// Where the standby countdown starts: when the saver came up, or the last time an app held sound.
    fn quiet_since(&self, up_since: u64) -> u64 {
        up_since.max(self.sound_at.unwrap_or(0))
    }

    // ---- input ------------------------------------------------------------------------------------------------------------------

    pub fn update(&mut self, input: &Input, now: u64) -> Vec<Effect> {
        let mut out = Vec::new();
        match input {
            Input::Topic { topic, data } if topic == "foreground" => {
                let home = data.get("home").and_then(Value::as_bool) == Some(true);
                let app = data.get("app").and_then(Value::as_str).unwrap_or("");
                // the saver came up over what was in front; something else in front is a new picture
                if home != self.home_front || app != self.front {
                    self.owned = false;
                    self.home_front = home;
                    self.front = app.to_string();
                }
                self.covered = data.get("covered").and_then(Value::as_bool) == Some(true);
            }
            Input::Topic { topic, data } if topic == "playing" => {
                self.video = data.get("video").and_then(Value::as_bool) == Some(true);
            }
            // the Home key is the compositor's own and does not come over the key socket: it is told as a topic, and ends the saver
            Input::Topic { topic, .. } if topic == "homekey" && self.up() => self.wake(now, &mut out),
            Input::Topic { topic, data } if topic == "paneldim" => {
                let carry = data.get("carry").and_then(Value::as_bool) == Some(true);
                if carry != self.panel_carry {
                    self.panel_carry = carry;
                    self.redraw = true;
                }
            }
            Input::Topic { topic, data } if topic == "audio" => {
                if let Some(v) = data.get("volumeStatus") {
                    let heard = (v.get("volume").and_then(Value::as_i64), v.get("muteStatus").and_then(Value::as_bool));
                    let changed = self.audio.is_some_and(|was| was != heard);
                    self.audio = Some(heard);
                    if changed && self.up() {
                        self.wake(now, &mut out);
                    }
                }
            }
            Input::Helper { topic, data } if topic == "screen" => {
                self.power_state = data.get("state").and_then(Value::as_str).unwrap_or("").to_string();
                let on = data.get("on").and_then(Value::as_bool) != Some(false);
                if on != self.tv_on {
                    self.tv_on = on;
                    // the TV came on again after being off: the subscription is made anew, in case tvpower kept none through standby
                    if on && self.voting {
                        self.close_vote(&mut out);
                        self.open_vote(now, &mut out);
                    }
                }
            }
            Input::Helper { topic, data } if topic == "saver" => {
                // the helper asks for the screen to be woken (a doorbell): acted on when the count has moved since the first document
                let seq = data.pointer("/wake/seq").and_then(Value::as_u64).unwrap_or(0);
                match self.wake_seen {
                    None => self.wake_seen = Some(seq),
                    Some(seen) if seq != seen => {
                        self.wake_seen = Some(seq);
                        if self.up() {
                            self.wake(now, &mut out);
                        }
                    }
                    _ => {}
                }
            }
            Input::Luna { tag, payload } => self.heard(*tag, payload, now, &mut out),
            Input::Key { name, down, repeat } if self.up() => self.key(name, *down, *repeat, now, &mut out),
            Input::Pointer { x, y, buttons, visible } if self.up() && *visible => {
                if self.held.is_some() || now < self.quiet_until {
                    // a key of the hold is down: whatever the pointer does is the hand's that holds the remote; where it is now is where it stays
                    self.pointer = Some((*x, *y));
                } else if *buttons != 0 {
                    self.wake(now, &mut out);
                } else {
                    match self.pointer {
                        None => self.pointer = Some((*x, *y)),
                        Some((px, py)) if (x - px).abs() + (y - py).abs() > POINTER_MOVE => self.wake(now, &mut out),
                        _ => {}
                    }
                }
            }
            Input::Tick => self.tick(now, &mut out),
            _ => {}
        }
        self.settle(now, &mut out);
        out
    }

    /// Any key, the pointer or the helper's request: the TV is asked to turn the screen on when LG's state is the saver's; a saver that is
    /// the only one simply ends.
    fn wake(&mut self, _now: u64, out: &mut Vec<Effect>) {
        let lg = self.lg();
        self.owned = false;
        self.forced = false;
        if self.power_state == "Screen Saver" {
            self.power_state = "Active".into();
        }
        if lg {
            out.push(Effect::Luna { tag: TAG_WAKE, uri: format!("{TVPOWER}/power/turnOnScreen"), payload: json!({}), subscribe: false });
        }
        out.push(Effect::Redraw);
    }

    /// A key while the saver is up. Up and Down are waited on: a tap wakes it when it is let go, a hold changes the pace of the glide and does
    /// not wake it. Any other key wakes it at once, and so does the other of the two while one is down.
    fn key(&mut self, name: &str, down: bool, repeat: bool, now: u64, out: &mut Vec<Effect>) {
        let dir = match name {
            "up" => Some(true),
            "down" => Some(false),
            _ => None,
        };
        // the repeat of the held key is news of it before anything else: a stalled clock does not make a held key look let go
        if let (true, true, Some(d), Some(h)) = (down, repeat, dir, self.held.as_mut())
            && d == h.faster
        {
            h.last = now;
            h.repeats = true;
        }
        self.advance(now);
        match (down, dir, self.held) {
            (false, Some(d), Some(h)) if d == h.faster => {
                self.held = None;
                self.quiet_until = now + POINTER_QUIET_MS;
                if h.state == Hold::Pending {
                    self.wake(now, out);
                }
            }
            (false, ..) => {}
            (true, Some(d), Some(h)) if d == h.faster => {
                // a repeat is the same press going on; a new press means that the release was lost
                if !repeat {
                    self.held = Some(Held { faster: d, since: now, last: now, repeats: false, state: Hold::Pending });
                }
            }
            (true, Some(d), None) if !repeat => self.held = Some(Held { faster: d, since: now, last: now, repeats: false, state: Hold::Pending }),
            (true, ..) => self.wake(now, out),
        }
    }

    /// The hold's time passing: it begins when the key has been down for `holdMs`, changes the pace every [`look::STEP_MS`], and stops when
    /// the cap is reached or the repeats stop coming (a release that was lost); in the second case the key is taken as let go.
    fn advance(&mut self, now: u64) {
        let Some(mut h) = self.held else { return };
        let begin = h.since + self.cfg.hold_ms;
        let lost_at = h.repeats.then_some(h.last + LOST_MS);
        let end = lost_at.unwrap_or(u64::MAX).min(h.since + HOLD_CAP_MS);
        if h.state == Hold::Pending && begin <= now.min(end) {
            h.state = Hold::Ramping { next: begin };
        }
        if let Hold::Ramping { mut next } = h.state {
            while next <= now.min(end) {
                self.step_pace(h.faster, next);
                next += look::STEP_MS;
            }
            h.state = if now >= end { Hold::Spent } else { Hold::Ramping { next } };
        }
        // let go in all but name: its repeats stopped, or the cap ran out on a remote that sends none to say it is still down
        let capped = now >= h.since + HOLD_CAP_MS;
        if lost_at.is_some_and(|l| now > l) || (capped && !h.repeats) {
            self.held = None;
            self.quiet_until = now + POINTER_QUIET_MS;
        } else {
            self.held = Some(h);
        }
    }

    /// When the hold next wants the clock: its beginning, its next step, the cap, the repeats having stopped.
    fn held_due(&self) -> Option<u64> {
        let h = self.held?;
        let own = match h.state {
            Hold::Pending => Some(h.since + self.cfg.hold_ms),
            Hold::Ramping { next } => Some(next.min(h.since + HOLD_CAP_MS)),
            Hold::Spent => None,
        };
        let ends = if h.repeats { h.last + LOST_MS + 1 } else { h.since + HOLD_CAP_MS };
        [own, Some(ends)].into_iter().flatten().min()
    }

    /// One step of the hold: the pace up or down by a fixed factor, kept between the fastest and the slowest, and the glide carried on from
    /// where the block is at `at` and the way it goes (`Glide::phase_after`), so that it does not jump, stop or turn back.
    fn step_pace(&mut self, faster: bool, at: u64) {
        let next = (if faster { self.pace * look::PACE_STEP } else { self.pace / look::PACE_STEP }).clamp(look::PACE_MIN, look::PACE_MAX);
        let Some(since) = self.up_since else { return };
        if next == self.pace {
            return;
        }
        let t = at.saturating_sub(since + u64::from(look::FADE_IN_MS)) as f64;
        self.phase = look::Glide::new(self.screen, self.block, self.phase).paced(self.pace).phase_after(t, self.screen, self.block, (0.0, 0.0), next);
        self.pace = next;
        self.pace_changes = self.pace_changes.wrapping_add(1);
        self.redraw = true;
    }

    /// The shell's own live view (the Cameras viewer, the camera pop-up) came up or went: the saver does not draw over it.
    pub fn set_live_view(&mut self, on: bool, now: u64) -> Vec<Effect> {
        let mut out = Vec::new();
        if self.live_view != on {
            self.live_view = on;
            self.settle(now, &mut out);
        }
        out
    }

    pub fn wake_for_event(&mut self, now: u64) -> Vec<Effect> {
        let mut out = Vec::new();
        if self.up() {
            self.wake(now, &mut out);
            self.settle(now, &mut out);
        }
        out
    }

    // ---- the vote ---------------------------------------------------------------------------------------------------------------------

    fn open_vote(&mut self, now: u64, out: &mut Vec<Effect>) {
        for (i, list) in LISTS.iter().enumerate() {
            if self.subs[i].tag.is_some() {
                continue;
            }
            self.subs[i].tag = Some(TAG_SUB[i]);
            out.push(Effect::Luna {
                tag: TAG_SUB[i],
                uri: format!("{TVPOWER}{list}/registerScreenSaverRequest"),
                payload: json!({"clientName": self.client, "subscribe": true}),
                subscribe: true,
            });
        }
        self.arm(now);
    }

    fn close_vote(&mut self, out: &mut Vec<Effect>) {
        for sub in &mut self.subs {
            if let Some(tag) = sub.tag.take() {
                out.push(Effect::Cancel { tag });
            }
            *sub = Sub::default();
        }
        self.retry_at = None;
    }

    fn pending(&self) -> bool {
        self.subs.iter().any(|s| !s.live)
    }

    fn delay(&self) -> u64 {
        if self.subs.iter().any(|s| !s.live && s.fails < RETRY_FAST) { RETRY_MS } else { RETRY_SLOW_MS }
    }

    fn arm(&mut self, now: u64) {
        if !(self.voting && self.pending()) {
            self.retry_at = None;
        } else if self.retry_at.is_none() {
            self.retry_at = Some(now + self.delay());
        }
    }

    /// An answer of tvpower: to a subscription (live, or refused), or a question on it (it has a timestamp); or the media server's pipelines.
    fn heard(&mut self, tag: u64, payload: &Value, now: u64, out: &mut Vec<Effect>) {
        if tag == TAG_SOUND || tag == TAG_MEDIA {
            if tag == TAG_SOUND {
                self.sound_holders = Some(sound_holders(payload));
            } else {
                self.sound_still = Some(still_apps(payload));
            }
            if let (Some(holders), Some(still)) = (&self.sound_holders, &self.sound_still)
                && holders.iter().any(|app| !still.contains(app))
            {
                self.sound_at = Some(now);
            }
            return;
        }
        let Some(i) = TAG_SUB.iter().position(|t| *t == tag) else {
            return;
        };
        if payload.get("returnValue").and_then(Value::as_bool) == Some(false) {
            // tvpower said no (not up yet, not in a state to take it): the call is let go, and asked for again
            if let Some(t) = self.subs[i].tag.take() {
                out.push(Effect::Cancel { tag: t });
            }
            self.subs[i].live = false;
            self.subs[i].fails += 1;
            self.last_refusal = format!("{} {}", LISTS[i], payload.to_string().replace(['{', '}', '"', '\\'], "").chars().take(160).collect::<String>());
            self.retry_at = None;
            self.arm(now);
            return;
        }
        if !self.subs[i].live {
            self.subs[i].live = true;
            self.subs[i].fails = 0;
            out.push(Effect::Log(format!("[saver] on tvpower's list {}", LISTS[i])));
        }
        self.arm(now);
        // the subscription's own answer has no timestamp; a question has one
        let stamp = payload.get("timestamp").filter(|t| !t.is_null() && t.as_str() != Some(""));
        let Some(stamp) = stamp else {
            return;
        };
        self.asked += 1;
        self.answers += 1;
        out.push(Effect::Luna {
            tag: TAG_ANSWER + self.answers % ANSWER_RING,
            uri: format!("{TVPOWER}{}/responseScreenSaverRequest", LISTS[i]),
            payload: json!({"clientName": self.client, "timestamp": stamp.clone(), "ack": false}),
            subscribe: false,
        });
        let draws = self.takes_over() && self.can_draw();
        out.push(Effect::Log(format!(
            "[saver] {} asked over {}: no ({})",
            LISTS[i],
            if self.home_front { "Home" } else { self.front.as_str() },
            match (self.takes_over(), draws) {
                (false, _) => "LumaTV's saver is off: nothing is drawn",
                (true, true) => "LumaTV's saver draws",
                (true, false) => "a video, a live view or a cover is on the screen: nothing is drawn",
            }
        )));
        if draws {
            self.owned = true;
        }
    }

    // ---- time -------------------------------------------------------------------------------------------------------------------------

    fn tick(&mut self, now: u64, out: &mut Vec<Effect>) {
        if self.retry_at.is_some_and(|t| now >= t) {
            self.retry_at = None;
            for sub in &mut self.subs {
                if sub.live {
                    continue;
                }
                if let Some(tag) = sub.tag.take() {
                    out.push(Effect::Cancel { tag });
                    sub.fails += 1;
                }
            }
            self.open_vote(now, out);
        }
        self.advance(now);
        let Some(since) = self.up_since else {
            return;
        };
        if self.standby_waits() && now >= self.sound_poll_at {
            self.sound_poll_at = now + SOUND_MS;
            // The foreground list of the last poll never came: its apps count as sound, as they did before it was asked.
            if let (Some(holders), None) = (&self.sound_holders, &self.sound_still)
                && !holders.is_empty()
            {
                self.sound_at = Some(now);
            }
            // Both answers belong to this poll: one of an earlier poll could name an app as paused that plays again.
            (self.sound_holders, self.sound_still) = (None, None);
            out.push(Effect::Luna { tag: TAG_MEDIA, uri: MEDIA.into(), payload: json!({}), subscribe: false });
            out.push(Effect::Luna { tag: TAG_SOUND, uri: PIPELINES.into(), payload: json!({}), subscribe: false });
        }
        if self.standby_waits() && now.saturating_sub(self.quiet_since(since)) >= self.cfg.standby_ms {
            self.standby_sent = true;
            out.push(Effect::Luna { tag: TAG_STANDBY, uri: format!("{TVPOWER}/power/powerOff"), payload: json!({"reason": "remoteKey"}), subscribe: false });
        }
        if now >= self.look_at {
            self.look_at = now + LOOK_MS;
            self.level = look::level(&self.cfg, now.saturating_sub(since));
            self.redraw = true;
        }
    }

    /// After every input: what changed in what is wanted and what is up.
    fn settle(&mut self, now: u64, out: &mut Vec<Effect>) {
        // `owned` ends with the things it depends on
        if !self.tv_on || !self.takes_over() || !self.can_draw() {
            self.owned = false;
        }
        if !self.voting {
            self.voting = true;
            self.open_vote(now, out);
        }
        let up = self.up();
        if up && self.up_since.is_none() {
            self.up_since = Some(now);
            self.level = 1.0;
            self.phase = (self.rng.unit(), self.rng.unit());
            self.look_at = now + LOOK_MS;
            self.standby_sent = false;
            self.sound_at = None;
            self.sound_poll_at = now;
            self.pointer = None;
            self.pace = 1.0;
            self.held = None;
            self.quiet_until = 0;
            self.redraw = true;
        } else if !up && self.up_since.is_some() {
            self.up_since = None;
            self.pointer = None;
            self.pace = 1.0;
            self.held = None;
            self.redraw = true;
        }
        if self.redraw {
            self.redraw = false;
            out.push(Effect::Redraw);
        }
    }

    pub fn due_at(&self) -> Option<u64> {
        let mut due = self.retry_at;
        if self.up_since.is_some() {
            due = [due, Some(self.look_at), self.held_due()].into_iter().flatten().min();
            if self.standby_waits() {
                if let Some(since) = self.up_since {
                    due = due.into_iter().chain([self.quiet_since(since) + self.cfg.standby_ms, self.sound_poll_at]).min();
                }
            }
        }
        due
    }

    pub fn view(&self, now: u64) -> View {
        let up_ms = self.up_since.map_or(0, |s| now.saturating_sub(s));
        let glide_at = self.up_since.map_or(0, |s| s + u64::from(look::FADE_IN_MS));
        let glide = look::Glide::new(self.screen, self.block, self.phase).paced(self.pace);
        let t = now.saturating_sub(glide_at) as f64;
        let level_at = |up_ms: u64| if self.panel_carry { 1.0 } else { look::level(&self.cfg, up_ms) };
        let run = self.up_since.filter(|_| now >= glide_at).and_then(|since| {
            let until = (glide_at + glide.next_turn(t)?.ceil() as u64).max(now + 1);
            Some(Run { from: glide.at(t), to: glide.at((until - glide_at) as f64), until, level: level_at(until - since) })
        });
        View { up: self.up(), level: level_at(up_ms), pos: glide.at(t), glide_at, run, carry: self.panel_carry, pace: self.pace_changes, cap: self.cfg.cap, glance: self.cfg.glance, reduced: self.cfg.reduced }
    }

    /// What the compositor is told: the saver is up (OLED care stands aside; the helper's rules read it), and a read of the vote for the gate.
    pub fn state(&self) -> Value {
        // `level` and `carry` are what the compositor reads to dim the panel in the saver's place (`paneldim`): only while the saver says it does not
        // draw the dim itself
        json!({"up": self.up(), "active": self.active(), "owned": self.owned, "forced": self.forced, "level": self.level, "carry": self.panel_carry,
               "canDraw": self.can_draw(),
               "vote": {"registered": self.subs.iter().any(|s| s.live), "power2": self.subs[0].live, "power": self.subs[1].live,
                        "fails": self.subs[0].fails + self.subs[1].fails, "asked": self.asked, "lastRefusal": self.last_refusal}})
    }

    /// Whether the saver wants every key (any key wakes it): while it is up.
    pub fn wants_keys(&self) -> bool {
        self.up()
    }

    pub fn power_state(&self) -> &str {
        &self.power_state
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_000_000;

    fn saver() -> Saver {
        Saver::new(Config::from_theme(&json!({}), false), "org.nphil.lumatv", 5)
    }

    fn topic(t: &str, v: Value) -> Input {
        Input::Topic { topic: t.into(), data: v }
    }

    fn helper(t: &str, v: Value) -> Input {
        Input::Helper { topic: t.into(), data: v }
    }

    fn home(s: &mut Saver, now: u64) -> Vec<Effect> {
        s.update(&topic("foreground", json!({"app": "", "home": true})), now)
    }

    fn luna_calls(fx: &[Effect]) -> Vec<(u64, String, Value, bool)> {
        fx.iter()
            .filter_map(|e| match e {
                Effect::Luna { tag, uri, payload, subscribe } => Some((*tag, uri.clone(), payload.clone(), *subscribe)),
                _ => None,
            })
            .collect()
    }

    fn question(s: &mut Saver, list: usize, stamp: u64, now: u64) -> Vec<Effect> {
        s.update(&Input::Luna { tag: TAG_SUB[list], payload: json!({"returnValue": true, "timestamp": stamp}) }, now)
    }

    #[test]
    fn over_an_app_without_a_video_the_question_is_answered_no_and_lumatvs_saver_takes_the_screen() {
        for app in ["com.beb.plxnative", "com.nvidia.geforcenow", "arbitrary.app"] {
            let mut s = saver();
            s.update(&topic("foreground", json!({"app": app, "home": false, "covered": true})), NOW);
            s.update(&helper("screen", json!({"on": true, "state": "Active"})), NOW + 1);
            assert!(!s.up(), "{app}: the app stays visible until tvpower asks");
            let fx = question(&mut s, 0, 7, NOW + 2);
            assert_eq!(luna_calls(&fx)[0].2["ack"], false, "{app}: LG's saver never starts");
            assert!(s.up() && s.view(NOW + 2).up && s.wants_keys() && s.state()["owned"] == true, "{app}: LumaTV's saver is up");
            assert!(fx.contains(&Effect::Redraw));
        }
    }

    #[test]
    fn native_app_saver_wakes_like_home_and_follows_native_pointer_and_power_state() {
        let mut s = saver();
        s.update(&topic("foreground", json!({"app": "marquee", "home": false})), NOW);
        s.update(&helper("screen", json!({"on": true, "state": "Screen Saver"})), NOW + 1);
        let pointer = |x, buttons| Input::Pointer { x, y: 10.0, buttons, visible: true };
        assert!(luna_calls(&s.update(&pointer(1.0, 0), NOW + 2)).is_empty());
        assert!(luna_calls(&s.update(&pointer(5.0, 0), NOW + 3)).is_empty());
        assert!(s.up(), "small pointer movement does not wake");
        let fx = s.update(&Input::Key { name: "ok".into(), down: false, repeat: false }, NOW + 4);
        assert!(luna_calls(&fx).is_empty() && s.up());
        let fx = s.update(&Input::Key { name: "ok".into(), down: true, repeat: false }, NOW + 5);
        let calls = luna_calls(&fx);
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].1, "luna://com.webos.service.tvpower/power/turnOnScreen");
        assert!(!s.up() && !s.wants_keys() && fx.contains(&Effect::Redraw));
        s.update(&helper("screen", json!({"on": true, "state": "Active"})), NOW + 6);
        assert!(!s.up());
        s.update(&helper("screen", json!({"on": true, "state": "Screen Saver"})), NOW + 7);
        s.update(&pointer(1.0, 0), NOW + 8);
        let fx = s.update(&pointer(100.0, 0), NOW + 9);
        assert_eq!(luna_calls(&fx)[0].1, "luna://com.webos.service.tvpower/power/turnOnScreen");
        assert!(!s.up() && fx.contains(&Effect::Redraw));
        s.update(&helper("screen", json!({"on": true, "state": "Screen Saver"})), NOW + 10);
        let fx = s.update(&pointer(100.0, 1), NOW + 11);
        assert_eq!(luna_calls(&fx)[0].1, "luna://com.webos.service.tvpower/power/turnOnScreen");
        assert!(!s.up());
    }

    #[test]
    fn another_app_in_front_ends_ownership_but_keeps_lgs_confirmed_state() {
        let mut s = saver();
        home(&mut s, NOW);
        question(&mut s, 0, 1, NOW + 1);
        let fx = s.update(&topic("foreground", json!({"app": "game", "home": false})), NOW + 2);
        assert!(!s.up() && s.state()["owned"] == false && fx.contains(&Effect::Redraw));
        question(&mut s, 0, 2, NOW + 3);
        assert!(s.up(), "the next question takes the screen over the game");
        s.update(&topic("foreground", json!({"app": "game", "home": false, "covered": true})), NOW + 4);
        assert!(s.up(), "the same app told again is no new picture");
        s.update(&topic("foreground", json!({"app": "other", "home": false})), NOW + 5);
        assert!(!s.up());
        let fx = s.update(&helper("screen", json!({"on": true, "state": "Screen Saver"})), NOW + 6);
        assert!(s.up() && fx.contains(&Effect::Redraw), "LG's saver started before the vote: drawn over");
        s.update(&helper("screen", json!({"on": false, "state": "Screen Saver"})), NOW + 7);
        assert!(!s.up(), "the TV being off takes precedence over a stale native state");
        s.update(&helper("screen", json!({"on": true, "state": "Screen Saver"})), NOW + 8);
        assert!(s.up());
        s.set_config(Config::from_theme(&json!({"screensaver": {"style": "off"}}), false), NOW + 9);
        assert!(!s.up());
    }

    #[test]
    fn native_app_saver_never_writes_lgs_timeout_preference() {
        let mut s = saver();
        let mut effects = s.update(&topic("foreground", json!({"app": "game", "home": false})), NOW);
        effects.extend(s.update(&helper("screen", json!({"on": true, "state": "Active"})), NOW + 1));
        effects.extend(s.update(&Input::Tick, NOW + 3_600_000));
        assert!(!s.up(), "time alone cannot start the saver");
        effects.extend(s.update(&helper("screen", json!({"on": true, "state": "Screen Saver"})), NOW + 3_600_001));
        effects.extend(s.update(&Input::Key { name: "left".into(), down: true, repeat: false }, NOW + 3_600_002));
        assert!(luna_calls(&effects).iter().all(|c| c.1.starts_with(TVPOWER)), "only tvpower is called: {effects:?}");
    }

    #[test]
    fn it_is_on_both_of_tvpowers_lists_whatever_is_in_front_and_stays_on_them() {
        let mut s = saver();
        let calls = luna_calls(&s.update(&topic("foreground", json!({"app": "netflix", "home": false})), NOW));
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].1, "luna://com.webos.service.tvpower/power2/registerScreenSaverRequest");
        assert_eq!(calls[1].1, "luna://com.webos.service.tvpower/power/registerScreenSaverRequest");
        assert_eq!(calls[0].2, json!({"clientName": "org.nphil.lumatv", "subscribe": true}));
        assert!(calls.iter().all(|c| c.3), "subscriptions");
        let mut fx = home(&mut s, NOW + 1);
        fx.extend(s.update(&topic("foreground", json!({"app": "netflix", "home": false})), NOW + 2));
        fx.extend(s.set_config(Config::from_theme(&json!({"screensaver": {"style": "off"}}), false), NOW + 3));
        assert!(luna_calls(&fx).is_empty() && !fx.iter().any(|e| matches!(e, Effect::Cancel { .. })), "{fx:?}");
    }

    #[test]
    fn every_question_is_answered_no_and_with_the_saver_off_nothing_is_drawn() {
        let mut s = saver();
        home(&mut s, NOW);
        let fx = question(&mut s, 0, 77, NOW + 10);
        let calls = luna_calls(&fx);
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].1, "luna://com.webos.service.tvpower/power2/responseScreenSaverRequest");
        assert_eq!(calls[0].2, json!({"clientName": "org.nphil.lumatv", "timestamp": 77, "ack": false}), "no: LG's saver is not started");
        assert!(!calls[0].3);
        assert!(s.up() && s.state()["owned"] == true && s.state()["vote"]["asked"] == 1);
        assert!(fx.contains(&Effect::Redraw));
        // the subscription's own answer has no timestamp and asks nothing
        let mut t = saver();
        home(&mut t, NOW);
        assert!(luna_calls(&t.update(&Input::Luna { tag: TAG_SUB[1], payload: json!({"returnValue": true}) }, NOW + 1)).is_empty());
        assert_eq!(t.state()["vote"]["power"], true);
        // the owner turned LumaTV's saver off: still no, and nothing is drawn
        let mut u = Saver::new(Config::from_theme(&json!({"screensaver": {"style": "off"}}), false), "c", 1);
        u.update(&topic("foreground", json!({"app": "netflix", "home": false})), NOW);
        assert_eq!(luna_calls(&question(&mut u, 1, 5, NOW + 1))[0].2["ack"], false);
        assert!(!u.up() && u.state()["owned"] == false);
    }

    #[test]
    fn it_ends_on_a_key_and_asks_the_tv_to_turn_the_screen_on_only_when_lgs_state_is_the_saver() {
        let mut s = saver();
        home(&mut s, NOW);
        question(&mut s, 0, 1, NOW + 1);
        assert!(s.up());
        let fx = s.update(&Input::Key { name: "left".into(), down: true, repeat: false }, NOW + 50);
        assert!(luna_calls(&fx).is_empty(), "the state is Active: there is nothing to ask, it simply ends");
        assert!(!s.up());
        // LG's state is Screen Saver: the TV is asked
        let mut t = saver();
        home(&mut t, NOW);
        t.update(&helper("screen", json!({"on": true, "state": "Screen Saver"})), NOW + 1);
        assert!(t.up());
        let fx = t.update(&Input::Key { name: "ok".into(), down: true, repeat: false }, NOW + 2);
        let calls = luna_calls(&fx);
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].1, "luna://com.webos.service.tvpower/power/turnOnScreen");
        t.update(&helper("screen", json!({"on": true, "state": "Active"})), NOW + 3);
        assert!(!t.up(), "the power state ends it");
        // a key while it is not up is not its business
        assert!(luna_calls(&t.update(&Input::Key { name: "ok".into(), down: true, repeat: false }, NOW + 4)).is_empty());
        // a release does not wake
        let mut u = saver();
        home(&mut u, NOW);
        u.update(&helper("screen", json!({"state": "Screen Saver"})), NOW + 1);
        assert!(luna_calls(&u.update(&Input::Key { name: "ok".into(), down: false, repeat: false }, NOW + 2)).is_empty());
        assert!(u.up());
    }

    #[test]
    fn a_pointer_that_moves_wakes_an_owned_saver_and_the_first_sample_is_only_where_it_rests() {
        let mut s = saver();
        home(&mut s, NOW);
        question(&mut s, 0, 1, NOW + 1);
        let at = |x: f32, y: f32, buttons: u32| Input::Pointer { x, y, buttons, visible: true };
        s.update(&at(500.0, 500.0, 0), NOW + 2);
        s.update(&at(505.0, 503.0, 0), NOW + 3);
        assert!(s.up(), "a few pixels is not a move");
        s.update(&at(520.0, 500.0, 0), NOW + 4);
        assert!(!s.up(), "twenty is");
        let mut t = saver();
        home(&mut t, NOW);
        question(&mut t, 0, 1, NOW + 1);
        t.update(&at(5.0, 5.0, 1), NOW + 2);
        assert!(!t.up(), "a button wakes at once");
        // The compositor also asks LG to wake when it receives the pointer over LG's own saver.
        let mut u = saver();
        home(&mut u, NOW);
        u.update(&helper("screen", json!({"state": "Screen Saver"})), NOW + 1);
        u.update(&at(1.0, 1.0, 0), NOW + 2);
        let fx = u.update(&at(900.0, 900.0, 0), NOW + 3);
        assert!(!u.up());
        assert_eq!(luna_calls(&fx)[0].1, "luna://com.webos.service.tvpower/power/turnOnScreen");
    }

    #[test]
    fn a_volume_key_ends_the_saver_because_the_bar_it_would_show_is_under_it_and_the_first_reading_is_only_the_level() {
        let mut s = saver();
        home(&mut s, NOW);
        question(&mut s, 0, 1, NOW + 1);
        let audio = |volume: i64, muted: bool| topic("audio", json!({"volumeStatus": {"volume": volume, "muteStatus": muted}}));
        s.update(&audio(20, false), NOW + 2);
        assert!(s.up(), "the first reading is where the volume already was");
        s.update(&audio(20, false), NOW + 3);
        assert!(s.up(), "the same reading again changes nothing");
        s.update(&audio(21, false), NOW + 4);
        assert!(!s.up(), "a step of the volume ends it");
        let mut t = saver();
        home(&mut t, NOW);
        question(&mut t, 0, 1, NOW + 1);
        t.update(&audio(20, false), NOW + 2);
        t.update(&audio(20, true), NOW + 3);
        assert!(!t.up(), "so does the mute key");
        // LG's own saver: the TV is asked to turn the screen on
        let mut u = saver();
        home(&mut u, NOW);
        u.update(&helper("screen", json!({"on": true, "state": "Screen Saver"})), NOW + 1);
        u.update(&audio(20, false), NOW + 2);
        let fx = u.update(&audio(25, false), NOW + 3);
        assert_eq!(luna_calls(&fx).len(), 1, "the screen is asked to come on: {fx:?}");
    }

    #[test]
    fn the_home_key_ends_the_saver_it_is_told_as_a_topic_because_the_key_socket_does_not_carry_it() {
        let mut s = saver();
        home(&mut s, NOW);
        question(&mut s, 0, 1, NOW + 1);
        assert!(s.up());
        s.update(&topic("homekey", json!({"n": 1, "switcher": false})), NOW + 2);
        assert!(!s.up());
        let mut t = saver();
        home(&mut t, NOW);
        t.update(&helper("screen", json!({"on": true, "state": "Screen Saver"})), NOW + 1);
        let calls = luna_calls(&t.update(&topic("homekey", json!({"n": 2})), NOW + 2));
        assert_eq!(calls.len(), 1, "LG's own state: the screen is asked to come on");
        let mut u = saver();
        home(&mut u, NOW);
        assert!(luna_calls(&u.update(&topic("homekey", json!({"n": 3})), NOW + 1)).is_empty(), "not up: not its business");
    }

    #[test]
    fn the_saver_ends_when_an_app_comes_to_the_front_the_tv_goes_off_or_the_owner_turns_it_off_and_a_tv_that_comes_back_asks_again() {
        let mut s = saver();
        home(&mut s, NOW);
        question(&mut s, 0, 1, NOW + 1);
        s.update(&topic("foreground", json!({"app": "netflix", "home": false})), NOW + 2);
        assert!(!s.up() && s.state()["owned"] == false);
        let mut t = saver();
        home(&mut t, NOW);
        question(&mut t, 0, 1, NOW + 1);
        t.update(&helper("screen", json!({"on": false, "state": "Active Standby"})), NOW + 2);
        assert!(!t.up(), "off");
        let fx = t.update(&helper("screen", json!({"on": true, "state": "Active"})), NOW + 3);
        let calls = luna_calls(&fx);
        assert_eq!(calls.iter().filter(|c| c.3).count(), 2, "the subscriptions are made anew when the TV comes on");
        let mut u = saver();
        home(&mut u, NOW);
        question(&mut u, 0, 1, NOW + 1);
        u.set_config(Config::from_theme(&json!({"screensaver": {"style": "off"}}), false), NOW + 2);
        assert!(!u.up());
    }

    #[test]
    fn a_subscription_that_was_refused_is_asked_again_in_three_seconds_five_times_and_then_once_a_minute() {
        let mut s = saver();
        home(&mut s, NOW);
        assert_eq!(s.due_at(), Some(NOW + RETRY_MS));
        let refuse =
            |s: &mut Saver, now: u64| s.update(&Input::Luna { tag: TAG_SUB[0], payload: json!({"returnValue": false, "errorText": "not ready"}) }, now);
        s.update(&Input::Luna { tag: TAG_SUB[1], payload: json!({"returnValue": true}) }, NOW + 1);
        let fx = refuse(&mut s, NOW + 2);
        assert!(fx.iter().any(|e| matches!(e, Effect::Cancel { tag } if *tag == TAG_SUB[0])), "the refused call is let go");
        assert_eq!(s.state()["vote"]["fails"], 1);
        assert!(s.state()["vote"]["lastRefusal"].as_str().unwrap().contains("/power2"));
        let mut now = NOW + 2;
        for fails in 2..=5 {
            let due = s.due_at().unwrap();
            assert_eq!(due, now + RETRY_MS, "fast retries: {fails}");
            now = due;
            let fx = s.update(&Input::Tick, now);
            assert_eq!(luna_calls(&fx).iter().filter(|c| c.3).count(), 1, "only the list that has not taken it is asked");
            refuse(&mut s, now);
            let _ = fails;
        }
        assert_eq!(s.due_at(), Some(now + RETRY_SLOW_MS), "after five fails: once a minute");
        let due = s.due_at().unwrap();
        s.update(&Input::Tick, due);
        s.update(&Input::Luna { tag: TAG_SUB[0], payload: json!({"returnValue": true}) }, due + 1);
        assert_eq!(s.due_at(), None, "both lists have it: nothing more is asked");
    }

    #[test]
    fn the_block_holds_while_the_black_comes_in_then_glides_one_straight_run_after_another_and_the_dim_runs_down() {
        let mut s = saver();
        home(&mut s, NOW);
        s.update(&helper("screen", json!({"state": "Screen Saver"})), NOW);
        assert!(s.up());
        let v0 = s.view(NOW);
        assert_eq!((v0.level, v0.glide_at, v0.run), (1.0, NOW + u64::from(look::FADE_IN_MS), None), "still while the black comes in");
        assert_eq!(s.view(NOW + 500).pos, v0.pos);
        // from then on every look is at a run that begins where the block is and ends at a wall, a moment later: never still, never faded out
        let mut at = v0.glide_at;
        let mut from = v0.pos;
        for _ in 0..300 {
            let v = s.view(at);
            let run = v.run.expect("a run");
            // no run is longer than the block takes to go the whole room along the slower axis, at the pace the time to cross sets
            let longest = 1020.0 / 900.0 * look::CROSS_MS / look::SLOPE;
            assert!(run.until > at && ((run.until - at) as f64) <= longest + 2.0, "a run is a leg of the glide: {at} {run:?} (at most {longest})");
            assert_eq!(run.from, v.pos);
            assert_ne!(run.to, run.from, "it moves: {run:?}");
            if at > v0.glide_at {
                assert!((v.pos.0 - from.0).abs() < 1.0 && (v.pos.1 - from.1).abs() < 1.0, "a run begins where the last one ended: {from:?} {:?}", v.pos);
            }
            from = run.to;
            at = run.until;
        }
        assert!(s.view(NOW + 1000).level < 1.0 || s.view(NOW + 60_000).level < 1.0, "and the dim runs down");
        let late = s.view(NOW + 30 * 60_000);
        assert!((late.level - 0.4).abs() < 0.006);
        assert!((late.run.unwrap().level - 0.4).abs() < 0.006, "a run ends at the brightness it will have");
    }

    #[test]
    fn with_the_panel_carrying_the_dim_the_block_is_drawn_at_its_first_brightness_and_the_level_is_told_to_the_compositor() {
        let mut s = saver();
        home(&mut s, NOW);
        question(&mut s, 0, 1, NOW + 1);
        assert!(s.up());
        // not told: the saver dims its own picture and says so
        s.update(&Input::Tick, NOW + 10 * 60_000);
        let state = s.state();
        assert_eq!(state["carry"], false);
        assert!((s.view(NOW + 10 * 60_000).level - 0.7).abs() < 0.006, "its own dim");
        // told: drawn at 1, and the level the dim has reached is what the compositor reads
        let fx = s.update(&topic("paneldim", json!({"carry": true})), NOW + 10 * 60_000 + 1);
        assert!(fx.contains(&Effect::Redraw), "the picture is drawn again at its first brightness");
        assert_eq!(s.view(NOW + 10 * 60_000 + 1).level, 1.0);
        s.update(&Input::Tick, NOW + 20 * 60_000);
        let state = s.state();
        assert_eq!(state["carry"], true);
        assert!((state["level"].as_f64().unwrap() - 0.4).abs() < 0.006, "the dim's own curve, for the panel: {state}");
        assert_eq!(s.view(NOW + 20 * 60_000).level, 1.0);
        // taken away again (the panel failed): the saver dims its own picture from where the curve is
        s.update(&topic("paneldim", json!({"carry": false})), NOW + 20 * 60_000 + 2);
        assert!((s.view(NOW + 20 * 60_000 + 2).level - 0.4).abs() < 0.006);
        // a new time up starts at 1 again
        s.update(&Input::Key { name: "left".into(), down: true, repeat: false }, NOW + 20 * 60_000 + 3);
        assert!(!s.up());
        home(&mut s, NOW + 21 * 60_000);
        question(&mut s, 0, 2, NOW + 21 * 60_000 + 1);
        assert_eq!(s.state()["level"].as_f64(), Some(1.0));
    }

    #[test]
    fn after_the_standby_hours_the_tv_is_put_in_standby_once() {
        let mut s = Saver::new(Config::from_theme(&json!({"screensaver": {"standbyHours": 1}}), false), "c", 3);
        home(&mut s, NOW);
        for tag in TAG_SUB {
            s.update(&Input::Luna { tag, payload: json!({"returnValue": true}) }, NOW);
        }
        s.update(&helper("screen", json!({"state": "Screen Saver"})), NOW);
        let mut now = NOW;
        let mut sent = 0;
        while now < NOW + 2 * 3_600_000 {
            now = s.due_at().unwrap().max(now);
            for c in luna_calls(&s.update(&Input::Tick, now)).into_iter().filter(|c| !matches!(c.0, TAG_SOUND | TAG_MEDIA)) {
                assert_eq!((c.1.as_str(), c.2.clone()), ("luna://com.webos.service.tvpower/power/powerOff", json!({"reason": "remoteKey"})));
                assert!(now >= NOW + 3_600_000, "not before the hour");
                sent += 1;
            }
            now += 1;
        }
        assert_eq!(sent, 1);
        let mut never = Saver::new(Config::from_theme(&json!({"screensaver": {"standbyHours": 0}}), false), "c", 3);
        home(&mut never, NOW);
        never.update(&helper("screen", json!({"state": "Screen Saver"})), NOW);
        assert!(luna_calls(&never.update(&Input::Tick, NOW + 9 * 3_600_000)).iter().all(|c| !c.1.ends_with("powerOff")), "0 hours is never");
    }

    #[test]
    fn the_standby_waits_while_an_app_holds_sound_and_counts_the_hours_again_from_when_it_stops() {
        const HOUR: u64 = 3_600_000;
        let mut s = Saver::new(Config::from_theme(&json!({"screensaver": {"standbyHours": 1}}), false), "c", 3);
        home(&mut s, NOW);
        for tag in TAG_SUB {
            s.update(&Input::Luna { tag, payload: json!({"returnValue": true}) }, NOW);
        }
        s.update(&helper("screen", json!({"state": "Screen Saver"})), NOW);
        let stops = NOW + 90 * 60_000;
        let music = json!([
            {"currentAppId": "", "resource": [{"resource": "ADEC"}]},
            {"currentAppId": "org.example.music", "resource": [{"index": 1, "resource": "ADEC"}, {"index": 5, "resource": "ADEC_BANDWIDTH"}]},
        ]);
        let silence = json!([{"currentAppId": "com.webos.app.home", "resource": [{"resource": "MAIN_SCALER"}]}]);
        let (mut now, mut polls, mut standby_at) = (NOW, 0, None);
        while now < stops + 2 * HOUR && standby_at.is_none() {
            now = s.due_at().unwrap().max(now);
            for c in luna_calls(&s.update(&Input::Tick, now)) {
                if c.0 == TAG_MEDIA {
                    assert_eq!(c.1, "luna://com.webos.media/getForegroundAppInfo");
                    s.update(&Input::Luna { tag: TAG_MEDIA, payload: json!({"returnValue": true, "foregroundAppInfo": []}) }, now);
                } else if c.0 == TAG_SOUND {
                    polls += 1;
                    assert_eq!(c.1, "luna://com.webos.media/getActivePipelines");
                    s.update(&Input::Luna { tag: TAG_SOUND, payload: if now < stops { music.clone() } else { silence.clone() } }, now);
                } else {
                    standby_at = Some(now);
                }
            }
            now += 1;
        }
        let at = standby_at.expect("standby once the sound stopped");
        assert!(at > stops + HOUR - SOUND_MS - 2 && at <= stops + HOUR + 1, "an hour of nothing after the sound, not after the saver came up: {}", at - NOW);
        assert!(polls > 100 && s.up(), "the saver stayed up and the media server was asked about every {SOUND_MS} ms");
        // an answer that is not a list says nothing about sound
        assert!(sound_holders(&json!({"returnValue": false, "errorCode": -1})).is_empty());
        assert!(sound_holders(&silence).is_empty());
    }

    /// The media server's answer for an app with one pipeline in `state`.
    fn media(app: &str, state: &str) -> Value {
        json!({"returnValue": true, "foregroundAppInfo": [{"appId": app, "playState": state, "type": "media", "mediaId": "_m", "windowId": "_w"}]})
    }

    /// The saver up from `NOW` with the standby at an hour; each poll's pipelines answer is `pipelines` and its foreground list is `listed(now)`
    /// (`None`: no answer). When the standby went out, or `None` if it did not before `until`.
    fn standby_with(pipelines: &Value, listed: impl Fn(u64) -> Option<Value>, until: u64) -> Option<u64> {
        let mut s = Saver::new(Config::from_theme(&json!({"screensaver": {"standbyHours": 1}}), false), "c", 3);
        home(&mut s, NOW);
        for tag in TAG_SUB {
            s.update(&Input::Luna { tag, payload: json!({"returnValue": true}) }, NOW);
        }
        s.update(&helper("screen", json!({"state": "Screen Saver"})), NOW);
        let mut now = NOW;
        while now < until {
            now = s.due_at().unwrap().max(now);
            for c in luna_calls(&s.update(&Input::Tick, now)) {
                match c.0 {
                    TAG_MEDIA => {
                        assert_eq!(c.1, "luna://com.webos.media/getForegroundAppInfo");
                        if let Some(payload) = listed(now) {
                            s.update(&Input::Luna { tag: TAG_MEDIA, payload }, now);
                        }
                    }
                    TAG_SOUND => {
                        s.update(&Input::Luna { tag: TAG_SOUND, payload: pipelines.clone() }, now);
                    }
                    _ => return Some(now),
                }
            }
            now += 1;
        }
        None
    }

    #[test]
    fn an_app_the_media_server_says_is_paused_does_not_hold_the_standby_but_one_playing_again_does() {
        const HOUR: u64 = 3_600_000;
        let app = "com.beb.plxnative";
        let holds = json!([{"currentAppId": app, "resource": [{"index": 1, "resource": "ADEC"}, {"index": 0, "resource": "VDEC"}]}]);
        // paused all along: the hour counts from when the saver came up
        let at = standby_with(&holds, |_| Some(media(app, "paused")), NOW + 3 * HOUR).expect("standby for a paused app");
        assert!((NOW + HOUR..=NOW + HOUR + 1).contains(&at), "{}", at - NOW);
        // playing from half an hour to an hour and a half, paused after: the hour counts from the last poll that found it playing
        let (from, to) = (NOW + 30 * 60_000, NOW + 90 * 60_000);
        let state = |now: u64| Some(media(app, if (from..to).contains(&now) { "playing" } else { "paused" }));
        let at = standby_with(&holds, state, NOW + 4 * HOUR).expect("standby once it paused");
        assert!(at > to + HOUR - SOUND_MS - 2 && at <= to + HOUR + 1, "{}", at - NOW);
        // no state named is playing, an app it does not list counts as before, so does a refused call and one that never answers
        let unnamed = json!({"foregroundAppInfo": [{"appId": app, "type": "media"}]});
        let other = media("com.webos.app.home", "paused");
        let refused = json!({"returnValue": false, "errorCode": -1});
        for answer in [Some(unnamed), Some(other), Some(refused), None] {
            assert_eq!(standby_with(&holds, |_| answer.clone(), NOW + 3 * HOUR), None, "{answer:?}");
        }
    }

    #[test]
    fn the_two_answers_name_the_apps_that_hold_sound_and_the_apps_that_are_paused() {
        assert!(sound_holders(&json!({"returnValue": false})).is_empty());
        let pipelines = json!([
            {"currentAppId": "a", "resource": [{"resource": "MAIN_SOUND"}]},
            {"currentAppId": "", "resource": [{"resource": "ADEC"}]},
            {"currentAppId": "b", "resource": [{"resource": "MAIN_SCALER"}]},
        ]);
        assert_eq!(sound_holders(&pipelines), ["a"]);
        let list = json!({"foregroundAppInfo": [
            {"appId": "yt", "playState": "paused", "type": "media"},
            {"appId": "yt", "playState": "playing", "type": "media"},
            {"appId": "m", "playState": "loaded", "type": "media"},
            {"appId": "m", "playState": "unloaded", "type": "media"},
            {"appId": "s", "playState": "starting", "type": "media"},
            {"appId": "h", "playState": "paused", "type": "avconnector"},
        ]});
        assert_eq!(still_apps(&list), ["m"], "all of an app's pipelines paused, media only");
        assert!(still_apps(&json!({"returnValue": false})).is_empty());
    }

    #[test]
    fn the_helper_asking_for_a_wake_ends_a_saver_that_is_up_but_the_first_document_is_only_the_count() {
        let mut s = saver();
        home(&mut s, NOW);
        s.update(&helper("screen", json!({"state": "Screen Saver"})), NOW);
        s.update(&helper("saver", json!({"items": [], "wake": {"seq": 4}})), NOW + 1);
        assert!(s.up(), "the first document is the count it starts from");
        let fx = s.update(&helper("saver", json!({"items": [], "wake": {"seq": 5, "class": "doorbell"}})), NOW + 2);
        assert_eq!(luna_calls(&fx).len(), 1, "the TV is asked to turn the screen on");
        let same = s.update(&helper("saver", json!({"items": [], "wake": {"seq": 5}})), NOW + 3);
        assert!(luna_calls(&same).is_empty());
    }

    #[test]
    fn a_preview_is_up_without_lgs_state() {
        let mut s = saver();
        let fx = s.force(true, NOW);
        assert!(s.up() && luna_calls(&fx).iter().all(|c| c.3), "only the vote's subscriptions");
        assert!(s.wants_keys());
        let fx = s.update(&Input::Key { name: "ok".into(), down: true, repeat: false }, NOW + 1);
        assert_eq!(luna_calls(&fx).len(), 1, "it asks the TV, as it always did");
    }

    #[test]
    fn the_view_is_on_the_screen_wherever_the_glide_is() {
        let mut s = saver();
        s.set_geometry((1920.0, 1080.0), (900.0, 540.0), (0.0, 0.0), NOW);
        home(&mut s, NOW);
        s.update(&helper("screen", json!({"state": "Screen Saver"})), NOW);
        for step in 0..2000u64 {
            let t = NOW + step * 17_000;
            let v = s.view(t);
            let inside = |p: (f32, f32)| p.0 >= -0.01 && p.1 >= -0.01 && p.0 + 900.0 <= 1920.01 && p.1 + 540.0 <= 1080.01;
            assert!(inside(v.pos), "{:?}", v.pos);
            if let Some(r) = v.run {
                assert!(inside(r.to), "{r:?}");
            }
        }
    }

    #[test]
    fn when_the_words_change_the_block_keeps_its_place_and_way() {
        let mut s = saver();
        home(&mut s, NOW);
        s.update(&helper("screen", json!({"state": "Screen Saver"})), NOW);
        let t = NOW + 200_000;
        let before = s.view(t).pos;
        // a taller block, its corner moved up a little in the picture: the picture's own place is the same, so the corner is where it was
        s.set_geometry((1920.0, 1080.0), (900.0, 600.0), (0.0, -4.0), t);
        let after = s.view(t).pos;
        let want = (before.0, (before.1 - 4.0).clamp(0.0, 480.0));
        assert!((after.0 - want.0).abs() < 0.05 && (after.1 - want.1).abs() < 0.05, "{before:?} {after:?}");
        // and a block that is too big for where it was is brought inside
        s.set_geometry((1920.0, 1080.0), (1800.0, 1000.0), (0.0, 0.0), t);
        let p = s.view(t).pos;
        assert!(p.0 >= 0.0 && p.0 + 1800.0 <= 1920.01 && p.1 >= 0.0 && p.1 + 1000.0 <= 1080.01, "{p:?}");
    }

    fn up_saver() -> Saver {
        let mut s = saver();
        home(&mut s, NOW);
        s.update(&helper("screen", json!({"state": "Screen Saver"})), NOW);
        assert!(s.up());
        s
    }

    fn key(s: &mut Saver, name: &str, down: bool, repeat: bool, now: u64) -> Vec<Effect> {
        s.update(&Input::Key { name: name.into(), down, repeat }, now)
    }

    /// `name` pressed at `t0` and held until `until`, as a remote does: no repeat for 450 ms, then one every 250 (they fall on the steps of the pace
    /// from holdMs on, which are every 250 ms from 700). Returns the pace after each step, by time, and the largest jump of the block at one.
    fn hold(s: &mut Saver, name: &str, t0: u64, until: u64) -> (Vec<(u64, f64)>, f32) {
        assert!(luna_calls(&key(s, name, true, false, t0)).is_empty());
        let mut paces = vec![(t0, s.pace)];
        let mut jump = 0.0f32;
        let mut t = t0 + 450;
        while t <= until {
            let before = s.view(t).pos;
            key(s, name, true, true, t);
            let after = s.view(t).pos;
            jump = jump.max((after.0 - before.0).hypot(after.1 - before.1));
            assert!(s.up(), "a held {name} does not wake it, at {t}");
            if s.pace != paces.last().unwrap().1 {
                paces.push((t, s.pace));
            }
            t += 250;
        }
        (paces, jump)
    }

    #[test]
    fn a_tap_of_up_or_down_wakes_it_when_let_go_and_not_before() {
        for name in ["up", "down"] {
            let mut s = up_saver();
            let fx = key(&mut s, name, true, false, NOW + 3000);
            assert!(s.up() && luna_calls(&fx).is_empty(), "{name}: pressed, it waits to see what it is");
            assert!(s.up(), "{name}: a repeat before holdMs is the same press");
            key(&mut s, name, true, true, NOW + 3450);
            assert!(s.up());
            let fx = key(&mut s, name, false, false, NOW + 3500);
            assert!(!s.up(), "{name}: let go before holdMs is a tap");
            assert_eq!(luna_calls(&fx)[0].1, format!("{TVPOWER}/power/turnOnScreen"), "and the TV is asked as for any key");
            assert_eq!(s.pace, 1.0);
        }
    }

    #[test]
    fn a_hold_is_found_on_the_clock_with_no_key_to_say_so_and_the_first_step_comes_at_holdms() {
        let mut s = up_saver();
        let t0 = NOW + 3000;
        key(&mut s, "up", true, false, t0);
        assert!(s.due_at().unwrap() <= t0 + 700);
        let fx = s.update(&Input::Tick, t0 + 699);
        assert!(s.pace == 1.0 && !fx.contains(&Effect::Redraw), "not before holdMs");
        let fx = s.update(&Input::Tick, t0 + 700);
        assert!(s.up() && fx.contains(&Effect::Redraw) && (s.pace - look::PACE_STEP).abs() < 1e-9, "{}", s.pace);
        assert_eq!(s.pace_changes, 1);
    }

    #[test]
    fn a_hold_of_up_speeds_the_glide_up_step_by_step_to_the_fastest_without_a_jump() {
        let mut s = up_saver();
        let t0 = NOW + 3000;
        let (paces, jump) = hold(&mut s, "up", t0, t0 + 9000);
        assert!(jump < 1.0, "the block is where it was across a step: {jump}");
        assert_eq!(s.pace, look::PACE_MAX, "to the fastest, and no further");
        assert!(paces.windows(2).all(|w| w[1].1 > w[0].1 && w[1].1 <= w[0].1 * look::PACE_STEP * 1.0001), "a fixed factor a step: {paces:?}");
        assert!(look::CROSS_MS / s.pace >= look::FASTEST_MS - 0.001);
        let v = s.view(t0 + 9000);
        let run = v.run.expect("still gliding");
        assert!(run.until > t0 + 9000 && run.to != run.from, "never stopped: {run:?}");
        assert_eq!(v.pace, s.pace_changes, "the surface is told that the run it has in the air is old");
    }

    #[test]
    fn a_hold_of_down_slows_the_glide_to_the_slowest_and_it_still_moves() {
        let mut s = up_saver();
        let t0 = NOW + 3000;
        let (_, jump) = hold(&mut s, "down", t0, t0 + 12_000);
        assert!(jump < 1.0, "{jump}");
        assert_eq!(s.pace, look::PACE_MIN);
        assert!(look::CROSS_MS / s.pace <= look::SLOWEST_MS + 0.001);
        let (a, b) = (s.view(t0 + 12_000).pos, s.view(t0 + 13_000).pos);
        assert!((b.0 - a.0).hypot(b.1 - a.1) > 0.05, "it goes on, a little: {a:?} {b:?}");
        assert!(s.view(t0 + 13_000).run.is_some());
    }

    #[test]
    fn let_go_the_pace_stays_until_the_saver_ends_a_further_hold_changes_it_and_the_next_saver_is_at_the_default() {
        let mut s = up_saver();
        let t0 = NOW + 3000;
        hold(&mut s, "up", t0, t0 + 3000);
        let kept = s.pace;
        assert!(kept > 1.5);
        let fx = key(&mut s, "up", false, false, t0 + 3100);
        assert!(s.up() && luna_calls(&fx).is_empty(), "letting go of a hold is not a tap");
        s.update(&Input::Tick, t0 + 10 * 60_000);
        assert!(s.up() && s.pace == kept, "it stays as it was left");
        hold(&mut s, "down", t0 + 20_000, t0 + 21_500);
        assert!(s.pace < kept, "a further hold changes it again");
        // another key wakes it, and a saver that comes up again is at the default
        let fx = key(&mut s, "ok", true, false, t0 + 30_000);
        assert!(!s.up() && !luna_calls(&fx).is_empty());
        s.force(true, t0 + 40_000);
        assert!(s.up() && s.pace == 1.0 && s.held.is_none());
    }

    #[test]
    fn holds_with_no_repeats_one_after_another_each_start_fresh_whichever_key() {
        for (first, second) in [("up", "down"), ("up", "up"), ("down", "up")] {
            let mut s = up_saver();
            let mut t = NOW + 3000;
            let mut paces = vec![s.pace];
            for name in [first, second] {
                key(&mut s, name, true, false, t);
                s.update(&Input::Tick, t + 700);
                s.update(&Input::Tick, t + 3000);
                key(&mut s, name, false, false, t + 3000);
                assert!(s.up() && s.held.is_none(), "{first} then {second}: {name} let go");
                paces.push(s.pace);
                t += 8000;
            }
            assert!(paces[1] != paces[0] && paces[2] != paces[1], "each hold changed the pace: {paces:?}");
        }
    }

    #[test]
    fn any_other_key_and_the_other_of_the_two_wake_it_even_while_one_is_down_and_a_repeat_nothing_waits_for_does_too() {
        for other in ["ok", "left", "back", "down"] {
            let mut s = up_saver();
            key(&mut s, "up", true, false, NOW + 3000);
            key(&mut s, other, true, false, NOW + 3100);
            assert!(!s.up(), "{other} while up is down wakes it");
        }
        let mut s = up_saver();
        key(&mut s, "ok", true, false, NOW + 3000);
        assert!(!s.up(), "a key that is not up or down wakes it as it always did");
        let mut s = up_saver();
        key(&mut s, "up", true, true, NOW + 3000);
        assert!(!s.up(), "a repeat of a press the saver did not see is a key like any");
    }

    #[test]
    fn the_pointer_does_not_wake_it_while_up_or_down_is_held_or_for_half_a_second_after() {
        let mut s = up_saver();
        let ptr = |x, buttons| Input::Pointer { x, y: 300.0, buttons, visible: true };
        s.update(&ptr(100.0, 0), NOW + 2000);
        let t0 = NOW + 3000;
        key(&mut s, "up", true, false, t0);
        for (i, x) in [180.0, 400.0, 900.0].into_iter().enumerate() {
            s.update(&ptr(x, if i == 2 { 1 } else { 0 }), t0 + 100 + 100 * i as u64);
            assert!(s.up(), "a shaken remote while the key is down");
        }
        s.update(&Input::Tick, t0 + 800);
        key(&mut s, "up", false, false, t0 + 900);
        s.update(&ptr(1500.0, 0), t0 + 1200);
        assert!(s.up(), "and for a moment after it is let go");
        s.update(&ptr(1500.0, 0), t0 + 1500);
        assert!(s.up(), "a pointer that has stayed put where the shaking left it does not wake it");
        s.update(&ptr(1700.0, 0), t0 + 1600);
        assert!(!s.up(), "one that moves afterwards does");
    }

    #[test]
    fn a_hold_whose_release_is_lost_stops_changing_the_pace_when_the_repeats_stop_and_at_the_cap_on_a_remote_with_none() {
        let mut s = up_saver();
        let t0 = NOW + 3000;
        key(&mut s, "up", true, false, t0);
        key(&mut s, "up", true, true, t0 + 450);
        key(&mut s, "up", true, true, t0 + 950);
        s.update(&Input::Tick, t0 + 1000);
        let at_last = s.pace;
        assert!(at_last > 1.0);
        let end = t0 + 950 + LOST_MS;
        assert!(s.due_at().unwrap() <= end + 1);
        s.update(&Input::Tick, end + 1);
        let stopped = s.pace;
        assert!(stopped >= at_last && stopped < look::PACE_MAX && s.held.is_none() && s.up(), "the ramp ran to where the repeats stopped, and ended: {stopped}");
        s.update(&Input::Tick, end + 20_000);
        assert_eq!(s.pace, stopped, "and the pace is kept");
        // a remote that sends no repeats: it is held until the cap
        let mut s = up_saver();
        key(&mut s, "down", true, false, t0);
        s.update(&Input::Tick, t0 + 20_000);
        assert!(s.pace == look::PACE_MIN && s.held.is_some() && s.up());
        s.update(&Input::Tick, t0 + HOLD_CAP_MS + 1);
        assert!(s.held.is_none() && s.up() && s.pace == look::PACE_MIN, "let go in all but name at the cap");
    }

    #[test]
    fn a_hold_does_not_start_the_standby_countdown_again() {
        let mut s = Saver::new(Config::from_theme(&json!({"screensaver": {"standbyHours": 1}}), false), "c", 3);
        home(&mut s, NOW);
        for tag in TAG_SUB {
            s.update(&Input::Luna { tag, payload: json!({"returnValue": true}) }, NOW);
        }
        s.update(&helper("screen", json!({"state": "Screen Saver"})), NOW);
        hold(&mut s, "up", NOW + 3000, NOW + 8000);
        let fx = s.update(&Input::Tick, NOW + 3_600_000);
        assert_eq!(luna_calls(&fx).iter().filter(|c| c.0 == TAG_STANDBY).count(), 1, "standby comes an hour after the saver came up, hold or no");
    }

    /// Home in front with the vote on its way: a saver that takes the screen over Home when tvpower asks.
    fn voting_saver() -> Saver {
        let mut s = saver();
        home(&mut s, NOW);
        s.update(&helper("screen", json!({"on": true, "state": "Active"})), NOW);
        s
    }

    #[test]
    fn tvpowers_question_is_answered_no_but_nothing_is_drawn_over_a_video_a_cover_or_a_live_view() {
        for blocked in ["video", "app video", "covered", "live view"] {
            let mut s = voting_saver();
            match blocked {
                "video" => drop(s.update(&topic("playing", json!({"video": true})), NOW + 1)),
                "app video" => {
                    s.update(&topic("foreground", json!({"app": "com.beb.plxnative", "home": false, "covered": true})), NOW + 1);
                    s.update(&topic("playing", json!({"video": true})), NOW + 1);
                }
                "covered" => drop(s.update(&topic("foreground", json!({"app": "", "home": true, "covered": true})), NOW + 1)),
                _ => drop(s.set_live_view(true, NOW + 1)),
            }
            let calls = luna_calls(&question(&mut s, 0, 7, NOW + 2));
            assert_eq!(calls[0].2["ack"], false, "{blocked}: LG's saver must not start over it either");
            assert!(!s.up() && s.state()["owned"] == false, "{blocked}: nothing drawn");
            // it is gone: the next question takes the screen
            match blocked {
                "video" | "app video" => drop(s.update(&topic("playing", json!({"video": false})), NOW + 3)),
                "covered" => drop(s.update(&topic("foreground", json!({"app": "", "home": true, "covered": false})), NOW + 3)),
                _ => drop(s.set_live_view(false, NOW + 3)),
            }
            question(&mut s, 0, 8, NOW + 4);
            assert!(s.up(), "{blocked}: the next question takes the screen");
        }
    }

    #[test]
    fn a_saver_that_is_up_ends_when_a_video_or_a_live_view_starts_and_lgs_confirmed_saver_is_not_this_rule() {
        let mut s = voting_saver();
        question(&mut s, 0, 7, NOW + 1);
        assert!(s.up());
        let fx = s.update(&topic("playing", json!({"video": true})), NOW + 2);
        assert!(!s.up() && fx.contains(&Effect::Redraw), "a video started under it");
        assert!(luna_calls(&fx).is_empty(), "it only stops drawing: tvpower is not asked to wake anything");
        s.update(&topic("playing", json!({"video": false})), NOW + 3);
        question(&mut s, 0, 8, NOW + 4);
        assert!(s.up());
        s.set_live_view(true, NOW + 5);
        assert!(!s.up(), "the viewer came up");
        // LG approved a saver over a paused video (its policy): it is drawn whatever the compositor says of video
        let mut s = saver();
        s.update(&topic("foreground", json!({"app": "netflix", "home": false, "covered": true})), NOW);
        s.update(&topic("playing", json!({"video": true})), NOW);
        s.update(&helper("screen", json!({"on": true, "state": "Screen Saver"})), NOW + 1);
        assert!(s.up(), "LG's confirmed saver is LG's decision");
    }

    #[test]
    fn an_app_left_paused_gets_the_saver_at_the_next_question_and_the_first_key_ends_it_for_the_app_to_stay_paused() {
        let mut s = saver();
        s.update(&topic("foreground", json!({"app": "com.beb.plxnative", "home": false, "covered": true})), NOW);
        s.update(&helper("screen", json!({"on": true, "state": "Active"})), NOW + 1);
        // it plays: the compositor says a video moves, the question is answered no and nothing is drawn
        s.update(&topic("playing", json!({"video": true})), NOW + 2);
        question(&mut s, 0, 7, NOW + 3);
        assert!(!s.up());
        // it is paused (the media server's word, told as no video): the saver comes when tvpower asks next
        s.update(&topic("playing", json!({"video": false})), NOW + 4);
        assert!(!s.up(), "nothing is drawn until the idle timer asks");
        let calls = luna_calls(&question(&mut s, 0, 8, NOW + 5));
        assert_eq!(calls[0].2["ack"], false);
        assert!(s.up() && s.wants_keys(), "the saver holds the keys: they are not the app's");
        // the first key ends it and does nothing else, so the app is still on its paused frame
        let fx = key(&mut s, "ok", true, false, NOW + 6);
        assert!(!s.up() && !s.wants_keys() && luna_calls(&fx).is_empty());
        // it plays on, or is paused again: the answer follows what is on the screen
        s.update(&topic("playing", json!({"video": true})), NOW + 7);
        question(&mut s, 0, 9, NOW + 8);
        assert!(!s.up(), "a video that plays is never covered");
    }
}
