// SPDX-License-Identifier: MIT OR Apache-2.0
//! A country's amateur rules, as RadioPost reads them from Aether's rules files (Aether's
//! ADR-0167, design 14): whom a gateway may hand third-party mail to (RP-6 §5.1) and where it may
//! run unattended (RP-7 §5.1). A country with no file is in safe mode: it hands third-party mail to
//! nobody and runs nothing unattended.
//!
//! The files in `core/radiopost/rules/` are copies of Aether's, kept byte for byte by
//! `tools/rules_sync.py`; RadioPost reads three of their blocks and ignores the rest.

use serde_json::Value;
use std::sync::OnceLock;

/// The rules files RadioPost carries: (ISO 3166-1 code, the file).
const FILES: &[(&str, &str)] = &[
    ("US", include_str!("../rules/us-fcc-part97.json")),
    ("GB", include_str!("../rules/uk-ofcom-ofw611.json")),
];

/// Whom the rules let a gateway hand third-party mail to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThirdParty {
    /// Nobody: no file, or a file that forbids it.
    None,
    /// Stations of the country and of the countries it has arrangements with.
    Arrangements {
        /// The country's own callsign prefixes.
        own_prefixes: Vec<String>,
        /// The arrangements: (prefixes as written, such as `VE, VO, VY` or `LO–LW`, the country).
        arrangements: Vec<(String, String)>,
    },
    /// Any amateur station.
    Any,
}

/// One country's rules, as RadioPost uses them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rules {
    /// The country's ISO 3166-1 code, as the gateway gave it (upper case).
    pub country: String,
    /// The file's name, such as *United Kingdom — Ofcom amateur licence*; `None` in safe mode.
    pub name: Option<String>,
    /// The regulator's short name, such as *Ofcom*.
    pub authority: Option<String>,
    /// Whether a local ham or the national society has checked the file (false for a draft).
    pub checked: bool,
    /// Who checked it, in a sentence, when it was checked.
    pub checked_by: Option<String>,
    /// Where a station under automatic control may start a data transmission, hertz, ends
    /// included, in order: the file's automatic segments within its data segments, less any band
    /// the file excludes.
    pub segments: Vec<(u64, u64)>,
    /// Whom third-party mail may be handed to.
    pub third_party: ThirdParty,
}

impl Rules {
    /// The rules of `country` (`UK` reads as `GB`), or safe mode where RadioPost has no file.
    #[must_use]
    pub fn for_country(country: &str) -> Rules {
        let code = match country.trim().to_uppercase().as_str() {
            "UK" => "GB".to_owned(),
            other => other.to_owned(),
        };
        read()
            .iter()
            .find(|r| r.country == code)
            .cloned()
            .unwrap_or_else(|| Rules::safe(&code))
    }

    /// Safe mode: no third-party mail, nothing unattended.
    #[must_use]
    pub fn safe(country: &str) -> Rules {
        Rules {
            country: country.to_owned(),
            name: None,
            authority: None,
            checked: false,
            checked_by: None,
            segments: Vec::new(),
            third_party: ThirdParty::None,
        }
    }

    /// Whether this is safe mode (RadioPost has no file for the country).
    #[must_use]
    pub fn is_safe(&self) -> bool {
        self.name.is_none()
    }

    /// The countries that have a file: (code, the file's name, checked).
    #[must_use]
    pub fn known() -> Vec<(String, String, bool)> {
        read()
            .iter()
            .map(|r| {
                (
                    r.country.clone(),
                    r.name.clone().unwrap_or_default(),
                    r.checked,
                )
            })
            .collect()
    }

    /// Every file RadioPost carries, read.
    #[must_use]
    pub fn all() -> &'static [Rules] {
        read()
    }

    /// What a panel shows of the rules: its "What this gateway may do" box.
    #[must_use]
    pub fn json(&self) -> Value {
        let (third_party, arrangements) = match &self.third_party {
            ThirdParty::None => ("none", Vec::new()),
            ThirdParty::Any => ("any", Vec::new()),
            ThirdParty::Arrangements { arrangements, .. } => (
                "arrangements",
                arrangements.iter().map(|(_, c)| c.clone()).collect(),
            ),
        };
        serde_json::json!({
            "country": self.country,
            "name": self.name,
            "authority": self.authority,
            "checked": self.checked,
            "checked_by": self.checked_by,
            "safe": self.is_safe(),
            "third_party": third_party,
            "arrangements": arrangements,
            "segments": self.segments,
        })
    }

    fn from_file(country: &str, file: &Value) -> Rules {
        let text = |v: &Value| v.as_str().map(str::to_owned);
        let check = &file["check"];
        let checked = check["status"].as_str() == Some("checked");
        let checked_by = check["checked_by"].as_object().map(|by| {
            let mut who = by
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            for key in ["callsign", "society"] {
                if let Some(more) = by.get(key).and_then(Value::as_str) {
                    who.push(' ');
                    who.push_str(more);
                }
            }
            match by.get("on").and_then(Value::as_str) {
                Some(on) => format!("{who} on {on}"),
                None => who,
            }
        });
        Rules {
            country: country.to_owned(),
            name: text(&file["name"]),
            authority: text(&file["authority_short"]),
            checked,
            checked_by,
            segments: automatic_segments(file),
            third_party: third_party(file),
        }
    }
}

/// Every file, read once.
fn read() -> &'static [Rules] {
    static READ: OnceLock<Vec<Rules>> = OnceLock::new();
    READ.get_or_init(|| {
        FILES
            .iter()
            .filter_map(|(code, text)| {
                let file = serde_json::from_str::<Value>(text).ok()?;
                Some(Rules::from_file(code, &file))
            })
            .collect()
    })
}

/// A list of `{low_hz, high_hz, band?}` as (low, high, band).
fn ranges(list: &Value) -> Vec<(u64, u64, String)> {
    list.as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|r| {
                    Some((
                        r["low_hz"].as_u64()?,
                        r["high_hz"].as_u64()?,
                        r["band"].as_str().unwrap_or("").to_owned(),
                    ))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn automatic_segments(file: &Value) -> Vec<(u64, u64)> {
    let automatic = &file["automatic"];
    let data = ranges(&file["data_segments"]);
    let excluded: Vec<&str> = automatic["excluded_bands"]
        .as_array()
        .map(|b| b.iter().filter_map(|x| x["band"].as_str()).collect())
        .unwrap_or_default();
    let data: Vec<(u64, u64, String)> = data
        .into_iter()
        .filter(|(_, _, band)| !excluded.contains(&band.as_str()))
        .collect();
    let mut out: Vec<(u64, u64)> = match automatic["allowed"].as_str() {
        Some("data") => data.iter().map(|&(a, b, _)| (a, b)).collect(),
        Some("segments") => {
            let mut v = Vec::new();
            for (a, b, _) in ranges(&automatic["segments"]) {
                for &(c, d, _) in &data {
                    let (low, high) = (a.max(c), b.min(d));
                    if low < high {
                        v.push((low, high));
                    }
                }
            }
            v
        }
        _ => Vec::new(),
    };
    out.sort_unstable();
    out.dedup();
    out
}

fn third_party(file: &Value) -> ThirdParty {
    let block = &file["third_party"];
    match block["allowed"].as_str() {
        Some("any") => ThirdParty::Any,
        Some("arrangements") => ThirdParty::Arrangements {
            own_prefixes: block["own_prefixes"]
                .as_array()
                .map(|p| {
                    p.iter()
                        .filter_map(|x| x.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default(),
            arrangements: block["arrangements"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|x| {
                            Some((
                                x["prefixes"].as_str()?.to_owned(),
                                x["country"].as_str()?.to_owned(),
                            ))
                        })
                        .collect()
                })
                .unwrap_or_default(),
        },
        _ => ThirdParty::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_file_reads() {
        for (code, _) in FILES {
            let r = Rules::for_country(code);
            assert!(!r.is_safe(), "{code}");
            assert!(!r.segments.is_empty(), "{code}");
        }
    }

    #[test]
    fn the_us_file_gives_the_segments_radiopost_had() {
        let us = Rules::for_country("US");
        let had: Vec<(u64, u64)> = vec![
            (3_585_000, 3_600_000),
            (7_100_000, 7_105_000),
            (10_140_000, 10_150_000),
            (14_095_000, 14_099_500),
            (14_100_500, 14_112_000),
            (18_105_000, 18_110_000),
            (21_090_000, 21_100_000),
            (24_925_000, 24_930_000),
            (28_120_000, 28_189_000),
            (50_100_000, 54_000_000),
            (144_100_000, 148_000_000),
            (222_000_000, 225_000_000),
            (430_000_000, 450_000_000),
        ];
        assert_eq!(us.segments, had);
    }

    #[test]
    fn a_country_with_no_file_is_in_safe_mode() {
        let r = Rules::for_country("FI");
        assert!(r.is_safe());
        assert_eq!(r.segments, Vec::<(u64, u64)>::new(), "{:?}", r.segments);
        assert_eq!(r.third_party, ThirdParty::None);
    }

    #[test]
    fn uk_reads_as_gb_and_is_a_draft() {
        let r = Rules::for_country("uk");
        assert_eq!(r.country, "GB");
        assert!(!r.checked);
        assert!(r.checked_by.is_none());
        assert_eq!(r.third_party, ThirdParty::Any);
        // no automatic control on 5 MHz, and data anywhere else on the bands
        assert!(
            !r.segments
                .iter()
                .any(|&(a, _)| (5_000_000..6_000_000).contains(&a))
        );
        assert!(r.segments.contains(&(14_000_000, 14_350_000)));
    }

    /// The manual's screenshots feed the gateway's page this list (`tools/manual/screens.mjs`), so
    /// it must be what `GET /api/state` gives. `RADIOPOST_WRITE_RULES=1` writes it again.
    #[test]
    fn the_manual_stand_in_holds_what_the_gateway_says() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tools/manual/gateway-rules.json"
        );
        let now =
            serde_json::to_string_pretty(&Rules::all().iter().map(Rules::json).collect::<Vec<_>>())
                .unwrap()
                + "\n";
        if std::env::var_os("RADIOPOST_WRITE_RULES").is_some() {
            std::fs::write(path, &now).unwrap();
        }
        let kept = std::fs::read_to_string(path).unwrap_or_default();
        assert!(
            kept == now,
            "{path} is stale: run this test with RADIOPOST_WRITE_RULES=1"
        );
    }
}
