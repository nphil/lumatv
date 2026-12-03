//! The time in other places, for the World clocks face: a zone read from the system's `zoneinfo` (a TZif file: its transitions, then its
//! POSIX rule for the years after them), with no zone state of the process touched (`localtime_r` is the TV's own zone; setting `TZ` to
//! read another would change every other reader's time). A place whose zone cannot be read is left out of the face rather than shown at
//! the wrong time.

use super::clock::{Civil, days_in_month, weekday_of};

const ZONEINFO: &str = "/usr/share/zoneinfo";

/// A zone: the transitions in force up to a year, and the rule after the last of them.
#[derive(Clone, Debug, PartialEq)]
pub struct Zone {
    /// Offsets from UTC in seconds, east positive, by transition type; the first is what holds before the first transition.
    types: Vec<i32>,
    /// (the instant it starts at, its type), in order.
    transitions: Vec<(i64, u8)>,
    rule: Option<Rule>,
}

/// A POSIX `TZ` rule with month-week-day changeovers: `std` and `dst` offsets (east positive), when each starts, in local seconds of the day
/// before it (`dst` begins at `start` on the standard clock and ends at `end` on the daylight one).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rule {
    std: i32,
    dst: i32,
    start: Change,
    end: Change,
}

/// The `week`th `weekday` (0 Sunday; week 5 is the last) of `month`, at `secs` into the day.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Change {
    month: u32,
    week: u32,
    weekday: u32,
    secs: i32,
}

impl Zone {
    /// The zone `name` names (`America/New_York`) in the system's zoneinfo; `None` where it is not there or is not a plain zone name.
    pub fn load(name: &str) -> Option<Self> {
        let plain = !name.is_empty() && !name.starts_with('/') && !name.split('/').any(|p| p.is_empty() || p == "." || p == "..") && name.chars().all(|c| c.is_ascii_alphanumeric() || "_+-/".contains(c));
        if !plain {
            return None;
        }
        Self::parse(&std::fs::read(format!("{ZONEINFO}/{name}")).ok()?)
    }

    /// A TZif file's second (64-bit) block and its footer.
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let be32 = |at: usize| bytes.get(at..at + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize);
        let counts = |at: usize| -> Option<[usize; 6]> {
            if bytes.get(at..at + 4)? != b"TZif" {
                return None;
            }
            let mut c = [0; 6];
            for (i, v) in c.iter_mut().enumerate() {
                *v = be32(at + 20 + 4 * i)?;
            }
            Some(c)
        };
        // counts: isutc, isstd, leap, time, type, char
        let v1 = counts(0)?;
        let skip = v1[3] * 5 + v1[4] * 6 + v1[5] + v1[2] * 8 + v1[1] + v1[0];
        let head = 44 + skip;
        let [isutc, isstd, leap, time, typ, chars] = counts(head)?;
        let mut at = head + 44;
        let times = bytes.get(at..at + time * 8)?;
        at += time * 8;
        let idx = bytes.get(at..at + time)?;
        at += time;
        let ttinfo = bytes.get(at..at + typ * 6)?;
        at += typ * 6 + chars + leap * 12 + isstd + isutc;
        let types: Vec<i32> = ttinfo.chunks_exact(6).map(|t| i32::from_be_bytes([t[0], t[1], t[2], t[3]])).collect();
        let transitions: Vec<(i64, u8)> = times.chunks_exact(8).zip(idx).map(|(t, i)| (i64::from_be_bytes([t[0], t[1], t[2], t[3], t[4], t[5], t[6], t[7]]), *i)).collect();
        if types.is_empty() || transitions.iter().any(|(_, i)| *i as usize >= types.len()) {
            return None;
        }
        let footer = bytes.get(at..).and_then(|f| std::str::from_utf8(f).ok()).map(|f| f.trim_matches('\n'));
        let rule = footer.and_then(Rule::parse);
        // a zone with no rule that has no transitions at all holds its one offset; one that ends on a rule-less footer keeps its last type
        Some(Self { types, transitions, rule })
    }

    /// The offset from UTC at the instant `epoch_s`, east positive, in seconds.
    pub fn offset(&self, epoch_s: i64) -> i32 {
        match self.transitions.last() {
            Some(&(last, _)) if epoch_s >= last => match self.rule {
                Some(rule) => rule.offset(epoch_s),
                None => self.types[self.transitions[self.transitions.len() - 1].1 as usize],
            },
            Some(_) => {
                let i = self.transitions.partition_point(|(t, _)| *t <= epoch_s);
                if i == 0 { self.types[0] } else { self.types[self.transitions[i - 1].1 as usize] }
            }
            None => self.rule.map_or(self.types[0], |r| r.offset(epoch_s)),
        }
    }

    /// The calendar and the clock in this zone at `epoch_ms`.
    pub fn civil(&self, epoch_ms: u64) -> Civil {
        let secs = (epoch_ms / 1000) as i64;
        civil_of(secs + i64::from(self.offset(secs)))
    }
}

/// The calendar fields of `local` seconds since the epoch on a clock that is already in the zone.
pub fn civil_of(local: i64) -> Civil {
    let days = local.div_euclid(86_400);
    let secs = local.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = (yoe + era * 400 + i64::from(month <= 2)) as i32;
    Civil { year, month, day, hour: (secs / 3600) as u32, minute: (secs % 3600 / 60) as u32, second: (secs % 60) as u32, weekday: (days + 4).rem_euclid(7) as u32 }
}

/// Days since the epoch of the civil date.
pub fn days_from_civil(year: i32, month: u32, day: u32) -> i64 {
    let y = i64::from(year) - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * i64::from(if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + i64::from(day) - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

impl Change {
    /// The local seconds since the epoch of this change in `year`.
    fn local(&self, year: i32) -> i64 {
        let first = weekday_of(year, self.month, 1);
        let mut day = 1 + (self.weekday + 7 - first) % 7 + (self.week - 1) * 7;
        while day > days_in_month(year, self.month) {
            day -= 7;
        }
        days_from_civil(year, self.month, day) * 86_400 + i64::from(self.secs)
    }
}

impl Rule {
    fn offset(&self, epoch_s: i64) -> i32 {
        let year = civil_of(epoch_s + i64::from(self.std)).year;
        let start = self.start.local(year) - i64::from(self.std);
        let end = self.end.local(year) - i64::from(self.dst);
        let dst = if start < end { (start..end).contains(&epoch_s) } else { epoch_s >= start || epoch_s < end };
        if dst { self.dst } else { self.std }
    }

    /// `EST5EDT,M3.2.0,M11.1.0` and `<+03>-3`: a rule with no daylight part is its one offset for ever (`start` and `end` are then equal).
    fn parse(text: &str) -> Option<Self> {
        let mut rest = text;
        let name = |s: &mut &str| -> Option<()> {
            if let Some(r) = s.strip_prefix('<') {
                *s = &r[r.find('>')? + 1..];
            } else {
                let n = s.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(s.len());
                if n < 3 {
                    return None;
                }
                *s = &s[n..];
            }
            Some(())
        };
        let hms = |s: &mut &str| -> Option<i32> {
            let sign = if s.starts_with('-') { -1 } else { 1 };
            if s.starts_with(['+', '-']) {
                *s = &s[1..];
            }
            let n = s.find(|c: char| !(c.is_ascii_digit() || c == ':')).unwrap_or(s.len());
            let mut parts = s[..n].split(':').map(|p| p.parse::<i32>().ok());
            let h = parts.next()??;
            let m = parts.next().unwrap_or(Some(0))?;
            let sec = parts.next().unwrap_or(Some(0))?;
            *s = &s[n..];
            Some(sign * (h * 3600 + m * 60 + sec))
        };
        name(&mut rest)?;
        let std = -hms(&mut rest)?;
        if rest.is_empty() {
            let any = Change { month: 1, week: 1, weekday: 0, secs: 0 };
            return Some(Self { std, dst: std, start: any, end: any });
        }
        name(&mut rest)?;
        let dst = if rest.starts_with(',') { std + 3600 } else { -hms(&mut rest)? };
        let change = |s: &str| -> Option<Change> {
            let (date, time) = s.split_once('/').map_or((s, None), |(d, t)| (d, Some(t)));
            let mut parts = date.strip_prefix('M')?.split('.').map(|p| p.parse::<u32>().ok());
            let (month, week, weekday) = (parts.next()??, parts.next()??, parts.next()??);
            if !(1..=12).contains(&month) || !(1..=5).contains(&week) || weekday > 6 {
                return None;
            }
            let mut t = time.unwrap_or("2");
            Some(Change { month, week, weekday, secs: hms(&mut t)? })
        };
        let mut rules = rest.strip_prefix(',')?.split(',');
        let (start, end) = (change(rules.next()?)?, change(rules.next()?)?);
        Some(Self { std, dst, start, end })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(y: i32, m: u32, d: u32, h: u32, min: u32) -> i64 {
        days_from_civil(y, m, d) * 86_400 + i64::from(h * 3600 + min * 60)
    }

    #[test]
    fn a_northern_rule_changes_at_its_own_clock_s_two_and_a_southern_one_runs_over_the_new_year() {
        let ny = Rule::parse("EST5EDT,M3.2.0,M11.1.0").unwrap();
        assert_eq!(ny.offset(at(2026, 3, 8, 6, 59)), -5 * 3600, "one minute before 2:00 EST");
        assert_eq!(ny.offset(at(2026, 3, 8, 7, 0)), -4 * 3600, "2:00 EST is 7:00 UTC");
        assert_eq!(ny.offset(at(2026, 11, 1, 5, 59)), -4 * 3600);
        assert_eq!(ny.offset(at(2026, 11, 1, 6, 0)), -5 * 3600, "2:00 EDT is 6:00 UTC");
        let sydney = Rule::parse("AEST-10AEDT,M10.1.0,M4.1.0/3").unwrap();
        assert_eq!((sydney.offset(at(2026, 1, 1, 0, 0)), sydney.offset(at(2026, 7, 1, 0, 0))), (11 * 3600, 10 * 3600));
        assert_eq!(Rule::parse("<+0530>-5:30").unwrap().offset(0), 19_800);
        let london = Rule::parse("GMT0BST,M3.5.0/1,M10.5.0").unwrap();
        assert_eq!((london.offset(at(2026, 12, 2, 12, 0)), london.offset(at(2026, 7, 1, 12, 0))), (0, 3600));
        assert!(Rule::parse("EST5EDT,J60,J300").is_none());
    }

    /// A TZif file of one block of each version: `+0` before 1970-01-01 01:00, then a rule.
    fn tzif(footer: &str) -> Vec<u8> {
        let header = |time: u32, typ: u32, chars: u32| {
            let mut h = b"TZif2".to_vec();
            h.extend([0; 15]);
            for c in [0, 0, 0, time, typ, chars] {
                h.extend(c.to_be_bytes());
            }
            h
        };
        let mut out = header(0, 1, 1);
        out.extend([0, 0, 0, 0, 0, 0, 0]);
        out.extend(header(1, 2, 1));
        out.extend(3600i64.to_be_bytes());
        out.push(1);
        out.extend([0, 0, 0, 0, 0, 0, 0, 0, 14, 16, 1, 0]);
        out.push(0);
        out.extend(format!("\n{footer}\n").bytes());
        out
    }

    #[test]
    fn a_zone_reads_its_transitions_and_then_its_rule() {
        let z = Zone::parse(&tzif("EST5EDT,M3.2.0,M11.1.0")).unwrap();
        assert_eq!(z.offset(0), 0, "before the first transition: the first type");
        assert_eq!(z.offset(at(2026, 7, 1, 12, 0)), -4 * 3600, "after the last transition: the rule");
        let c = z.civil(at(2026, 12, 2, 21, 42) as u64 * 1000);
        assert_eq!((c.day, c.hour, c.minute, c.weekday), (2, 16, 42, 3), "4:42 PM on Wednesday 2 December in New York");
        assert!(Zone::parse(b"nope").is_none());
        assert!(Zone::load("../etc/passwd").is_none() && Zone::load("/etc/passwd").is_none());
    }
}
