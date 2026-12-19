// SPDX-License-Identifier: MIT OR Apache-2.0
//! Settings a program keeps in the laptop's own folders, which no option moves (JS8Call's in
//! `%LOCALAPPDATA%\JS8Call`): before it starts, the laptop's own folder is renamed aside
//! (`JS8Call.flash-aside`) and the stick's copy put in its place; once it has closed, what it
//! left there goes back to the stick, and the laptop's own folder is put back (the design's D3:
//! leave nothing on the laptop).
//!
//! Each swap is written in the stick's state before anything moves, so one left open (Flash
//! closed, the stick pulled, the laptop shut down) is finished the next time the stick's Flash
//! runs on that laptop.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::launch;
use crate::recipe::{self, FLASH_SETTINGS, Reach};
use crate::scan;
use crate::stick::State;
use crate::system::System;

/// What a laptop's own settings folder is renamed to while the stick's is in its place.
pub const ASIDE: &str = ".flash-aside";

/// For this long after a start a swap is left open though the program is not seen running: it
/// may not be in the list of processes yet.
pub const SETTLE_S: u64 = 30;

/// Settings put in a laptop's own folder, to be taken back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Swap {
    /// The program's folder on the stick (`Programs/js8call`).
    pub program: String,
    /// The laptop's name.
    pub computer: String,
    /// The laptop's own folder the settings were put in.
    pub laptop: PathBuf,
    /// The stick's copy, inside the program's folder (`Flash settings/JS8Call`).
    pub stick: String,
    /// Where the laptop's own folder was renamed to, when it had one.
    pub aside: Option<PathBuf>,
    /// When the program was started, in seconds since 1970.
    pub began: u64,
}

/// Puts the stick's copy of a program's settings in the laptop's own folders, and keeps in the
/// state what to take back. Returns how many folders were put in.
///
/// # Errors
///
/// The state could not be written, or a folder could not be moved or copied.
pub fn swap_in(
    system: &dyn System,
    root: &Path,
    state: &mut State,
    index: usize,
    now: u64,
) -> Result<usize, String> {
    let Some(p) = state.programs.get(index).cloned() else {
        return Ok(0);
    };
    let Some(o) = recipe::by_id(&p.recipe).and_then(|r| r.outside.as_ref()) else {
        return Ok(0);
    };
    let Reach::Swap(known) = o.reach else {
        return Ok(0);
    };
    let base = system
        .folder(known)
        .ok_or("Windows did not say where this laptop keeps its settings")?;
    let computer = system.computer();
    let folder = state.folder(root, &p);
    let mut n = 0;
    for (name, _) in o.copy {
        let laptop = base.join(name);
        if state
            .swaps
            .iter()
            .any(|s| s.computer.eq_ignore_ascii_case(&computer) && same(&s.laptop, &laptop))
        {
            return Err(format!(
                "{} still holds the stick's {}: close the program first",
                laptop.display(),
                p.name
            ));
        }
        let aside = laptop.exists().then(|| free_aside(&laptop));
        let stick = format!("{FLASH_SETTINGS}/{name}");
        state.swaps.push(Swap {
            program: p.folder.clone(),
            computer: computer.clone(),
            laptop: laptop.clone(),
            stick: stick.clone(),
            aside: aside.clone(),
            began: now,
        });
        // written before anything moves: a swap cut short is finished next time
        state
            .write(root)
            .map_err(|e| format!("the stick's state: {e}"))?;
        if let Some(aside) = &aside
            && let Err(e) = std::fs::rename(&laptop, aside)
        {
            // nothing moved: the laptop's own folder must not be taken for the stick's
            state.swaps.pop();
            let _ = state.write(root);
            return Err(format!(
                "{} could not be set aside (is the program open from this laptop?): {e}",
                laptop.display()
            ));
        }
        let from = folder.join(&stick);
        if from.exists() {
            copy_all(&from, &laptop)?;
        }
        n += 1;
    }
    Ok(n)
}

/// What [`finish`] did.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Finished {
    /// Swaps taken back.
    pub done: usize,
    /// Swaps on this laptop still open (their program runs, or a step failed).
    pub open: usize,
    /// What failed.
    pub problems: Vec<String>,
}

/// Takes back every swap on this laptop whose program no longer runs from the stick: its
/// settings to the stick, the laptop's own folder put back. The state is written when one
/// changed.
pub fn finish(system: &dyn System, root: &Path, state: &mut State, now: u64) -> Finished {
    let mut out = Finished::default();
    let computer = system.computer();
    if !state
        .swaps
        .iter()
        .any(|s| s.computer.eq_ignore_ascii_case(&computer))
    {
        return out;
    }
    let running: Vec<String> = launch::running(system, root, state)
        .into_iter()
        .filter_map(|(i, _)| state.programs.get(i).map(|p| p.folder.clone()))
        .collect();
    let mut kept = Vec::new();
    for s in std::mem::take(&mut state.swaps) {
        let here = s.computer.eq_ignore_ascii_case(&computer);
        let busy = running.contains(&s.program) || now < s.began.saturating_add(SETTLE_S);
        if !here {
            kept.push(s);
            continue;
        }
        if busy {
            out.open += 1;
            kept.push(s);
            continue;
        }
        match take_back(root, &s) {
            Ok(()) => out.done += 1,
            Err(e) => {
                out.problems.push(e);
                out.open += 1;
                kept.push(s);
            }
        }
    }
    state.swaps = kept;
    if out.done > 0
        && let Err(e) = state.write(root)
    {
        out.problems.push(format!("the stick's state: {e}"));
    }
    out
}

/// Takes back at once the swaps of `program` on this laptop, running or not: its start failed.
pub fn undo(system: &dyn System, root: &Path, state: &mut State, program: &str) -> Vec<String> {
    let computer = system.computer();
    let mut problems = Vec::new();
    let mut kept = Vec::new();
    for s in std::mem::take(&mut state.swaps) {
        if s.program == program && s.computer.eq_ignore_ascii_case(&computer) {
            if let Err(e) = take_back(root, &s) {
                problems.push(e);
                kept.push(s);
            }
        } else {
            kept.push(s);
        }
    }
    state.swaps = kept;
    if let Err(e) = state.write(root) {
        problems.push(format!("the stick's state: {e}"));
    }
    problems
}

fn take_back(root: &Path, s: &Swap) -> Result<(), String> {
    let to = root
        .join(s.program.replace('/', std::path::MAIN_SEPARATOR_STR))
        .join(s.stick.replace('/', std::path::MAIN_SEPARATOR_STR));
    if s.laptop.exists() {
        copy_all(&s.laptop, &to)?;
        let gone = if s.laptop.is_dir() {
            std::fs::remove_dir_all(&s.laptop)
        } else {
            std::fs::remove_file(&s.laptop)
        };
        gone.map_err(|e| format!("{}: {e}", s.laptop.display()))?;
    }
    if let Some(aside) = &s.aside
        && aside.exists()
    {
        std::fs::rename(aside, &s.laptop).map_err(|e| {
            format!(
                "{} could not be put back as {}: {e}",
                aside.display(),
                s.laptop.display()
            )
        })?;
    }
    Ok(())
}

/// A name beside `laptop` that nothing has: `JS8Call.flash-aside`, then `-2`, `-3`, …
fn free_aside(laptop: &Path) -> PathBuf {
    let name = laptop
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    (1..=1000)
        .map(|n| {
            let candidate = if n == 1 {
                format!("{name}{ASIDE}")
            } else {
                format!("{name}{ASIDE}-{n}")
            };
            laptop.with_file_name(candidate)
        })
        .find(|c| !c.exists())
        .unwrap_or_default()
}

/// Copies a file, or a folder and everything in it, over what is there.
fn copy_all(from: &Path, to: &Path) -> Result<(), String> {
    let mut pairs: Vec<(PathBuf, PathBuf)> = Vec::new();
    if from.is_file() {
        pairs.push((from.to_owned(), to.to_owned()));
    } else {
        std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
        scan::walk(from, Path::new(""), &mut |rel, _| {
            pairs.push((from.join(rel), to.join(rel)));
        });
    }
    for (src, dst) in pairs {
        if let Some(dir) = dst.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        std::fs::copy(&src, &dst).map_err(|e| format!("{}: {e}", src.display()))?;
    }
    Ok(())
}

fn same(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        p.to_string_lossy()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_ascii_lowercase()
    };
    norm(a) == norm(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stick::{FORMAT, OnStick};
    use crate::system::{Fake, Process};
    use crate::testing::{tempdir, write};

    fn laptop(dir: &Path) -> (Fake, PathBuf, State) {
        let root = dir.join("E");
        let local = dir.join("Local");
        write(&root.join("Programs/js8call/bin/js8call.exe"), "exe");
        write(
            &root.join("Programs/js8call/Flash settings/JS8Call/JS8Call.ini"),
            "[Configuration]\nMyCall=KK4ODA\n",
        );
        write(
            &local.join("JS8Call/JS8Call.ini"),
            "[Configuration]\nMyCall=W1AW\n",
        );
        let mut fake = Fake::default();
        fake.folders.insert("LOCALAPPDATA".into(), local);
        fake.computer = "COS-LAPTOP".into();
        let state = State {
            format: FORMAT,
            built_by: "ARIFACUPC".into(),
            programs: vec![OnStick {
                recipe: "js8call".into(),
                name: "JS8Call".into(),
                folder: "Programs/js8call".into(),
                exe: "bin/js8call.exe".into(),
                version: None,
                home_folder: PathBuf::from(r"C:\Program Files\js8call"),
            }],
            ..State::default()
        };
        state.write(&root).expect("the state");
        (fake, root, state)
    }

    fn read(p: &Path) -> String {
        std::fs::read_to_string(p).unwrap_or_default()
    }

    #[test]
    fn the_sticks_settings_go_in_and_come_back_with_the_laptops_own_put_back() {
        let dir = tempdir("swap");
        let (fake, root, mut state) = laptop(&dir);
        let local = dir.join("Local");
        assert_eq!(swap_in(&fake, &root, &mut state, 0, 1000), Ok(1));
        assert!(read(&local.join("JS8Call/JS8Call.ini")).contains("KK4ODA"));
        assert!(read(&local.join("JS8Call.flash-aside/JS8Call.ini")).contains("W1AW"));
        // the swap is on the stick before the program starts
        assert_eq!(State::read(&root).expect("a state").swaps.len(), 1);

        // the program runs and writes its settings and a log
        fake.log.lock().expect("the log").running.push(Process {
            pid: 7,
            path: root.join("Programs/js8call/bin/js8call.exe"),
        });
        write(
            &local.join("JS8Call/JS8Call.ini"),
            "[Configuration]\nMyCall=KK4ODA\nGrid=EM73\n",
        );
        write(&local.join("JS8Call/ALL.TXT"), "heard\n");
        let open = finish(&fake, &root, &mut state, 2000);
        assert_eq!(
            (open.done, open.open),
            (0, 1),
            "nothing moves while it runs"
        );

        fake.log.lock().expect("the log").running.clear();
        let early = finish(&fake, &root, &mut state, 1000 + SETTLE_S - 1);
        assert_eq!(
            early.done, 0,
            "a program just started may not be listed yet"
        );
        let done = finish(&fake, &root, &mut state, 2000);
        assert_eq!((done.done, done.open), (1, 0), "{:?}", done.problems);
        let on_stick = root.join("Programs/js8call/Flash settings/JS8Call");
        assert!(read(&on_stick.join("JS8Call.ini")).contains("EM73"));
        assert_eq!(read(&on_stick.join("ALL.TXT")), "heard\n");
        assert!(read(&local.join("JS8Call/JS8Call.ini")).contains("W1AW"));
        assert!(!local.join("JS8Call.flash-aside").exists());
        assert_eq!(State::read(&root).expect("a state").swaps, Vec::new());
    }

    #[test]
    fn a_laptop_without_the_folder_is_left_without_it() {
        let dir = tempdir("swap-none");
        let (fake, root, mut state) = laptop(&dir);
        let local = dir.join("Local");
        std::fs::remove_dir_all(local.join("JS8Call")).expect("removed");
        assert_eq!(swap_in(&fake, &root, &mut state, 0, 1000), Ok(1));
        assert!(state.swaps[0].aside.is_none());
        let done = finish(&fake, &root, &mut state, 2000);
        assert_eq!(done.done, 1);
        assert!(!local.join("JS8Call").exists());
    }

    #[test]
    fn a_swap_on_another_laptop_waits_for_that_laptop() {
        let dir = tempdir("swap-other");
        let (mut fake, root, mut state) = laptop(&dir);
        assert_eq!(swap_in(&fake, &root, &mut state, 0, 1000), Ok(1));
        fake.computer = "HAM-MINIPC".into();
        let r = finish(&fake, &root, &mut state, 5000);
        assert_eq!((r.done, r.open), (0, 0));
        assert_eq!(state.swaps.len(), 1);
    }

    #[test]
    fn an_aside_name_already_taken_gets_a_number() {
        let dir = tempdir("swap-aside");
        write(&dir.join("JS8Call.flash-aside/x"), "x");
        assert_eq!(
            free_aside(&dir.join("JS8Call")),
            dir.join("JS8Call.flash-aside-2")
        );
    }
}
