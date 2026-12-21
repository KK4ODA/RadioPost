// SPDX-License-Identifier: MIT OR Apache-2.0
//! Bug reports and feature requests: a GitHub issue form for the RadioPost project, filled in from
//! what this program runs, opened in the system's browser.
//!
//! The panel shows the user every line first (Setup's **Report a problem…**), and the user may edit
//! any of it. The link is made here, never taken from the page, so the page can open nothing but
//! the project's own forms. Nothing secret goes in: no token, password or message, and log lines
//! lose their email addresses and the user's folder name ([`scrub`]).

use std::fmt::Write as _;

/// Where a new issue is opened.
pub const ISSUES_NEW: &str = "https://github.com/KK4ODA/RadioPost/issues/new";

/// GitHub refuses a link past about 8 kB: the log is cut from its oldest line to fit.
pub const URL_MAX: usize = 7600;

/// The log lines a bug report offers.
pub const LOG_LINES: usize = 40;

/// What the user is sending.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Something does not work: `bug_report.yml`, with the log when the user ticks it.
    Bug,
    /// An idea: `feature_request.yml`, never with the log.
    Feature,
}

impl Kind {
    /// The page's word for it.
    #[must_use]
    pub fn named(word: &str) -> Option<Kind> {
        match word {
            "bug" => Some(Kind::Bug),
            "feature" => Some(Kind::Feature),
            _ => None,
        }
    }

    fn template(self) -> &'static str {
        match self {
            Kind::Bug => "bug_report.yml",
            Kind::Feature => "feature_request.yml",
        }
    }
}

/// The operating system as a user names it, with the processor.
#[must_use]
pub fn computer() -> String {
    let os = match std::env::consts::OS {
        "windows" => "Windows",
        "macos" => "macOS",
        "linux" => "Linux",
        other => other,
    };
    format!("{os} {}", std::env::consts::ARCH)
}

/// A log line fit for a public page: email addresses become `<email>`, and the folder name after
/// `Users` or `home` in a path becomes `<user>`.
#[must_use]
pub fn scrub(line: &str) -> String {
    let words = scrub_paths(line);
    let mut out = String::with_capacity(words.len());
    let mut rest = words.as_str();
    while let Some(at) = rest.find('@') {
        let (before, after) = rest.split_at(at);
        let local = before
            .char_indices()
            .rev()
            .take_while(|(_, c)| c.is_ascii_alphanumeric() || "._+-".contains(*c))
            .last()
            .map_or(before.len(), |(i, _)| i);
        let domain: usize = after[1..]
            .char_indices()
            .take_while(|(_, c)| c.is_ascii_alphanumeric() || ".-".contains(*c))
            .last()
            .map_or(0, |(i, c)| i + c.len_utf8());
        let host = after[1..=domain].trim_end_matches('.');
        if local < before.len() && host.contains('.') {
            out.push_str(&before[..local]);
            out.push_str("<email>");
            rest = &after[1 + host.len()..];
        } else {
            out.push_str(before);
            out.push('@');
            rest = &after[1..];
        }
    }
    out.push_str(rest);
    out
}

fn scrub_paths(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    loop {
        let found = ["\\Users\\", "/Users/", "/home/", "\\home\\"]
            .iter()
            .filter_map(|mark| rest.find(mark).map(|at| (at, mark.len())))
            .min();
        let Some((at, len)) = found else { break };
        out.push_str(&rest[..at + len]);
        rest = &rest[at + len..];
        let name = rest
            .find(|c: char| c == '\\' || c == '/' || c.is_whitespace())
            .unwrap_or(rest.len());
        if name > 0 {
            out.push_str("<user>");
        }
        rest = &rest[name..];
    }
    out.push_str(rest);
    out
}

/// The station box's text split back into the form's fields: the `RadioPost:` line is the
/// version, the `Computer:` line the computer, the rest the setup.
fn fields(station: &str) -> (String, String, String) {
    let mut version = String::new();
    let mut os = String::new();
    let mut rest = Vec::new();
    for line in station.lines().map(str::trim_end) {
        let lower = line.to_ascii_lowercase();
        if version.is_empty() && lower.starts_with("radiopost:") {
            line["radiopost:".len()..].trim().clone_into(&mut version);
        } else if os.is_empty() && lower.starts_with("computer:") {
            line["computer:".len()..].trim().clone_into(&mut os);
        } else if !line.is_empty() {
            rest.push(line);
        }
    }
    (version, os, rest.join("\n"))
}

/// The issue's link. The log's oldest lines are dropped until it is under [`URL_MAX`]; the answer
/// says how many stayed.
#[must_use]
pub fn url(kind: Kind, station: &str, log: &[String]) -> (String, usize) {
    let (version, os, setup) = fields(station);
    let build = |lines: &[String]| {
        let mut pairs = vec![
            ("template", kind.template().to_owned()),
            ("version", version.clone()),
        ];
        match kind {
            Kind::Bug => {
                pairs.push(("os", os.clone()));
                pairs.push(("setup", setup.clone()));
            }
            Kind::Feature => {
                let both: Vec<String> = [
                    (!os.is_empty()).then(|| format!("Computer: {os}")),
                    Some(setup.clone()),
                ]
                .into_iter()
                .flatten()
                .filter(|s| !s.is_empty())
                .collect();
                pairs.push(("setup", both.join("\n")));
            }
        }
        if !lines.is_empty() {
            pairs.push(("logs", lines.join("\n")));
        }
        let query: Vec<String> = pairs
            .iter()
            .map(|(name, value)| format!("{name}={}", encode(value)))
            .collect();
        format!("{ISSUES_NEW}?{}", query.join("&"))
    };
    let log: &[String] = if kind == Kind::Bug { log } else { &[] };
    let mut from = 0;
    let mut link = build(log);
    while link.len() > URL_MAX && from < log.len() {
        from += 1;
        link = build(&log[from..]);
    }
    (link, log.len() - from)
}

/// A query value, percent-encoded as a form encodes it (RFC 3986's unreserved characters kept).
fn encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn email_addresses_and_user_folders_are_taken_out() {
        assert_eq!(
            scrub("sent to n1call@example.org and Kk4oda+x@mail.radiopost.org."),
            "sent to <email> and <email>."
        );
        assert_eq!(
            scrub(r"log at C:\Users\Facundo\RadioPost\x"),
            r"log at C:\Users\<user>\RadioPost\x"
        );
        assert_eq!(
            scrub("/home/alice/.radiopost and /Users/bob"),
            "/home/<user>/.radiopost and /Users/<user>"
        );
        assert_eq!(
            scrub("KK4ODA@ the gateway, a@b"),
            "KK4ODA@ the gateway, a@b"
        );
    }

    #[test]
    fn a_bug_reports_fields_come_from_the_station_box() {
        let station = "RadioPost: 0.1.0-beta.70\nComputer: Windows x86_64\nModem: Aether 0.3.0-beta.19\n\nCallsign: KK4ODA";
        let (link, kept) = url(Kind::Bug, station, &["12:00 called KK4ODA-1".to_owned()]);
        assert!(link.starts_with("https://github.com/KK4ODA/RadioPost/issues/new?template=bug_report.yml&version=0.1.0-beta.70&os=Windows%20x86_64&setup=Modem%3A%20Aether"), "{link}");
        assert!(link.contains("%0ACallsign%3A%20KK4ODA"), "{link}");
        assert!(
            link.ends_with("&logs=12%3A00%20called%20KK4ODA-1"),
            "{link}"
        );
        assert_eq!(kept, 1);
    }

    #[test]
    fn a_long_log_is_cut_from_its_oldest_line_and_an_idea_carries_none() {
        let log: Vec<String> = (0..40)
            .map(|i| format!("{i:02} {}", "x".repeat(300)))
            .collect();
        let (link, kept) = url(Kind::Bug, "RadioPost: 1\nComputer: Linux", &log);
        assert!(link.len() <= URL_MAX, "{}", link.len());
        assert!(kept < 40 && kept > 0);
        assert!(link.contains("39%20x"), "the newest line stays");
        assert!(!link.contains("logs=00%20"), "the oldest line goes");
        let (idea, kept) = url(
            Kind::Feature,
            "RadioPost: 1\nComputer: Linux\nModem: Mercury",
            &log,
        );
        assert_eq!(kept, 0);
        assert!(idea.contains("template=feature_request.yml"));
        assert!(
            idea.contains("setup=Computer%3A%20Linux%0AModem%3A%20Mercury"),
            "{idea}"
        );
        assert!(!idea.contains("logs="));
    }
}
