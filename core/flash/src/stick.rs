// SPDX-License-Identifier: MIT OR Apache-2.0
//! The stick: its layout, its state file, the checks before anything is written to it, and the
//! copy itself.
//!
//! ```text
//! E:\RadioPost Flash.exe
//! E:\Programs\<program's folder>\…
//! E:\Settings\flash.json
//! ```
//!
//! A copy is a mirror of each program's folder less what its recipe leaves out (mail and logs).
//! What the recipe leaves out belongs to the stick from then on, so refreshing never deletes
//! the mail a program kept on it; nor does it touch a portable program's `data` folder but for
//! the settings it copies there from home.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::interface::{self, Interface};
use crate::recipe::{self, Recipe};
use crate::rewrite::{self, Text};
use crate::scan::{self, Found};
use crate::system::{Drive, Protection, System};
use crate::vb6;

/// Where the state file is, inside the stick.
pub const STATE: &str = "Settings/flash.json";
/// Where the programs are, inside the stick.
pub const PROGRAMS: &str = "Programs";
/// Flash's own file on the stick.
pub const SELF: &str = "RadioPost Flash.exe";
/// After this many days without a refresh, the window says the stick may be out of date (D7).
pub const STALE_DAYS: u64 = 90;

/// A program on the stick.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnStick {
    /// Its recipe's id.
    pub recipe: String,
    /// What the member reads.
    pub name: String,
    /// Its folder inside the stick, `Programs/VARA`.
    pub folder: String,
    /// Its program file's name.
    pub exe: String,
    /// Its version when copied.
    pub version: Option<String>,
    /// Where it came from on the home computer.
    pub home_folder: PathBuf,
}

/// What the stick keeps about itself.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    /// The file's format.
    pub format: u32,
    /// The computer that built it.
    pub built_by: String,
    /// When it was built, in seconds since 1970.
    pub built_at: u64,
    /// When it was last refreshed.
    pub refreshed_at: u64,
    /// The drive letter the programs' settings name now (`E:`).
    pub letter: String,
    /// The member ticked that it may stay unencrypted (a Home edition, D5).
    pub unencrypted_ok: bool,
    /// The programs.
    pub programs: Vec<OnStick>,
    /// The interfaces the home computer had when the stick was built.
    pub home: Vec<Interface>,
    /// The interfaces whose COM ports and sound devices the settings name now: the home
    /// computer's, then the last laptop's.
    pub written: Vec<Interface>,
    /// The interface picked on each computer that had several, by computer name.
    pub choices: BTreeMap<String, String>,
}

/// The state file's format.
pub const FORMAT: u32 = 1;

impl State {
    /// Reads the stick's state; none when it is no Flash stick.
    #[must_use]
    pub fn read(root: &Path) -> Option<State> {
        let text = std::fs::read_to_string(root.join(STATE)).ok()?;
        serde_json::from_str(&text).ok()
    }

    /// Writes it.
    ///
    /// # Errors
    ///
    /// It could not be written.
    pub fn write(&self, root: &Path) -> std::io::Result<()> {
        let path = root.join(STATE);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        rewrite::write_whole(&path, text.as_bytes())
    }

    /// Whether it went unrefreshed for [`STALE_DAYS`].
    #[must_use]
    pub fn stale(&self, now: u64) -> bool {
        now.saturating_sub(self.refreshed_at) > STALE_DAYS * 86_400
    }

    /// A program's folder on the stick.
    #[must_use]
    pub fn folder(&self, root: &Path, p: &OnStick) -> PathBuf {
        root.join(p.folder.replace('/', std::path::MAIN_SEPARATOR_STR))
    }
}

/// The stick a program file runs from: its folder, when that folder holds a stick's state.
#[must_use]
pub fn of(exe: &Path) -> Option<PathBuf> {
    let dir = exe.parent()?;
    dir.join(STATE).is_file().then(|| dir.to_owned())
}

/// Seconds since 1970.
#[must_use]
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Why a drive cannot take the stick yet.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum Refusal {
    /// It is locked: unlock it in Explorer first.
    Locked,
    /// BitLocker is off and this edition can turn it on.
    NotEncrypted,
    /// BitLocker is off and this edition cannot turn it on: the member may tick to go on.
    CannotEncrypt,
    /// Too small.
    TooSmall {
        /// Bytes needed.
        need: u64,
        /// Bytes free.
        free: u64,
    },
}

/// Whether Windows' edition can turn BitLocker on (Home cannot, D5).
#[must_use]
pub fn can_encrypt(edition: &str) -> bool {
    !edition.to_ascii_lowercase().contains("home")
}

/// Checks a drive before the copy: encrypted, or the member's tick on an edition that cannot
/// encrypt, and room for `need` bytes more than it holds of the stick now.
///
/// # Errors
///
/// Why it cannot take the stick yet.
pub fn check(drive: &Drive, edition: &str, unencrypted_ok: bool, need: u64) -> Result<(), Refusal> {
    match drive.protection {
        Protection::Locked => return Err(Refusal::Locked),
        Protection::Off | Protection::Unknown if can_encrypt(edition) => {
            return Err(Refusal::NotEncrypted);
        }
        Protection::Off | Protection::Unknown if !unencrypted_ok => {
            return Err(Refusal::CannotEncrypt);
        }
        Protection::On | Protection::Off | Protection::Unknown => {}
    }
    let held = held_bytes(&drive.root);
    let free = drive.free.unwrap_or(0).saturating_add(held);
    if need > free {
        return Err(Refusal::TooSmall { need, free });
    }
    Ok(())
}

/// What the stick's programs take now (a refresh writes over them).
fn held_bytes(root: &Path) -> u64 {
    let mut total = 0;
    scan::walk(&root.join(PROGRAMS), Path::new(""), &mut |_, len| {
        total += len;
    });
    total
}

/// Adds the programs the chosen ones need (VarAC needs VARA HF): the indexes into `found`, in
/// its order.
#[must_use]
pub fn with_needs(found: &[Found], chosen: &[usize]) -> Vec<usize> {
    let mut out: BTreeSet<usize> = chosen
        .iter()
        .copied()
        .filter(|&i| i < found.len())
        .collect();
    let mut more = true;
    while more {
        more = false;
        let needs: Vec<&str> = out
            .iter()
            .filter_map(|&i| recipe::by_id(found[i].recipe))
            .flat_map(|r| r.needs.iter().copied())
            .collect();
        for need in needs {
            if !out.iter().any(|&i| found[i].recipe == need)
                && let Some(i) = found.iter().position(|f| f.recipe == need)
            {
                out.insert(i);
                more = true;
            }
        }
    }
    out.into_iter().collect()
}

/// How far a copy has come.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Progress {
    /// The program being copied.
    pub program: String,
    /// Bytes copied so far, over all programs.
    pub done: u64,
    /// Bytes to copy in all.
    pub total: u64,
    /// The file being copied.
    pub file: String,
}

/// Copies the programs found to the stick at `root` and writes its state. With a state already
/// on the stick this is a refresh: what the member picked on each computer is kept.
///
/// # Errors
///
/// A file could not be read or written, or `cancel` was set.
pub fn build(
    system: &dyn System,
    root: &Path,
    found: &[Found],
    unencrypted_ok: bool,
    progress: &mut dyn FnMut(&Progress),
    cancel: &AtomicBool,
) -> Result<State, String> {
    let letter = rewrite::letter_of(root).unwrap_or_default();
    let old = State::read(root);
    let mut now_on: Vec<OnStick> = Vec::new();
    let mut taken: BTreeSet<String> = BTreeSet::new();
    for f in found {
        let leaf = f
            .folder
            .file_name()
            .map_or_else(|| f.recipe.to_owned(), |n| n.to_string_lossy().into_owned());
        // the folder it had on this stick, or its own name, or its name with a number
        let kept = old.as_ref().and_then(|s| {
            s.programs
                .iter()
                .find(|p| p.recipe == f.recipe && same_path(&p.home_folder, &f.folder))
                .map(|p| p.folder.clone())
        });
        let folder = kept.unwrap_or_else(|| {
            (1..=1000)
                .map(|n| {
                    if n == 1 {
                        format!("{PROGRAMS}/{leaf}")
                    } else {
                        format!("{PROGRAMS}/{leaf} {n}")
                    }
                })
                .find(|c| !taken.contains(&c.to_ascii_lowercase()))
                .unwrap_or_default()
        });
        taken.insert(folder.to_ascii_lowercase());
        now_on.push(OnStick {
            recipe: f.recipe.to_owned(),
            name: f.name.clone(),
            folder,
            exe: f
                .exe
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            version: f.version.clone(),
            home_folder: f.folder.clone(),
        });
    }
    let mut state = State {
        format: FORMAT,
        built_by: system.computer(),
        built_at: old.as_ref().map_or_else(now, |s| s.built_at),
        refreshed_at: now(),
        letter: letter.clone(),
        unencrypted_ok,
        programs: now_on,
        home: interface::find(&system.devices()),
        written: Vec::new(),
        choices: old.as_ref().map(|s| s.choices.clone()).unwrap_or_default(),
    };
    state.written.clone_from(&state.home);
    let total: u64 = found.iter().map(|f| f.bytes).sum();
    let mut at = Progress {
        total,
        ..Progress::default()
    };
    for (f, p) in found.iter().zip(&state.programs) {
        let r = recipe::by_id(f.recipe).ok_or_else(|| format!("no recipe {}", f.recipe))?;
        at.program.clone_from(&p.name);
        let dest = state.folder(root, p);
        mirror(r, &f.folder, &dest, &mut at, progress, cancel)?;
        if let Some(portable) = &r.portable {
            portable_setup(system, portable, &dest)?;
        }
        if r.vb6 {
            vb6::travel(system, &dest.join(&p.exe)).map_err(|e| format!("{}: {e}", p.name))?;
        }
    }
    // the programs' settings name their folders on the stick, as the letter is now
    let moves: Vec<(String, String)> = state
        .programs
        .iter()
        .map(|p| {
            (
                p.home_folder.to_string_lossy().into_owned(),
                format!("{letter}\\{}", p.folder.replace('/', "\\")),
            )
        })
        .collect();
    for path in settings_files(root, &state) {
        rewrite_file(&path, |t| rewrite::replace_paths(t, &moves))?;
    }
    copy_self(root)?;
    state
        .write(root)
        .map_err(|e| format!("the stick's state: {e}"))?;
    Ok(state)
}

/// Rewrites one file, writing it only when something changed.
///
/// # Errors
///
/// It could not be read or written.
pub fn rewrite_file(
    path: &Path,
    change: impl FnOnce(&mut String) -> usize,
) -> Result<usize, String> {
    let mut text = Text::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let n = change(&mut text.text);
    if n > 0 {
        text.write(path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(n)
}

/// Every settings file of every program on the stick, as its recipe names them.
#[must_use]
pub fn settings_files(root: &Path, state: &State) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for p in &state.programs {
        let Some(r) = recipe::by_id(&p.recipe) else {
            continue;
        };
        let folder = state.folder(root, p);
        scan::walk(&folder, Path::new(""), &mut |rel, _| {
            let rel_text = rel.to_string_lossy();
            if r.settings.iter().any(|s| recipe::matches(s, &rel_text)) {
                out.push(folder.join(rel));
            }
        });
    }
    out.sort();
    out
}

fn same_path(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        p.to_string_lossy()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_ascii_lowercase()
    };
    norm(a) == norm(b)
}

/// Whether a path inside a program's folder on the stick belongs to the stick: what its recipe
/// leaves out, and a portable program's own `data` and `portable`.
fn the_sticks(r: &Recipe, rel: &str) -> bool {
    if recipe::left_out(r, rel) {
        return true;
    }
    let first = rel.split(['/', '\\']).next().unwrap_or_default();
    r.portable.is_some()
        && (first.eq_ignore_ascii_case("data") || first.eq_ignore_ascii_case("portable"))
}

/// Mirrors a program's folder: copies what is new or changed, deletes what home no longer has
/// (never what belongs to the stick).
fn mirror(
    r: &Recipe,
    from: &Path,
    to: &Path,
    at: &mut Progress,
    progress: &mut dyn FnMut(&Progress),
    cancel: &AtomicBool,
) -> Result<(), String> {
    let mut wanted: BTreeSet<String> = BTreeSet::new();
    let mut files: Vec<(PathBuf, u64)> = Vec::new();
    scan::walk(from, Path::new(""), &mut |rel, len| {
        if !the_sticks(r, &rel.to_string_lossy()) {
            wanted.insert(rel.to_string_lossy().to_ascii_lowercase());
            files.push((rel.to_path_buf(), len));
        }
    });
    let mut stale: Vec<PathBuf> = Vec::new();
    scan::walk(to, Path::new(""), &mut |rel, _| {
        let text = rel.to_string_lossy();
        if !the_sticks(r, &text) && !wanted.contains(&text.to_ascii_lowercase()) {
            stale.push(rel.to_path_buf());
        }
    });
    for rel in stale {
        std::fs::remove_file(to.join(&rel))
            .map_err(|e| format!("{}: {e}", to.join(&rel).display()))?;
    }
    for (rel, len) in files {
        if cancel.load(Ordering::Relaxed) {
            return Err("stopped".into());
        }
        let (src, dst) = (from.join(&rel), to.join(&rel));
        at.file = rel.to_string_lossy().into_owned();
        progress(at);
        if !unchanged(&src, &dst, len) {
            if let Some(dir) = dst.parent() {
                std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            }
            std::fs::copy(&src, &dst).map_err(|e| format!("{}: {e}", src.display()))?;
        }
        at.done += len;
    }
    progress(at);
    Ok(())
}

/// Whether the stick's copy is the home file still: the same length, written no earlier.
fn unchanged(src: &Path, dst: &Path, len: u64) -> bool {
    let (Ok(s), Ok(d)) = (std::fs::metadata(src), std::fs::metadata(dst)) else {
        return false;
    };
    d.len() == len && matches!((s.modified(), d.modified()), (Ok(sm), Ok(dm)) if dm >= sm)
}

/// The `portable` file, and the settings home keeps elsewhere copied into `data`.
fn portable_setup(system: &dyn System, p: &recipe::Portable, dest: &Path) -> Result<(), String> {
    let marker = dest.join("portable");
    if !marker.exists() {
        std::fs::write(&marker, b"").map_err(|e| format!("{}: {e}", marker.display()))?;
    }
    let data = dest.join("data");
    std::fs::create_dir_all(&data).map_err(|e| format!("{}: {e}", data.display()))?;
    let Some((known, folder, names)) = p.settings else {
        return Ok(());
    };
    let Some(base) = system.folder(known) else {
        return Ok(());
    };
    let home = base.join(folder);
    for name in names {
        let src = home.join(name);
        if src.is_file() {
            std::fs::copy(&src, data.join(name)).map_err(|e| format!("{}: {e}", src.display()))?;
        } else if src.is_dir() {
            let mut err = None;
            scan::walk(&src, Path::new(""), &mut |rel, _| {
                let target = data.join(name).join(rel);
                let r = target
                    .parent()
                    .map_or(Ok(()), std::fs::create_dir_all)
                    .and_then(|()| std::fs::copy(src.join(rel), &target).map(|_| ()));
                if let Err(e) = r {
                    err.get_or_insert(format!("{}: {e}", target.display()));
                }
            });
            if let Some(e) = err {
                return Err(e);
            }
        }
    }
    Ok(())
}

/// Flash's own program file at the stick's root, unless it runs from there already.
fn copy_self(root: &Path) -> Result<(), String> {
    let Ok(me) = std::env::current_exe() else {
        return Ok(());
    };
    let dst = root.join(SELF);
    if same_path(&me, &dst)
        || !me
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
    {
        return Ok(());
    }
    std::fs::copy(&me, &dst)
        .map(|_| ())
        .map_err(|e| format!("{}: {e}", dst.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::{Fake, Installed};
    use crate::testing::{tempdir, touch, write};

    fn drive(protection: Protection, free: u64) -> Drive {
        Drive {
            root: PathBuf::from("/nonexistent-stick"),
            protection,
            free: Some(free),
            ..Drive::default()
        }
    }

    #[test]
    fn a_drive_is_checked_before_anything_is_written() {
        let pro = "Windows 11 Pro";
        let home = "Windows 11 Home";
        assert_eq!(check(&drive(Protection::On, 100), pro, false, 50), Ok(()));
        assert_eq!(
            check(&drive(Protection::Locked, 100), pro, false, 50),
            Err(Refusal::Locked)
        );
        assert_eq!(
            check(&drive(Protection::Off, 100), pro, true, 50),
            Err(Refusal::NotEncrypted)
        );
        assert_eq!(
            check(&drive(Protection::Unknown, 100), home, false, 50),
            Err(Refusal::CannotEncrypt)
        );
        assert_eq!(
            check(&drive(Protection::Unknown, 100), home, true, 50),
            Ok(())
        );
        assert_eq!(
            check(&drive(Protection::On, 10), pro, false, 50),
            Err(Refusal::TooSmall { need: 50, free: 10 })
        );
    }

    #[test]
    fn varac_brings_vara_hf() {
        let f = |recipe: &'static str| Found {
            recipe,
            name: recipe.into(),
            folder: PathBuf::new(),
            exe: PathBuf::new(),
            version: None,
            bytes: 0,
            refused: None,
        };
        let found = [f("radiopost"), f("vara-hf"), f("varac")];
        assert_eq!(with_needs(&found, &[2]), vec![1, 2]);
        assert_eq!(with_needs(&found, &[0]), vec![0]);
    }

    /// A home computer with Winlink Express (its mail), VarAC pointing at VARA, and Aether.
    fn home(dir: &Path) -> Fake {
        let c = dir.join("C");
        let local = dir.join("Local");
        let roaming = dir.join("Roaming");
        touch(&c.join("VARA/VARA.exe"), 100);
        write(
            &c.join("VARA/VARA.ini"),
            "[Soundcard]\r\nInput Device Name=Microphone (USB Audio CODEC)\r\n",
        );
        touch(&c.join("VarAC/VarAC.exe"), 100);
        write(
            &c.join("VarAC/VarAC.ini"),
            &format!(
                "VarahfMainPath={}\r\nLogPath={}\r\nRigCATport=COM6\r\n",
                c.join("VARA/VARA.exe").display(),
                c.join("VarAC/Logs").display()
            ),
        );
        touch(&c.join("RMS Express/RMS Express.exe"), 100);
        write(
            &c.join("RMS Express/KK4ODA/KK4ODA.ini"),
            "[Vara]\r\nControl Port=COM6\r\n",
        );
        touch(&c.join("RMS Express/KK4ODA/Messages/ABC.mime"), 5000);
        touch(&local.join("Aether/aether-hf.exe"), 100);
        write(
            &roaming.join("aether-hf/station.toml"),
            "[ptt]\nport = \"COM7\"\n",
        );
        touch(
            &roaming.join("aether-hf/profiles/VarAC default.aetherprofile"),
            10,
        );
        touch(&roaming.join("aether-hf/logs/aetherd-1.log"), 10);
        let mut fake = Fake::default();
        fake.folders.insert("SystemDrive".into(), c);
        fake.folders.insert("LOCALAPPDATA".into(), local);
        fake.folders.insert("APPDATA".into(), roaming);
        fake.computer = "ARIFACUPC".into();
        fake.edition = "Windows 11 Pro".into();
        fake.installed.push(Installed {
            name: "Aether".into(),
            version: Some("0.3.0-beta.9".into()),
            ..Installed::default()
        });
        fake.devices = crate::interface::tests::ftdx10_home();
        fake
    }

    #[test]
    fn a_stick_is_built_and_refreshed_without_losing_its_own() {
        let dir = tempdir("build");
        let fake = home(&dir);
        let stick = dir.join("stick");
        std::fs::create_dir_all(&stick).expect("stick");
        let found = scan::scan(&fake).found;
        let names: Vec<&str> = found.iter().map(|f| f.recipe).collect();
        assert_eq!(names, ["aether", "winlink-express", "vara-hf", "varac"]);
        let cancel = AtomicBool::new(false);
        let mut seen = 0;
        let state =
            build(&fake, &stick, &found, false, &mut |_| seen += 1, &cancel).expect("built");
        assert!(seen > 0);
        assert_eq!(state.built_by, "ARIFACUPC");
        assert!(!state.home.is_empty(), "no interface found at home");
        let folders: Vec<&str> = state.programs.iter().map(|p| p.folder.as_str()).collect();
        assert_eq!(
            folders,
            [
                "Programs/Aether",
                "Programs/RMS Express",
                "Programs/VARA",
                "Programs/VarAC"
            ]
        );
        // mail stays home; Aether's settings came along, its logs did not
        assert!(!stick.join("Programs/RMS Express/KK4ODA/Messages").exists());
        assert!(stick.join("Programs/Aether/portable").is_file());
        assert!(stick.join("Programs/Aether/data/station.toml").is_file());
        assert!(
            stick
                .join("Programs/Aether/data/profiles/VarAC default.aetherprofile")
                .is_file()
        );
        assert!(!stick.join("Programs/Aether/data/logs").exists());
        // VarAC names VARA on the stick (no letter here: the test's stick has none)
        let varac = std::fs::read_to_string(stick.join("Programs/VarAC/VarAC.ini")).expect("ini");
        assert!(
            varac.contains("VarahfMainPath=\\Programs\\VARA\\VARA.exe")
                || varac.contains("VarahfMainPath=/Programs/VARA/VARA.exe"),
            "{varac}"
        );
        assert_eq!(State::read(&stick), Some(state.clone()));

        // the stick keeps its own mail and RadioPost-like data across a refresh
        touch(
            &stick.join("Programs/RMS Express/KK4ODA/Messages/ON-STICK.mime"),
            10,
        );
        touch(&stick.join("Programs/Aether/data/heard.json"), 10);
        std::fs::remove_file(dir.join("C/VarAC/VarAC.ini")).expect("gone at home");
        let mut picked = state.clone();
        picked.choices.insert("LAPTOP".into(), "USB\\X".into());
        picked.write(&stick).expect("written");
        let again = build(&fake, &stick, &found, false, &mut |_| {}, &cancel).expect("refreshed");
        assert!(
            stick
                .join("Programs/RMS Express/KK4ODA/Messages/ON-STICK.mime")
                .is_file()
        );
        assert!(stick.join("Programs/Aether/data/heard.json").is_file());
        assert!(
            !stick.join("Programs/VarAC/VarAC.ini").exists(),
            "home deleted it"
        );
        assert_eq!(
            again.choices.get("LAPTOP").map(String::as_str),
            Some("USB\\X")
        );
        assert_eq!(again.built_at, state.built_at);
    }

    #[test]
    fn a_cancelled_copy_stops() {
        let dir = tempdir("cancel");
        let fake = home(&dir);
        let stick = dir.join("stick");
        let found = scan::scan(&fake).found;
        let cancel = AtomicBool::new(true);
        assert!(build(&fake, &stick, &found, false, &mut |_| {}, &cancel).is_err());
        assert_eq!(State::read(&stick), None);
    }

    #[test]
    fn a_stick_goes_stale_after_ninety_days() {
        let s = State {
            refreshed_at: 1_000,
            ..State::default()
        };
        assert!(!s.stale(1_000 + 89 * 86_400));
        assert!(s.stale(1_000 + 91 * 86_400));
    }
}
