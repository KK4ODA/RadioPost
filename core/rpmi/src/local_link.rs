// SPDX-License-Identifier: MIT OR Apache-2.0
//! RadioPost Gateway's local link, as the RadioPost app on the same computer finds it: a modem
//! with no radio between the two programs (the gateway's `local_link` module runs it). Its port
//! and the words its `hello` says are here so that both programs agree on them.

/// The port on `127.0.0.1` where the app reaches the gateway, beside the app's panel (8620) and
/// the gateway's (8621).
pub const PORT: u16 = 8622;

/// The environment variable that moves the link to another port, `0` for none: for tests that
/// run gateways and apps beside a real pair. Both programs read it.
pub const PORT_VARIABLE: &str = "RADIOPOST_LOCAL_LINK_PORT";

/// The port in use: [`PORT`] unless [`PORT_VARIABLE`] says another, `None` when it says `0`.
#[must_use]
pub fn port() -> Option<u16> {
    match std::env::var(PORT_VARIABLE) {
        Ok(p) => p.trim().parse().ok().filter(|p| *p != 0),
        Err(_) => Some(PORT),
    }
}

/// The port where a station's gateway also answers on every interface, for the RadioPost app on
/// the laptops of the station's network (design 10 §11): beside the loopback end, since a
/// listening socket on `0.0.0.0` cannot share [`PORT`] with one on `127.0.0.1`.
pub const STATION_PORT: u16 = 8623;

/// The environment variable that moves [`STATION_PORT`], `0` for none. Both programs read it.
pub const STATION_PORT_VARIABLE: &str = "RADIOPOST_STATION_LINK_PORT";

/// The station's port in use: [`STATION_PORT`] unless [`STATION_PORT_VARIABLE`] says another,
/// `None` when it says `0`.
#[must_use]
pub fn station_port() -> Option<u16> {
    match std::env::var(STATION_PORT_VARIABLE) {
        Ok(p) => p.trim().parse().ok().filter(|p| *p != 0),
        Err(_) => Some(STATION_PORT),
    }
}

/// What its `hello` says before the gateway's callsign (RP-4 §3 `modem`).
pub const HELLO: &str = "RadioPost Gateway local link";

/// The gateway's callsign in a modem's `hello` words, when they are the local link's.
#[must_use]
pub fn gateway_of(said: &str) -> Option<&str> {
    said.strip_prefix(HELLO)
        .map(str::trim)
        .filter(|c| !c.is_empty() && !c.contains(' '))
}

#[cfg(test)]
mod tests {
    use super::gateway_of;

    #[test]
    fn the_hello_names_the_gateway() {
        assert_eq!(
            gateway_of("RadioPost Gateway local link KK4ODA-1"),
            Some("KK4ODA-1")
        );
        assert_eq!(gateway_of("RadioPost Gateway local link"), None);
        assert_eq!(gateway_of("Aether HF 0.3.0"), None);
    }
}
