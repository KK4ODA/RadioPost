// SPDX-License-Identifier: MIT OR Apache-2.0
//! The recipes: how each program Flash knows is found, copied and started. A recipe ships only
//! after its program ran from a stick on a laptop without admin rights (the design's D8); the
//! bench of 2026-12-17 is the evidence for these.
//!
//! RadioPost, Aether, Winlink Express, VARA HF, VARA FM and VarAC keep their settings beside
//! themselves or in a portable mode. The others keep them elsewhere on the computer ([`Outside`]):
//! Flash copies those settings into the program's `Flash settings` folder on the stick, and
//! points the program at them when it starts (fldigi, flrig, flmsg, Graywolf by an option,
//! CHIRP by `APPDATA`), or, for JS8Call, which no option moves, puts them in the laptop's own
//! folder while it runs and takes them back after.

use crate::system::Known;

/// A program's own portable mode: a file named `portable` beside it, its settings in `data`.
#[derive(Debug)]
pub struct Portable {
    /// The first version that has it.
    pub since: &'static str,
    /// Settings the home computer keeps elsewhere, copied into `data`: the folder and the files
    /// or folders in it.
    pub settings: Option<(Known, &'static str, &'static [&'static str])>,
}

/// The folder inside a program's folder on the stick that holds the settings it keeps
/// elsewhere at home.
pub const FLASH_SETTINGS: &str = "Flash settings";

/// Where a program keeps its settings outside its own folder, and how it finds the stick's copy.
#[derive(Debug)]
pub struct Outside {
    /// The folder they are in at home. With [`Outside::fl_apps`], a program installed under a
    /// folder named `FL_APPS` keeps them in that folder instead, as the fl programs do.
    pub home: Known,
    /// Whether the `FL_APPS` rule holds.
    pub fl_apps: bool,
    /// The folders or files there that are copied, each with what of it stays home (patterns as
    /// [`Recipe::leave_out`]'s, inside it).
    pub copy: &'static [(&'static str, &'static [&'static str])],
    /// How the program finds the copy.
    pub reach: Reach,
    /// A program option whose value names another settings folder, read from the home
    /// computer's shortcuts: each folder so named makes a copy of its own (flrig, one a radio).
    pub variants: Option<&'static str>,
}

/// How a program finds its settings on the stick.
#[derive(Debug)]
pub enum Reach {
    /// Started with these arguments; `{}` in one is the `Flash settings` folder.
    Args(&'static [&'static str]),
    /// Started with this environment variable naming the `Flash settings` folder.
    Env(&'static str),
    /// Put in the laptop's own folder under this known folder before it starts, and taken back
    /// to the stick, the laptop's own put back, once it has closed.
    Swap(Known),
}

/// How Flash handles one program.
#[derive(Debug)]
pub struct Recipe {
    /// A short name for the stick's state file and the panel (`vara-hf`).
    pub id: &'static str,
    /// What the member reads.
    pub name: &'static str,
    /// The program file's name, the first that is there.
    pub exe: &'static [&'static str],
    /// How the uninstall list names it: a name that starts with one of these.
    pub listed: &'static [&'static str],
    /// Where its installer usually puts it.
    pub usual: &'static [(Known, &'static str)],
    /// Its portable mode, for RadioPost and Aether.
    pub portable: Option<Portable>,
    /// Its settings kept outside its folder.
    pub outside: Option<Outside>,
    /// What is not copied (the design's D6: mail and logs), as patterns over the path inside the
    /// program's folder: `*` is any one folder or file name, `**` any number of them.
    pub leave_out: &'static [&'static str],
    /// The settings files Flash rewrites at each Start (paths, the COM port, the sound card),
    /// as patterns inside the program's folder on the stick.
    pub settings: &'static [&'static str],
    /// A Visual Basic 6 program whose controls travel with it, with a registration-free manifest.
    pub vb6: bool,
    /// The recipes it needs on the stick as well.
    pub needs: &'static [&'static str],
    /// Said on its tile before it starts.
    pub note: Option<&'static str>,
}

/// The programs Flash copies, in the order the panel shows them.
pub const RECIPES: &[Recipe] = &[
    Recipe {
        id: "radiopost",
        name: "RadioPost",
        exe: &["radiopost-app.exe", "RadioPost.exe"],
        listed: &["RadioPost"],
        usual: &[(Known::LocalAppData, "RadioPost")],
        portable: Some(Portable {
            since: "0.1.0-beta.65",
            settings: None,
        }),
        outside: None,
        leave_out: &[],
        settings: &[],
        vb6: false,
        needs: &[],
        note: Some(
            "The stick is a device of your account of its own. The first time, enroll it: in \
             RadioPost, Setup, Add a device.",
        ),
    },
    Recipe {
        id: "aether",
        name: "Aether",
        exe: &["aether-hf.exe"],
        listed: &["Aether"],
        usual: &[
            (Known::LocalAppData, "Aether"),
            (Known::LocalAppData, "Aether HF"),
        ],
        portable: Some(Portable {
            since: "0.3.0-beta.9",
            settings: Some((
                Known::AppData,
                "aether-hf",
                &[
                    "station.toml",
                    "profiles.json",
                    "profiles",
                    "frequencies.json",
                ],
            )),
        }),
        outside: None,
        leave_out: &[],
        settings: &["data/station.toml", "data/profiles/*.aetherprofile"],
        vb6: false,
        needs: &[],
        note: None,
    },
    Recipe {
        id: "winlink-express",
        name: "Winlink Express",
        exe: &["RMS Express.exe"],
        listed: &["Winlink Express", "RMS Express"],
        usual: &[(Known::SystemRoot, "RMS Express")],
        portable: None,
        outside: None,
        leave_out: &["**/Messages", "**/Logs", "Logs", "**/*.log"],
        settings: &["*.ini", "*/*.ini"],
        vb6: false,
        needs: &[],
        note: None,
    },
    Recipe {
        id: "vara-hf",
        name: "VARA HF",
        exe: &["VARA.exe"],
        listed: &["VARA HF", "VARA "],
        usual: &[(Known::SystemRoot, "VARA")],
        portable: None,
        outside: None,
        leave_out: &["**/*.log"],
        settings: &["*.ini"],
        vb6: true,
        needs: &[],
        note: Some(
            "Windows may ask to let VARA on the network. Cancel is right: programs on this \
             laptop reach it at 127.0.0.1 all the same.",
        ),
    },
    Recipe {
        id: "vara-fm",
        name: "VARA FM",
        exe: &["VARAFM.exe"],
        listed: &["VARA FM"],
        usual: &[(Known::SystemRoot, "VARA FM")],
        portable: None,
        outside: None,
        leave_out: &["**/*.log"],
        settings: &["*.ini"],
        vb6: true,
        needs: &[],
        note: Some(
            "Windows may ask to let VARA FM on the network. Cancel is right: programs on this \
             laptop reach it at 127.0.0.1 all the same.",
        ),
    },
    Recipe {
        id: "varac",
        name: "VarAC",
        exe: &["VarAC.exe"],
        listed: &["VarAC"],
        usual: &[(Known::SystemRoot, "VarAC")],
        portable: None,
        outside: None,
        leave_out: &["**/*.log", "Logs", "**/Logs"],
        settings: &["*.ini"],
        vb6: false,
        needs: &["vara-hf"],
        note: None,
    },
    Recipe {
        id: "js8call",
        name: "JS8Call",
        exe: &["js8call.exe", "bin/js8call.exe"],
        listed: &["JS8Call"],
        usual: &[
            (Known::ProgramFiles, "js8call"),
            (Known::ProgramFilesX86, "js8call"),
            (Known::LocalAppData, "Programs/js8call"),
        ],
        portable: None,
        outside: Some(Outside {
            home: Known::LocalAppData,
            fl_apps: false,
            copy: &[(
                "JS8Call",
                &[
                    "ALL.TXT",
                    "DIRECTED.TXT",
                    "**/*.log",
                    "*.adi",
                    "save",
                    "inbox.db3",
                ],
            )],
            reach: Reach::Swap(Known::LocalAppData),
            variants: None,
        }),
        leave_out: &["**/*.log"],
        settings: &["Flash settings/JS8Call/JS8Call.ini"],
        vb6: false,
        needs: &[],
        note: Some(
            "JS8Call keeps its settings in the laptop's own folder, which no option moves: Flash \
             puts the stick's there while it runs and takes them back when it closes. Close it \
             before you pull the stick.",
        ),
    },
    Recipe {
        id: "fldigi",
        name: "fldigi",
        exe: &["fldigi.exe"],
        listed: &["Fldigi"],
        usual: &[
            (Known::ProgramFilesX86, "Fldigi*"),
            (Known::ProgramFiles, "Fldigi*"),
        ],
        portable: None,
        outside: Some(Outside {
            home: Known::Profile,
            fl_apps: true,
            copy: &[(
                "fldigi.files",
                &["logs", "temp", "kml", "debug*", "**/*.log"],
            )],
            reach: Reach::Args(&["--home-dir", "{}"]),
            variants: None,
        }),
        leave_out: &["**/*.log"],
        settings: &[
            "Flash settings/fldigi.files/*.xml",
            "Flash settings/fldigi.files/*.prefs",
        ],
        vb6: false,
        needs: &[],
        note: None,
    },
    Recipe {
        id: "flrig",
        name: "flrig",
        exe: &["flrig.exe"],
        listed: &["flrig"],
        usual: &[
            (Known::ProgramFilesX86, "flrig*"),
            (Known::ProgramFiles, "flrig*"),
        ],
        portable: None,
        outside: Some(Outside {
            home: Known::Profile,
            fl_apps: true,
            copy: &[("flrig.files", &["**/*.log", "debug*", "trace*"])],
            reach: Reach::Args(&["--config-dir", "{}\\flrig.files"]),
            variants: Some("--config-dir"),
        }),
        leave_out: &["**/*.log"],
        settings: &[
            "Flash settings/flrig.files/*.prfs",
            "Flash settings/flrig.files/*.prefs",
        ],
        vb6: false,
        needs: &[],
        note: Some("flrig waits at Initializing until its radio answers on the COM port it names."),
    },
    Recipe {
        id: "flmsg",
        name: "flmsg",
        exe: &["flmsg.exe"],
        listed: &["flmsg"],
        usual: &[
            (Known::ProgramFilesX86, "flmsg*"),
            (Known::ProgramFiles, "flmsg*"),
        ],
        portable: None,
        outside: Some(Outside {
            home: Known::Profile,
            fl_apps: true,
            copy: &[(
                "NBEMS.files",
                &[
                    "ARQ",
                    "ICS/messages",
                    "WRAP",
                    "TRANSFERS",
                    "temp_files",
                    "log_files",
                    "**/*.log",
                ],
            )],
            reach: Reach::Args(&["--flmsg-dir", "{}\\NBEMS.files"]),
            variants: None,
        }),
        leave_out: &["**/*.log"],
        settings: &[],
        vb6: false,
        needs: &[],
        note: None,
    },
    Recipe {
        id: "chirp",
        name: "CHIRP",
        exe: &["chirpwx.exe", "chirp.exe"],
        listed: &["CHIRP"],
        usual: &[
            (Known::ProgramFiles, "CHIRP"),
            (Known::ProgramFilesX86, "CHIRP"),
        ],
        portable: None,
        outside: Some(Outside {
            home: Known::AppData,
            fl_apps: false,
            copy: &[("CHIRP", &["**/*.log"])],
            reach: Reach::Env("APPDATA"),
            variants: None,
        }),
        leave_out: &["**/*.log"],
        settings: &["Flash settings/CHIRP/chirp.config"],
        vb6: false,
        needs: &[],
        note: None,
    },
    Recipe {
        id: "graywolf",
        name: "Graywolf",
        exe: &["graywolf.exe"],
        listed: &["Graywolf"],
        usual: &[
            (Known::ProgramFiles, "Graywolf"),
            (Known::ProgramFilesX86, "Graywolf"),
        ],
        portable: None,
        outside: Some(Outside {
            home: Known::ProgramData,
            fl_apps: false,
            copy: &[("graywolf.db", &[]), ("tiles", &[])],
            reach: Reach::Args(&[
                "-config",
                "{}\\graywolf.db",
                "-history-db",
                "{}\\graywolf-history.db",
            ]),
            variants: None,
        }),
        leave_out: &["**/*.log"],
        settings: &[],
        vb6: false,
        needs: &[],
        note: Some(
            "Set its sound card and GPS port in its page, http://127.0.0.1:8080, on each laptop: \
             Flash cannot write them into its database. Do not run it at home at the same time: \
             both would log in to APRS-IS as you.",
        ),
    },
];

/// Ham programs Flash recognises in the uninstall list but has no recipe for yet (D8).
pub const NOT_YET: &[&str] = &[
    "WSJT-X",
    "Dire Wolf",
    "YAAC",
    "RadioPost Gateway",
    "Winlink RMS",
    "RMS Trimode",
    "RMS Packet",
    "N1MM",
    "Log4OM",
    "Ham Radio Deluxe",
    "JTDX",
    "MSHV",
    "Pat",
    "ARDOP",
    "SoundModem",
];

/// The recipe named `id`.
#[must_use]
pub fn by_id(id: &str) -> Option<&'static Recipe> {
    RECIPES.iter().find(|r| r.id == id)
}

/// Whether `path` (inside a program's folder, `/` or `\` between names) matches `pattern`:
/// `*` stands for one name (and matches inside a name, as `*.ini`), `**` for any number of
/// names. Names compare without regard to case, as Windows does.
#[must_use]
pub fn matches(pattern: &str, path: &str) -> bool {
    let pattern: Vec<String> = parts(pattern);
    let path: Vec<String> = parts(path);
    matches_parts(&pattern, &path)
}

fn parts(text: &str) -> Vec<String> {
    text.split(['/', '\\'])
        .filter(|p| !p.is_empty())
        .map(str::to_ascii_lowercase)
        .collect()
}

fn matches_parts(pattern: &[String], path: &[String]) -> bool {
    match pattern.split_first() {
        None => path.is_empty(),
        Some((first, rest)) if first == "**" => {
            (0..=path.len()).any(|skip| matches_parts(rest, &path[skip..]))
        }
        Some((first, rest)) => path
            .split_first()
            .is_some_and(|(name, more)| name_matches(first, name) && matches_parts(rest, more)),
    }
}

/// `*` inside one name: any run of characters.
fn name_matches(pattern: &str, name: &str) -> bool {
    let Some((head, tail)) = pattern.split_once('*') else {
        return pattern == name;
    };
    if !name.starts_with(head) {
        return false;
    }
    let rest = &name[head.len()..];
    if tail.is_empty() {
        return true;
    }
    (0..=rest.len())
        .filter(|&i| rest.is_char_boundary(i))
        .any(|i| name_matches(tail, &rest[i..]))
}

/// Whether a path inside a program's folder is left out, or lies inside a folder that is.
#[must_use]
pub fn left_out(recipe: &Recipe, path: &str) -> bool {
    left_out_by(recipe.leave_out, path)
}

/// Whether a path is left out by these patterns, or lies inside a folder that is.
#[must_use]
pub fn left_out_by(patterns: &[&str], path: &str) -> bool {
    let names = parts(path);
    patterns
        .iter()
        .any(|p| (1..=names.len()).any(|n| matches_parts(&parts(p), &names[..n])))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_match_as_written() {
        assert!(matches("*.ini", "VARA.ini"));
        assert!(matches("*.INI", "vara.ini"));
        assert!(!matches("*.ini", "OCX/VARA.ini"));
        assert!(matches("*/*.ini", "KK4ODA/KK4ODA.ini"));
        assert!(matches("**/Messages", "KK4ODA/Messages"));
        assert!(matches("**/Messages", "Messages"));
        assert!(matches("**/*.log", "a/b/c.log"));
        assert!(!matches("**/*.log", "a/b/c.logs"));
        assert!(matches("data/station.toml", "data\\station.toml"));
        assert!(matches("a*b*c", "aXXbYYc"));
        assert!(!matches("a*b*c", "aXXbYY"));
    }

    #[test]
    fn mail_and_logs_stay_home() {
        let wle = by_id("winlink-express").expect("a recipe");
        assert!(left_out(wle, "KK4ODA/Messages/ABC123.mime"));
        assert!(left_out(wle, "Logs/RMS Express Program 20261217.log"));
        assert!(left_out(wle, "KK4ODA/Logs/x.txt"));
        assert!(!left_out(wle, "RMS Express.ini"));
        assert!(!left_out(wle, "KK4ODA/Contacts.dat"));
    }

    #[test]
    fn every_recipe_it_needs_is_a_recipe() {
        for r in RECIPES {
            for n in r.needs {
                assert!(by_id(n).is_some(), "{} needs {n}, which is no recipe", r.id);
            }
            assert!(!r.exe.is_empty(), "{} names no program file", r.id);
            if let Some(p) = &r.portable {
                assert!(semver::Version::parse(p.since).is_ok(), "{}", r.id);
            }
        }
    }
}
