// SPDX-License-Identifier: MIT OR Apache-2.0
//! The SSIDs this computer answers P2P calls at (wishlist W45): `KK4ODA-2` on the laptop and
//! `KK4ODA-7` on the station's mini PC, so that a listener can tell an operator's several
//! stations apart, though every one of them holds a credential that says `KK4ODA`.
//!
//! RP-1 §6.3 has a client called compare base callsigns (D40), and the session already goes to the
//! home whose callsign shares the called one's base. What was missing was the modem: it answers
//! only the callsigns a program claims (RP-4 §1.1), compared exactly, so a call to `KK4ODA-2`
//! never reached a client that claimed `KK4ODA`. Listening now claims these too.
//!
//! They are the computer's, as the station is: one file in the first home, `ssids.json`,
//! `{"answer_at": ["KK4ODA-2", "KK4ODA-7"]}`. Each is a callsign as sent (RP-0 §6.1) whose base is
//! the base of one of this computer's callsigns, and is not one of those callsigns itself. Calls
//! still go out as the callsign chosen.

use std::path::Path;

use serde_json::{Value, json};

use crate::store::{Error, write};

/// The file in the first home.
pub const FILE: &str = "ssids.json";

/// The most a computer answers at besides its own callsigns.
pub const MAX: usize = 8;

/// The SSIDs kept in the first home `base`, as saved: none when the file is missing or unreadable.
#[must_use]
pub fn load(base: &Path) -> Vec<String> {
    std::fs::read(base.join(FILE))
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| {
            v["answer_at"].as_array().map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
        })
        .unwrap_or_default()
}

/// What `text` names, checked against this computer's own callsigns `own`: callsigns separated by
/// commas or spaces, in uppercase, each once, in the order typed.
///
/// # Errors
///
/// One that is not a callsign as sent, whose base is none of `own`'s, that is one of `own`, or
/// more than [`MAX`]. The message names it.
pub fn parse(text: &str, own: &[String]) -> Result<Vec<String>, Error> {
    let mut out: Vec<String> = Vec::new();
    for word in text.split([',', ' ', '\n', '\t']).filter(|w| !w.is_empty()) {
        let call = word.trim().to_ascii_uppercase();
        if !radiopost::callsign::valid(&call) {
            return Err(format!(
                "{word} is not a callsign as it is sent, such as KK4ODA-2"
            ));
        }
        if own.iter().any(|c| c.eq_ignore_ascii_case(&call)) {
            return Err(format!(
                "{call} is one of this computer's callsigns: it is answered already"
            ));
        }
        if !own.iter().any(|c| radiopost::callsign::same_base(c, &call)) {
            let mine = if own.is_empty() {
                "none yet: enroll first".to_owned()
            } else {
                own.join(", ")
            };
            return Err(format!(
                "{call} is not another way of writing this computer's callsigns ({mine}): \
                 a credential answers only for its own callsign's SSIDs (RP-1 §6.3)"
            ));
        }
        if !out.contains(&call) {
            out.push(call);
        }
    }
    if out.len() > MAX {
        return Err(format!("{} SSIDs: at most {MAX}", out.len()));
    }
    Ok(out)
}

/// Keeps `calls` in the first home `base`; an empty list removes the file.
///
/// # Errors
///
/// The file cannot be written or removed.
pub fn save(base: &Path, calls: &[String]) -> Result<(), Error> {
    let path = base.join(FILE);
    if calls.is_empty() {
        return match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        };
    }
    let bytes =
        serde_json::to_vec_pretty(&json!({"answer_at": calls})).map_err(|e| e.to_string())?;
    write(&path, &bytes)
}

/// The SSIDs kept that still belong to one of `own`: a callsign removed leaves its SSIDs
/// unclaimed, though the file keeps them until the operator saves the field again.
#[must_use]
pub fn claimable(base: &Path, own: &[String]) -> Vec<String> {
    load(base)
        .into_iter()
        .filter(|s| {
            !own.iter().any(|c| c.eq_ignore_ascii_case(s))
                && own.iter().any(|c| radiopost::callsign::same_base(c, s))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{claimable, load, parse, save};

    fn own() -> Vec<String> {
        vec!["KK4ODA".into(), "WD5EMA".into()]
    }

    #[test]
    fn ssids_of_the_computers_callsigns_are_taken_in_order_each_once() {
        assert_eq!(
            parse("kk4oda-2, KK4ODA-7 wd5ema-1,KK4ODA-2", &own()).unwrap(),
            ["KK4ODA-2", "KK4ODA-7", "WD5EMA-1"]
        );
        assert_eq!(parse("  ", &own()).unwrap(), Vec::<String>::new());
    }

    #[test]
    fn another_licensees_callsign_is_refused() {
        let e = parse("KK4ODA-2, N0CALL-1", &own()).unwrap_err();
        assert!(e.contains("N0CALL-1"), "{e}");
    }

    #[test]
    fn the_callsign_itself_and_a_malformed_one_are_refused() {
        assert!(
            parse("KK4ODA", &own())
                .unwrap_err()
                .contains("answered already")
        );
        assert!(
            parse("KK4ODA-16", &own())
                .unwrap_err()
                .contains("not a callsign")
        );
        assert!(parse("KK4ODA-2", &[]).unwrap_err().contains("enroll first"));
    }

    #[test]
    fn more_than_eight_are_refused() {
        let many = (1..=9)
            .map(|n| format!("KK4ODA-{n}"))
            .collect::<Vec<_>>()
            .join(",");
        assert!(parse(&many, &own()).unwrap_err().contains("at most 8"));
    }

    #[test]
    fn kept_and_cleared_and_only_the_callsigns_own_claimed() {
        let dir = std::env::temp_dir().join(format!("radiopost-ssids-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let dir = Dir(dir);
        assert_eq!(load(dir.path()), Vec::<String>::new());
        save(dir.path(), &["KK4ODA-2".into(), "WD5EMA-1".into()]).unwrap();
        assert_eq!(load(dir.path()), ["KK4ODA-2", "WD5EMA-1"]);
        assert_eq!(claimable(dir.path(), &["KK4ODA".into()]), ["KK4ODA-2"]);
        save(dir.path(), &[]).unwrap();
        assert_eq!(load(dir.path()), Vec::<String>::new());
        save(dir.path(), &[]).unwrap();
    }

    struct Dir(std::path::PathBuf);

    impl Dir {
        fn path(&self) -> &std::path::Path {
            &self.0
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}
