//! The operating-system calls the helper makes, with the `unsafe` kept in this one module behind safe functions.

#![allow(unsafe_code)]

use std::ffi::CString;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, RawFd};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn check(result: libc::c_int) -> io::Result<libc::c_int> {
    if result < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(result)
    }
}

/// Opens (creating) a lock file and takes an exclusive `flock` on it without waiting. `Some(file)` holds the lock for as long as
/// it lives; `None` means another process holds it. The kernel drops the lock when the holder dies, whatever way it dies.
/// The file is opened close-on-exec, so no program the helper starts can inherit the lock and outlive the helper with it.
pub fn try_lock(path: &Path) -> io::Result<Option<File>> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o644)
        .open(path)?;
    // SAFETY: `file` owns a valid descriptor for the duration of the call.
    let result = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if result == 0 {
        return Ok(Some(file));
    }
    let error = io::Error::last_os_error();
    if error.kind() == io::ErrorKind::WouldBlock {
        Ok(None)
    } else {
        Err(error)
    }
}

/// What a lock file says about the process that holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LockInfo {
    pub pid: u32,
    /// The port the API listens on, once it does.
    pub port: Option<u16>,
    /// The process that runs the service when `pid` is its supervisor.
    pub worker: Option<u32>,
}

/// Replaces the content of a lock file we hold with the pid that stops the helper and, once known, the API's port and the
/// service's own pid when a supervisor runs it: `pid\nport\nworker\n` (`-` for a port not known yet).
pub fn write_info(
    file: &mut File,
    pid: u32,
    port: Option<u16>,
    worker: Option<u32>,
) -> io::Result<()> {
    file.set_len(0)?;
    std::io::Seek::seek(file, io::SeekFrom::Start(0))?;
    let text = match (port, worker) {
        (Some(port), Some(worker)) => format!("{pid}\n{port}\n{worker}\n"),
        (Some(port), None) => format!("{pid}\n{port}\n"),
        (None, Some(worker)) => format!("{pid}\n-\n{worker}\n"),
        (None, None) => format!("{pid}\n"),
    };
    file.write_all(text.as_bytes())?;
    file.flush()
}

/// What a lock file names, if it holds a pid.
pub fn read_info(path: &Path) -> Option<LockInfo> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut lines = text.lines();
    let pid = lines
        .next()?
        .trim()
        .parse::<u32>()
        .ok()
        .filter(|p| *p > 1)?;
    let port = lines.next().and_then(|l| l.trim().parse::<u16>().ok());
    let worker = lines
        .next()
        .and_then(|l| l.trim().parse::<u32>().ok())
        .filter(|p| *p > 1);
    Some(LockInfo { pid, port, worker })
}

/// Where a program is: a path that names a file, or the first match for a bare name in `PATH` and then in the usual system
/// directories (a boot hook starts the helper with a bare `PATH`, and `luna-send` and `curl` live in `/usr/bin`).
pub fn which(program: &str) -> Option<PathBuf> {
    if program.contains('/') {
        return Path::new(program).is_file().then(|| PathBuf::from(program));
    }
    let from_path = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect::<Vec<_>>())
        .unwrap_or_default();
    let usual = ["/usr/bin", "/usr/sbin", "/bin", "/sbin", "/usr/local/bin"].map(PathBuf::from);
    from_path
        .into_iter()
        .chain(usual)
        .map(|dir| dir.join(program))
        .find(|candidate| candidate.is_file())
}

/// Fills `buf` from the kernel's random source (`getrandom`, which blocks only until the pool is first seeded).
pub fn random_bytes(buf: &mut [u8]) -> io::Result<()> {
    let mut filled = 0;
    while filled < buf.len() {
        let rest = &mut buf[filled..];
        // SAFETY: the pointer and the length describe the unfilled tail of `buf`, which is valid for writes.
        let n = unsafe { libc::getrandom(rest.as_mut_ptr().cast(), rest.len(), 0) };
        if n < 0 {
            let error = io::Error::last_os_error();
            if error.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(error);
        }
        filled += usize::try_from(n).unwrap_or(0);
    }
    Ok(())
}

/// The IPv4 addresses of the interfaces that are up, with the interface's name. Loopback is included.
pub fn ipv4_interfaces() -> Vec<(String, std::net::Ipv4Addr)> {
    let mut found = Vec::new();
    let mut list: *mut libc::ifaddrs = std::ptr::null_mut();
    // SAFETY: `getifaddrs` fills `list` with a linked list that is read below and released with `freeifaddrs`.
    if unsafe { libc::getifaddrs(&mut list) } != 0 {
        return found;
    }
    let mut at = list;
    while !at.is_null() {
        // SAFETY: `at` is a node of the list `getifaddrs` returned, which stays valid until `freeifaddrs`.
        let node = unsafe { &*at };
        at = node.ifa_next;
        if node.ifa_addr.is_null() || node.ifa_flags & (libc::IFF_UP as libc::c_uint) == 0 {
            continue;
        }
        // SAFETY: `ifa_addr` is non-null; its first field is the address family.
        if i32::from(unsafe { (*node.ifa_addr).sa_family }) != libc::AF_INET {
            continue;
        }
        // SAFETY: an `AF_INET` address is a `sockaddr_in`.
        let raw = unsafe { (*node.ifa_addr.cast::<libc::sockaddr_in>()).sin_addr.s_addr };
        // SAFETY: `ifa_name` is a NUL-terminated string owned by the list.
        let name = unsafe { std::ffi::CStr::from_ptr(node.ifa_name) }
            .to_string_lossy()
            .into_owned();
        found.push((name, std::net::Ipv4Addr::from(u32::from_be(raw))));
    }
    // SAFETY: `list` came from `getifaddrs` and is not used after this.
    unsafe { libc::freeifaddrs(list) };
    found
}

/// The interface of the default route in the text of `/proc/net/route` (the up route with a gateway and an all-zero
/// destination and mask, the lowest metric if there are several).
pub fn default_route_interface(route_table: &str) -> Option<String> {
    route_table
        .lines()
        .skip(1)
        .filter_map(|line| {
            let f: Vec<&str> = line.split_whitespace().collect();
            let flags = u32::from_str_radix(f.get(3)?, 16).ok()?;
            let metric = f.get(6)?.parse::<u32>().ok()?;
            let is_default = *f.get(1)? == "00000000" && *f.get(7)? == "00000000";
            (is_default && flags & 0x1 != 0 && flags & 0x2 != 0).then(|| (metric, f[0].to_owned()))
        })
        .min_by_key(|(metric, _)| *metric)
        .map(|(_, name)| name)
}

/// Whether an address is one a LAN listener may be bound to: loopback, private (RFC 1918) or link-local, never a public one.
pub fn is_lan_address(ip: std::net::Ipv4Addr) -> bool {
    ip.is_loopback() || ip.is_private() || ip.is_link_local()
}

/// The address a LAN listener should bind to: the one given, else the first private address of the default route's interface,
/// else the first private non-loopback address of any interface. Never a public address.
pub fn lan_ipv4(explicit: Option<std::net::Ipv4Addr>) -> Option<std::net::Ipv4Addr> {
    if let Some(ip) = explicit {
        return is_lan_address(ip).then_some(ip);
    }
    let interfaces = ipv4_interfaces();
    let private = |ip: &std::net::Ipv4Addr| ip.is_private() || ip.is_link_local();
    if let Some(name) = std::fs::read_to_string("/proc/net/route")
        .ok()
        .and_then(|text| default_route_interface(&text))
        && let Some((_, ip)) = interfaces.iter().find(|(n, ip)| *n == name && private(ip))
    {
        return Some(*ip);
    }
    interfaces.iter().map(|(_, ip)| *ip).find(private)
}

/// Whether an interface name is a wired one (`eth0`, `enp1s0`); wireless ones are `wlan0`, `wlp2s0`.
fn is_wired(name: &str) -> bool {
    name.starts_with("eth") || name.starts_with("en")
}

/// The private addresses of the TV, the one to give out first at the front: those of a wired interface, then that of the default route's
/// interface, then the rest. With two interfaces on one network (wired and Wi-Fi) the wired one is the one a hub keeps, and it does not
/// move with the Wi-Fi's roaming.
pub fn rank_lan_addresses(interfaces: &[(String, std::net::Ipv4Addr)], default_interface: Option<&str>) -> Vec<std::net::Ipv4Addr> {
    let mut found: Vec<&(String, std::net::Ipv4Addr)> = interfaces.iter().filter(|(_, ip)| ip.is_private() || ip.is_link_local()).collect();
    found.sort_by_key(|(name, _)| (!is_wired(name), Some(name.as_str()) != default_interface));
    let mut out: Vec<std::net::Ipv4Addr> = Vec::new();
    for (_, ip) in found {
        if !out.contains(ip) {
            out.push(*ip);
        }
    }
    out
}

/// [`rank_lan_addresses`] of this TV as it is now.
pub fn lan_ipv4_ranked() -> Vec<std::net::Ipv4Addr> {
    let default = std::fs::read_to_string("/proc/net/route").ok().and_then(|text| default_route_interface(&text));
    rank_lan_addresses(&ipv4_interfaces(), default.as_deref())
}

pub fn pid() -> u32 {
    std::process::id()
}

/// Sends `signal` to `pid`.
pub fn kill(pid: u32, signal: i32) -> io::Result<()> {
    let pid =
        libc::pid_t::try_from(pid).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
    // SAFETY: `kill` takes plain integers.
    check(unsafe { libc::kill(pid, signal) }).map(drop)
}

/// Whether a process with this pid exists.
pub fn pid_alive(pid: u32) -> bool {
    let Ok(pid) = libc::pid_t::try_from(pid) else {
        return false;
    };
    // SAFETY: signal 0 only checks that the process exists.
    let result = unsafe { libc::kill(pid, 0) };
    result == 0 || io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

/// The user id and group id of a user in the passwd database.
pub fn lookup_user(name: &str) -> Option<(u32, u32)> {
    let name = CString::new(name).ok()?;
    // SAFETY: `getpwnam` returns null or a pointer to a static record that is read at once, before any other call.
    unsafe {
        let entry = libc::getpwnam(name.as_ptr());
        if entry.is_null() {
            None
        } else {
            Some(((*entry).pw_uid, (*entry).pw_gid))
        }
    }
}

pub fn is_root() -> bool {
    // SAFETY: `geteuid` has no preconditions.
    unsafe { libc::geteuid() == 0 }
}

/// Lowers the process's scheduling priority by `increment` (the helper is background work and must never take a core from the
/// compositor); children inherit it.
pub fn lower_priority(increment: i32) {
    // SAFETY: `nice` takes a plain integer; a failure is harmless and ignored.
    unsafe {
        libc::nice(increment);
    }
}

/// Puts the calling thread in SCHED_BATCH at nice 10 or lower: bulk work no frame waits for (the guide's fetches, the weather map's tiles,
/// the tuner's streams). A batch thread never preempts the thread running where it wakes, so a burst of it does not cut into the UI's or
/// the compositor's slice; the threads it starts inherit both. Best effort.
pub fn bulk_thread() {
    // SAFETY: `gettid`, `getpriority`, `sched_setscheduler` and `setpriority` take plain integers and a parameter on our stack (zeroed:
    // musl's sched_param has private fields, so no struct literal; priority 0 is what SCHED_BATCH takes).
    unsafe {
        let tid = libc::gettid() as libc::id_t;
        let nice = libc::getpriority(libc::PRIO_PROCESS, tid).max(10);
        libc::sched_setscheduler(0, libc::SCHED_BATCH, &std::mem::zeroed::<libc::sched_param>());
        libc::setpriority(libc::PRIO_PROCESS, tid, nice);
    }
}

/// Blocks the termination signals in the calling thread, so threads started after this inherit the mask and the signals are
/// delivered only to [`wait_termination`].
pub fn block_termination_signals() {
    // SAFETY: the set is initialised before use and only plain signal numbers are added.
    unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        for signal in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP, libc::SIGQUIT] {
            libc::sigaddset(&mut set, signal);
        }
        libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
    }
}

/// Waits for a termination signal (they must be blocked first) and returns its number. A hangup is not a request to stop:
/// it is waited past, so an SSH session closing never takes the helper down.
pub fn wait_termination() -> i32 {
    // SAFETY: as in `block_termination_signals`; `sigwait` writes the signal number to a valid integer.
    unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        for signal in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP, libc::SIGQUIT] {
            libc::sigaddset(&mut set, signal);
        }
        loop {
            let mut got: libc::c_int = 0;
            if libc::sigwait(&set, &mut got) != 0 {
                continue;
            }
            if got != libc::SIGHUP {
                return got;
            }
        }
    }
}

/// What `fork_detached` leaves each side holding.
pub enum Forked {
    /// The original process: the child's pid and the read end of the readiness pipe.
    Parent { child: u32, ready: File },
    /// The detached child: the write end of the readiness pipe.
    Child { ready: File },
}

/// Forks a detached daemon: the child becomes a session leader, has no controlling terminal, its standard streams point at
/// `/dev/null`, and every other inherited descriptor is closed (a shell's lock descriptor must not outlive the command that
/// started the helper, and a captured stdout must reach end of file when the starter exits). Call before any thread exists.
pub fn fork_detached() -> io::Result<Forked> {
    let mut fds: [RawFd; 2] = [0; 2];
    // SAFETY: `fds` has room for the two descriptors `pipe2` writes. Close-on-exec: the child keeps the write end for its report,
    // and no program it starts may inherit it.
    check(unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) })?;
    // SAFETY: `fork` in a process with one thread; the child only calls async-signal-safe functions until it returns to Rust code
    // that does not depend on other threads (there are none).
    let pid = unsafe { libc::fork() };
    if pid < 0 {
        let error = io::Error::last_os_error();
        // SAFETY: both descriptors were just created and are owned here.
        unsafe {
            libc::close(fds[0]);
            libc::close(fds[1]);
        }
        return Err(error);
    }
    if pid > 0 {
        // SAFETY: the write end belongs to the child now; this side owns the read end.
        unsafe { libc::close(fds[1]) };
        // SAFETY: `fds[0]` is a valid descriptor owned only by this `File`.
        let ready = unsafe { File::from_raw_fd(fds[0]) };
        return Ok(Forked::Parent {
            child: u32::try_from(pid).unwrap_or(0),
            ready,
        });
    }
    // The child.
    // SAFETY: plain calls on descriptors this process owns.
    unsafe {
        libc::close(fds[0]);
        libc::setsid();
        libc::umask(0o022);
        let null = libc::open(c"/dev/null".as_ptr(), libc::O_RDWR);
        if null >= 0 {
            for target in 0..3 {
                libc::dup2(null, target);
            }
            if null > 2 {
                libc::close(null);
            }
        }
        libc::chdir(c"/".as_ptr());
    }
    close_other_descriptors(fds[1]);
    // SAFETY: `fds[1]` is a valid descriptor owned only by this `File`.
    let ready = unsafe { File::from_raw_fd(fds[1]) };
    Ok(Forked::Child { ready })
}

fn close_other_descriptors(keep: RawFd) {
    let open: Vec<RawFd> = std::fs::read_dir("/proc/self/fd")
        .map(|dir| {
            dir.filter_map(Result::ok)
                .filter_map(|e| e.file_name().to_str().and_then(|n| n.parse::<RawFd>().ok()))
                .collect()
        })
        .unwrap_or_else(|_| (3..256).collect());
    for fd in open {
        if fd > 2 && fd != keep {
            // SAFETY: closing a descriptor number; the directory handle's own number is already closed and gives EBADF, which is ignored.
            unsafe {
                libc::close(fd);
            }
        }
    }
}

/// The supervisor's signals as a descriptor: the termination signals and `SIGCHLD` are blocked for the calling thread and arrive
/// as readable records, so one `poll` waits for a signal, the service's report and a timeout together without a race.
pub struct SignalFd {
    fd: File,
}

/// What a [`SignalFd::wait`] found.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Woken {
    /// The signals that arrived, in order.
    pub signals: Vec<i32>,
    /// The extra descriptor is readable, or at its end.
    pub extra: bool,
}

impl SignalFd {
    /// Blocks `signals` for the calling thread and returns the descriptor that receives them.
    pub fn new(signals: &[i32]) -> io::Result<Self> {
        // SAFETY: the set is initialised before use and only plain signal numbers are added; `signalfd` returns a new descriptor
        // that this `File` then owns alone.
        unsafe {
            let mut set: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut set);
            for signal in signals {
                libc::sigaddset(&mut set, *signal);
            }
            let blocked = libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
            if blocked != 0 {
                return Err(io::Error::from_raw_os_error(blocked));
            }
            let fd = check(libc::signalfd(
                -1,
                &set,
                libc::SFD_CLOEXEC | libc::SFD_NONBLOCK,
            ))?;
            Ok(Self {
                fd: File::from_raw_fd(fd),
            })
        }
    }

    /// Waits at most `timeout` (`None` for as long as it takes) for a signal or for `extra` to become readable.
    pub fn wait(&self, extra: Option<RawFd>, timeout: Option<Duration>) -> Woken {
        let mut fds = [
            libc::pollfd {
                fd: self.fd.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            },
            libc::pollfd {
                fd: extra.unwrap_or(-1),
                events: libc::POLLIN,
                revents: 0,
            },
        ];
        let millis = timeout.map_or(-1, |t| {
            // Rounded up: a wait that returns early would spin until the deadline.
            i32::try_from(t.as_millis() + 1).unwrap_or(i32::MAX)
        });
        // SAFETY: two valid `pollfd`s are passed with a count of two; a negative descriptor is ignored by `poll`.
        let ready = unsafe { libc::poll(fds.as_mut_ptr(), 2, millis) };
        let mut woken = Woken::default();
        if ready <= 0 {
            return woken;
        }
        woken.extra = fds[1].revents != 0;
        if fds[0].revents & libc::POLLIN != 0 {
            let mut file = &self.fd;
            let mut record = [0u8; 128];
            // `signalfd_siginfo` is 128 bytes and its first field is the signal number; a non-blocking read gives whole records.
            while let Ok(n) = file.read(&mut record) {
                if n < 4 {
                    break;
                }
                woken.signals.push(i32::from_ne_bytes([
                    record[0], record[1], record[2], record[3],
                ]));
            }
        }
        woken
    }
}

/// Forks the service's process out of a supervisor: no new session and no change to the descriptors, but every signal unblocked
/// again (the supervisor blocks them for its [`SignalFd`]). The parent gets the child's pid and the read end of a pipe the child
/// reports on; the child the write end. Call from a process with one thread.
pub fn fork_worker() -> io::Result<Forked> {
    let mut fds: [RawFd; 2] = [0; 2];
    // SAFETY: `fds` has room for the two descriptors `pipe2` writes; close-on-exec, so no program the service starts keeps it.
    check(unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) })?;
    // SAFETY: `fork` in a process with one thread; the child goes on to ordinary Rust code that depends on no other thread.
    let pid = unsafe { libc::fork() };
    if pid < 0 {
        let error = io::Error::last_os_error();
        // SAFETY: both descriptors were just created and are owned here.
        unsafe {
            libc::close(fds[0]);
            libc::close(fds[1]);
        }
        return Err(error);
    }
    if pid > 0 {
        // SAFETY: the write end belongs to the child now; this side owns the read end.
        unsafe { libc::close(fds[1]) };
        // SAFETY: `fds[0]` is a valid descriptor owned only by this `File`.
        let ready = unsafe { File::from_raw_fd(fds[0]) };
        return Ok(Forked::Parent {
            child: u32::try_from(pid).unwrap_or(0),
            ready,
        });
    }
    // SAFETY: plain calls on descriptors and a signal set this process owns.
    unsafe {
        libc::close(fds[0]);
        let mut none: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut none);
        libc::pthread_sigmask(libc::SIG_SETMASK, &none, std::ptr::null_mut());
    }
    // SAFETY: `fds[1]` is a valid descriptor owned only by this `File`.
    let ready = unsafe { File::from_raw_fd(fds[1]) };
    Ok(Forked::Child { ready })
}

/// How a child that was waited for ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChildEnd {
    Exited(i32),
    Signaled(i32),
}

impl std::fmt::Display for ChildEnd {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Exited(code) => write!(f, "exit code {code}"),
            Self::Signaled(signal) => write!(f, "signal {signal}"),
        }
    }
}

/// Waits for the child `pid` to end and collects it.
pub fn wait_exit(pid: u32) {
    if let Ok(pid) = libc::pid_t::try_from(pid) {
        let mut status: libc::c_int = 0;
        // SAFETY: `waitpid` writes the status to a valid integer.
        unsafe { libc::waitpid(pid, &mut status, 0) };
    }
}

/// Collects `pid` if it has ended, without waiting. `None` while it still runs (or is not our child).
pub fn reap(pid: u32) -> Option<ChildEnd> {
    let pid = libc::pid_t::try_from(pid).ok()?;
    let mut status: libc::c_int = 0;
    // SAFETY: `waitpid` writes the status to a valid integer.
    let got = unsafe { libc::waitpid(pid, &mut status, libc::WNOHANG) };
    if got != pid {
        return None;
    }
    if libc::WIFSIGNALED(status) {
        Some(ChildEnd::Signaled(libc::WTERMSIG(status)))
    } else {
        Some(ChildEnd::Exited(libc::WEXITSTATUS(status)))
    }
}

/// Reads one line from a pipe, waiting at most `timeout`. `None` if nothing came (the other end closed or time ran out).
pub fn read_line_timeout(pipe: &mut File, timeout: Duration) -> Option<String> {
    let deadline = Instant::now() + timeout;
    let mut line = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        let mut poll = libc::pollfd {
            fd: pipe.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        let millis = i32::try_from(left.as_millis()).unwrap_or(i32::MAX);
        // SAFETY: one valid `pollfd` is passed with a count of one.
        let ready = unsafe { libc::poll(&mut poll, 1, millis) };
        if ready < 0 {
            if io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return None;
        }
        if ready == 0 {
            return None;
        }
        match pipe.read(&mut byte) {
            Ok(1) if byte[0] == b'\n' => return Some(String::from_utf8_lossy(&line).into_owned()),
            Ok(1) => line.push(byte[0]),
            _ => return (!line.is_empty()).then(|| String::from_utf8_lossy(&line).into_owned()),
        }
    }
}

/// Resident memory of this process in KiB, from `/proc/self/status`.
pub fn rss_kb() -> Option<u64> {
    status_field("VmRSS:")
}

/// The number of threads of this process.
pub fn threads() -> Option<u64> {
    status_field("Threads:")
}

fn status_field(name: &str) -> Option<u64> {
    let text = std::fs::read_to_string("/proc/self/status").ok()?;
    text.lines()
        .find_map(|l| l.strip_prefix(name))
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|n| n.parse().ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lock_is_exclusive_and_released_with_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("helper.lock");
        let mut first = try_lock(&path).unwrap().expect("first lock");
        write_info(&mut first, 4242, Some(18731), None).unwrap();
        assert!(try_lock(&path).unwrap().is_none());
        assert_eq!(
            read_info(&path),
            Some(LockInfo {
                pid: 4242,
                port: Some(18731),
                worker: None
            })
        );
        drop(first);
        // A program another test is starting at this very moment holds the open file (and so the lock) between its fork and
        // its exec; the lock is free as soon as that exec has closed it.
        let freed = (0..200).any(|_| {
            let free = try_lock(&path).unwrap().is_some();
            if !free {
                std::thread::sleep(Duration::from_millis(10));
            }
            free
        });
        assert!(freed, "the lock was never released");
    }

    #[test]
    fn the_info_is_rewritten_not_appended() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("helper.lock");
        let mut file = try_lock(&path).unwrap().unwrap();
        write_info(&mut file, 123456, Some(18731), None).unwrap();
        write_info(&mut file, 7, None, None).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "7\n");
        assert_eq!(
            read_info(&path),
            Some(LockInfo {
                pid: 7,
                port: None,
                worker: None
            })
        );
    }

    #[test]
    fn a_supervisor_names_its_service_beside_the_port() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("helper.lock");
        let mut file = try_lock(&path).unwrap().unwrap();
        write_info(&mut file, 10, Some(18731), Some(11)).unwrap();
        assert_eq!(
            read_info(&path),
            Some(LockInfo {
                pid: 10,
                port: Some(18731),
                worker: Some(11)
            })
        );
        write_info(&mut file, 10, None, Some(11)).unwrap();
        assert_eq!(
            read_info(&path),
            Some(LockInfo {
                pid: 10,
                port: None,
                worker: Some(11)
            })
        );
    }

    #[test]
    fn info_that_is_not_a_pid_is_not_read() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x");
        assert_eq!(read_info(&path), None);
        std::fs::write(&path, "").unwrap();
        assert_eq!(read_info(&path), None);
        std::fs::write(&path, "abc\n").unwrap();
        assert_eq!(read_info(&path), None);
        std::fs::write(&path, "1\n").unwrap();
        assert_eq!(read_info(&path), None);
        std::fs::write(&path, "55\nnot-a-port\n").unwrap();
        assert_eq!(
            read_info(&path),
            Some(LockInfo {
                pid: 55,
                port: None,
                worker: None
            })
        );
    }

    #[test]
    fn this_process_is_alive_and_a_huge_pid_is_not() {
        assert!(pid_alive(pid()));
        assert!(!pid_alive(4_000_000_000));
    }

    #[test]
    fn random_bytes_differ_and_fill_the_buffer() {
        let (mut a, mut b) = ([0u8; 32], [0u8; 32]);
        random_bytes(&mut a).unwrap();
        random_bytes(&mut b).unwrap();
        assert_ne!(a, b);
        assert_ne!(a, [0u8; 32]);
        let mut big = vec![0u8; 5000];
        random_bytes(&mut big).unwrap();
        assert!(big.iter().filter(|b| **b == 0).count() < 100);
        random_bytes(&mut []).unwrap();
    }

    #[test]
    fn the_default_route_is_found_in_the_route_table() {
        let table = "Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT\n\
                     wlan0\t00000000\t0101A8C0\t0003\t0\t0\t600\t00000000\t0\t0\t0\n\
                     eth0\t00000000\t0101A8C0\t0003\t0\t0\t100\t00000000\t0\t0\t0\n\
                     eth0\t0001A8C0\t00000000\t0001\t0\t0\t100\t00FFFFFF\t0\t0\t0\n";
        assert_eq!(default_route_interface(table).as_deref(), Some("eth0"));
        let down = "Iface\tDestination\tGateway\tFlags\tRefCnt\tUse\tMetric\tMask\n\
                    eth0\t00000000\t0101A8C0\t0002\t0\t0\t100\t00000000\n";
        assert_eq!(default_route_interface(down), None);
        assert_eq!(default_route_interface(""), None);
        assert_eq!(default_route_interface("Iface\nnot a route\n"), None);
    }

    #[test]
    fn lan_addresses_are_private_loopback_or_link_local_never_public() {
        use std::net::Ipv4Addr;
        for ok in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.9",
            "172.31.255.1",
            "192.168.1.75",
            "169.254.3.4",
        ] {
            assert!(is_lan_address(ok.parse().unwrap()), "{ok}");
        }
        for bad in [
            "8.8.8.8",
            "0.0.0.0",
            "172.32.0.1",
            "100.64.0.1",
            "255.255.255.255",
            "192.169.0.1",
        ] {
            assert!(!is_lan_address(bad.parse().unwrap()), "{bad}");
        }
        assert_eq!(
            lan_ipv4(Some(Ipv4Addr::new(192, 168, 1, 5))),
            Some(Ipv4Addr::new(192, 168, 1, 5))
        );
        assert_eq!(lan_ipv4(Some(Ipv4Addr::new(8, 8, 8, 8))), None);
        assert!(ipv4_interfaces().iter().any(|(_, ip)| ip.is_loopback()));
    }

    #[test]
    fn with_a_wired_and_a_wireless_address_the_wired_one_comes_first_whatever_the_default_route_is() {
        use std::net::Ipv4Addr;
        let both = [("lo".to_owned(), Ipv4Addr::LOCALHOST), ("wlan0".to_owned(), Ipv4Addr::new(192, 168, 1, 180)), ("eth0".to_owned(), Ipv4Addr::new(192, 168, 1, 242)), ("ppp0".to_owned(), Ipv4Addr::new(8, 8, 8, 8))];
        let wired = Ipv4Addr::new(192, 168, 1, 242);
        let wireless = Ipv4Addr::new(192, 168, 1, 180);
        assert_eq!(rank_lan_addresses(&both, Some("wlan0")), [wired, wireless]);
        assert_eq!(rank_lan_addresses(&both, Some("eth0")), [wired, wireless]);
        assert_eq!(rank_lan_addresses(&both[..2], Some("wlan0")), [wireless]);
        assert!(rank_lan_addresses(&both[..1], None).is_empty());
        let two_wireless = [("wlan0".to_owned(), wireless), ("wlan1".to_owned(), Ipv4Addr::new(10, 0, 0, 3))];
        assert_eq!(rank_lan_addresses(&two_wireless, Some("wlan1")), [Ipv4Addr::new(10, 0, 0, 3), wireless], "no wired one: the default route's");
    }

    #[test]
    fn programs_are_found_by_path_or_by_name_in_the_usual_places() {
        assert!(which("/bin/sh").is_some());
        assert!(which("sh").is_some());
        assert_eq!(which("/nonexistent/program"), None);
        assert_eq!(which("no-such-program-anywhere"), None);
        // A relative path with a slash is taken as written, not searched.
        assert_eq!(which("bin/sh"), None);
    }

    #[test]
    fn the_passwd_database_is_read() {
        assert_eq!(lookup_user("root"), Some((0, 0)));
        assert_eq!(lookup_user("no-such-user-here"), None);
    }

    #[test]
    fn memory_and_threads_are_reported() {
        assert!(rss_kb().is_some_and(|k| k > 100));
        assert!(threads().is_some_and(|t| t >= 1));
    }

    #[test]
    fn a_line_is_read_from_a_pipe_with_a_timeout() {
        let mut fds: [RawFd; 2] = [0; 2];
        // Close-on-exec: a program another test starts at the same moment must not inherit the write end and keep the
        // pipe from reaching end of file.
        assert_eq!(unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) }, 0);
        let mut read = unsafe { File::from_raw_fd(fds[0]) };
        let mut write = unsafe { File::from_raw_fd(fds[1]) };
        assert_eq!(
            read_line_timeout(&mut read, Duration::from_millis(30)),
            None
        );
        write.write_all(b"ok 18731\nrest").unwrap();
        assert_eq!(
            read_line_timeout(&mut read, Duration::from_secs(1)).as_deref(),
            Some("ok 18731")
        );
        drop(write);
        assert_eq!(
            read_line_timeout(&mut read, Duration::from_secs(1)).as_deref(),
            Some("rest")
        );
    }
}
