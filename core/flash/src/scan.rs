// SPDX-License-Identifier: MIT OR Apache-2.0
//! Finding the programs on the home computer: in Windows' uninstall list and in the folders
//! their installers usually use. A folder counts only when the recipe's program file is in it,
//! so one entry in the uninstall list that names another program's folder finds nothing.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::recipe::{self, RECIPES, Recipe};
use crate::system::System;

/// A program found.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Found {
    /// Its recipe's id.
    pub recipe: &'static str,
    /// Its recipe's name, and the folder's when one computer has two copies
    /// (`Winlink Express, RMS Express_TS480`).
    pub name: String,
    /// The folder it runs from.
    pub folder: PathBuf,
    /// The program file.
    pub exe: PathBuf,
    /// Its version, as the uninstall list or the file says.
    pub version: Option<String>,
    /// What would be copied, in bytes (mail and logs left out).
    pub bytes: u64,
    /// Why it cannot go on the stick as it is, when it cannot (an install older than its
    /// portable mode).
    pub refused: Option<String>,
}

/// What a scan found.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Scan {
    /// The programs with recipes.
    pub found: Vec<Found>,
    /// Other ham programs, which Flash does not copy yet.
    pub not_yet: Vec<String>,
}

/// Scans the computer.
#[must_use]
pub fn scan(system: &dyn System) -> Scan {
    let installed = system.installed();
    let mut found = Vec::new();
    for r in RECIPES {
        let mut folders: Vec<PathBuf> = Vec::new();
        let mut versions: Vec<(PathBuf, String)> = Vec::new();
        for i in installed.iter().filter(|i| listed_as(r, &i.name)) {
            for folder in [i.location.clone(), i.icon.as_deref().and_then(icon_folder)]
                .into_iter()
                .flatten()
            {
                if let Some(v) = &i.version {
                    versions.push((folder.clone(), v.clone()));
                }
                folders.push(folder);
            }
        }
        for (known, rel) in r.usual {
            if let Some(base) = system.folder(*known) {
                folders.extend(expand(&base, rel));
            }
        }
        let mut seen = BTreeSet::new();
        let mut mine: Vec<Found> = Vec::new();
        for folder in folders {
            let Some(exe) = r.exe.iter().map(|e| folder.join(e)).find(|e| e.is_file()) else {
                continue;
            };
            if !seen.insert(folder.to_string_lossy().to_ascii_lowercase()) {
                continue;
            }
            let version = system.file_version(&exe).or_else(|| {
                versions
                    .iter()
                    .find(|(f, _)| same_folder(f, &folder))
                    .map(|(_, v)| v.clone())
            });
            let refused = r.portable.as_ref().and_then(|p| {
                let have = version.as_deref()?;
                older(have, p.since).then(|| {
                    format!(
                        "{} {have} cannot run from a stick: update it to {} or newer first",
                        r.name, p.since
                    )
                })
            });
            mine.push(Found {
                recipe: r.id,
                name: r.name.to_owned(),
                bytes: size(r, &folder),
                folder,
                exe,
                version,
                refused,
            });
        }
        if mine.len() > 1 {
            for f in &mut mine {
                let leaf = f
                    .folder
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned());
                if let Some(leaf) = leaf {
                    f.name = format!("{}, {leaf}", r.name);
                }
            }
        }
        found.extend(mine);
    }
    let mut not_yet = BTreeSet::new();
    for i in &installed {
        if let Some(n) = recipe::NOT_YET
            .iter()
            .find(|n| starts_with(&i.name, n) && !RECIPES.iter().any(|r| listed_as(r, &i.name)))
        {
            not_yet.insert((*n).to_owned());
        }
    }
    Scan {
        found,
        not_yet: not_yet.into_iter().collect(),
    }
}

fn starts_with(name: &str, start: &str) -> bool {
    // by bytes, but only where a character ends: "Intel® …" cut inside its ® had panicked
    name.get(..start.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(start))
}

fn listed_as(r: &Recipe, name: &str) -> bool {
    r.listed.iter().any(|l| starts_with(name, l))
        && !(r.id == "radiopost" && starts_with(name, "RadioPost Gateway"))
}

/// The folder a `DisplayIcon` names (`"C:\VARA\VARA.exe",0`).
fn icon_folder(icon: &Path) -> Option<PathBuf> {
    let text = icon.to_string_lossy();
    let text = text.trim().trim_matches('"');
    let text = match text.rsplit_once(',') {
        Some((path, index)) if index.trim().parse::<i32>().is_ok() => path.trim_matches('"'),
        _ => text,
    };
    Path::new(text).parent().map(Path::to_path_buf)
}

/// `RMS Express*` under a folder: every folder there whose name matches.
fn expand(base: &Path, rel: &str) -> Vec<PathBuf> {
    if !rel.contains('*') {
        return vec![base.join(rel)];
    }
    let Ok(entries) = std::fs::read_dir(base) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = entries
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter(|e| recipe::matches(rel, &e.file_name().to_string_lossy()))
        .map(|e| e.path())
        .collect();
    out.sort();
    out
}

fn same_folder(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        p.to_string_lossy()
            .trim_end_matches(['\\', '/'])
            .to_ascii_lowercase()
    };
    norm(a) == norm(b)
}

/// Whether version `have` is older than `since` (both as semver; one that is not reads as new
/// enough, since Flash cannot tell).
#[must_use]
pub fn older(have: &str, since: &str) -> bool {
    match (
        semver::Version::parse(have.trim().trim_start_matches('v')),
        semver::Version::parse(since),
    ) {
        (Ok(h), Ok(s)) => h < s,
        _ => false,
    }
}

/// The bytes a recipe copies from a folder.
#[must_use]
pub fn size(r: &Recipe, folder: &Path) -> u64 {
    let mut total = 0;
    walk(folder, Path::new(""), &mut |rel, len| {
        if !recipe::left_out(r, &rel.to_string_lossy()) {
            total += len;
        }
    });
    total
}

/// Every file under `root`, with its path inside it and its length; a folder left unreadable is
/// skipped.
pub(crate) fn walk(root: &Path, rel: &Path, each: &mut dyn FnMut(&Path, u64)) {
    let Ok(entries) = std::fs::read_dir(root.join(rel)) else {
        return;
    };
    for e in entries.flatten() {
        let inner = rel.join(e.file_name());
        match e.file_type() {
            Ok(t) if t.is_dir() => walk(root, &inner, each),
            Ok(t) if t.is_file() => each(&inner, e.metadata().map_or(0, |m| m.len())),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::{Fake, Installed};
    use crate::testing::{tempdir, touch};

    #[test]
    fn programs_are_found_where_their_files_are() {
        let home = tempdir("scan");
        let c = home.join("C");
        let local = home.join("Local");
        touch(&c.join("VARA/VARA.exe"), 100);
        touch(&c.join("VARA/VARA.ini"), 10);
        touch(&c.join("VARA FM/VARAFM.exe"), 100);
        touch(&c.join("RMS Express/RMS Express.exe"), 200);
        touch(&c.join("RMS Express/KK4ODA/Messages/a.mime"), 5000);
        touch(&c.join("RMS Express/RMS Express.ini"), 20);
        touch(&local.join("Aether HF/aether-hf.exe"), 300);
        touch(&local.join("RadioPost/radiopost-app.exe"), 400);
        let mut fake = Fake::default();
        fake.folders.insert("SystemDrive".into(), c.clone());
        fake.folders.insert("LOCALAPPDATA".into(), local.clone());
        fake.installed = vec![
            Installed {
                name: "VARA FM v4.3.9".into(),
                version: Some("4.3.9".into()),
                icon: Some(c.join("VARA FM/VARAFM.exe,0")),
                ..Installed::default()
            },
            Installed {
                name: "JS8Call version 2.2.0".into(),
                ..Installed::default()
            },
            Installed {
                name: "RadioPost Gateway".into(),
                ..Installed::default()
            },
            // ® takes bytes 5 and 6: cut at "fldigi"'s six, a byte slice panicked
            Installed {
                name: "Intel® Graphics Command Center".into(),
                ..Installed::default()
            },
        ];
        fake.versions
            .insert(local.join("Aether HF/aether-hf.exe"), "0.3.0-beta.8".into());
        fake.versions.insert(
            local.join("RadioPost/radiopost-app.exe"),
            "0.1.0-beta.65".into(),
        );
        let s = scan(&fake);
        let ids: Vec<&str> = s.found.iter().map(|f| f.recipe).collect();
        assert_eq!(
            ids,
            [
                "radiopost",
                "aether",
                "winlink-express",
                "vara-hf",
                "vara-fm"
            ]
        );
        let wle = &s.found[2];
        assert_eq!(wle.bytes, 220, "the message is left out");
        let fm = &s.found[4];
        assert_eq!(fm.version.as_deref(), Some("4.3.9"));
        let aether = &s.found[1];
        assert!(
            aether
                .refused
                .as_deref()
                .is_some_and(|r| r.contains("0.3.0-beta.9")),
            "{aether:?}"
        );
        assert!(s.found[0].refused.is_none());
        assert_eq!(s.not_yet, ["JS8Call", "RadioPost Gateway"]);
    }

    #[test]
    fn two_copies_are_named_by_their_folders() {
        let home = tempdir("two");
        let c = home.join("C");
        touch(&c.join("RMS Express/RMS Express.exe"), 1);
        touch(&c.join("RMS Express_TS480/RMS Express.exe"), 1);
        let mut fake = Fake::default();
        fake.folders.insert("SystemDrive".into(), c.clone());
        fake.installed = vec![Installed {
            name: "Winlink Express".into(),
            location: Some(c.join("RMS Express_TS480")),
            ..Installed::default()
        }];
        let s = scan(&fake);
        let names: Vec<&str> = s.found.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Winlink Express, RMS Express_TS480",
                "Winlink Express, RMS Express"
            ]
        );
    }

    #[test]
    fn an_icon_names_its_folder() {
        assert_eq!(
            icon_folder(Path::new("\"C:/VARA/VARA.exe\",0")),
            Some(PathBuf::from("C:/VARA"))
        );
        assert_eq!(
            icon_folder(Path::new("C:/VARA/VARA.exe")),
            Some(PathBuf::from("C:/VARA"))
        );
    }

    #[test]
    fn versions_compare_as_semver() {
        assert!(older("0.3.0-beta.8", "0.3.0-beta.9"));
        assert!(!older("0.3.0-beta.10", "0.3.0-beta.9"));
        assert!(!older("0.3.0", "0.3.0-beta.9"));
        assert!(!older("1.8.6.0", "0.3.0-beta.9"), "not semver: new enough");
    }
}
