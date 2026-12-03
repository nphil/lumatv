//! How an alarm or a timer rings: the ring's own state (ringing, snoozed, over), the sound and the thread that plays it.
//!
//! **Ring.** An alarm rings up to `RING_CAP_MS` unanswered, then snoozes itself once (for the alarm's own snooze time) and rings up to the
//! cap again, then stops. A press of Snooze starts the snooze at once and leaves the one self-snooze unused. An alarm whose snooze is Off
//! has no Snooze and no self-snooze. A timer snoozes for a minute ("1 more min") and never snoozes itself.
//!
//! **Sound.** The TV's mixed output (`plug:media`, as the voice assistant speaks through) plays a short phrase over and over; each phrase is
//! scaled by a gain that rises from quiet to full over `RISE_MS`. An alarm rings through the TV's mute (the mute is lifted for the ring and
//! put back after it); a timer respects it.

use crate::timeutil::now_ms;
use parking_lot::{Condvar, Mutex};
use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

/// A ring left unanswered this long snoozes itself, or stops.
pub const RING_CAP_MS: u64 = 600_000;
/// "1 more min" on a timer's sheet.
pub const TIMER_SNOOZE_MS: u64 = 60_000;
/// How long the volume takes to rise from `GAIN_FLOOR` to full.
pub const RISE_MS: u64 = 30_000;
const GAIN_FLOOR: f32 = 0.04;
const RATE: u32 = 16_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Alarm,
    Timer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Ringing { since: u64 },
    Snoozed { until: u64 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ring {
    pub kind: Kind,
    pub id: String,
    pub label: String,
    pub h: u8,
    pub m: u8,
    pub sound: String,
    /// What Snooze waits; 0: this ring has no Snooze.
    pub snooze_ms: u64,
    /// Whether an unanswered ring snoozes itself once.
    pub self_snooze: bool,
    pub self_snoozed: bool,
    pub phase: Phase,
}

impl Ring {
    pub fn ringing(&self) -> bool {
        matches!(self.phase, Phase::Ringing { .. })
    }

    /// When the ring next changes by itself.
    pub fn next_at(&self) -> u64 {
        match self.phase {
            Phase::Ringing { since } => since + RING_CAP_MS,
            Phase::Snoozed { until } => until,
        }
    }

    /// Advances to `now`; false when the ring is over.
    pub fn tick(&mut self, now: u64) -> bool {
        while now >= self.next_at() {
            match self.phase {
                Phase::Snoozed { until } => self.phase = Phase::Ringing { since: until },
                Phase::Ringing { since } if self.self_snooze && !self.self_snoozed && self.snooze_ms > 0 => {
                    self.self_snoozed = true;
                    self.phase = Phase::Snoozed { until: since + RING_CAP_MS + self.snooze_ms };
                }
                Phase::Ringing { .. } => return false,
            }
        }
        true
    }

    /// Snooze pressed; false when this ring has none.
    pub fn snooze(&mut self, now: u64) -> bool {
        if self.snooze_ms == 0 || !self.ringing() {
            return false;
        }
        self.phase = Phase::Snoozed { until: now + self.snooze_ms };
        true
    }
}

/// The volume's factor `elapsed_ms` into a ring: quiet at first, full after `RISE_MS`.
pub fn gain(elapsed_ms: u64) -> f32 {
    let t = (elapsed_ms as f32 / RISE_MS as f32).min(1.0);
    GAIN_FLOOR + (1.0 - GAIN_FLOOR) * t
}

pub const SOUNDS: [&str; 4] = ["chime", "sunrise", "pulse", "birds"];

fn note(out: &mut Vec<f32>, hz: f32, to_hz: f32, secs: f32, attack: f32) {
    let n = (secs * RATE as f32) as usize;
    for i in 0..n {
        let t = i as f32 / n as f32;
        let f = hz + (to_hz - hz) * t;
        let env = (t / attack.max(0.001)).min(1.0) * (1.0 - t).powi(2);
        let phase = std::f32::consts::TAU * f * (i as f32 / RATE as f32);
        out.push(phase.sin() * env * 0.8);
    }
}

fn rest(out: &mut Vec<f32>, secs: f32) {
    out.resize(out.len() + (secs * RATE as f32) as usize, 0.0);
}

/// One phrase of a sound, 16 kHz mono, peak below 1.0. An unknown name is the chime.
pub fn phrase(sound: &str) -> Vec<f32> {
    let mut out = Vec::new();
    match sound {
        "sunrise" => {
            for hz in [523.0, 659.0, 784.0, 1047.0] {
                note(&mut out, hz, hz, 0.6, 0.25);
            }
            rest(&mut out, 1.2);
        }
        "pulse" => {
            for _ in 0..2 {
                note(&mut out, 1000.0, 1000.0, 0.14, 0.05);
                rest(&mut out, 0.1);
            }
            rest(&mut out, 0.9);
        }
        "birds" => {
            for _ in 0..3 {
                note(&mut out, 2000.0, 3200.0, 0.12, 0.1);
                rest(&mut out, 0.08);
            }
            rest(&mut out, 1.2);
        }
        _ => {
            for hz in [880.0, 1175.0, 1480.0] {
                note(&mut out, hz, hz, 0.45, 0.02);
            }
            rest(&mut out, 1.4);
        }
    }
    out
}

/// A phrase as little-endian 16-bit samples at `gain`.
pub fn pcm(phrase: &[f32], gain: f32) -> Vec<u8> {
    phrase.iter().flat_map(|s| ((s * gain * f32::from(i16::MAX)) as i16).to_le_bytes()).collect()
}

/// Where the sound goes.
pub trait Player: Send + Sync {
    /// Plays `pcm` (16 kHz mono 16-bit) and returns when it has played or `stop` says so.
    fn play(&self, pcm: &[u8], stop: &dyn Fn() -> bool);
}

/// The TV's mute.
pub trait Mute: Send + Sync {
    fn muted(&self) -> Option<bool>;
    fn set_muted(&self, muted: bool);
}

pub struct Aplay;

impl Player for Aplay {
    fn play(&self, pcm: &[u8], stop: &dyn Fn() -> bool) {
        let rate = RATE.to_string();
        let args = ["-q", "-D", "plug:media", "-t", "raw", "-f", "S16_LE", "-c", "1", "-r", rate.as_str()];
        let Ok(mut child) = Command::new("aplay").args(args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else {
            // no player on this machine: keep the phrase's length so the loop does not spin
            std::thread::sleep(Duration::from_millis(500));
            return;
        };
        if let Some(mut stdin) = child.stdin.take() {
            for chunk in pcm.chunks(4096) {
                if stop() || stdin.write_all(chunk).is_err() {
                    break;
                }
            }
        }
        if stop() {
            let _ = child.kill();
        }
        let _ = child.wait();
    }
}

/// The audio service's mute, through `luna-send`.
pub struct LunaMute(pub String);

impl Mute for LunaMute {
    fn muted(&self) -> Option<bool> {
        crate::luna::once(&self.0, "luna://com.webos.service.audio/master/getVolume", "{}")?.pointer("/volumeStatus/muteStatus")?.as_bool()
    }

    fn set_muted(&self, muted: bool) {
        let _ = crate::luna::once(&self.0, "luna://com.webos.service.audio/master/setMuted", &format!("{{\"muted\":{muted}}}"));
    }
}

/// What the sound thread is to play: from when, which sound, and whether it rings through the mute.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Job {
    pub since: u64,
    pub sound: String,
    pub through_mute: bool,
}

pub struct Sounder {
    job: Mutex<Option<Job>>,
    wake: Condvar,
    player: Box<dyn Player>,
    mute: Box<dyn Mute>,
}

impl Sounder {
    pub fn new(player: Box<dyn Player>, mute: Box<dyn Mute>) -> Arc<Self> {
        Arc::new(Self { job: Mutex::new(None), wake: Condvar::new(), player, mute })
    }

    /// Starts, changes or (with none) ends the sound.
    pub fn set(&self, job: Option<Job>) {
        let mut cur = self.job.lock();
        if *cur != job {
            *cur = job;
            self.wake.notify_all();
        }
    }

    /// The sound thread: idle until there is a job.
    pub fn run(&self) {
        loop {
            let job = {
                let mut cur = self.job.lock();
                loop {
                    match cur.clone() {
                        Some(job) => break job,
                        None => self.wake.wait(&mut cur),
                    }
                }
            };
            let lifted = job.through_mute && self.mute.muted() == Some(true);
            if lifted {
                self.mute.set_muted(false);
            }
            let notes = phrase(&job.sound);
            let current = |j: &Job| self.job.lock().as_ref() == Some(j);
            while current(&job) {
                let bytes = pcm(&notes, gain(now_ms().saturating_sub(job.since)));
                self.player.play(&bytes, &|| !current(&job));
            }
            if lifted {
                self.mute.set_muted(true);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: u64 = 60_000;

    fn alarm(snooze_min: u64) -> Ring {
        Ring {
            kind: Kind::Alarm,
            id: "a1".into(),
            label: "Wake up".into(),
            h: 7,
            m: 0,
            sound: "chime".into(),
            snooze_ms: snooze_min * MIN,
            self_snooze: true,
            self_snoozed: false,
            phase: Phase::Ringing { since: 0 },
        }
    }

    #[test]
    fn an_unanswered_alarm_snoozes_itself_once_then_stops_after_ten_minutes_each() {
        let mut r = alarm(5);
        assert!(r.tick(10 * MIN - 1) && r.ringing());
        assert!(r.tick(10 * MIN) && !r.ringing(), "the first ten minutes end in the self-snooze");
        assert_eq!(r.next_at(), 15 * MIN);
        assert!(r.tick(15 * MIN) && r.ringing());
        assert!(r.tick(25 * MIN - 1));
        assert!(!r.tick(25 * MIN), "after the second ten minutes it stops");
    }

    #[test]
    fn a_late_wake_runs_every_step_it_missed() {
        let mut r = alarm(5);
        assert!(!r.tick(40 * MIN));
        let mut r = alarm(5);
        assert!(r.tick(17 * MIN) && r.ringing() && r.phase == Phase::Ringing { since: 15 * MIN });
    }

    #[test]
    fn a_pressed_snooze_waits_its_time_and_leaves_the_self_snooze_for_the_next_ring() {
        let mut r = alarm(10);
        assert!(r.snooze(MIN) && !r.ringing());
        assert!(r.tick(11 * MIN) && r.ringing() && !r.self_snoozed);
        assert!(r.tick(21 * MIN) && !r.ringing() && r.self_snoozed);
    }

    #[test]
    fn snooze_off_has_no_snooze_and_no_self_snooze_and_a_timer_never_snoozes_itself() {
        let mut off = alarm(0);
        assert!(!off.snooze(1));
        assert!(!off.tick(10 * MIN));
        let mut timer = Ring { kind: Kind::Timer, snooze_ms: TIMER_SNOOZE_MS, self_snooze: false, ..alarm(0) };
        assert!(timer.snooze(5) && timer.tick(5 + MIN) && timer.ringing());
        assert!(!timer.tick(5 + MIN + RING_CAP_MS));
    }

    #[test]
    fn the_volume_rises_from_quiet_to_full_over_thirty_seconds() {
        assert!((gain(0) - GAIN_FLOOR).abs() < 1e-6);
        assert!(gain(15_000) > gain(5_000));
        assert!((gain(RISE_MS) - 1.0).abs() < 1e-6 && (gain(10 * MIN) - 1.0).abs() < 1e-6);
        let quiet = pcm(&phrase("chime"), gain(0));
        let loud = pcm(&phrase("chime"), 1.0);
        let peak = |b: &[u8]| b.chunks(2).map(|c| i16::from_le_bytes([c[0], c[1]]).unsigned_abs()).max().unwrap();
        assert!(peak(&quiet) < peak(&loud) / 10 && peak(&loud) > 10_000);
    }

    #[test]
    fn every_sound_is_a_phrase_of_one_to_five_seconds_that_does_not_clip() {
        for s in SOUNDS {
            let p = phrase(s);
            let secs = p.len() as f32 / RATE as f32;
            assert!((1.0..5.0).contains(&secs), "{s}: {secs}");
            assert!(p.iter().all(|v| v.abs() <= 0.85), "{s}");
        }
    }
}
