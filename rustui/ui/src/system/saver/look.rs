//! The numbers of the saver: how bright anything may be, how it dims over time, and how the block glides.
//!
//! The saver is a burn-in rule before it is a picture (`docs/research/oledcare-result.md`, `docs/mocks/BATCH3.md`): the screen is black but for
//! what is shown, everything shown moves, and nothing is bright. The rule is a number here and a test over the rendered frame: **no pixel of
//! the saver is brighter than [`PEAK`] of full white** (97 of 255), whatever the theme says, and the average level of the picture stays a
//! fraction of a percent. A theme can only go lower.
//!
//! Contrast is traded on purpose. Lucent asks 4.5:1 for text and 7:1 for the TV's distance reading; on true black the saver's primary ink is
//! 3.4:1 at its first minute and about 1.4:1 once it has dimmed (against a black that emits nothing: the ratio's 0.05 flare floor does not
//! exist on an OLED, and the marks are read from the dark). Lucent's own rule for the screensaver is "dim clock and urgent state only" (section 9,
//! night rules); the burn-in cap is the limit, not a floor, and waking the TV brings the normal UI back.

use serde_json::Value;

/// The hard ceiling of every pixel of the saver, as a fraction of full white (0.38 of 255 is 97).
pub const PEAK: f32 = 0.38;
/// The inks, as fractions of the cap: the hands, the date, the temperature and the titles of notices; the condition, the values and the ages;
/// the ring, the ticks and the minor marks.
pub const INK1: f32 = 1.0;
pub const INK2: f32 = 0.78;
pub const INK3: f32 = 0.52;
/// The brightest a glow gets, as a fraction of the cap (alpha): a halo is a hint of light, not a second stroke.
pub const GLOW: f32 = 0.10;
/// The saver never dims below this fraction of its first brightness, whatever `dimTo` says: a clock that cannot be seen is a black screen.
pub const FLOOR: f32 = 0.25;

/// Black comes in over this long when the saver comes up, and the block holds still until it has.
pub const FADE_IN_MS: u32 = 700;
/// How long the block takes to cross its own width: a slow drift (about 30 px a second for a 900 px block on a 1080p screen), steady in
/// a screen's whole time up (a block that stands still, or steps, wears the same pixels). 2 s read as racing across the screen on the set.
pub const CROSS_MS: f64 = 30_000.0;
/// How often the block crosses the room up and down for each time it crosses it side to side: an irrational, so the path never closes on
/// itself and in time covers the whole screen.
pub const SLOPE: f64 = 0.618_033_988_749_895;
/// The fastest and the slowest the glide goes, as the time to cross the block's own width, for the hold of Up and Down while the saver is up.
pub const FASTEST_MS: f64 = 1500.0;
pub const SLOWEST_MS: f64 = 120_000.0;
/// The glide's pace as a multiple of the default, kept within these two.
pub const PACE_MIN: f64 = CROSS_MS / SLOWEST_MS;
pub const PACE_MAX: f64 = CROSS_MS / FASTEST_MS;
/// A held Up or Down changes the pace by this factor every `STEP_MS`: twice in a second.
pub const PACE_STEP: f64 = 1.189_207_115_002_721;
pub const STEP_MS: u64 = 250;

/// What the owner chose (`theme.screensaver`), read the way the QML does, with the shipped theme's numbers for what is missing.
#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// `style: off`.
    pub off: bool,
    pub dim: bool,
    /// The level the saver dims to, of its first.
    pub dim_to: f32,
    pub dim_over_ms: u64,
    /// The brightest any pixel gets: `min(PEAK, clockLevel)`.
    pub cap: f32,
    /// After this long up the TV is put in standby; 0 never.
    pub standby_ms: u64,
    /// The weather, the saver's items and the notices around the clock.
    pub glance: bool,
    pub reduced: bool,
    /// How long a key is held for the hold's meaning (`motion.holdMs`, Home's own).
    pub hold_ms: u64,
}

fn num(v: Option<&Value>, default: f64) -> f64 {
    v.and_then(Value::as_f64).filter(|n| n.is_finite()).unwrap_or(default)
}

impl Config {
    /// `theme` is the merged theme; `reduced` the person's setting (the second hand steps once a second; the glide is burn-in care and stays).
    pub fn from_theme(theme: &Value, reduced: bool) -> Config {
        let s = theme.get("screensaver").unwrap_or(&Value::Null);
        let flag = |k: &str| s.get(k).and_then(Value::as_bool) != Some(false);
        let level = num(s.get("clockLevel"), 0.4).clamp(0.05, 1.0) as f32;
        Config {
            off: s.get("style").and_then(Value::as_str) == Some("off"),
            dim: flag("dim"),
            dim_to: (num(s.get("dimTo"), 0.4) as f32).clamp(FLOOR, 1.0),
            dim_over_ms: (num(s.get("dimOverMin"), 20.0).clamp(1.0, 600.0) * 60_000.0) as u64,
            cap: level.min(PEAK),
            standby_ms: (num(s.get("standbyHours"), 4.0).clamp(0.0, 48.0) * 3_600_000.0) as u64,
            glance: flag("glance"),
            reduced,
            hold_ms: theme.pointer("/motion/holdMs").and_then(Value::as_u64).unwrap_or(700).clamp(100, 5000),
        }
    }
}

/// How bright the saver is `up_ms` after it came up, of its first: down to `dim_to` over `dim_over_ms`, in steps of a half percent (the
/// compositor is told when this changes, not every frame).
pub fn level(cfg: &Config, up_ms: u64) -> f32 {
    if !cfg.dim {
        return 1.0;
    }
    let done = (up_ms as f64 / cfg.dim_over_ms as f64).min(1.0) as f32;
    let raw = 1.0 - (1.0 - cfg.dim_to) * done;
    (raw * 200.0).round() / 200.0
}

/// A small generator of the block's next spot (xorshift64*): the spot is not a secret, only never the same twice in a row.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed | 1)
    }

    /// 0 up to 1, not including 1.
    pub fn unit(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        let v = x.wrapping_mul(0x2545_F491_4F6C_DD1D);
        ((v >> 40) as f32) / (1u64 << 24) as f32
    }
}

/// The room the block may move in on `screen` for a block of `block`: the whole screen. The block is the tight bounds of what is drawn, so
/// that the clock's ring and the words touch the real edges as it turns.
pub fn room(screen: (f32, f32), block: (f32, f32)) -> (f32, f32) {
    ((screen.0 - block.0).max(0.0), (screen.1 - block.1).max(0.0))
}

/// Where a wave that rises and falls between 0 and `r` at a steady pace is after it has run `s`: the bounce of a block between two walls.
fn bounce(s: f64, r: f64) -> f64 {
    if r <= 0.0 {
        return 0.0;
    }
    let m = s.rem_euclid(2.0 * r);
    if m <= r { m } else { 2.0 * r - m }
}

/// The block's path: a straight glide at a steady speed that bounces off the edges of the screen, like a logo on a menu screen. It is a
/// function of the time since the glide began, so that it needs no state, never stops and can be drawn as one straight run at a time
/// between two bounces ([`Glide::next_turn`]), which the compositor flies on its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glide {
    /// How far the block's corner may go from the screen's.
    room: (f64, f64),
    /// Pixels a millisecond.
    speed: (f64, f64),
    /// Where on its way to and fro each axis starts, in pixels of a cycle of twice the room.
    start: (f64, f64),
}

impl Glide {
    /// The glide of a block of `block` pixels on `screen`, from `phase` (fractions of a cycle of each axis, 0 up to 1). Sideways it is
    /// `CROSS_MS` per block width; up and down it goes at the pace that crosses the room `SLOPE` times as often as it does sideways (its ratio
    /// to the room's kept within a quarter to four, so that a thin room does not make it race).
    pub fn new(screen: (f32, f32), block: (f32, f32), phase: (f32, f32)) -> Glide {
        let r = room(screen, block);
        let vx = f64::from(block.0.max(1.0)) / CROSS_MS;
        let vy = if r.0 > 0.0 { vx * SLOPE * f64::from(r.1 / r.0).clamp(0.25, 4.0) } else { vx * SLOPE };
        Glide {
            room: (f64::from(r.0), f64::from(r.1)),
            speed: (vx, vy),
            start: (f64::from(phase.0) * 2.0 * f64::from(r.0), f64::from(phase.1) * 2.0 * f64::from(r.1)),
        }
    }

    /// This glide at `pace` times the pace of the default (a hold of Up or Down changes it).
    pub fn paced(mut self, pace: f64) -> Glide {
        self.speed = (self.speed.0 * pace, self.speed.1 * pace);
        self
    }

    /// The phase that carries on from where this glide is at `t_ms` on a new `screen` and `block` (the words changed, and so did the bounds
    /// of what is drawn) and at a new `pace`: the block keeps its way and its place, moved by `shift` (how far its corner moved in the
    /// picture) and kept inside.
    pub fn phase_after(&self, t_ms: f64, screen: (f32, f32), block: (f32, f32), shift: (f32, f32), pace: f64) -> (f32, f32) {
        let next = Glide::new(screen, block, (0.0, 0.0)).paced(pace);
        let axis = |start: f64, v: f64, r: f64, shift: f64, r2: f64, v2: f64| -> f32 {
            if r2 <= 0.0 {
                return 0.0;
            }
            let s = start + v * t_ms;
            let m = s.rem_euclid((2.0 * r).max(f64::MIN_POSITIVE));
            let (p, up) = if r <= 0.0 { (0.0, true) } else if m <= r { (m, true) } else { (2.0 * r - m, false) };
            let p = (p + shift).clamp(0.0, r2);
            let s2 = if up { p } else { 2.0 * r2 - p };
            ((s2 - v2 * t_ms).rem_euclid(2.0 * r2) / (2.0 * r2)) as f32
        };
        (axis(self.start.0, self.speed.0, self.room.0, f64::from(shift.0), next.room.0, next.speed.0), axis(self.start.1, self.speed.1, self.room.1, f64::from(shift.1), next.room.1, next.speed.1))
    }

    /// The block's top-left corner `t_ms` after the glide began, in pixels of the screen (a fraction of one: the compositor places a layer
    /// between pixels).
    pub fn at(&self, t_ms: f64) -> (f32, f32) {
        let x = bounce(self.start.0 + self.speed.0 * t_ms, self.room.0);
        let y = bounce(self.start.1 + self.speed.1 * t_ms, self.room.1);
        (x as f32, y as f32)
    }

    /// When the block next turns at a wall after `t_ms` (one standing at a wall turns at the next): the path is a straight line until then.
    /// None for a block with no room to move in.
    pub fn next_turn(&self, t_ms: f64) -> Option<f64> {
        let one = |start: f64, v: f64, r: f64| (r > 0.0).then(|| ((((start + v * t_ms) / r) + 1e-9).floor() + 1.0).mul_add(r, -start) / v);
        match (one(self.start.0, self.speed.0, self.room.0), one(self.start.1, self.speed.1, self.room.1)) {
            (Some(x), Some(y)) => Some(x.min(y)),
            (x, y) => x.or(y),
        }
    }
}

/// `value` of an ink at `strength` of the cap and `level` of the dim, as the 0 to 255 a channel carries: never more than the cap.
pub fn channel(cap: f32, strength: f32, ink: u8) -> u8 {
    let top = (cap * 255.0).round();
    ((f32::from(ink) / 255.0 * top * strength.clamp(0.0, 1.0)).round()).min(top) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn cfg(v: Value) -> Config {
        Config::from_theme(&json!({"screensaver": v}), false)
    }

    #[test]
    fn a_theme_that_says_nothing_gets_the_shipped_numbers_and_the_cap_can_only_go_down() {
        let c = Config::from_theme(&json!({}), false);
        assert_eq!((c.dim_to, c.dim_over_ms, c.cap), (0.4, 20 * 60_000, 0.38));
        assert_eq!(c.standby_ms, 4 * 3_600_000);
        assert!(c.dim && c.glance && !c.off);
        assert_eq!(cfg(json!({"clockLevel": 0.9})).cap, PEAK, "a bright theme is held to the cap");
        assert_eq!(cfg(json!({"clockLevel": 0.2})).cap, 0.2, "a dim one is believed");
        assert_eq!(cfg(json!({"clockLevel": 0.0})).cap, 0.05, "and never to nothing");
        assert_eq!(cfg(json!({"dimTo": 0.01})).dim_to, FLOOR, "a clock that cannot be seen is a black screen");
        assert!(cfg(json!({"style": "off"})).off);
        assert_eq!(cfg(json!({"clockLevel": "bright", "dimOverMin": null})).cap, 0.38, "a value of the wrong kind is not taken");
    }

    #[test]
    fn the_level_runs_down_to_dim_to_over_the_time_and_stays() {
        let c = cfg(json!({"dimTo": 0.4, "dimOverMin": 20}));
        assert_eq!(level(&c, 0), 1.0);
        assert!((level(&c, 10 * 60_000) - 0.7).abs() < 0.006);
        assert!((level(&c, 20 * 60_000) - 0.4).abs() < 0.006);
        assert!((level(&c, 5 * 3_600_000) - 0.4).abs() < 0.006, "and no lower");
        assert_eq!(level(&cfg(json!({"dim": false})), 3_600_000), 1.0);
        let mut last = 1.0;
        for m in 0..=25 {
            let l = level(&c, m * 60_000);
            assert!(l <= last, "it only goes down");
            last = l;
        }
    }

    #[test]
    fn the_block_glides_at_a_steady_calm_pace_and_crosses_its_own_width_in_the_time_set() {
        let (screen, block) = ((1920.0, 1080.0), (900.0, 540.0));
        let g = Glide::new(screen, block, (0.36, 0.58));
        // the way along x over the time to cross, summed in small steps through any bounce, is the block's width
        let mut way = 0.0;
        let mut prev = g.at(0.0);
        for i in 1..=2000 {
            let p = g.at(f64::from(i) * CROSS_MS / 2000.0);
            way += f64::from((p.0 - prev.0).abs());
            prev = p;
        }
        assert!((way - 900.0).abs() < 3.0, "{way}");
    }

    #[test]
    fn the_glide_never_stops_stays_on_the_screen_and_visits_every_region_within_sixty_sweeps() {
        for (screen, block) in [((1920.0, 1080.0), (900.0, 540.0)), ((1920.0, 1080.0), (760.0, 380.0)), ((3840.0, 2160.0), (1800.0, 1080.0)), ((1920.0, 1080.0), (338.0, 338.0))] {
            for phase in [(0.0, 0.0), (0.36, 0.58), (0.97, 0.2)] {
                let g = Glide::new(screen, block, phase);
                let r = room(screen, block);
                let mut seen = [[false; 4]; 3];
                let mut prev = g.at(0.0);
                // the bound is sixty times the time to cross the room side to side, whatever the pace; a step is a twentieth of a block's crossing
                let (step, steps) = (CROSS_MS / 20.0, (60.0 * f64::from(r.0) / g.speed.0 / (CROSS_MS / 20.0)).ceil() as u32);
                for i in 1..=steps {
                    let p = g.at(f64::from(i) * step);
                    assert!(p.0 >= -0.01 && p.0 <= r.0 + 0.01 && p.1 >= -0.01 && p.1 <= r.1 + 0.01, "{p:?} is on the screen: {screen:?} {block:?} {phase:?}");
                    assert!((p.0 - prev.0).hypot(p.1 - prev.1) > block.0 / 1000.0, "it never stops: {prev:?} -> {p:?}");
                    let cell = |v: f32, room: f32, n: usize| ((v / room * n as f32) as usize).min(n - 1);
                    seen[cell(p.1, r.1, 3)][cell(p.0, r.0, 4)] = true;
                    prev = p;
                }
                assert!(seen.iter().flatten().all(|v| *v), "every region of the room is visited: {seen:?} {screen:?} {block:?} {phase:?}");
            }
        }
    }

    #[test]
    fn at_every_turn_the_block_touches_one_or_two_edges_of_the_screen_and_never_leaves_it() {
        for (screen, block) in [((1920.0, 1080.0), (900.0, 540.0)), ((1920.0, 1080.0), (338.0, 338.0))] {
            let g = Glide::new(screen, block, (0.36, 0.58));
            let mut t = 0.0;
            for _ in 0..200 {
                let turn = g.next_turn(t).expect("a block with room turns");
                assert!(turn > t, "{t} {turn}");
                let (a, b) = (g.at(t), g.at(turn));
                let mid = g.at((t + turn) / 2.0);
                assert!((mid.0 - (a.0 + b.0) / 2.0).abs() < 0.01 && (mid.1 - (a.1 + b.1) / 2.0).abs() < 0.01, "one straight line: {a:?} {mid:?} {b:?}");
                let touching = [b.0, screen.0 - (b.0 + block.0), b.1, screen.1 - (b.1 + block.1)];
                assert!(touching.iter().all(|d| *d >= -0.01), "inside the screen: {b:?}");
                let n = touching.iter().filter(|d| d.abs() < 0.5).count();
                assert!((1..=2).contains(&n), "it turns at one or two edges: {b:?} {touching:?}");
                t = turn;
            }
        }
        assert_eq!(Glide::new((1920.0, 1080.0), (1920.0, 1080.0), (0.5, 0.5)).next_turn(0.0), None, "a block that fills the screen has none to move in");
    }

    #[test]
    fn a_new_size_of_block_keeps_its_place_and_its_way_and_stays_inside() {
        let screen = (1920.0, 1080.0);
        let g = Glide::new(screen, (900.0, 540.0), (0.3, 0.7));
        let t = 123_456.0;
        let before = g.at(t);
        let (later_x, later_y) = {
            let p = g.at(t + 10.0);
            (p.0 > before.0, p.1 > before.1)
        };
        for (block, shift) in [((900.0, 600.0), (0.0, 0.0)), ((600.0, 400.0), (5.0, -3.0)), ((1800.0, 1000.0), (0.0, 40.0))] {
            let n = Glide::new(screen, block, g.phase_after(t, screen, block, shift, 1.0));
            let r = room(screen, block);
            let want = ((before.0 + shift.0).clamp(0.0, r.0), (before.1 + shift.1).clamp(0.0, r.1));
            let p = n.at(t);
            assert!((p.0 - want.0).abs() < 0.05 && (p.1 - want.1).abs() < 0.05, "{block:?}: {p:?} {want:?}");
            let q = n.at(t + 10.0);
            // the way on is the same one, unless the wall is where it stands
            assert!(((q.0 > p.0) == later_x) || p.0 <= 0.05 || p.0 >= r.0 - 0.05, "{block:?}");
            assert!(((q.1 > p.1) == later_y) || p.1 <= 0.05 || p.1 >= r.1 - 0.05, "{block:?}");
        }
    }

    #[test]
    fn a_channel_never_exceeds_the_cap() {
        for ink in [0u8, 90, 200, 255] {
            for s in [0.0, 0.5, 1.0, 2.0] {
                assert!(channel(0.38, s, ink) <= 97, "{ink} at {s}");
            }
        }
        assert_eq!(channel(0.38, 1.0, 255), 97);
        assert_eq!(channel(0.38, INK3, 255), 50);
        assert_eq!(channel(0.2, 1.0, 255), 51);
    }

    #[test]
    fn the_random_numbers_are_in_range_and_not_one_value() {
        let mut r = Rng::new(0);
        let v: Vec<f32> = (0..1000).map(|_| r.unit()).collect();
        assert!(v.iter().all(|x| (0.0..1.0).contains(x)));
        let mean = v.iter().sum::<f32>() / 1000.0;
        assert!((0.4..0.6).contains(&mean), "{mean}");
    }
}
