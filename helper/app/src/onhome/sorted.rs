//! The sorted order of the Smart home card, for one person: what changed just now first, then what this person uses at this time of day,
//! then the base order (cameras, then the owner's list).
//!
//! Everything here is pure: the clock is passed in. Counts live on the TV only, bounded and decaying: at most [`MAX_THINGS`] things
//! of [`SLOTS`] three-hour slots of local time each per profile, halving every [`HALF_LIFE_S`], written at most every [`WRITE_EVERY_MS`]
//! (and at stop) to `profiles/<id>/onhome-use.json`.

use super::tile::{self, Ent};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io;
use std::path::Path;

pub const SLOTS: usize = 8;
pub const MAX_THINGS: usize = 64;
/// Counts halve every 14 days.
pub const HALF_LIFE_S: f64 = 14.0 * 86_400.0;
/// At most this often is the file written, while counts change.
pub const WRITE_EVERY_MS: u64 = 10 * 60 * 1000;
/// How long a change stays "just changed".
pub const JUST_S: f64 = 600.0;
/// A thing whose every count has decayed below this is forgotten.
const FORGET_BELOW: f64 = 0.05;
/// The biggest file read back: 64 things of up to 128 characters and eight counts are about 16 KB.
pub const FILE_MAX: u64 = 64 * 1024;

/// The three-hour slot of local time an instant is in.
pub fn slot_at(unix_s: i64, utc_offset_s: i64) -> usize {
    ((unix_s + utc_offset_s).rem_euclid(86_400) / 10_800) as usize
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Usage {
    /// Unix seconds the counts were last decayed to.
    stamp: i64,
    things: BTreeMap<String, [f64; SLOTS]>,
}

impl Usage {
    pub fn load(path: &Path) -> Self {
        let Ok(meta) = std::fs::metadata(path) else { return Self::default() };
        if meta.len() > FILE_MAX {
            return Self::default();
        }
        let doc = std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or(Value::Null);
        let mut things = BTreeMap::new();
        for (id, counts) in doc["things"].as_object().into_iter().flatten() {
            let row: Vec<f64> = counts.as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
            if id.len() <= 128 && row.len() == SLOTS && row.iter().all(|c| c.is_finite() && *c >= 0.0) && things.len() < MAX_THINGS {
                let mut slots = [0.0; SLOTS];
                slots.copy_from_slice(&row);
                things.insert(id.clone(), slots);
            }
        }
        Self { stamp: doc["stamp"].as_i64().unwrap_or(0), things }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if self.things.is_empty() {
            return match std::fs::remove_file(path) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            };
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, json!({"stamp": self.stamp, "things": self.things}).to_string())?;
        std::fs::rename(tmp, path)
    }

    /// Brings every count down to `now_s`: halved for each half-life that has passed. A clock that went back changes nothing.
    fn decay(&mut self, now_s: i64) {
        let elapsed = (now_s - self.stamp).max(0) as f64;
        if self.stamp != 0 && elapsed > 0.0 {
            let keep = 0.5f64.powf(elapsed / HALF_LIFE_S);
            for slots in self.things.values_mut() {
                slots.iter_mut().for_each(|c| *c *= keep);
            }
            self.things.retain(|_, slots| slots.iter().any(|c| *c >= FORGET_BELOW));
        }
        if now_s > self.stamp {
            self.stamp = now_s;
        }
    }

    /// One use of `id` in `slot`. At the cap the least used thing makes room.
    pub fn record(&mut self, id: &str, slot: usize, now_s: i64) {
        self.decay(now_s);
        if !self.things.contains_key(id) && self.things.len() >= MAX_THINGS {
            let least = self.things.iter().map(|(k, v)| (v.iter().sum::<f64>(), k.clone())).min_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
            if let Some((_, k)) = least {
                self.things.remove(&k);
            }
        }
        self.things.entry(id.to_owned()).or_insert([0.0; SLOTS])[slot % SLOTS] += 1.0;
    }

    /// How much `id` is used in `slot`, as of `now_s`.
    pub fn score(&self, id: &str, slot: usize, now_s: i64) -> f64 {
        let keep = 0.5f64.powf((now_s - self.stamp).max(0) as f64 / HALF_LIFE_S);
        self.things.get(id).map_or(0.0, |s| s[slot % SLOTS] * keep)
    }

    pub fn len(&self) -> usize {
        self.things.len()
    }

    pub fn is_empty(&self) -> bool {
        self.things.is_empty()
    }
}

/// When each thing's state last changed, for the states that are not numbers. Home Assistant's own stamp (`changed`) is taken when the
/// integration sends one; else the TV stamps the moment it saw the state differ. A state seen for the first time has no stamp: it is not
/// known to have changed.
#[derive(Debug, Default)]
pub struct Stamps {
    seen: BTreeMap<String, (String, Option<f64>)>,
}

impl Stamps {
    /// Looks at one thing and says when it last changed, in Unix seconds. `hint` is the integration's own stamp.
    pub fn observe(&mut self, id: &str, e: &Ent, hint: Option<f64>, now_s: f64) -> Option<f64> {
        if !tile::state_change_counts(id, e) {
            // a number's drift is no news, and a thing that is only unavailable keeps the stamp it had
            return if e.gone() { self.seen.get(id).and_then(|s| s.1) } else { None };
        }
        let at = match self.seen.get(id) {
            Some((state, at)) if hint.is_none() => if *state == e.state { *at } else { Some(now_s) },
            Some(_) | None => hint,
        };
        match self.seen.get_mut(id) {
            Some(slot) => *slot = (e.state.clone(), at),
            None => {
                self.seen.insert(id.to_owned(), (e.state.clone(), at));
            }
        }
        at
    }

    /// Forgets what is no longer there.
    pub fn keep_only(&mut self, present: &dyn Fn(&str) -> bool) {
        self.seen.retain(|id, _| present(id));
    }
}

/// The ids best first: those whose state changed in the last [`JUST_S`] (newest first), then by how much `score` says they are used now,
/// and what ties keeps the base order it came in.
pub fn order(base: &[String], changed: &dyn Fn(&str) -> Option<f64>, score: &dyn Fn(&str) -> f64, now_s: f64) -> Vec<String> {
    let mut rows: Vec<(usize, Option<f64>, f64, &String)> = base
        .iter()
        .enumerate()
        .map(|(i, id)| (i, changed(id).filter(|c| now_s - c >= -60.0 && now_s - c < JUST_S), score(id), id))
        .collect();
    rows.sort_by(|a, b| match (a.1, b.1) {
        (Some(x), Some(y)) => y.total_cmp(&x).then(a.0.cmp(&b.0)),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => b.2.total_cmp(&a.2).then(a.0.cmp(&b.0)),
    });
    rows.into_iter().map(|r| r.3.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const DAY: i64 = 86_400;
    const T0: i64 = 1_800_000_000;

    fn ent(state: &str, attrs: Value) -> Ent {
        Ent { state: state.into(), attrs: attrs.as_object().cloned().unwrap_or_default() }
    }

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn the_slot_is_the_three_hours_of_local_time() {
        let midnight_utc = 1_800_000_000 - 1_800_000_000 % DAY;
        assert_eq!(slot_at(midnight_utc, 0), 0);
        assert_eq!(slot_at(midnight_utc + 3 * 3600 - 1, 0), 0);
        assert_eq!(slot_at(midnight_utc + 3 * 3600, 0), 1);
        assert_eq!(slot_at(midnight_utc + 20 * 3600, 5 * 3600), 0, "past local midnight is the first slot of the next day");
        assert_eq!(slot_at(midnight_utc + 2 * 3600, -3 * 3600), 7, "before local midnight is the last");
    }

    #[test]
    fn what_is_used_in_this_slot_comes_first_and_ties_keep_the_base_order() {
        let mut u = Usage::default();
        for _ in 0..3 {
            u.record("light.b", 2, T0);
        }
        u.record("light.c", 2, T0);
        u.record("light.a", 5, T0);
        let base = ids(&["cam", "light.a", "light.b", "light.c", "light.d"]);
        let sorted = order(&base, &|_| None, &|id| u.score(id, 2, T0), T0 as f64);
        assert_eq!(sorted, ids(&["light.b", "light.c", "cam", "light.a", "light.d"]));
        let other = order(&base, &|_| None, &|id| u.score(id, 5, T0), T0 as f64);
        assert_eq!(other, ids(&["light.a", "cam", "light.b", "light.c", "light.d"]), "another time of day, another order");
    }

    #[test]
    fn a_change_in_the_last_ten_minutes_goes_before_use_newest_first_and_then_stops_counting() {
        let mut u = Usage::default();
        u.record("light.used", 1, T0);
        let base = ids(&["cam", "light.used", "door", "lock"]);
        let at = |id: &str| match id {
            "door" => Some(T0 as f64 - 30.0),
            "lock" => Some(T0 as f64 - 5.0),
            _ => None,
        };
        assert_eq!(order(&base, &at, &|id| u.score(id, 1, T0), T0 as f64), ids(&["lock", "door", "light.used", "cam"]));
        let later = T0 as f64 + 580.0;
        assert_eq!(order(&base, &at, &|id| u.score(id, 1, T0), later)[..2], ids(&["lock", "light.used"])[..], "door is 610 s old, lock 585 s");
        assert_eq!(order(&base, &at, &|id| u.score(id, 1, T0), T0 as f64 + 700.0), ids(&["light.used", "cam", "door", "lock"]));
    }

    #[test]
    fn a_number_sensors_drift_never_counts_as_a_change_but_a_words_state_does() {
        let mut s = Stamps::default();
        let temp = |v: &str| ent(v, json!({"unit_of_measurement": "\u{b0}C", "device_class": "temperature"}));
        for (i, v) in ["21.0", "21.5", "22.0"].into_iter().enumerate() {
            assert_eq!(s.observe("sensor.t", &temp(v), None, T0 as f64 + i as f64), None, "even when the integration stamps it");
            assert_eq!(s.observe("sensor.t", &temp(v), Some(T0 as f64), T0 as f64 + i as f64), None);
        }
        let door = |v: &str| ent(v, json!({"device_class": "door"}));
        assert_eq!(s.observe("binary_sensor.d", &door("off"), None, 100.0), None, "first sight is not a change");
        assert_eq!(s.observe("binary_sensor.d", &door("off"), None, 200.0), None);
        assert_eq!(s.observe("binary_sensor.d", &door("on"), None, 300.0), Some(300.0));
        assert_eq!(s.observe("binary_sensor.d", &door("on"), None, 400.0), Some(300.0), "the stamp holds while the state does");
        assert_eq!(s.observe("binary_sensor.d", &door("off"), Some(350.0), 500.0), Some(350.0), "the integration's stamp wins");
        assert_eq!(s.observe("binary_sensor.d", &door("unavailable"), Some(450.0), 600.0), Some(350.0), "going unavailable is no news");
        assert_eq!(s.observe("binary_sensor.d", &door("off"), None, 700.0), Some(350.0), "and neither is coming back");
        let climate = ent("heat", json!({"current_temperature": 20.0}));
        assert_eq!(s.observe("climate.c", &climate, None, 10.0), None);
        assert_eq!(s.observe("climate.c", &ent("cool", json!({"current_temperature": 20.5})), None, 20.0), Some(20.0), "a mode is a state; the room's temperature is not");
        s.keep_only(&|id| id == "climate.c");
        assert_eq!(s.seen.len(), 1);
    }

    #[test]
    fn counts_halve_every_fourteen_days_and_a_forgotten_thing_leaves() {
        let mut u = Usage::default();
        u.record("light.a", 0, T0);
        assert!((u.score("light.a", 0, T0 + 14 * DAY) - 0.5).abs() < 1e-9);
        assert!((u.score("light.a", 0, T0 + 28 * DAY) - 0.25).abs() < 1e-9);
        u.record("light.b", 0, T0 + 14 * DAY);
        assert!((u.score("light.a", 0, T0 + 14 * DAY) - 0.5).abs() < 1e-9, "decayed by the same law when a use is written");
        u.record("light.b", 0, T0 + 200 * DAY);
        assert_eq!(u.len(), 1, "a thing not used for months is forgotten");
        u.record("light.b", 0, T0 + 100 * DAY);
        assert!(u.score("light.b", 0, T0 + 200 * DAY) > 0.99, "a clock that went back loses nothing");
    }

    #[test]
    fn at_most_sixty_four_things_are_kept_and_the_least_used_makes_room() {
        let mut u = Usage::default();
        for i in 0..MAX_THINGS {
            u.record(&format!("light.t{i}"), 0, T0);
            u.record(&format!("light.t{i}"), 0, T0);
        }
        u.record("light.t0", 0, T0);
        u.record("light.t1", 0, T0);
        u.record("light.new", 3, T0);
        assert_eq!(u.len(), MAX_THINGS);
        assert!(u.score("light.new", 3, T0) > 0.9);
        assert!(u.score("light.t0", 0, T0) > 2.9 && u.score("light.t1", 0, T0) > 2.9, "the busy ones stay");
        assert!(u.score("light.t10", 0, T0) == 0.0, "of the least used the first by name goes");
    }

    #[test]
    fn counts_are_written_back_whole_a_cut_file_is_ignored_and_a_big_one_is_not_read() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("onhome-use.json");
        let mut u = Usage::default();
        u.save(&file).unwrap();
        assert!(!file.exists());
        u.record("light.a", 4, T0);
        u.save(&file).unwrap();
        assert_eq!(Usage::load(&file), u);
        let big = format!("{{\"stamp\":1,\"things\":{{{}}}}}", (0..300).map(|i| format!("\"light.t{i}\":[1,0,0,0,0,0,0,0]")).collect::<Vec<_>>().join(","));
        std::fs::write(&file, big).unwrap();
        assert_eq!(Usage::load(&file).len(), MAX_THINGS, "a file with more is cut to the cap");
        std::fs::write(&file, vec![b' '; FILE_MAX as usize + 1]).unwrap();
        assert!(Usage::load(&file).is_empty());
        std::fs::write(&file, "{\"stamp\":1,\"things\":{\"light.a\":[1,2]}}").unwrap();
        assert!(Usage::load(&file).is_empty(), "a row of the wrong length is dropped");
    }
}
