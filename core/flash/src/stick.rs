// SPDX-License-Identifier: MIT OR Apache-2.0
//! The stick: its layout, its state file, the checks before anything is written to it, and the
//! copy itself.
//!
//! ```text
//! E:\Start here - RadioPost Flash.exe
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
use crate::recipe::{self, FLASH_SETTINGS, Recipe};
use crate::rewrite::{self, Text};
use crate::scan::{self, Found};
use crate::system::{Drive, Protection, System};
use crate::vb6;

/// Where the state file is, inside the stick.
pub const STATE: &str = "Settings/flash.json";
/// Where the programs are, inside the stick.
pub const PROGRAMS: &str = "Programs";
/// Flash's own file on the stick.
pub const SELF: &str = "Start here - RadioPost Flash.exe";

/// The name Flash had at the stick's root up to 0.1.0-beta.72, taken away at the next build.
const SELF_BEFORE: &str = "RadioPost Flash.exe";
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
    /// Its program file, inside its folder (`VARA.exe`, or one in a folder under it).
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

    /// A program's file on the stick.
    #[must_use]
    pub fn exe(&self, root: &Path, p: &OnStick) -> PathBuf {
        self.folder(root, p)
            .join(p.exe.replace('/', std::path::MAIN_SEPARATOR_STR))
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
    /// What each program's copy changed on the stick, in the order copied.
    pub changes: Vec<Change>,
}

/// What a copy changed on the stick for one program.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Change {
    /// The program.
    pub program: String,
    /// Files written: new, or changed at home since the last copy.
    pub copied: u64,
    /// Their bytes.
    pub bytes: u64,
    /// Files taken off because home no longer has them.
    pub removed: u64,
    /// The version on the stick before, when it was another.
    pub was: Option<String>,
    /// It was not on the stick before.
    pub new: bool,
    /// It was on the stick and is no longer: home no longer has it, it was not picked, or
    /// Flash no longer copies it (JS8Call from 0.1.0-beta.74). Its folder is deleted.
    pub gone: bool,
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
    let now_on = placed(found, old.as_ref());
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
    let gone = take_off(root, old.as_ref(), &state)?;
    for (f, p) in found.iter().zip(&state.programs) {
        let r = recipe::by_id(f.recipe).ok_or_else(|| format!("no recipe {}", f.recipe))?;
        at.program.clone_from(&p.name);
        let before = old
            .as_ref()
            .and_then(|s| s.programs.iter().find(|o| o.folder == p.folder));
        at.changes.push(Change {
            program: p.name.clone(),
            was: before
                .and_then(|o| o.version.clone())
                .filter(|v| Some(v) != p.version.as_ref()),
            new: before.is_none(),
            ..Change::default()
        });
        let dest = state.folder(root, p);
        mirror(r, &f.folder, &dest, &mut at, progress, cancel)?;
        for (src, name) in &f.outside {
            let to = dest.join(FLASH_SETTINGS).join(name);
            copy_over(src, &to, scan::leave_of(r, name), &mut at)?;
        }
        if let Some(portable) = &r.portable {
            portable_setup(system, portable, &dest)?;
        }
        if r.vb6 {
            vb6::travel(system, &state.exe(root, p)).map_err(|e| format!("{}: {e}", p.name))?;
        }
    }
    let moves = moves(found, &state, &letter);
    for path in settings_files(root, &state) {
        rewrite_file(&path, |t| rewrite::replace_paths(t, &moves))?;
    }
    copy_self(root)?;
    at.changes.extend(gone);
    // the last report carries what each program's copy changed, for the page to say
    at.file.clear();
    progress(&at);
    state
        .write(root)
        .map_err(|e| format!("the stick's state: {e}"))?;
    Ok(state)
}

/// Deletes the folders of the programs the stick had and no longer has, before anything is
/// copied: only a folder under `Programs` that no program now on the stick uses.
fn take_off(root: &Path, old: Option<&State>, now: &State) -> Result<Vec<Change>, String> {
    let Some(old) = old else {
        return Ok(Vec::new());
    };
    let kept: BTreeSet<String> = now
        .programs
        .iter()
        .map(|p| p.folder.to_ascii_lowercase())
        .collect();
    let mut gone = Vec::new();
    for p in &old.programs {
        let rel = Path::new(&p.folder);
        let ours = rel.starts_with(PROGRAMS)
            && rel.components().count() > 1
            && rel
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_)));
        if !ours || kept.contains(&p.folder.to_ascii_lowercase()) {
            continue;
        }
        let folder = old.folder(root, p);
        if folder.exists() {
            std::fs::remove_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        }
        gone.push(Change {
            program: p.name.clone(),
            gone: true,
            ..Change::default()
        });
    }
    Ok(gone)
}

/// Where each program found goes on the stick: the folder it had there, or its own name, or its
/// name with a number.
fn placed(found: &[Found], old: Option<&State>) -> Vec<OnStick> {
    let mut now_on: Vec<OnStick> = Vec::new();
    let mut taken: BTreeSet<String> = BTreeSet::new();
    for f in found {
        let mut leaf = f
            .folder
            .file_name()
            .map_or_else(|| f.recipe.to_owned(), |n| n.to_string_lossy().into_owned());
        // under a folder of that name the fl programs keep their files there, whatever they
        // are told
        if leaf.eq_ignore_ascii_case("FL_APPS") {
            f.recipe.clone_into(&mut leaf);
        }
        if let Some(v) = &f.variant {
            leaf = format!("{leaf} {v}");
        }
        // the folder it had on this stick, or its own name, or its name with a number
        let kept = old.and_then(|s| {
            s.programs
                .iter()
                .find(|p| {
                    p.recipe == f.recipe && same_path(&p.home_folder, &f.folder) && p.name == f.name
                })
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
            exe: f.exe.strip_prefix(&f.folder).map_or_else(
                |_| {
                    f.exe
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default()
                },
                |rel| rel.to_string_lossy().replace('\\', "/"),
            ),
            version: f.version.clone(),
            home_folder: f.folder.clone(),
        });
    }
    now_on
}

/// What the programs' settings files say of home that becomes the stick: each program's folder,
/// as the letter is now, and the settings it keeps outside it (fldigi's logbook path) their
/// copies in `Flash settings`.
fn moves(found: &[Found], state: &State, letter: &str) -> Vec<(String, String)> {
    let mut moves: Vec<(String, String)> = state
        .programs
        .iter()
        .map(|p| {
            (
                p.home_folder.to_string_lossy().into_owned(),
                format!("{letter}\\{}", p.folder.replace('/', "\\")),
            )
        })
        .collect();
    for (f, p) in found.iter().zip(&state.programs) {
        for (src, name) in &f.outside {
            moves.push((
                src.to_string_lossy().into_owned(),
                format!(
                    "{letter}\\{}\\{FLASH_SETTINGS}\\{name}",
                    p.folder.replace('/', "\\")
                ),
            ));
        }
    }
    moves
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
/// leaves out, a portable program's own `data` and `portable`, and the `Flash settings` of one
/// that keeps its settings outside its folder.
fn the_sticks(r: &Recipe, rel: &str) -> bool {
    if recipe::left_out(r, rel) {
        return true;
    }
    let first = rel.split(['/', '\\']).next().unwrap_or_default();
    (r.portable.is_some()
        && (first.eq_ignore_ascii_case("data") || first.eq_ignore_ascii_case("portable")))
        || (r.outside.is_some() && first.eq_ignore_ascii_case(FLASH_SETTINGS))
}

/// Copies settings kept outside a program's folder into its `Flash settings`: what is new or
/// changed, nothing taken away (what the program wrote on the stick, its logs on a laptop, stays).
fn copy_over(src: &Path, to: &Path, leave: &[&str], at: &mut Progress) -> Result<(), String> {
    let mut files: Vec<(PathBuf, PathBuf, u64)> = Vec::new();
    if src.is_file() {
        let len = std::fs::metadata(src).map_or(0, |m| m.len());
        files.push((src.to_owned(), to.to_owned(), len));
    } else {
        scan::walk(src, Path::new(""), &mut |rel, len| {
            if !recipe::left_out_by(leave, &rel.to_string_lossy()) {
                files.push((src.join(rel), to.join(rel), len));
            }
        });
    }
    for (from, dst, len) in files {
        if !unchanged(&from, &dst, len) {
            let counts = changed_at_home(&from, &dst);
            if let Some(dir) = dst.parent() {
                std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            }
            std::fs::copy(&from, &dst).map_err(|e| format!("{}: {e}", from.display()))?;
            if let Some(c) = at.changes.last_mut().filter(|_| counts) {
                c.copied += 1;
                c.bytes += len;
            }
        }
        at.done += len;
    }
    Ok(())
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
        if let Some(c) = at.changes.last_mut() {
            c.removed += 1;
        }
    }
    for (rel, len) in files {
        if cancel.load(Ordering::Relaxed) {
            return Err("stopped".into());
        }
        let (src, dst) = (from.join(&rel), to.join(&rel));
        at.file = rel.to_string_lossy().into_owned();
        progress(at);
        if !unchanged(&src, &dst, len) {
            let counts = changed_at_home(&src, &dst);
            if let Some(dir) = dst.parent() {
                std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            }
            std::fs::copy(&src, &dst).map_err(|e| format!("{}: {e}", src.display()))?;
            if let Some(c) = at.changes.last_mut().filter(|_| counts) {
                c.copied += 1;
                c.bytes += len;
            }
        }
        at.done += len;
    }
    progress(at);
    Ok(())
}

/// Whether a copy is news to tell: the stick has no such file, or home wrote its own since.
/// A settings file Flash rewrote for the stick is copied again at each refresh, home's being the
/// one that names home's interface, and is not news.
fn changed_at_home(src: &Path, dst: &Path) -> bool {
    let (Ok(s), Ok(d)) = (std::fs::metadata(src), std::fs::metadata(dst)) else {
        return true;
    };
    !matches!((s.modified(), d.modified()), (Ok(sm), Ok(dm)) if dm >= sm)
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
        .map_err(|e| format!("{}: {e}", dst.display()))?;
    drop_old_name(root, &me);
    Ok(())
}

/// The root file under Flash's old name goes, unless it is the program running.
fn drop_old_name(root: &Path, me: &Path) {
    let old = root.join(SELF_BEFORE);
    if old.is_file() && !same_path(me, &old) {
        let _ = std::fs::remove_file(&old);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::{Fake, Installed};
    use crate::testing::{tempdir, touch, write};

    #[test]
    fn the_old_root_name_goes_unless_it_is_running() {
        let root = tempdir("old-name");
        touch(&root.join(SELF_BEFORE), 1);
        drop_old_name(&root, &root.join(SELF_BEFORE));
        assert!(
            root.join(SELF_BEFORE).is_file(),
            "the running program stays"
        );
        drop_old_name(&root, &root.join(SELF));
        assert!(!root.join(SELF_BEFORE).exists(), "the old name went");
    }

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
            outside: Vec::new(),
            variant: None,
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
    fn settings_kept_outside_go_in_flash_settings_and_refresh_says_what_changed() {
        let dir = tempdir("outside");
        let pf = dir.join("PF86");
        let profile = dir.join("Profile");
        touch(&pf.join("Fldigi-4.2.06/fldigi.exe"), 100);
        let files = profile.join("fldigi.files");
        write(
            &files.join("fldigi_def.xml"),
            &format!(
                "<LOGBOOKFILENAME>{}\\logs\\logbook.adif</LOGBOOKFILENAME>\n",
                files.display()
            ),
        );
        touch(&files.join("logs/fldigi.log"), 50);
        touch(&files.join("temp/x"), 50);
        let mut fake = Fake::default();
        fake.folders.insert("ProgramFiles(x86)".into(), pf.clone());
        fake.folders.insert("USERPROFILE".into(), profile);
        fake.computer = "HOME".into();
        let stick = dir.join("stick");
        std::fs::create_dir_all(&stick).expect("stick");
        let found = scan::scan(&fake).found;
        assert_eq!(found.len(), 1);
        let cancel = AtomicBool::new(false);
        let mut last = Progress::default();
        let state = build(
            &fake,
            &stick,
            &found,
            false,
            &mut |p| last = p.clone(),
            &cancel,
        )
        .expect("built");
        let p = &state.programs[0];
        assert_eq!(p.folder, "Programs/Fldigi-4.2.06");
        assert_eq!(p.exe, "fldigi.exe");
        let settings = stick.join("Programs/Fldigi-4.2.06/Flash settings/fldigi.files");
        let xml = std::fs::read_to_string(settings.join("fldigi_def.xml")).expect("settings");
        assert!(xml.contains("Flash settings"), "{xml}");
        assert!(!settings.join("logs").exists(), "logs stay home");
        assert!(!settings.join("temp").exists());
        assert_eq!(last.changes.len(), 1);
        assert!(last.changes[0].new);
        assert_eq!(last.changes[0].copied, 2, "{:?}", last.changes);

        // what fldigi wrote on the laptop stays; a refresh with nothing new copies nothing
        touch(&settings.join("macros/laptop.mdf"), 5);
        let again = build(
            &fake,
            &stick,
            &found,
            false,
            &mut |p| last = p.clone(),
            &cancel,
        )
        .expect("refreshed");
        assert_eq!(again.programs[0].folder, "Programs/Fldigi-4.2.06");
        assert!(settings.join("macros/laptop.mdf").is_file());
        assert!(!last.changes[0].new);
        assert_eq!(last.changes[0].removed, 0, "{:?}", last.changes);
        assert_eq!(last.changes[0].copied, 0, "{:?}", last.changes);

        // a program the stick had and Flash no longer copies (beta.73's JS8Call) is taken off;
        // a folder outside Programs is never deleted, whatever the state says
        let mut old = State::read(&stick).expect("state");
        let other = |name: &str, folder: &str| OnStick {
            recipe: name.to_ascii_lowercase(),
            name: name.into(),
            folder: folder.into(),
            exe: "x.exe".into(),
            version: None,
            home_folder: "C:\\X".into(),
        };
        old.programs.push(other("JS8Call", "Programs/js8call"));
        old.programs.push(other("Odd", "Settings"));
        old.write(&stick).expect("written");
        touch(&stick.join("Programs/js8call/bin/js8call.exe"), 10);
        build(
            &fake,
            &stick,
            &found,
            false,
            &mut |p| last = p.clone(),
            &cancel,
        )
        .expect("refreshed");
        assert!(!stick.join("Programs/js8call").exists());
        assert!(stick.join("Settings").is_dir(), "not Flash's to delete");
        assert!(stick.join("Programs/Fldigi-4.2.06/fldigi.exe").is_file());
        let gone: Vec<&str> = last
            .changes
            .iter()
            .filter(|c| c.gone)
            .map(|c| c.program.as_str())
            .collect();
        assert_eq!(gone, ["JS8Call"]);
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
