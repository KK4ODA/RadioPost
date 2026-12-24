// SPDX-License-Identifier: MIT OR Apache-2.0
//! A station near me (design 10 §9): a station's post office announced on its local network by
//! multicast DNS (RFC 6762) and DNS-SD (RFC 6763), found by a client there, and its `.local` name
//! resolved by this program itself, so a computer whose system does not resolve `.local` still
//! reaches it.
//!
//! What is announced is a label for a list. A client trusts a key only when its fingerprint
//! matches the one the user typed from the station's card (RP-1 §7.6): anyone on the network can
//! answer multicast DNS.

use std::collections::HashMap;
use std::net::Ipv4Addr;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use mdns_sd::{HostnameResolutionEvent, ServiceDaemon, ServiceEvent, ServiceInfo};

/// The service a station announces (design 10 §9).
pub const SERVICE: &str = "_radiopost._tcp.local.";

/// How long an address found for a `.local` name is used before it is asked for again.
const KEEP: Duration = Duration::from_secs(60);

/// What a station announces: where its post office's API is, and what it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Station {
    /// The post office's domain (`field.n0call.org`).
    pub domain: String,
    /// The station's name, ending in `.local` (`radiopost-station.local`).
    pub name: String,
    /// The API's port.
    pub port: u16,
    /// The API's path (`/rp/v1`).
    pub path: String,
    /// The fingerprint the station says its key has: a label only.
    pub fingerprint: String,
    /// The IPv4 addresses the name was found at.
    pub addresses: Vec<Ipv4Addr>,
}

impl Station {
    /// The post office's base URL, as its users enroll at it.
    #[must_use]
    pub fn base_url(&self) -> String {
        format!("http://{}:{}{}", self.name, self.port, self.path)
    }
}

/// The host of a base URL when it is a `.local` name, lowercased, without a trailing dot.
#[must_use]
pub fn local_host(base: &str) -> Option<String> {
    let rest = base.split_once("://").map_or(base, |(_, r)| r);
    let host = rest.split(['/', ':']).next()?.trim_end_matches('.');
    let host = host.to_ascii_lowercase();
    // already lowercased, so a plain suffix test is the case-insensitive one
    let label = host.strip_suffix(".local")?;
    (!label.is_empty()).then_some(host)
}

/// A station's announcement, sent for as long as it is kept. [`Announcement::withdraw`] says
/// goodbye (TTL 0) so that browsers drop it at once.
pub struct Announcement {
    daemon: ServiceDaemon,
    fullname: String,
}

impl Announcement {
    /// Announces the post office at `base` (whose host must be a `.local` name) for `domain`,
    /// with its key's `fingerprint`, on every interface that is up.
    ///
    /// # Errors
    ///
    /// The base URL's host is not a `.local` name, or multicast DNS cannot start.
    pub fn start(base: &str, domain: &str, fingerprint: &str) -> Result<Self, String> {
        let host = local_host(base).ok_or_else(|| format!("{base} names no .local host"))?;
        let rest = base.split_once("://").map_or(base, |(_, r)| r);
        let after = &rest[rest.find(['/', ':']).unwrap_or(rest.len())..];
        let (port, path) = match after.strip_prefix(':') {
            Some(p) => {
                let end = p.find('/').unwrap_or(p.len());
                (
                    p[..end]
                        .parse::<u16>()
                        .map_err(|_| format!("{base}: port"))?,
                    &p[end..],
                )
            }
            None => (80, after),
        };
        let daemon = ServiceDaemon::new().map_err(|e| format!("multicast DNS: {e}"))?;
        let properties = [("domain", domain), ("path", path), ("fp", fingerprint)];
        let instance = host.trim_end_matches(".local");
        let info = ServiceInfo::new(
            SERVICE,
            instance,
            &format!("{host}."),
            "",
            port,
            &properties[..],
        )
        .map_err(|e| format!("multicast DNS: {e}"))?
        .enable_addr_auto();
        let fullname = info.get_fullname().to_owned();
        daemon
            .register(info)
            .map_err(|e| format!("multicast DNS: {e}"))?;
        Ok(Self { daemon, fullname })
    }

    /// Says goodbye and stops announcing.
    pub fn withdraw(self) {
        if let Ok(done) = self.daemon.unregister(&self.fullname) {
            let _ = done.recv_timeout(Duration::from_secs(2));
        }
        if let Ok(done) = self.daemon.shutdown() {
            let _ = done.recv_timeout(Duration::from_secs(1));
        }
    }
}

/// The stations announcing themselves on this computer's networks, listened for during `within`.
///
/// # Errors
///
/// Multicast DNS cannot start.
pub fn stations(within: Duration) -> Result<Vec<Station>, String> {
    let daemon = ServiceDaemon::new().map_err(|e| format!("multicast DNS: {e}"))?;
    let events = daemon
        .browse(SERVICE)
        .map_err(|e| format!("multicast DNS: {e}"))?;
    let until = Instant::now() + within;
    let mut found: Vec<Station> = Vec::new();
    while let Some(left) = until.checked_duration_since(Instant::now()) {
        let Ok(event) = events.recv_timeout(left) else {
            break;
        };
        let ServiceEvent::ServiceResolved(s) = event else {
            continue;
        };
        let name = s.get_hostname().trim_end_matches('.').to_ascii_lowercase();
        let mut addresses: Vec<Ipv4Addr> = s.get_addresses_v4().into_iter().collect();
        addresses.sort();
        let station = Station {
            domain: s
                .get_property_val_str("domain")
                .unwrap_or_default()
                .to_ascii_lowercase(),
            name: name.clone(),
            port: s.get_port(),
            path: s
                .get_property_val_str("path")
                .unwrap_or("/rp/v1")
                .to_owned(),
            fingerprint: s.get_property_val_str("fp").unwrap_or_default().to_owned(),
            addresses: addresses.clone(),
        };
        if let Some(a) = best_address(addresses.iter().copied()) {
            keep(&name, a);
        }
        found.retain(|f| !(f.name == station.name && f.port == station.port));
        found.push(station);
    }
    let _ = daemon.shutdown();
    found.sort_by(|a, b| (&a.domain, &a.name).cmp(&(&b.domain, &b.name)));
    Ok(found)
}

type Found = Mutex<HashMap<String, (Ipv4Addr, Instant)>>;

fn found() -> &'static Found {
    static FOUND: OnceLock<Found> = OnceLock::new();
    FOUND.get_or_init(|| Mutex::new(HashMap::new()))
}

fn keep(name: &str, at: Ipv4Addr) {
    found()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(name.to_owned(), (at, Instant::now()));
}

/// The IPv4 address of a `.local` name, asked by multicast DNS (up to 2 s) unless found in the
/// last minute. `None` when nothing answered.
#[must_use]
pub fn address_of(name: &str) -> Option<Ipv4Addr> {
    let name = name.trim_end_matches('.').to_ascii_lowercase();
    if let Some((at, when)) = found()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&name)
        .copied()
    {
        if when.elapsed() < KEEP {
            return Some(at);
        }
    }
    let daemon = ServiceDaemon::new().ok()?;
    let events = daemon
        .resolve_hostname(&format!("{name}."), Some(2000))
        .ok()?;
    let until = Instant::now() + Duration::from_millis(2500);
    let mut answer = None;
    while let Some(left) = until.checked_duration_since(Instant::now()) {
        match events.recv_timeout(left) {
            Ok(HostnameResolutionEvent::AddressesFound(_, addresses)) => {
                answer = best_address(addresses.iter().filter_map(|a| match a.to_ip_addr() {
                    std::net::IpAddr::V4(v4) => Some(v4),
                    std::net::IpAddr::V6(_) => None,
                }));
                if answer.is_some() {
                    break;
                }
            }
            Ok(HostnameResolutionEvent::SearchTimeout(_)) | Err(_) => break,
            Ok(_) => {}
        }
    }
    let _ = daemon.shutdown();
    if let Some(a) = answer {
        keep(&name, a);
    }
    answer
}

/// The address to reach a station at, of those its multicast DNS answer gives: one other than
/// loopback, since a station announces loopback too (§9 of design 10) and a laptop's own
/// `127.0.0.1` is not the station; loopback only when it is all there is.
fn best_address(addresses: impl Iterator<Item = Ipv4Addr>) -> Option<Ipv4Addr> {
    let (looped, other): (Vec<Ipv4Addr>, Vec<Ipv4Addr>) =
        addresses.partition(Ipv4Addr::is_loopback);
    other.into_iter().min().or_else(|| looped.into_iter().min())
}

/// `base` with its `.local` host replaced by the address multicast DNS gives for it, or `base`
/// unchanged when its host is not a `.local` name or nothing answered.
#[must_use]
pub fn resolved(base: &str) -> String {
    let Some(host) = local_host(base) else {
        return base.to_owned();
    };
    let Some(at) = address_of(&host) else {
        return base.to_owned();
    };
    let Some((scheme, rest)) = base.split_once("://") else {
        return base.to_owned();
    };
    let tail = &rest[rest.find(['/', ':']).unwrap_or(rest.len())..];
    format!("{scheme}://{at}{tail}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_station_is_reached_off_loopback_when_it_can_be() {
        let lo = Ipv4Addr::LOCALHOST;
        let lan = Ipv4Addr::new(192, 168, 4, 1);
        assert_eq!(best_address([lo, lan].into_iter()), Some(lan));
        assert_eq!(best_address([lo].into_iter()), Some(lo));
        assert_eq!(best_address(std::iter::empty()), None);
    }

    #[test]
    fn a_local_host_is_read_from_a_base_url() {
        assert_eq!(
            local_host("http://Radiopost-Station.local:8770/rp/v1").as_deref(),
            Some("radiopost-station.local")
        );
        assert_eq!(local_host("http://radiopost-station:8770/rp/v1"), None);
        assert_eq!(local_host("https://po.radiopost.org/rp/v1"), None);
        assert_eq!(local_host("http://.local/rp/v1"), None);
    }
}
