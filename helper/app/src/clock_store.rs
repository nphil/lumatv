//! The house's alarms and timers: one list, kept in `clock.json` beside the settings so it survives a restart, and the clock that makes them
//! ring (`clock_ring.rs` rings, this decides when).
//!
//! **When.** An alarm is a wall-clock time on the days it is set for (none set: once, then it turns itself off). The thread sleeps until the
//! next alarm, the end of the next timer or the next change of a ring; nothing is polled while nothing rings. An alarm or timer that fell due
//! while the TV was off, or more than `STALE_MS` ago, is missed: alarms ring only while the TV is on, and the TV is not woken for them.
//!
//! | Request | Answer |
//! |---|---|
//! | `GET /v1/clock` | the topic's document |
//! | `POST /v1/clock/alarms` | `{id?, hour, minute, days (bit 0 Monday to bit 6 Sunday), sound? (index), snooze?, label?, on?}`: adds an alarm, or replaces the one named `id` |
//! | `DELETE /v1/clock/alarms/{id}` | removes it |
//! | `POST /v1/clock/timers` | `{ms, label?}` starts a timer |
//! | `POST /v1/clock/timers/{id}/pause`, `resume`, `add` | `add` takes `{ms}` |
//! | `DELETE /v1/clock/timers/{id}` | cancels it |
//! | `POST /v1/clock/ring` | `{action: "snooze" or "stop"}` answers the ring now sounding |
//!
//! The topic `clock`: `{alarms, timers, next: {id, at}?, ring: {kind, id, label, h, m, phase, since? or until?, snoozeMs}?}`; alarms and timers
//! are `schedule.rs`'s records (times in ms since the epoch, `sound` an index into `clock_ring::SOUNDS`, `snooze` minutes, 0 Off); `phase` is
//! `ringing` or `snoozed`.

use crate::API_VERSION;
use crate::schedule::{Alarm, MAX_ALARMS, MAX_TIMERS, Timer, TimerState};
use crate::clock_ring::{Aplay, Job, Kind, LunaMute, Phase, Ring, SOUNDS, Sounder, TIMER_SNOOZE_MS};
use crate::ctx::Ctx;
use crate::http::{Request, Response, error_response};
use crate::hub::Hub;
use crate::timeutil::now_ms;
use parking_lot::{Condvar, Mutex};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, LazyLock};
use std::time::Duration;

pub const ROUTES: &[(&str, &str, &str)] = &[
    ("GET", "/v1/clock", "the house's alarms and timers, the next alarm and the ring sounding now"),
    ("POST", "/v1/clock/alarms", "adds an alarm or, with an id, replaces it: {id?, hour, minute, days (bit 0 Monday to bit 6 Sunday), sound? (index), snooze?, label?, on?}"),
    ("DELETE", "/v1/clock/alarms/{id}", "removes an alarm"),
    ("POST", "/v1/clock/timers", "starts a timer: {ms, label?}"),
    ("POST", "/v1/clock/timers/{id}/{action}", "pause, resume, or add {ms} to a timer"),
    ("DELETE", "/v1/clock/timers/{id}", "cancels a timer"),
    ("POST", "/v1/clock/ring", "answers the ring sounding now: {action: \"snooze\" or \"stop\"}"),
];

pub const TOPIC: &str = "clock";
const FILE: &str = "clock.json";
/// The file is read up to this size; the caps below keep it far smaller.
const FILE_MAX: u64 = 256 * 1024;
const LABEL_MAX: usize = 40;
const TIMER_MIN_MS: u64 = 1000;
const TIMER_MAX_MS: u64 = 99 * 3_600_000;
/// Something due longer ago than this is not rung.
const STALE_MS: u64 = 120_000;
/// While a ring sounds, whether the TV is still on is looked at this often.
const RING_WATCH_MS: u64 = 2000;
const DAY_MS: i64 = 86_400_000;
const SNOOZES: [u64; 4] = [0, 5, 10, 15];

#[derive(Clone, Debug, Default, PartialEq)]
struct Saved {
    alarms: Vec<Alarm>,
    timers: Vec<Timer>,
    serial: u64,
}

impl Saved {
    fn to_json(&self) -> Value {
        json!({"alarms": self.alarms.iter().map(Alarm::to_json).collect::<Vec<_>>(), "timers": self.timers.iter().map(Timer::to_json).collect::<Vec<_>>(), "serial": self.serial})
    }

    fn from_json(v: &Value) -> Self {
        let list = |k: &str| v.get(k).and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
        Self {
            alarms: list("alarms").iter().filter_map(Alarm::from_json).take(MAX_ALARMS).collect(),
            timers: list("timers").iter().filter_map(Timer::from_json).take(MAX_TIMERS).collect(),
            serial: v.get("serial").and_then(Value::as_u64).unwrap_or(0),
        }
    }
}

/// Seconds east of UTC at a time in ms.
type Offset<'a> = &'a dyn Fn(u64) -> i64;

/// The first moment after `after` that is `h:m` on one of the alarm's days, on a clock `offset` seconds east of UTC at that moment.
pub fn next_fire(a: &Alarm, after: u64, offset: Offset) -> Option<u64> {
    let off = offset(after) * 1000;
    let local = after as i64 + off;
    let day = local.div_euclid(DAY_MS);
    let any = a.days != 0;
    (0..=7).find_map(|o| {
        let d = day + o;
        // 1970-01-01 was a Thursday
        if any && !a.repeats_on((d + 3).rem_euclid(7) as u32) {
            return None;
        }
        let at = d * DAY_MS + (i64::from(a.hour) * 60 + i64::from(a.minute)) * 60_000;
        (at > local).then(|| {
            // the clocks may change between now and then: use the offset at the alarm's own moment
            let own = offset((at - off) as u64) * 1000;
            (at - own) as u64
        })
    })
}

fn text(v: Option<&Value>, default: &str) -> String {
    let t: String = v.and_then(Value::as_str).unwrap_or("").trim().chars().take(LABEL_MAX).collect();
    if t.is_empty() { default.to_owned() } else { t }
}

fn ring_json(r: &Ring) -> Value {
    let (phase, at) = match r.phase {
        Phase::Ringing { since } => ("ringing", json!({"since": since})),
        Phase::Snoozed { until } => ("snoozed", json!({"until": until})),
    };
    let mut v = json!({"kind": if r.kind == Kind::Alarm { "alarm" } else { "timer" }, "id": r.id, "label": r.label, "h": r.h, "m": r.m, "phase": phase, "snoozeMs": r.snooze_ms});
    if let (Some(map), Some(extra)) = (v.as_object_mut(), at.as_object()) {
        map.extend(extra.clone());
    }
    v
}

#[derive(Debug, Default)]
pub struct Core {
    saved: Saved,
    ring: Option<Ring>,
    /// The moment up to which due alarms have been looked at: an alarm rings once, when it falls between this and now.
    checked: u64,
}

type Failure = (u16, &'static str, String);

fn bad(message: &str) -> Failure {
    (400, "bad_request", message.to_owned())
}

impl Core {
    fn new(saved: Saved, now: u64) -> Self {
        let mut core = Self { saved, ring: None, checked: now };
        // a timer that ended while the helper was down is missed
        core.saved.timers.retain(|t| !matches!(t.state, TimerState::Running { end } if end <= now));
        core
    }

    fn json(&self, offset: Offset) -> Value {
        let next = self
            .saved
            .alarms
            .iter()
            .filter(|a| a.on)
            .filter_map(|a| next_fire(a, self.checked, offset).map(|at| (at, &a.id)))
            .min()
            .map(|(at, id)| json!({"id": id, "at": at}));
        json!({"alarms": self.saved.alarms.iter().map(Alarm::to_json).collect::<Vec<_>>(), "timers": self.saved.timers.iter().map(Timer::to_json).collect::<Vec<_>>(), "next": next, "ring": self.ring.as_ref().map(ring_json)})
    }

    /// What the sound thread should be playing.
    fn job(&self) -> Option<Job> {
        let r = self.ring.as_ref()?;
        match r.phase {
            Phase::Ringing { since } => Some(Job { since, sound: r.sound.clone(), through_mute: r.kind == Kind::Alarm }),
            Phase::Snoozed { .. } => None,
        }
    }

    /// Starts what fell due and moves the ring on; whether anything changed.
    fn step(&mut self, now: u64, tv_on: bool, offset: Offset) -> bool {
        let mut changed = false;
        if let Some(ring) = &mut self.ring {
            let before = ring.phase;
            if !tv_on || !ring.tick(now) {
                self.ring = None;
                changed = true;
            } else if ring.phase != before {
                changed = true;
            }
        }
        let (checked, mut start) = (self.checked, None);
        for a in self.saved.alarms.iter_mut().filter(|a| a.on) {
            let Some(at) = next_fire(a, checked, offset).filter(|at| *at <= now) else { continue };
            if a.days == 0 {
                a.on = false;
            }
            changed = true;
            if tv_on && now - at <= STALE_MS {
                let snooze_ms = u64::from(a.snooze) * 60_000;
                let sound = SOUNDS.get(usize::from(a.sound)).copied().unwrap_or(SOUNDS[0]);
                start = Some(Ring { kind: Kind::Alarm, id: a.id.clone(), label: a.label.clone(), h: a.hour, m: a.minute, sound: sound.into(), snooze_ms, self_snooze: snooze_ms > 0, self_snoozed: false, phase: Phase::Ringing { since: now } });
            }
        }
        let ended = |t: &Timer| match t.state {
            TimerState::Running { end } if end <= now => Some(end),
            _ => None,
        };
        let due: Vec<(Timer, u64)> = self.saved.timers.iter().filter_map(|t| ended(t).map(|e| (t.clone(), e))).collect();
        for (t, end) in due {
            self.saved.timers.retain(|x| x.id != t.id);
            changed = true;
            if tv_on && now - end <= STALE_MS {
                start = Some(Ring { kind: Kind::Timer, id: t.id, label: t.label, h: 0, m: 0, sound: SOUNDS[0].into(), snooze_ms: TIMER_SNOOZE_MS, self_snooze: false, self_snoozed: false, phase: Phase::Ringing { since: now } });
            }
        }
        if start.is_some() {
            self.ring = start;
        }
        self.checked = now;
        changed
    }

    /// When `step` next has something to do; none: nothing is waiting.
    fn next_wake(&self, now: u64, offset: Offset) -> Option<u64> {
        let alarms = self.saved.alarms.iter().filter(|a| a.on).filter_map(|a| next_fire(a, now, offset));
        let timers = self.saved.timers.iter().filter_map(|t| match t.state {
            TimerState::Running { end } => Some(end),
            TimerState::Paused { .. } => None,
        });
        let ring = self.ring.as_ref().map(|r| if r.ringing() { r.next_at().min(now + RING_WATCH_MS) } else { r.next_at() });
        alarms.chain(timers).chain(ring).min()
    }

    fn next_id(&mut self, prefix: char) -> String {
        self.saved.serial += 1;
        format!("{prefix}{}", self.saved.serial)
    }

    fn alarm_from(&mut self, body: &Value) -> Result<(), Failure> {
        let int = |k: &str, max: u64| body.get(k).and_then(Value::as_u64).filter(|v| *v < max);
        let (Some(hour), Some(minute)) = (int("hour", 24), int("minute", 60)) else {
            return Err(bad("send hour (0-23) and minute (0-59)"));
        };
        let days = int("days", 128).ok_or_else(|| bad("days is a number 0-127: bit 0 Monday to bit 6 Sunday"))?;
        let sound = int("sound", SOUNDS.len() as u64).unwrap_or(0);
        let snooze = body.get("snooze").and_then(Value::as_u64).unwrap_or(10);
        if !SNOOZES.contains(&snooze) {
            return Err(bad("snooze is 0, 5, 10 or 15 minutes"));
        }
        let id = body.get("id").and_then(Value::as_str);
        let existing = match id {
            Some(id) => Some(self.saved.alarms.iter().position(|a| a.id == id).ok_or((404, "no_such_alarm", "no alarm has that id".to_owned()))?),
            None if self.saved.alarms.len() >= MAX_ALARMS => return Err((400, "too_many", format!("at most {MAX_ALARMS} alarms"))),
            None => None,
        };
        let on = body.get("on").and_then(Value::as_bool).unwrap_or(true);
        let id = match id {
            Some(id) => id.to_owned(),
            None => self.next_id('a'),
        };
        let alarm = Alarm { id, label: text(body.get("label"), "Alarm"), hour: hour as u8, minute: minute as u8, days: days as u8, sound: sound as u8, snooze: snooze as u8, on };
        match existing {
            Some(i) => self.saved.alarms[i] = alarm,
            None => self.saved.alarms.push(alarm),
        }
        Ok(())
    }

    fn timer_ms(body: &Value) -> Result<u64, Failure> {
        body.get("ms").and_then(Value::as_u64).filter(|ms| (TIMER_MIN_MS..=TIMER_MAX_MS).contains(ms)).ok_or_else(|| bad("ms is 1 second to 99 hours"))
    }

    fn request(&mut self, method: &str, rest: &[&str], body: &Value, now: u64) -> Result<(), Failure> {
        let no_timer = || (404, "no_such_timer", "no timer has that id".to_owned());
        match (method, rest) {
            ("GET", []) => {}
            ("POST", ["alarms"]) => self.alarm_from(body)?,
            ("DELETE", ["alarms", id]) => {
                let before = self.saved.alarms.len();
                self.saved.alarms.retain(|a| a.id != *id);
                if self.saved.alarms.len() == before {
                    return Err((404, "no_such_alarm", "no alarm has that id".to_owned()));
                }
            }
            ("POST", ["timers"]) => {
                let ms = Self::timer_ms(body)?;
                if self.saved.timers.len() >= MAX_TIMERS {
                    return Err((400, "too_many", format!("at most {MAX_TIMERS} timers")));
                }
                let id = self.next_id('t');
                self.saved.timers.push(Timer { id, label: text(body.get("label"), "Timer"), total: ms, state: TimerState::Running { end: now + ms } });
            }
            ("DELETE", ["timers", id]) => {
                let before = self.saved.timers.len();
                self.saved.timers.retain(|t| t.id != *id);
                if self.saved.timers.len() == before {
                    return Err(no_timer());
                }
            }
            ("POST", ["timers", id, action]) => {
                let add = if *action == "add" { Some(Self::timer_ms(body)?) } else { None };
                let t = self.saved.timers.iter_mut().find(|t| t.id == *id).ok_or_else(no_timer)?;
                match (*action, t.state) {
                    ("pause", TimerState::Running { end }) => t.state = TimerState::Paused { left: end.saturating_sub(now) },
                    ("resume", TimerState::Paused { left }) => t.state = TimerState::Running { end: now + left },
                    ("pause" | "resume", _) => {}
                    ("add", state) => {
                        let ms = add.unwrap_or(0);
                        t.total = (t.total + ms).min(TIMER_MAX_MS);
                        t.state = match state {
                            TimerState::Running { end } => TimerState::Running { end: end + ms },
                            TimerState::Paused { left } => TimerState::Paused { left: left + ms },
                        };
                    }
                    _ => return Err(bad("the action is pause, resume or add")),
                }
            }
            ("POST", ["ring"]) => {
                let Some(ring) = &mut self.ring else {
                    return Err((409, "not_ringing", "nothing is ringing".to_owned()));
                };
                match body.get("action").and_then(Value::as_str) {
                    Some("snooze") if ring.snooze(now) => {}
                    Some("snooze") => return Err((409, "no_snooze", "this ring has no snooze".to_owned())),
                    Some("stop") => self.ring = None,
                    _ => return Err(bad("send {action: \"snooze\" or \"stop\"}")),
                }
            }
            _ => return Err((404, "not_found", "no such clock request".to_owned())),
        }
        Ok(())
    }
}

pub struct Store {
    core: Mutex<Core>,
    /// Where the list is kept; none in a test.
    path: Mutex<Option<PathBuf>>,
    changed: Condvar,
    sounder: Mutex<Option<Arc<Sounder>>>,
}

static STORE: LazyLock<Store> = LazyLock::new(|| Store { core: Mutex::new(Core::default()), path: Mutex::new(None), changed: Condvar::new(), sounder: Mutex::new(None) });

fn local_offset(ms: u64) -> i64 {
    crate::dnd::utc_offset_s((ms / 1000) as i64).unwrap_or(0)
}

fn body_of(request: &Request) -> Result<Value, Response> {
    if request.body.iter().all(u8::is_ascii_whitespace) {
        return Ok(json!({}));
    }
    match serde_json::from_slice::<Value>(&request.body) {
        Ok(v) if v.is_object() => Ok(v),
        _ => Err(error_response(400, "bad_request", "the body is a JSON object")),
    }
}

impl Store {
    /// Keeps and publishes the list and the ring, and tells the sound and the timer; called with the core locked.
    fn commit(&self, hub: &Hub, core: &Core) {
        if let Some(path) = self.path.lock().clone() {
            let tmp = path.with_extension("json.tmp");
            let bytes = serde_json::to_vec(&core.saved.to_json()).unwrap_or_default();
            if std::fs::write(&tmp, bytes).and_then(|()| std::fs::rename(&tmp, &path)).is_err() {
                let _ = std::fs::remove_file(&tmp);
            }
        }
        hub.set(TOPIC, core.json(&local_offset));
        if let Some(s) = self.sounder.lock().as_ref() {
            s.set(core.job());
        }
        self.changed.notify_all();
    }

    fn handle_at(&self, hub: &Hub, request: &Request, rest: &[&str], now: u64) -> Response {
        let body = match request.method.as_str() {
            "POST" => match body_of(request) {
                Ok(b) => b,
                Err(r) => return r,
            },
            _ => json!({}),
        };
        let mut core = self.core.lock();
        match core.request(&request.method, rest, &body, now) {
            Ok(()) => {
                if request.method != "GET" {
                    self.commit(hub, &core);
                }
                let mut doc = core.json(&local_offset);
                if let Some(map) = doc.as_object_mut() {
                    map.insert("ok".into(), Value::Bool(true));
                    map.insert("api".into(), json!(API_VERSION));
                    map.insert("now".into(), json!(now));
                }
                Response::json(200, &doc)
            }
            Err((status, code, message)) => error_response(status, code, &message),
        }
    }

    /// Sleeps until something is due and rings it.
    fn run(&self, hub: &Hub) {
        let mut core = self.core.lock();
        loop {
            let now = now_ms();
            if core.step(now, crate::screen::is_on(hub), &local_offset) {
                self.commit(hub, &core);
            }
            match core.next_wake(now, &local_offset) {
                Some(at) => {
                    self.changed.wait_for(&mut core, Duration::from_millis(at.saturating_sub(now).max(1)));
                }
                None => self.changed.wait(&mut core),
            }
        }
    }
}

/// Serves `/v1/clock/...`.
pub fn handle(hub: &Hub, request: &Request, rest: &[&str]) -> Response {
    STORE.handle_at(hub, request, rest, now_ms())
}

/// Reads the kept list, publishes the topic and starts the clock and the sound. Called once, with the helper's context.
pub fn open(ctx: &Ctx) {
    let path = ctx.paths.data_dir.join(FILE);
    let saved = std::fs::File::open(&path)
        .ok()
        .filter(|f| f.metadata().is_ok_and(|m| m.len() <= FILE_MAX))
        .and_then(|f| serde_json::from_reader::<_, Value>(f).ok())
        .map(|v| Saved::from_json(&v))
        .unwrap_or_default();
    let now = now_ms();
    *STORE.path.lock() = Some(path);
    {
        let mut core = STORE.core.lock();
        *core = Core::new(saved, now);
        STORE.commit(&ctx.hub, &core);
    }
    let luna = crate::sys::which(&ctx.config.luna.send).map_or_else(|| ctx.config.luna.send.clone(), |p| p.display().to_string());
    let sounder = Sounder::new(Box::new(Aplay), Box::new(LunaMute(luna)));
    *STORE.sounder.lock() = Some(sounder.clone());
    let spawn = |name: &str, f: Box<dyn FnOnce() + Send>| std::thread::Builder::new().name(name.to_owned()).stack_size(128 * 1024).spawn(f);
    let hub = ctx.hub.clone();
    if let Err(e) = spawn("clock-ring", Box::new(move || sounder.run())).and_then(|_| spawn("clock", Box::new(move || STORE.run(&hub)))) {
        crate::log_info!("clock: the alarm thread did not start ({e}); alarms will not ring");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: u64 = 60_000;
    const H: u64 = 3_600_000;
    /// A Monday 00:00 UTC.
    const MON: u64 = 1_799_625_600_000;

    fn utc(_: u64) -> i64 {
        0
    }

    fn alarm(hour: u8, minute: u8, days: u8) -> Alarm {
        Alarm { id: "a1".into(), label: "Wake up".into(), hour, minute, days, sound: 0, snooze: 10, on: true }
    }

    fn core_with(a: Alarm, now: u64) -> Core {
        Core::new(Saved { alarms: vec![a], ..Saved::default() }, now)
    }

    const OFF: u8 = 0;
    const WEEKDAYS: u8 = 0b001_1111;

    #[test]
    fn the_epoch_day_calendar_has_monday_at_the_start_of_the_week() {
        assert_eq!(((MON / DAY_MS as u64) + 3) % 7, 0);
    }

    #[test]
    fn an_alarm_finds_its_next_day_and_skips_the_days_it_is_off_on() {
        let a = alarm(7, 0, WEEKDAYS);
        // Friday 07:00 is past at Friday 08:00: the next is Monday
        assert_eq!(next_fire(&a, MON + 4 * 24 * H + 8 * H, &utc), Some(MON + 7 * 24 * H + 7 * H));
        assert_eq!(next_fire(&a, MON + 6 * H, &utc), Some(MON + 7 * H));
        assert_eq!(next_fire(&a, MON + 7 * H, &utc), Some(MON + 24 * H + 7 * H), "at the minute it has rung");
        assert_eq!(next_fire(&alarm(7, 0, OFF), MON + 8 * H, &utc), Some(MON + 24 * H + 7 * H), "no days: the next time it is 07:00");
    }

    #[test]
    fn an_alarm_is_read_on_the_tvs_wall_clock_not_in_utc() {
        // UTC-5: 07:00 local is 12:00 UTC
        let west = |_: u64| -5 * 3600;
        assert_eq!(next_fire(&alarm(7, 0, 0x7f), MON, &west), Some(MON + 12 * H));
        // at 20:00 local on Sunday (01:00 UTC Monday) the next 07:00 is Monday's, 12:00 UTC Monday
        assert_eq!(next_fire(&alarm(7, 0, 0x7f), MON + H, &west), Some(MON + 12 * H));
    }

    #[test]
    fn an_alarm_rings_once_when_due_with_the_tv_on_and_a_one_off_turns_itself_off() {
        let mut c = core_with(alarm(7, 0, WEEKDAYS), MON + 6 * H);
        assert!(!c.step(MON + 7 * H - 1, true, &utc));
        assert!(c.step(MON + 7 * H, true, &utc));
        assert!(c.ring.as_ref().is_some_and(|r| r.ringing() && r.label == "Wake up" && r.snooze_ms == 10 * MIN));
        c.ring = None;
        assert!(!c.step(MON + 7 * H + 1000, true, &utc), "it does not ring twice");
        let mut once = core_with(alarm(7, 0, OFF), MON + 6 * H);
        assert!(once.step(MON + 7 * H, true, &utc) && once.ring.is_some() && !once.saved.alarms[0].on);
    }

    #[test]
    fn an_alarm_due_while_the_tv_is_off_or_long_ago_is_missed_and_does_not_wake_anything() {
        let mut c = core_with(alarm(7, 0, OFF), MON + 6 * H);
        assert!(c.step(MON + 7 * H + 5, false, &utc));
        assert!(c.ring.is_none() && !c.saved.alarms[0].on, "missed, and a one-off is spent");
        let mut late = core_with(alarm(7, 0, WEEKDAYS), MON + 6 * H);
        late.step(MON + 7 * H + 3 * MIN, true, &utc);
        assert!(late.ring.is_none(), "a wake three minutes late does not ring");
    }

    #[test]
    fn a_ring_ends_when_the_tv_goes_off_and_a_timer_ends_with_its_sheet() {
        let mut c = Core::new(Saved::default(), MON);
        c.request("POST", &["timers"], &json!({"ms": 5 * MIN, "label": "Tea"}), MON).unwrap();
        assert_eq!(c.next_wake(MON, &utc), Some(MON + 5 * MIN));
        assert!(c.step(MON + 5 * MIN, true, &utc));
        let r = c.ring.clone().unwrap();
        assert_eq!((r.kind, r.label.as_str(), c.saved.timers.len()), (Kind::Timer, "Tea", 0));
        assert!(c.job().is_some_and(|j| !j.through_mute), "a timer respects mute");
        assert_eq!(c.next_wake(MON + 5 * MIN, &utc), Some(MON + 5 * MIN + RING_WATCH_MS));
        assert!(c.step(MON + 5 * MIN + 1000, false, &utc) && c.ring.is_none());
    }

    #[test]
    fn requests_snooze_and_stop_the_ring_and_an_alarm_rings_through_mute() {
        let mut c = core_with(alarm(7, 0, WEEKDAYS), MON + 6 * H);
        assert_eq!(c.request("POST", &["ring"], &json!({"action": "stop"}), MON).unwrap_err().0, 409);
        c.step(MON + 7 * H, true, &utc);
        assert!(c.job().is_some_and(|j| j.through_mute));
        c.request("POST", &["ring"], &json!({"action": "snooze"}), MON + 7 * H + 5000).unwrap();
        assert!(c.job().is_none());
        assert_eq!(c.next_wake(MON + 7 * H + 5000, &utc), Some(MON + 7 * H + 5000 + 10 * MIN));
        assert!(c.step(MON + 7 * H + 5000 + 10 * MIN, true, &utc) && c.job().is_some());
        c.request("POST", &["ring"], &json!({"action": "stop"}), MON + 8 * H).unwrap();
        assert!(c.ring.is_none());
        c.saved.alarms[0].snooze = 0;
        c.step(MON + 24 * H + 7 * H, true, &utc);
        assert_eq!(c.request("POST", &["ring"], &json!({"action": "snooze"}), MON).unwrap_err().0, 409, "snooze Off has no Snooze");
    }

    #[test]
    fn alarms_are_added_replaced_and_removed_with_their_fields_checked_and_the_list_capped() {
        let mut c = Core::default();
        let new = json!({"hour": 6, "minute": 30, "days": 1, "sound": 3, "snooze": 5, "label": "  Run  "});
        c.request("POST", &["alarms"], &new, MON).unwrap();
        assert_eq!((c.saved.alarms[0].id.as_str(), c.saved.alarms[0].label.as_str(), c.saved.alarms[0].on), ("a1", "Run", true));
        c.request("POST", &["alarms"], &json!({"id": "a1", "hour": 6, "minute": 45, "days": 127, "on": false}), MON).unwrap();
        assert_eq!((c.saved.alarms.len(), c.saved.alarms[0].minute, c.saved.alarms[0].on, c.saved.alarms[0].snooze), (1, 45, false, 10));
        for bad in [json!({"hour": 24, "minute": 0, "days": 0}), json!({"hour": 1, "minute": 0, "days": 200}), json!({"hour": 1, "minute": 0}), json!({"hour": 1, "minute": 0, "days": 0, "snooze": 7})] {
            assert_eq!(c.request("POST", &["alarms"], &bad, MON).unwrap_err().0, 400, "{bad}");
        }
        assert_eq!(c.request("POST", &["alarms"], &json!({"id": "zz", "hour": 1, "minute": 0, "days": 0}), MON).unwrap_err().0, 404);
        for _ in 0..MAX_ALARMS {
            let _ = c.request("POST", &["alarms"], &new, MON);
        }
        assert_eq!(c.saved.alarms.len(), MAX_ALARMS);
        c.request("DELETE", &["alarms", "a1"], &json!({}), MON).unwrap();
        assert_eq!(c.saved.alarms.len(), MAX_ALARMS - 1);
    }

    #[test]
    fn a_timer_pauses_resumes_and_takes_more_time() {
        let mut c = Core::default();
        c.request("POST", &["timers"], &json!({"ms": 10 * MIN}), MON).unwrap();
        c.request("POST", &["timers", "t1", "pause"], &json!({}), MON + 4 * MIN).unwrap();
        assert_eq!(c.saved.timers[0].state, TimerState::Paused { left: 6 * MIN });
        assert_eq!(c.next_wake(MON + 9 * MIN, &utc), None, "a paused timer waits for nobody");
        c.request("POST", &["timers", "t1", "add"], &json!({"ms": MIN}), MON + 5 * MIN).unwrap();
        c.request("POST", &["timers", "t1", "resume"], &json!({}), MON + 6 * MIN).unwrap();
        assert_eq!((c.saved.timers[0].state, c.saved.timers[0].total), (TimerState::Running { end: MON + 13 * MIN }, 11 * MIN));
        assert_eq!(c.request("POST", &["timers"], &json!({"ms": 10}), MON).unwrap_err().0, 400);
        assert_eq!(c.request("DELETE", &["timers", "t9"], &json!({}), MON).unwrap_err().0, 404);
    }

    #[test]
    fn the_list_is_kept_in_a_file_and_a_timer_that_ended_while_down_is_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store { core: Mutex::new(Core::default()), path: Mutex::new(Some(dir.path().join(FILE))), changed: Condvar::new(), sounder: Mutex::new(None) };
        let hub = Hub::new(1);
        let call = |method: &str, rest: &[&str], body: &str| {
            let r = Request { method: method.into(), path: String::new(), query: Vec::new(), headers: Vec::new(), body: body.as_bytes().to_vec(), peer: std::net::IpAddr::from([127, 0, 0, 1]) };
            store.handle_at(&hub, &r, rest, MON).status
        };
        assert_eq!(call("POST", &["alarms"], r#"{"hour": 7, "minute": 0, "days": 31, "label": "Wake up"}"#), 200);
        assert_eq!(call("POST", &["timers"], r#"{"ms": 60000}"#), 200);
        assert_eq!(call("POST", &["timers"], r#"{"ms": 3600000}"#), 200);
        let saved = Saved::from_json(&serde_json::from_slice(&std::fs::read(dir.path().join(FILE)).unwrap()).unwrap());
        assert!(!dir.path().join("clock.json.tmp").exists());
        let back = Core::new(saved, MON + 10 * MIN);
        assert_eq!((back.saved.alarms[0].label.as_str(), back.saved.timers.len(), back.saved.timers[0].total), ("Wake up", 1, 3_600_000));
        let topic = hub.get(TOPIC).unwrap();
        assert_eq!((topic["alarms"].as_array().map(Vec::len), topic["timers"].as_array().map(Vec::len), topic["ring"].is_null()), (Some(1), Some(2), true));
    }
}
