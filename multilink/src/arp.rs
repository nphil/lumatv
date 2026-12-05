//! ARP flux guard. Two interfaces in one subnet answer ARP for each other's address
//! (arp_ignore=0), so the gateway sees one IP behind two MACs. Core, independent of Multi Link.
//! The same guard keeps the default-route interface's connected route first, so LAN traffic leaves with that interface's address.
use crate::{Result, linux};
use std::net::Ipv4Addr;
use std::collections::BTreeSet;
use std::ffi::CStr;
use std::fs;

pub const IGNORE: &str = "1";
pub const ANNOUNCE: &str = "2";

/// Interfaces that share an IPv4 subnet with another interface. Input: (name, address, prefix).
pub fn overlapping(addrs: &[(String, u32, u8)]) -> BTreeSet<String> {
    let net = |a: u32, p: u8| if p == 0 { 0 } else { a & (u32::MAX << (32 - u32::from(p.min(32)))) };
    let mut out = BTreeSet::new();
    for (i, (ni, ai, pi)) in addrs.iter().enumerate() {
        for (nj, aj, pj) in &addrs[i + 1..] {
            let p = *pi.min(pj);
            if ni != nj && p > 0 && net(*ai, p) == net(*aj, p) {
                out.insert(ni.clone());
                out.insert(nj.clone());
            }
        }
    }
    out
}

fn addresses() -> Result<Vec<(String, u32, u8)>> {
    let mut head: *mut libc::ifaddrs = std::ptr::null_mut();
    // SAFETY: getifaddrs fills a list freed below.
    if unsafe { libc::getifaddrs(&mut head) } != 0 { return Err(std::io::Error::last_os_error().to_string()); }
    let mut out = Vec::new();
    let mut p = head;
    while !p.is_null() {
        let a = unsafe { &*p };
        p = a.ifa_next;
        if a.ifa_addr.is_null() || a.ifa_netmask.is_null() || a.ifa_flags & libc::IFF_UP as u32 == 0 || a.ifa_flags & libc::IFF_LOOPBACK as u32 != 0 { continue; }
        if unsafe { (*a.ifa_addr).sa_family } != libc::AF_INET as u16 { continue; }
        let name = unsafe { CStr::from_ptr(a.ifa_name) }.to_string_lossy().into_owned();
        let ip = u32::from_be(unsafe { &*a.ifa_addr.cast::<libc::sockaddr_in>() }.sin_addr.s_addr);
        let mask = u32::from_be(unsafe { &*a.ifa_netmask.cast::<libc::sockaddr_in>() }.sin_addr.s_addr);
        out.push((name, ip, mask.leading_ones() as u8));
    }
    unsafe { libc::freeifaddrs(head) };
    Ok(out)
}

fn set(dir: &str, knob: &str, want: &str) -> Result<bool> {
    let path = format!("/proc/sys/net/ipv4/conf/{dir}/{knob}");
    match fs::read_to_string(&path) {
        Ok(v) if v.trim() == want => return Ok(false),
        Ok(_) => {}
        Err(_) => return Ok(false), // interface vanished
    }
    fs::write(&path, want).map_err(|e| format!("{path}: {e}"))?;
    Ok(true)
}

/// Apply arp_ignore=1/arp_announce=2 (per interface and `all`) and the default interface's route order while any subnet is shared.
/// Returns the number of values and routes changed.
pub fn apply() -> Result<usize> {
    let shared = overlapping(&addresses()?);
    if shared.is_empty() { return Ok(0); }
    let mut changed = 0;
    for dir in shared.iter().map(String::as_str).chain(["all"]) {
        if dir.contains(['/', '.']) { continue; }
        for (knob, want) in [("arp_ignore", IGNORE), ("arp_announce", ANNOUNCE)] {
            changed += usize::from(set(dir, knob, want)?);
        }
    }
    Ok(changed + demote()?)
}

/// A connected route that must sit behind the default-route interface's: `/proc/net/route` cannot reorder, so it is re-added with
/// a higher metric and the old one deleted.
#[derive(Debug, PartialEq, Eq)]
pub struct Demote { pub network: Ipv4Addr, pub prefix: u8, pub interface: String, pub source: Ipv4Addr, pub from: u32, pub to: u32 }

/// Metric gap below which the default-route interface is not strictly preferred; the demoted route lands this far above it.
const GAP: u32 = 100;

/// Connected routes (no gateway, not the default) of `table` (`/proc/net/route`) that tie with or beat the default-route
/// interface's route to the same network. `addrs` supplies each interface's source address. Nothing is demoted when the default
/// route is missing or ambiguous, or the default interface has no connected route to that network.
pub fn demotions(table: &str, addrs: &[(String, u32, u8)]) -> Vec<Demote> {
    let Some((wire, _)) = linux::default_route(table) else { return Vec::new() };
    let mut routes = Vec::new();
    for line in table.lines().skip(1) {
        let f: Vec<_> = line.split_whitespace().collect();
        if f.len() < 8 || f[2] != "00000000" || f[1] == "00000000" { continue; }
        let (Some(dest), Some(mask), Ok(metric)) = (linux::hex_address(f[1]), linux::hex_address(f[7]), f[6].parse::<u32>()) else { continue };
        routes.push((f[0], dest, mask.to_bits().leading_ones() as u8, metric));
    }
    let mut out = Vec::new();
    for &(_, network, prefix, wire_metric) in routes.iter().filter(|r| r.0 == wire) {
        for &(interface, _, _, metric) in routes.iter().filter(|r| r.0 != wire && r.1 == network && r.2 == prefix && r.3 <= wire_metric) {
            let Some(source) = addrs.iter().find(|a| a.0 == interface && a.2 == prefix).map(|a| Ipv4Addr::from(a.1)) else { continue };
            out.push(Demote { network, prefix, interface: interface.to_owned(), source, from: metric, to: wire_metric + GAP });
        }
    }
    out
}

/// Add the demoted route first so the subnet is never unrouted. Returns the number of routes moved.
fn demote() -> Result<usize> {
    let table = std::fs::read_to_string("/proc/net/route").map_err(|e| e.to_string())?;
    let fixes = demotions(&table, &addresses()?);
    for d in &fixes {
        let net = format!("{}/{}", d.network, d.prefix);
        let run = |args: &[&str]| linux::ip(&args.iter().map(|a| (*a).to_owned()).collect::<Vec<_>>()).map(|_| ());
        run(&["route", "add", &net, "dev", &d.interface, "proto", "kernel", "scope", "link", "src", &d.source.to_string(), "metric", &d.to.to_string()])?;
        run(&["route", "del", &net, "dev", &d.interface, "metric", &d.from.to_string()])?;
    }
    Ok(fixes.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn a(n: &str, ip: [u8; 4], p: u8) -> (String, u32, u8) { (n.into(), u32::from_be_bytes(ip), p) }
    #[test]
    fn same_subnet_flagged_others_not() {
        let s = overlapping(&[a("eth0", [192, 168, 1, 242], 24), a("wlan0", [192, 168, 1, 180], 24), a("usb0", [10, 0, 0, 2], 24)]);
        assert_eq!(s.into_iter().collect::<Vec<_>>(), ["eth0", "wlan0"]);
        assert!(overlapping(&[a("eth0", [192, 168, 1, 2], 24), a("wlan0", [192, 168, 2, 2], 24)]).is_empty());
    }

    const HEAD: &str = "Iface\tDestination\tGateway\tFlags\tRefCnt\tUse\tMetric\tMask\tMTU\tWindow\tIRTT\n";
    fn table(rows: &[&str]) -> String { format!("{HEAD}{}\n", rows.join("\n")) }
    const DEFAULT_ETH0: &str = "eth0\t00000000\t0101A8C0\t0003\t0\t0\t0\t00000000\t0\t0\t0";
    const LAN_ETH0: &str = "eth0\t0001A8C0\t00000000\t0001\t0\t0\t0\t00FFFFFF\t0\t0\t0";
    const LAN_WLAN0: &str = "wlan0\t0001A8C0\t00000000\t0001\t0\t0\t0\t00FFFFFF\t0\t0\t0";
    fn both() -> Vec<(String, u32, u8)> { vec![a("eth0", [192, 168, 1, 242], 24), a("wlan0", [192, 168, 1, 180], 24)] }

    #[test]
    fn the_wlan0_connected_route_moves_behind_the_wire_whichever_came_first() {
        for rows in [[DEFAULT_ETH0, LAN_WLAN0, LAN_ETH0], [DEFAULT_ETH0, LAN_ETH0, LAN_WLAN0]] {
            assert_eq!(demotions(&table(&rows), &both()), [Demote {
                network: [192, 168, 1, 0].into(), prefix: 24, interface: "wlan0".into(), source: [192, 168, 1, 180].into(), from: 0, to: 100 }]);
        }
    }

    #[test]
    fn a_route_already_behind_the_wire_and_routes_to_other_places_stay() {
        let behind = "wlan0\t0001A8C0\t00000000\t0001\t0\t0\t100\t00FFFFFF\t0\t0\t0";
        assert!(demotions(&table(&[DEFAULT_ETH0, LAN_ETH0, behind]), &both()).is_empty());
        // A host route through the gateway (Multi Link's) and a Wi-Fi-only network are not connected routes of the wire's network.
        let pinned = "wlan0\t0A05A8C0\t0101A8C0\t0007\t0\t0\t0\tFFFFFFFF\t0\t0\t0";
        let other = "wlan0\t0002A8C0\t00000000\t0001\t0\t0\t0\t00FFFFFF\t0\t0\t0";
        assert!(demotions(&table(&[DEFAULT_ETH0, LAN_ETH0, pinned, other]), &both()).is_empty());
    }

    #[test]
    fn without_one_default_route_nothing_is_reordered() {
        assert!(demotions(&table(&[LAN_WLAN0, LAN_ETH0]), &both()).is_empty());
        let second = "wlan0\t00000000\t0101A8C0\t0003\t0\t0\t0\t00000000\t0\t0\t0";
        assert!(demotions(&table(&[DEFAULT_ETH0, second, LAN_WLAN0, LAN_ETH0]), &both()).is_empty());
    }
}
