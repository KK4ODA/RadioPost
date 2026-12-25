// SPDX-License-Identifier: MIT OR Apache-2.0
//! Copies of this user's recent mail held at another post office (RP-5 §6.12, design 14). The
//! user opts in here; the home post office's operator names the holder. While the home post
//! office does not answer, the panel's **Held at …** folder reads the copies from the holder
//! with the credential the user already has, and opens them with this device's key: the holder
//! cannot read them. Once the home post office answers again the folder hides; nothing is
//! merged into the mailbox, which kept its own mail.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use radiopost_api::{Account, Http};
use serde_json::{Value, json};

use crate::store::Store;

type Error = String;

/// The file in the home that remembers the holder, for when the home post office is away.
const FILE: &str = "held-copies.json";

fn kept(store: &Store) -> PathBuf {
    store.home().join(FILE)
}

fn remember(store: &Store, state: &Value) {
    let keep = json!({"holder": state["holder"], "holder_api": state["holder_api"],
                      "on": state["on"]});
    let _ = std::fs::write(kept(store), keep.to_string());
}

fn remembered(store: &Store) -> Value {
    std::fs::read(kept(store))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(Value::Null)
}

/// The user's choice and its state at the home post office (`GET /held-copies`), or with `on`
/// the choice changed (`PUT`). The holder is remembered for when the home post office is away.
///
/// # Errors
///
/// No credential, or the home post office did not answer.
pub fn at_home(store: &Store, on: Option<bool>) -> Result<Value, Error> {
    let state = match on {
        None => crate::online::ask_home(store, "GET", "/held-copies", None)?,
        Some(on) => {
            crate::online::ask_home(store, "PUT", "/held-copies", Some(&json!({"on": on})))?
        }
    };
    remember(store, &state);
    Ok(state)
}

/// What the **Held at …** folder shows: nothing while the home post office answers
/// (`{"home": true}`), else the copies the holder keeps, opened with this device's key.
///
/// # Errors
///
/// No credential or device key.
pub fn folder(store: &Store) -> Result<Value, Error> {
    let home_said = match at_home(store, None) {
        Ok(state) => return Ok(json!({"home": true, "state": state})),
        Err(e) => e,
    };
    let saved = remembered(store);
    let (Some(holder), Some(api)) = (saved["holder"].as_str(), saved["holder_api"].as_str()) else {
        return Ok(json!({"home": false, "home_said": home_said, "held": Value::Null}));
    };
    if saved["on"] != true {
        return Ok(json!({"home": false, "home_said": home_said, "held": Value::Null}));
    }
    let key = store.device()?;
    let mut http = Http::new(
        api,
        Arc::new(Account {
            credential: store.credential()?,
            key: key.clone(),
        }),
        Arc::new(Mutex::new(None)),
    );
    let answer = match http.call("GET", "/held-copies/held", None) {
        Ok((200, Some(answer))) => answer,
        Ok((404, _)) => {
            return Ok(
                json!({"home": false, "home_said": home_said, "holder": holder,
                             "held": [], "said": "the holder keeps no copies for you"}),
            );
        }
        Ok((status, _)) => {
            return Ok(
                json!({"home": false, "home_said": home_said, "holder": holder,
                             "held": Value::Null, "said": format!("{holder} answered {status}")}),
            );
        }
        Err(code) => {
            return Ok(
                json!({"home": false, "home_said": home_said, "holder": holder,
                             "held": Value::Null,
                             "said": format!("{holder} did not answer: {}", code.name())}),
            );
        }
    };
    let held: Vec<Value> = answer["messages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| {
            let sealed = radiopost::base64url::decode(m["sealed"].as_str()?)?;
            let raw = radiopost_api::sealing::open_as_device(&sealed, &key).ok()?;
            Some(shown(&raw, m))
        })
        .collect();
    Ok(
        json!({"home": false, "home_said": home_said, "holder": holder,
              "answered_at": answer["answered_at"], "held": held}),
    )
}

/// A held message as the folder lists it: its headers, its text and the raw email.
fn shown(raw: &[u8], listed: &Value) -> Value {
    let text = String::from_utf8_lossy(raw).replace("\r\n", "\n");
    let (head, body) = text.split_once("\n\n").unwrap_or((&text, ""));
    let mut fields: Vec<(String, String)> = Vec::new();
    for line in head.lines() {
        if line.starts_with([' ', '\t']) {
            if let Some(last) = fields.last_mut() {
                last.1.push(' ');
                last.1.push_str(line.trim());
            }
        } else if let Some((name, value)) = line.split_once(':') {
            fields.push((name.trim().to_ascii_lowercase(), value.trim().to_owned()));
        }
    }
    let field = |name: &str| {
        fields
            .iter()
            .find(|(n, _)| n == name)
            .map_or(String::new(), |(_, v)| v.clone())
    };
    json!({"id": listed["id"], "received": listed["received"], "bytes": raw.len(),
           "from": field("from"), "to": field("to"), "subject": field("subject"),
           "date": field("date"), "text": body,
           "raw": radiopost::base64url::encode(raw)})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_email_is_shown_by_its_headers_and_text() {
        let raw = b"From: net@x.example\r\nSubject: Net\r\n tonight\r\n\r\nMeet at 8.";
        let m = shown(raw, &json!({"id": "ab", "received": 5}));
        assert_eq!(m["from"], "net@x.example");
        assert_eq!(m["subject"], "Net tonight");
        assert_eq!(m["text"], "Meet at 8.");
        assert_eq!(m["received"], 5);
    }
}
