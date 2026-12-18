// SPDX-License-Identifier: MIT OR Apache-2.0
//! The recipes: how each program Flash knows is found, copied and started. A recipe ships only
//! after its program ran from a stick on a laptop without admin rights (the design's D8); the
//! bench of 2026-12-17 is the evidence for these.
//!
//! This step has the programs that keep their settings beside themselves or in a portable
//! mode: RadioPost, Aether, Winlink Express, VARA HF, VARA FM and VarAC. JS8Call, CHIRP, the fl
//! programs and Graywolf ran too, but need their settings swapped in or pointed at, which the
//! next step builds; until then they are listed as not supported yet.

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
        leave_out: &["**/*.log", "Logs", "**/Logs"],
        settings: &["*.ini"],
        vb6: false,
        needs: &["vara-hf"],
        note: None,
    },
];

/// Ham programs Flash recognises in the uninstall list but has no recipe for yet (D8).
pub const NOT_YET: &[&str] = &[
    "JS8Call",
    "WSJT-X",
    "fldigi",
    "flrig",
    "flmsg",
    "CHIRP",
    "Dire Wolf",
    "YAAC",
    "Graywolf",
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
    let names = parts(path);
    recipe
        .leave_out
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
