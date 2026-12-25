// SPDX-License-Identifier: MIT OR Apache-2.0
//! A radio link between post offices, the gateway's side (RP-5 §7.10, RP-7 §4.5): its post office
//! names it as the gateway that calls another post office's partner gateway, and places a `link`
//! item for each link. The gateway calls in every one of the partner's windows, even with nothing
//! to send, since the partner may hold mail for this post office (decision D5 of the design).

use std::collections::HashMap;

use radiopost::forwarding::Window;
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

use crate::forward::{TRIES, TRY_EVERY_S};

/// A link as its `link` item gave it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OfficeLink {
    /// The gateway that answers for the other post office.
    pub partner: String,
    /// The partner's channel, hertz.
    pub dial_hz: u64,
    /// When the partner listens.
    pub every_s: u64,
    /// When in each period its window opens.
    pub at_s: u64,
    /// How long its window stays open.
    pub length_s: u64,
    /// The post office that placed it.
    pub by: String,
}

impl OfficeLink {
    /// The link a `link` item gives, or `None` for one that removes it (no window, or no
    /// partner).
    #[must_use]
    pub fn from_item(item: &Json, by: &str) -> Option<OfficeLink> {
        let partner = item["partner"].as_str()?.to_ascii_uppercase();
        let w = &item["window"];
        let window = Window::from_json(w)?;
        let dial_hz = w["dial_hz"].as_u64().filter(|d| *d > 0)?;
        (!partner.is_empty()).then(|| OfficeLink {
            partner,
            dial_hz,
            every_s: window.every_s,
            at_s: window.at_s,
            length_s: window.length_s,
            by: by.to_owned(),
        })
    }

    /// Its window (RP-7 §5).
    #[must_use]
    pub fn window(&self) -> Window {
        Window {
            every_s: self.every_s,
            at_s: self.at_s,
            length_s: self.length_s,
        }
    }
}

/// A call to a partner that [`LinkCaller::due`] says is due.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkDue {
    /// The other post office's domain.
    pub domain: String,
    /// The partner gateway to call.
    pub partner: String,
    /// Its channel, hertz.
    pub dial_hz: u64,
}

/// When a gateway calls its post office's partners: only inside a partner's window, at most
/// [`TRIES`] times in it a minute apart, not on a busy channel, and once a call has gone through,
/// not again in that window. Unlike RP-7 §6.2's forwarding calls, it calls whether or not it is
/// cut off and whether or not it holds mail for the partner.
#[derive(Debug, Default)]
pub struct LinkCaller {
    /// For each domain: the window the tries count in (when it opened), the tries, the last, and
    /// whether one went through.
    tries: HashMap<String, (u64, u32, u64, bool)>,
}

impl LinkCaller {
    /// The link to call now, if any, the first by domain among those due.
    pub fn due<'a>(
        &mut self,
        links: impl IntoIterator<Item = (&'a String, &'a OfficeLink)>,
        now: u64,
        busy: bool,
    ) -> Option<LinkDue> {
        if busy {
            return None;
        }
        for (domain, link) in links {
            let window = link.window();
            if window.every_s == 0 || !window.is_open(now) {
                continue;
            }
            let start = window.next(now);
            let entry = self
                .tries
                .entry(domain.clone())
                .or_insert((start, 0, 0, false));
            if entry.0 != start {
                *entry = (start, 0, 0, false);
            }
            let (_, tries, last, through) = *entry;
            if !through && tries < TRIES && (tries == 0 || now >= last + TRY_EVERY_S) {
                entry.1 += 1;
                entry.2 = now;
                return Some(LinkDue {
                    domain: domain.clone(),
                    partner: link.partner.clone(),
                    dial_hz: link.dial_hz,
                });
            }
        }
        None
    }

    /// How the call went: once it went through, no more calls for that link in this window.
    pub fn called(&mut self, domain: &str, through: bool) {
        if let Some(entry) = self.tries.get_mut(domain) {
            entry.3 |= through;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde_json::json;

    use super::{LinkCaller, OfficeLink};
    use crate::store::Store;

    /// The partner listens on 7.101 MHz ten minutes into every hour, for fifteen minutes.
    fn store() -> Store {
        let mut store = Store::default();
        let item = json!({"kind": "link", "domain": "field.example", "partner": "n0call-5",
            "window": {"dial_hz": 7_101_000, "every_s": 3600, "at_s": 600, "length_s": 900}});
        store.apply_at("home.example", &[item], None, 0);
        store
    }

    fn due(c: &mut LinkCaller, links: &BTreeMap<String, OfficeLink>, now: u64) -> Option<String> {
        c.due(links, now, false).map(|d| {
            assert_eq!(d.dial_hz, 7_101_000);
            assert_eq!(d.domain, "field.example");
            d.partner
        })
    }

    #[test]
    fn a_link_item_is_kept_and_one_with_no_window_removes_it() {
        let mut store = store();
        let link = &store.office_links["field.example"];
        assert_eq!(link.partner, "N0CALL-5");
        assert_eq!(link.by, "home.example");
        let gone = json!({"kind": "link", "domain": "field.example", "window": null});
        store.apply_at("home.example", &[gone], None, 0);
        assert!(store.office_links.is_empty(), "{:?}", store.office_links);
    }

    #[test]
    fn a_relay_item_is_kept_once() {
        let mut store = store();
        let relay = json!({"kind": "relay", "id": "cid-1", "air": "AAAA",
                           "to": ["bo@field.example"], "domain": "field.example",
                           "partner": "N0CALL-5"});
        store.apply_at("home.example", &[relay.clone(), relay], None, 0);
        assert_eq!(store.relays.len(), 1);
    }

    #[test]
    fn it_calls_only_in_the_partners_window_even_with_nothing_to_send() {
        let store = store();
        assert!(store.relays.is_empty(), "{:?}", store.relays);
        let links = &store.office_links;
        let mut c = LinkCaller::default();
        assert_eq!(due(&mut c, links, 599), None, "before the window");
        assert_eq!(due(&mut c, links, 600).as_deref(), Some("N0CALL-5"));
        assert_eq!(due(&mut c, links, 630), None, "a minute between tries");
        assert_eq!(due(&mut c, links, 660).as_deref(), Some("N0CALL-5"));
        assert_eq!(due(&mut c, links, 720).as_deref(), Some("N0CALL-5"));
        assert_eq!(due(&mut c, links, 780), None, "three tries a window");
        assert_eq!(due(&mut c, links, 1500), None, "after the window");
        assert_eq!(due(&mut c, links, 3600 + 600).as_deref(), Some("N0CALL-5"));
        c.called("field.example", true);
        assert_eq!(due(&mut c, links, 3600 + 700), None, "through: not again");
        assert_eq!(
            c.due(links, 7200 + 600, true),
            None,
            "not on a busy channel"
        );
    }
}
