// SPDX-License-Identifier: MIT OR Apache-2.0
//! Finding the programs on the home computer: in Windows' uninstall list and in the folders
//! their installers usually use. A folder counts only when the recipe's program file is in it,
//! so one entry in the uninstall list that names another program's folder finds nothing.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::recipe::{self, RECIPES, Recipe};
use crate::system::{Installed, Shortcut, System};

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
    /// The settings it keeps outside its folder, as they are copied: where each is at home and
    /// its name in the stick's `Flash settings`.
    pub outside: Vec<(PathBuf, String)>,
    /// For a copy made for one settings folder of several (flrig's radios), what tells it apart.
    pub variant: Option<String>,
}

/// What a scan found.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Scan {
    /// The programs with recipes.
    pub found: Vec<Found>,
    /// Other ham programs, which Flash does not copy yet.
    pub not_yet: Vec<String>,
}

/// How far a scan has got, for the page to show while it looks.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Looking {
    /// What it is doing now (`Looking for VARA HF`).
    pub step: String,
    /// Steps done, of `of`.
    pub done: usize,
    /// All the steps: reading the uninstall list, reading the shortcuts, one per recipe.
    pub of: usize,
    /// The programs found so far, by name, each once.
    pub found: Vec<String>,
}

/// Scans the computer.
#[must_use]
pub fn scan(system: &dyn System) -> Scan {
    scan_with(system, &mut |_| {})
}

/// Scans the computer, saying how far it has got before each step.
#[must_use]
pub fn scan_with(system: &dyn System, said: &mut dyn FnMut(&Looking)) -> Scan {
    let mut looking = Looking {
        step: "Reading Windows' list of installed programs".into(),
        done: 0,
        of: RECIPES.len() + 2,
        found: Vec::new(),
    };
    said(&looking);
    let installed = system.installed();
    looking.done += 1;
    looking.step = "Reading the shortcuts on the desktop and in the Start menu".into();
    said(&looking);
    let shortcuts = if RECIPES
        .iter()
        .any(|r| r.outside.as_ref().is_some_and(|o| o.variants.is_some()))
    {
        system.shortcuts()
    } else {
        Vec::new()
    };
    looking.done += 1;
    let mut found = Vec::new();
    for r in RECIPES {
        looking.step = format!("Looking for {}", r.name);
        said(&looking);
        let mine = copies_of(system, r, &installed);
        if !mine.is_empty() && !looking.found.iter().any(|n| n == r.name) {
            looking.found.push(r.name.to_owned());
        }
        for f in mine {
            found.extend(variants(r, f, &shortcuts));
        }
        looking.done += 1;
    }
    looking.step = "Done".into();
    said(&looking);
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

/// The copies of one recipe's program on this computer, named apart when there are several.
fn copies_of(system: &dyn System, r: &Recipe, installed: &[Installed]) -> Vec<Found> {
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
        // one program file is one copy, whether the uninstall list names its folder or the
        // folder under it (a `bin` under it)
        if !seen.insert(
            exe.to_string_lossy()
                .replace('/', "\\")
                .to_ascii_lowercase(),
        ) {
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
        let outside = outside_of(system, r, &exe);
        mine.push(Found {
            recipe: r.id,
            name: r.name.to_owned(),
            bytes: size(r, &folder) + outside_size(r, &outside),
            folder,
            exe,
            version,
            refused,
            outside,
            variant: None,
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
    mine
}

/// Where a program keeps the settings its recipe names outside its folder.
fn outside_of(system: &dyn System, r: &Recipe, exe: &Path) -> Vec<(PathBuf, String)> {
    let Some(o) = &r.outside else {
        return Vec::new();
    };
    let base = o
        .fl_apps
        .then(|| fl_apps_of(exe))
        .flatten()
        .or_else(|| system.folder(o.home));
    let Some(base) = base else {
        return Vec::new();
    };
    o.copy
        .iter()
        .map(|(name, _)| (base.join(name), (*name).to_owned()))
        .collect()
}

/// The folder named `FL_APPS` a program file is under, where the fl programs keep their files.
fn fl_apps_of(exe: &Path) -> Option<PathBuf> {
    exe.ancestors()
        .skip(1)
        .find(|a| a.file_name().is_some_and(|n| n == "FL_APPS"))
        .map(Path::to_path_buf)
}

/// What of the settings outside is copied, in bytes.
fn outside_size(r: &Recipe, outside: &[(PathBuf, String)]) -> u64 {
    outside
        .iter()
        .map(|(src, name)| {
            if src.is_file() {
                return std::fs::metadata(src).map_or(0, |m| m.len());
            }
            let leave = leave_of(r, name);
            let mut total = 0;
            walk(src, Path::new(""), &mut |rel, len| {
                if !recipe::left_out_by(leave, &rel.to_string_lossy()) {
                    total += len;
                }
            });
            total
        })
        .sum()
}

/// What of one settings folder outside stays home.
#[must_use]
pub fn leave_of(r: &Recipe, name: &str) -> &'static [&'static str] {
    r.outside
        .as_ref()
        .and_then(|o| o.copy.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)))
        .map_or(&[], |(_, l)| l)
}

/// The copies of one program the home computer's shortcuts ask for: one for each settings
/// folder an option of the recipe's names (`flrig.exe --config-dir "…\flrig.files-9700"`), and
/// the program as found when a shortcut starts it without one, or none names one.
fn variants(r: &Recipe, f: Found, shortcuts: &[Shortcut]) -> Vec<Found> {
    let Some(option) = r.outside.as_ref().and_then(|o| o.variants) else {
        return vec![f];
    };
    let mine: Vec<&Shortcut> = shortcuts
        .iter()
        .filter(|s| same_folder(&s.target, &f.exe))
        .collect();
    let mut dirs: Vec<PathBuf> = Vec::new();
    let mut plain = mine.is_empty();
    for s in mine {
        match option_value(&s.args, option) {
            Some(dir) => {
                let dir = PathBuf::from(dir);
                if !dirs.iter().any(|d| same_folder(d, &dir)) {
                    dirs.push(dir);
                }
            }
            None => plain = true,
        }
    }
    let mut out = Vec::new();
    if plain || dirs.is_empty() {
        out.push(f.clone());
    }
    let name = f
        .outside
        .first()
        .map(|(_, n)| n.clone())
        .unwrap_or_default();
    for dir in dirs {
        let leaf = dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let told = leaf
            .strip_prefix(&name)
            .unwrap_or(&leaf)
            .trim_matches(['-', '_', '.', ' '])
            .to_owned();
        let told = if told.is_empty() { leaf } else { told };
        let outside = vec![(dir, name.clone())];
        let mut v = f.clone();
        v.bytes = size(r, &f.folder) + outside_size(r, &outside);
        v.name = format!("{}, {told}", f.name);
        v.variant = Some(told);
        v.outside = outside;
        out.push(v);
    }
    out
}

/// The value an option has in a command line: `--config-dir "C:\x y"` or `--config-dir=C:\x`.
#[must_use]
pub fn option_value(args: &str, option: &str) -> Option<String> {
    let words = command_words(args);
    let mut it = words.iter();
    while let Some(w) = it.next() {
        if w.eq_ignore_ascii_case(option) {
            return it.next().cloned().filter(|v| !v.is_empty());
        }
        if let Some(v) = w
            .get(..option.len())
            .filter(|h| h.eq_ignore_ascii_case(option))
            .and_then(|_| w[option.len()..].strip_prefix('='))
        {
            return Some(v.to_owned());
        }
    }
    None
}

/// A command line in words, double quotes holding spaces.
fn command_words(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut word = String::new();
    let (mut quoted, mut any) = (false, false);
    for c in text.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                any = true;
            }
            c if c.is_whitespace() && !quoted => {
                if any {
                    out.push(std::mem::take(&mut word));
                    any = false;
                }
            }
            c => {
                word.push(c);
                any = true;
            }
        }
    }
    if any {
        out.push(word);
    }
    out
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
    use crate::system::Fake;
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
                name: "WSJT-X v2.7.0".into(),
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
        let mut said: Vec<Looking> = Vec::new();
        let s = scan_with(&fake, &mut |l| said.push(l.clone()));
        // the page is told each step as it starts, and what was found so far
        assert_eq!(said[0].step, "Reading Windows' list of installed programs");
        assert!(said.iter().any(|l| l.step == "Looking for VARA FM"));
        assert!(said.windows(2).all(|w| w[0].done <= w[1].done));
        let last = said.last().expect("a last step");
        assert_eq!((last.step.as_str(), last.done), ("Done", last.of));
        assert_eq!(
            last.found,
            [
                "RadioPost",
                "Aether",
                "Winlink Express",
                "VARA HF",
                "VARA FM"
            ]
        );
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
        assert_eq!(s.not_yet, ["RadioPost Gateway", "WSJT-X"]);
    }

    #[test]
    fn js8call_stays_at_home_and_is_said_so() {
        let home = tempdir("js8");
        let pf = home.join("PF");
        touch(&pf.join("js8call/bin/js8call.exe"), 100);
        let mut fake = Fake::default();
        fake.folders.insert("ProgramFiles".into(), pf.clone());
        fake.installed = vec![Installed {
            name: "JS8Call version 2.2.0".into(),
            location: Some(pf.join("js8call")),
            ..Installed::default()
        }];
        let s = scan(&fake);
        assert_eq!(s.found, Vec::new());
        assert_eq!(s.not_yet, ["JS8Call"]);
    }

    #[test]
    fn an_fl_program_in_fl_apps_keeps_its_files_there() {
        let home = tempdir("flapps");
        let c = home.join("C");
        let profile = home.join("Profile");
        touch(&c.join("FL_APPS/fldigi-4.2.06/fldigi.exe"), 100);
        touch(&c.join("FL_APPS/fldigi.files/fldigi_def.xml"), 20);
        touch(&c.join("FL_APPS/fldigi.files/logs/x.txt"), 9000);
        touch(&profile.join("fldigi.files/fldigi_def.xml"), 7000);
        let mut fake = Fake::default();
        fake.folders.insert("USERPROFILE".into(), profile);
        fake.installed = vec![Installed {
            name: "Fldigi 4.2.06".into(),
            location: Some(c.join("FL_APPS/fldigi-4.2.06")),
            ..Installed::default()
        }];
        let s = scan(&fake);
        assert_eq!(s.found.len(), 1);
        assert_eq!(
            s.found[0].outside,
            [(c.join("FL_APPS/fldigi.files"), "fldigi.files".to_owned())]
        );
        assert_eq!(s.found[0].bytes, 120);
    }

    #[test]
    fn flrig_is_one_copy_for_each_radio_its_shortcuts_name() {
        let home = tempdir("flrig");
        let pf = home.join("PF86");
        let profile = home.join("Profile");
        let exe = pf.join("flrig-2.0.05/flrig.exe");
        touch(&exe, 100);
        touch(&profile.join("flrig.files/FTDX10.prfs"), 10);
        touch(&profile.join("flrig.files-9700/IC-9700.prfs"), 20);
        let mut fake = Fake::default();
        fake.folders.insert("ProgramFiles(x86)".into(), pf);
        fake.folders.insert("USERPROFILE".into(), profile.clone());
        let dir9700 = profile.join("flrig.files-9700");
        fake.shortcuts = vec![
            Shortcut {
                name: "flrig".into(),
                target: exe.clone(),
                args: String::new(),
            },
            Shortcut {
                name: "flrig 9700".into(),
                target: exe.clone(),
                args: format!("--config-dir \"{}\"", dir9700.display()),
            },
            Shortcut {
                name: "flrig 9700 (desktop)".into(),
                target: exe,
                args: format!("--config-dir={}", dir9700.display()),
            },
        ];
        let s = scan(&fake);
        let names: Vec<&str> = s.found.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["flrig", "flrig, 9700"]);
        assert_eq!(s.found[0].bytes, 110);
        assert_eq!(s.found[1].bytes, 120);
        assert_eq!(s.found[1].variant.as_deref(), Some("9700"));
        assert_eq!(s.found[1].outside, [(dir9700, "flrig.files".to_owned())]);
    }

    #[test]
    fn an_option_is_read_quoted_or_joined() {
        let v = |a: &str| option_value(a, "--config-dir");
        assert_eq!(
            v(r#"--config-dir "C:\a b\x""#).as_deref(),
            Some(r"C:\a b\x")
        );
        assert_eq!(v(r"--CONFIG-DIR=C:\x --debug").as_deref(), Some(r"C:\x"));
        assert_eq!(v("--debug --config-dir").as_deref(), None);
        assert_eq!(v("--config-directory C:\\x").as_deref(), None);
        assert_eq!(v("").as_deref(), None);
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
