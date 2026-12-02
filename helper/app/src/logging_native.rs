//! Passive readers only: LG's existing RAM stdlog and an independent critical-only /dev/kmsg cursor.
use crate::ctx::Ctx;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::os::unix::net::UnixDatagram;
use std::path::Path;
use std::time::{Duration, Instant};

#[derive(Default)]
struct State { available: bool, error: Option<String>, gaps: u64, dropped: u64 }
impl State {
    fn json(&self) -> serde_json::Value {
        serde_json::json!({"available":self.available,"error":self.error,"gaps":self.gaps,"dropped":self.dropped})
    }
    fn failed(&mut self, error: io::Error) { self.available = false; self.error = Some(error.to_string()); }
}
struct Stdlog { file: File, inode: u64, offset: u64, line: [u8; 4096], used: usize, truncated: bool }
impl Stdlog {
    fn open(path: &Path, initial: bool) -> io::Result<Self> {
        crate::logging::require_ram(path)?;
        let mut file = OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK).open(path)?;
        crate::logging::require_ram_fd(&file)?;
        let metadata = file.metadata()?;
        if !metadata.is_file() { return Err(io::Error::other("native stdlog is not a regular RAM file")); }
        let inode = metadata.ino();
        let offset = if initial { file.seek(SeekFrom::End(0))? } else { 0 };
        Ok(Self { file, inode, offset, line: [0; 4096], used: 0, truncated: false })
    }
    /// Forwards what LG's log gained since the last tick; `Ok(true)` when it gained something.
    fn tick(&mut self, path: &Path, socket: &UnixDatagram, state: &mut State) -> io::Result<bool> {
        let mut read = false;
        let mut bytes = [0u8; 4096];
        for _ in 0..4 {
            let n = self.file.read(&mut bytes)?;
            if n == 0 {
                let metadata = std::fs::metadata(path)?;
                if metadata.ino() != self.inode {
                    // Compressed/rapid rotations are not replayed; this transition may contain a gap.
                    state.gaps = state.gaps.saturating_add(1);
                    *self = Self::open(path, false)?;
                } else if metadata.len() < self.offset {
                    state.gaps = state.gaps.saturating_add(1);
                    self.offset = self.file.seek(SeekFrom::Start(0))?;
                    self.used = 0;
                }
                break;
            }
            read = true;
            self.offset += n as u64;
            for &byte in &bytes[..n] {
                if byte == b'\n' {
                    send(socket, b"<14>lumatv-lg: ", &self.line[..self.used], state);
                    self.used = 0;
                    if self.truncated { state.gaps = state.gaps.saturating_add(1); self.truncated = false; }
                } else if self.used < self.line.len() {
                    self.line[self.used] = byte; self.used += 1;
                } else { self.truncated = true; }
            }
        }
        Ok(read)
    }
}
fn send(socket: &UnixDatagram, prefix: &[u8], payload: &[u8], state: &mut State) {
    let mut record = [0u8; crate::logging::RECORD_LIMIT];
    let n = payload.len().min(record.len() - prefix.len());
    record[..prefix.len()].copy_from_slice(prefix);
    record[prefix.len()..prefix.len()+n].copy_from_slice(&payload[..n]);
    if socket.send_to(&record[..prefix.len()+n], crate::logging::SOCKET).is_err() { state.dropped = state.dropped.saturating_add(1); }
}
fn kernel_open() -> io::Result<File> {
    let mut file = OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC).open("/dev/kmsg")?;
    // /dev/kmsg SEEK_END is this descriptor's cursor only; never consumes the global syslog cursor.
    file.seek(SeekFrom::End(0))?;
    Ok(file)
}
/// How long a repeated kernel line stays known after it was last heard: a longer quiet lets it log in full again.
const REPEAT_QUIET: Duration = Duration::from_secs(10);
/// A run that never goes quiet is still summed up this often, so the log shows it going on.
const REPEAT_SUMMARY: Duration = Duration::from_secs(60);
/// How many different lines are watched for repeats at once; the least recently heard is summed up and dropped past this.
const REPEAT_KEYS: usize = 32;

struct Seen { priority: u8, text: Vec<u8>, suppressed: u64, first: u64, last: u64, heard: Instant, summed: Instant }

/// Identical kernel lines (`alsasndout ERR … is invalid` came 4,825 times in minutes and pushed everything else out of the RAM
/// log): the first goes through, the repeats are counted, and one line gives the count and the first and last kernel time.
#[derive(Default)]
struct Repeats { seen: Vec<Seen> }
impl Repeats {
    /// Whether `text` is to be logged now: the first of its kind, or the first after a quiet spell. `emit` gets the summary of a
    /// line that had to make room for it.
    fn admit(&mut self, now: Instant, priority: u8, stamp: u64, text: &[u8], emit: &mut dyn FnMut(u8, &[u8])) -> bool {
        if let Some(seen) = self.seen.iter_mut().find(|s| s.text == text) {
            if seen.suppressed == 0 { seen.first = stamp; }
            seen.suppressed += 1;
            seen.last = stamp;
            seen.heard = now;
            return false;
        }
        if self.seen.len() >= REPEAT_KEYS
            && let Some(oldest) = (0..self.seen.len()).min_by_key(|&i| self.seen[i].heard)
        {
            Self::summarise(&mut self.seen[oldest], emit);
            self.seen.swap_remove(oldest);
        }
        self.seen.push(Seen { priority, text: text.to_vec(), suppressed: 0, first: stamp, last: stamp, heard: now, summed: now });
        true
    }
    /// Sums up what went quiet or has run for [`REPEAT_SUMMARY`], and forgets what went quiet.
    fn flush(&mut self, now: Instant, emit: &mut dyn FnMut(u8, &[u8])) {
        self.seen.retain_mut(|s| {
            let quiet = now.saturating_duration_since(s.heard) >= REPEAT_QUIET;
            if quiet || now.saturating_duration_since(s.summed) >= REPEAT_SUMMARY {
                Self::summarise(s, emit);
                s.summed = now;
            }
            !quiet
        });
    }
    fn summarise(s: &mut Seen, emit: &mut dyn FnMut(u8, &[u8])) {
        if s.suppressed == 0 { return; }
        let text = String::from_utf8_lossy(&s.text);
        let line = format!("{} (repeated {} more times, kernel time {:.3}s to {:.3}s)", text.trim_end(), s.suppressed, s.first as f64 / 1e6, s.last as f64 / 1e6);
        s.suppressed = 0;
        emit(s.priority, line.as_bytes());
    }
}
fn kernel_prefix(priority: u8) -> &'static [u8] {
    match priority & 7 { 0 => b"<8>lumatv-kernel: ", 1 => b"<9>lumatv-kernel: ", 2 => b"<10>lumatv-kernel: ", 3 => b"<11>lumatv-kernel: ", _ => b"<12>lumatv-kernel: " }
}
/// The priority, sequence, time (microseconds since boot) and text of one `/dev/kmsg` record.
fn kernel_record(record: &[u8]) -> Option<(u8, u64, u64, &[u8])> {
    let semicolon = record.iter().position(|b| *b == b';')?;
    let header = std::str::from_utf8(&record[..semicolon]).ok()?;
    let mut fields = header.split(',');
    let priority: u8 = fields.next()?.parse().ok()?;
    let sequence = fields.next()?.parse().ok()?;
    let stamp = fields.next()?.parse().ok()?;
    Some((priority, sequence, stamp, &record[semicolon+1..]))
}
fn kernel_tick(file: &mut File, last: &mut Option<u64>, repeats: &mut Repeats, socket: &UnixDatagram, state: &mut State) -> io::Result<bool> {
    let mut read = false;
    let mut record = [0u8; 8192];
    let now = Instant::now();
    for _ in 0..4 {
        match file.read(&mut record) {
            Ok(0) => break,
            Ok(n) => {
                read = true;
                let Some((priority, sequence, stamp, payload)) = kernel_record(&record[..n]) else { state.gaps = state.gaps.saturating_add(1); continue; };
                if last.is_some_and(|previous| sequence != previous + 1) { state.gaps = state.gaps.saturating_add(1); }
                *last = Some(sequence);
                if priority & 7 <= 4 && repeats.admit(now, priority, stamp, payload, &mut |p, line| send(socket, kernel_prefix(p), line, state)) {
                    send(socket, kernel_prefix(priority), payload, state);
                }
            }
            Err(error) if error.raw_os_error() == Some(libc::EPIPE) => { state.gaps = state.gaps.saturating_add(1); *last = None; },
            Err(error) if matches!(error.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted) => break,
            Err(error) => return Err(error),
        }
    }
    Ok(read)
}

pub fn run(ctx: Ctx) {
    let socket = match UnixDatagram::unbound().and_then(|socket| { socket.set_nonblocking(true)?; crate::logging::socket_buffer(&socket)?; Ok(socket) }) {
        Ok(socket) => socket,
        Err(error) => { ctx.hub.set("loggingSources", serde_json::json!({"error":error.to_string()})); return; }
    };
    let path = Path::new("/var/log/messages");
    let mut lg = None;
    let mut kernel = None;
    let mut lg_state = State::default();
    let mut kernel_state = State::default();
    let mut last_sequence = None;
    let mut repeats = Repeats::default();
    let mut retry = Instant::now();
    let mut publish = Instant::now();
    while !ctx.stop.is_set() {
        if Instant::now() >= retry {
            if lg.is_none() {
                match Stdlog::open(path, true) { Ok(reader) => { lg = Some(reader); lg_state.available = true; lg_state.error = None; }, Err(error) => lg_state.failed(error) }
            }
            if kernel.is_none() {
                match kernel_open() { Ok(reader) => { kernel = Some(reader); kernel_state.available = true; kernel_state.error = None; }, Err(error) => kernel_state.failed(error) }
            }
            retry = Instant::now() + Duration::from_secs(5);
        }
        let mut read = false;
        if let Some(reader) = lg.as_mut() {
            match reader.tick(path, &socket, &mut lg_state) { Ok(got) => read |= got, Err(error) => { lg_state.failed(error); lg = None; publish = Instant::now(); } }
        }
        if let Some(reader) = kernel.as_mut() {
            match kernel_tick(reader, &mut last_sequence, &mut repeats, &socket, &mut kernel_state) { Ok(got) => read |= got, Err(error) => { kernel_state.failed(error); kernel = None; publish = Instant::now(); } }
        }
        repeats.flush(Instant::now(), &mut |p, line| send(&socket, kernel_prefix(p), line, &mut kernel_state));
        if Instant::now() >= publish {
            ctx.hub.set("loggingSources", serde_json::json!({"lgStdlog":lg_state.json(),"criticalKernel":kernel_state.json(),"kernelSeverityMax":4,"startsAtEnd":true,"lgCoverage":"accepted stdlog only; compressed rotations are not replayed"}));
            publish = Instant::now() + Duration::from_secs(5);
        }
        // 20 ms while lines arrive, 250 ms when none did: a quiet log no longer wakes the helper 50 times a second
        if ctx.stop.sleep(Duration::from_millis(if read { 20 } else { 250 })) { break; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kernel_header_preserves_sequence_and_severity() {
        let (priority, sequence, stamp, payload) = kernel_record(b"4,123,456000,-;critical-marker\n").unwrap();
        assert_eq!((priority & 7, sequence, stamp, payload), (4, 123, 456000, b"critical-marker\n".as_slice()));
        assert!(kernel_record(b"invalid").is_none());
    }
    const SPAM: &[u8] = b"alsasndout   ERR (02215:02215) sndout_check 99: input(0x0) port(0x0) is invalid\n";
    fn summaries(repeats: &mut Repeats, now: Instant) -> Vec<String> {
        let mut out = Vec::new();
        repeats.flush(now, &mut |_, line| out.push(String::from_utf8_lossy(line).into_owned()));
        out
    }
    #[test]
    fn identical_kernel_lines_log_once_and_one_line_gives_the_count_and_first_and_last_time() {
        let (mut repeats, t0) = (Repeats::default(), Instant::now());
        let mut room = Vec::new();
        let admitted: Vec<bool> = (0..5u64).map(|i| repeats.admit(t0 + Duration::from_millis(i * 100), 3, 1_000_000 + i * 250_000, SPAM, &mut |_, l| room.push(l.to_vec()))).collect();
        assert_eq!(admitted, [true, false, false, false, false]);
        assert!(room.is_empty());
        assert!(summaries(&mut repeats, t0 + Duration::from_secs(5)).is_empty(), "still running: not summed up before the quiet or the minute");
        let done = summaries(&mut repeats, t0 + REPEAT_QUIET + Duration::from_millis(400));
        assert_eq!(done, ["alsasndout   ERR (02215:02215) sndout_check 99: input(0x0) port(0x0) is invalid (repeated 4 more times, kernel time 1.250s to 2.000s)"]);
        assert!(repeats.admit(t0 + Duration::from_secs(60), 3, 90_000_000, SPAM, &mut |_, _| {}), "after a quiet spell the line is logged in full again");
    }
    #[test]
    fn interleaved_repeats_are_counted_per_line_and_a_line_seen_once_has_no_summary() {
        let (mut repeats, t0) = (Repeats::default(), Instant::now());
        let other: &[u8] = b"other kernel line\n";
        let once: &[u8] = b"only once\n";
        let mut admitted = Vec::new();
        for (i, line) in [SPAM, other, SPAM, once, other, SPAM].into_iter().enumerate() {
            admitted.push(repeats.admit(t0 + Duration::from_millis(i as u64), 3, i as u64 * 1_000_000, line, &mut |_, _| {}));
        }
        assert_eq!(admitted, [true, true, false, true, false, false]);
        let mut done = summaries(&mut repeats, t0 + REPEAT_QUIET + Duration::from_secs(1));
        done.sort();
        assert_eq!(done.len(), 2);
        assert!(done[0].ends_with("(repeated 2 more times, kernel time 2.000s to 5.000s)"), "{done:?}");
        assert!(done[1].starts_with("other kernel line") && done[1].ends_with("(repeated 1 more times, kernel time 4.000s to 4.000s)"), "{done:?}");
    }
    #[test]
    fn a_run_that_never_goes_quiet_is_summed_up_every_minute_and_the_watch_list_is_bounded() {
        let (mut repeats, t0) = (Repeats::default(), Instant::now());
        repeats.admit(t0, 3, 0, SPAM, &mut |_, _| {});
        for s in 1..=59u64 { repeats.admit(t0 + Duration::from_secs(s), 3, s * 1_000_000, SPAM, &mut |_, _| {}); }
        assert!(summaries(&mut repeats, t0 + Duration::from_secs(59)).is_empty());
        repeats.admit(t0 + Duration::from_secs(60), 3, 60_000_000, SPAM, &mut |_, _| {});
        assert_eq!(summaries(&mut repeats, t0 + Duration::from_secs(60)).len(), 1);
        let mut evicted = Vec::new();
        for i in 0..=REPEAT_KEYS as u64 {
            let line = format!("line {i}\n");
            repeats.admit(t0 + Duration::from_secs(61), 3, 0, line.as_bytes(), &mut |_, l| evicted.push(l.to_vec()));
            repeats.admit(t0 + Duration::from_secs(61), 3, 0, line.as_bytes(), &mut |_, l| evicted.push(l.to_vec()));
        }
        assert!(repeats.seen.len() <= REPEAT_KEYS);
        assert!(!evicted.is_empty(), "the line that made room was summed up on the way out");
    }
    #[test]
    fn native_reader_starts_at_end_and_handles_rotation_without_replay() {
        use std::io::Write;
        let dir = tempfile::tempdir_in("/dev/shm").unwrap();
        let path = dir.path().join("messages");
        std::fs::write(&path, b"old boot data\n").unwrap();
        let mut reader = Stdlog::open(&path, true).unwrap();
        assert_eq!(reader.offset, 14);
        OpenOptions::new().append(true).open(&path).unwrap().write_all(b"new accepted data\n").unwrap();
        let socket = UnixDatagram::unbound().unwrap(); socket.set_nonblocking(true).unwrap();
        let mut state = State::default();
        reader.tick(&path, &socket, &mut state).unwrap();
        assert_eq!(state.dropped, 1);
        std::fs::rename(&path, dir.path().join("messages.0")).unwrap();
        std::fs::write(&path, b"new generation\n").unwrap();
        reader.tick(&path, &socket, &mut state).unwrap();
        reader.tick(&path, &socket, &mut state).unwrap();
        assert_eq!((state.gaps, state.dropped), (1, 2));
    }
}
