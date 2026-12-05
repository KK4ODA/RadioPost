// SPDX-License-Identifier: MIT OR Apache-2.0
//! Aether's control token, for an Aether on another computer (RP-4 §9.1).
//!
//! Aether's control API asks a connection from another computer for the token in its settings
//! (`[control] token`), as `Authorization: Bearer <token>` on the WebSocket's opening request; a
//! connection from its own computer needs none. A station whose radio, and so Aether, is out in a
//! barn runs RadioPost on the computer in the house, and reaches Aether across the network.
//!
//! The token is kept apart from Aether's address, in `aether-tokens.json` beside the program's
//! other files, under the address's host and port: the address is shown on the gateway's page and
//! written in the programs' logs, which go with the files a station shares when something went
//! wrong, and the token must go with neither. A program names the folder once, at its start
//! ([`keep_in`]); the adapter reads the file at each connection it opens to Aether, so a token
//! set meanwhile is used by the next one.
//!
//! The token crosses the network in the clear (Aether's control API is `ws://`, not `wss://`): it
//! keeps others on the station's own network from keying the radio, and is no protection across
//! the Internet.

use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde_json::{Map, Value};
use tungstenite::http::{HeaderValue, Uri};

/// The file the tokens are kept in, in the folder [`keep_in`] names.
pub const FILE: &str = "aether-tokens.json";

static FOLDER: Mutex<Option<PathBuf>> = Mutex::new(None);

/// From now on, the adapter reads Aether's tokens from [`FILE`] in `dir`.
pub fn keep_in(dir: &Path) {
    *FOLDER.lock().unwrap_or_else(PoisonError::into_inner) = Some(dir.to_owned());
}

/// The token kept for the Aether at `url`, from the folder [`keep_in`] named: none while no
/// folder is named.
#[must_use]
pub fn for_aether(url: &str) -> Option<String> {
    let dir = FOLDER
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()?;
    Tokens::in_dir(&dir).token_for(url)
}

/// The address a token is kept under: the host of a `ws://` address, in lower case, and its
/// port, `barn-pi:8515`. None for what is not a `ws://` address with a host.
#[must_use]
pub fn key(url: &str) -> Option<String> {
    let uri: Uri = url.trim().parse().ok()?;
    if uri.scheme_str() != Some("ws") {
        return None;
    }
    let host = uri.host()?.to_ascii_lowercase();
    if host.is_empty() {
        return None;
    }
    Some(format!("{host}:{}", uri.port_u16().unwrap_or(80)))
}

/// Whether `url` names Aether on another computer: a `ws://` address whose host is not this
/// computer's own (`localhost`, `127.x.x.x`, `::1`). Only such an Aether asks for a token.
#[must_use]
pub fn elsewhere(url: &str) -> bool {
    let Some(uri) = url.trim().parse::<Uri>().ok() else {
        return false;
    };
    if uri.scheme_str() != Some("ws") {
        return false;
    }
    let Some(host) = uri.host() else {
        return false;
    };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    if host.eq_ignore_ascii_case("localhost") {
        return false;
    }
    !host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

/// The `Authorization` header's value that carries `token`, `Bearer <token>`.
///
/// # Errors
///
/// The token is empty, or holds a character a header cannot carry: a line break or another
/// control character.
pub fn checked(token: &str) -> Result<HeaderValue, String> {
    let token = token.trim();
    if token.is_empty() {
        return Err("the token is empty".into());
    }
    HeaderValue::from_str(&format!("Bearer {token}"))
        .map_err(|_| "a token is one line, with no control characters".to_owned())
}

/// The tokens kept in one folder's [`FILE`].
#[derive(Clone, Debug)]
pub struct Tokens {
    path: PathBuf,
}

impl Tokens {
    /// The tokens kept in `dir`.
    #[must_use]
    pub fn in_dir(dir: &Path) -> Tokens {
        Tokens {
            path: dir.join(FILE),
        }
    }

    /// What the file holds: an empty map when there is none, or it is not a JSON object.
    fn read(&self) -> Map<String, Value> {
        fs::read_to_string(&self.path)
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .and_then(|v| match v {
                Value::Object(map) => Some(map),
                _ => None,
            })
            .unwrap_or_default()
    }

    /// The token kept for the Aether at `url`. [`Tokens::set`] keeps none for an Aether on this
    /// computer, which asks for none; one written there by hand is sent all the same.
    #[must_use]
    pub fn token_for(&self, url: &str) -> Option<String> {
        let key = key(url)?;
        self.read()
            .get(&key)
            .and_then(Value::as_str)
            .map(str::to_owned)
    }

    /// Whether a token is kept for the Aether at `url`.
    #[must_use]
    pub fn has(&self, url: &str) -> bool {
        self.token_for(url).is_some()
    }

    /// Keeps `token` for the Aether at `url`; an empty one removes what was kept. The file is
    /// written whole, readable by this computer's user alone where the system has such a rule.
    ///
    /// # Errors
    ///
    /// `url` names no Aether on another computer, the token is not one a header carries, or the
    /// file could not be written.
    pub fn set(&self, url: &str, token: &str) -> Result<(), String> {
        if !elsewhere(url) {
            return Err(format!(
                "{url} is not Aether on another computer: Aether asks a program on its own \
                 computer for no token"
            ));
        }
        let key = key(url).ok_or_else(|| format!("{url} names no host"))?;
        let mut map = self.read();
        let token = token.trim();
        if token.is_empty() {
            map.remove(&key);
        } else {
            checked(token)?;
            map.insert(key, Value::String(token.to_owned()));
        }
        self.write(&map)
            .map_err(|e| format!("{}: {e}", self.path.display()))
    }

    fn write(&self, map: &Map<String, Value>) -> io::Result<()> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let mut text = serde_json::to_string_pretty(map).map_err(io::Error::other)?;
        text.push('\n');
        let new = self.path.with_extension("json.new");
        let mut options = OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt as _;
            options.mode(0o600);
        }
        let mut file = options.open(&new)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(&new, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "radiopost-aether-tokens-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn a_token_is_kept_under_the_host_and_port() {
        assert_eq!(key("ws://Barn-Pi:8515/v1").as_deref(), Some("barn-pi:8515"));
        assert_eq!(
            key("ws://192.168.1.20/v1").as_deref(),
            Some("192.168.1.20:80")
        );
        assert_eq!(
            key("ws://[fd00::20]:8515/v1").as_deref(),
            Some("[fd00::20]:8515")
        );
        assert_eq!(key("127.0.0.1:8600"), None, "an RPMI adapter's address");
        assert_eq!(
            key("wss://barn-pi:8515/v1"),
            None,
            "Aether serves ws:// alone"
        );
    }

    #[test]
    fn only_an_aether_on_another_computer_asks_for_one() {
        for here in [
            "ws://127.0.0.1:8515/v1",
            "ws://127.0.0.2:8515/v1",
            "ws://localhost:8515/v1",
            "ws://LOCALHOST:8515/v1",
            "ws://[::1]:8515/v1",
            "127.0.0.1:8600",
            "",
        ] {
            assert!(!elsewhere(here), "{here}");
        }
        for there in [
            "ws://barn-pi:8515/v1",
            "ws://192.168.1.20:8515/v1",
            "ws://[fd00::20]:8515/v1",
        ] {
            assert!(elsewhere(there), "{there}");
        }
    }

    #[test]
    fn a_token_set_is_read_back_and_removed() {
        let dir = scratch("set");
        let tokens = Tokens::in_dir(&dir);
        assert!(!tokens.has("ws://barn-pi:8515/v1"));
        tokens
            .set("ws://barn-pi:8515/v1", "  s3cret-token  ")
            .expect("kept");
        assert_eq!(
            tokens.token_for("ws://BARN-PI:8515/v1").as_deref(),
            Some("s3cret-token"),
            "the host in another case, the same Aether"
        );
        assert_eq!(
            tokens.token_for("ws://barn-pi:8516/v1"),
            None,
            "another port"
        );
        tokens.set("ws://shack:8515/v1", "other").expect("kept");
        tokens.set("ws://barn-pi:8515/v1", "").expect("removed");
        assert!(!tokens.has("ws://barn-pi:8515/v1"));
        assert_eq!(
            tokens.token_for("ws://shack:8515/v1").as_deref(),
            Some("other")
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_a_header_cannot_carry_is_refused() {
        let dir = scratch("refused");
        let tokens = Tokens::in_dir(&dir);
        assert!(tokens.set("ws://barn-pi:8515/v1", "two\nlines").is_err());
        assert!(tokens.set("ws://barn-pi:8515/v1", "bell\u{7}").is_err());
        assert!(
            tokens.set("ws://127.0.0.1:8515/v1", "x").is_err(),
            "Aether on this computer asks for none"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn the_file_is_the_users_alone() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = scratch("mode");
        Tokens::in_dir(&dir)
            .set("ws://barn-pi:8515/v1", "s3cret")
            .expect("kept");
        let mode = fs::metadata(dir.join(FILE))
            .expect("written")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
        let _ = fs::remove_dir_all(&dir);
    }
}
