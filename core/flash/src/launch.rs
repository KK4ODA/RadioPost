// SPDX-License-Identifier: MIT OR Apache-2.0
//! Starting the stick's programs on a laptop: the stick's drive letter and the radio interface
//! plugged in written into their settings first, then each program started from its folder on
//! the stick; and Eject, which asks them to close.

use std::path::Path;

use serde::Serialize;

use crate::interface::{self, Interface};
use crate::rewrite;
use crate::stick::{self, State};
use crate::system::{Launch, System};

/// Which interface the programs will be set to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum Choice {
    /// None is plugged in: the programs keep the COM port and sound card they named last.
    None,
    /// This one.
    Use {
        /// The interface.
        interface: Interface,
    },
    /// Several are plugged in and this computer has no pick yet: the member picks one.
    Ask {
        /// The ones plugged in.
        interfaces: Vec<Interface>,
    },
}

/// The interface to use on `computer`.
#[must_use]
pub fn choose(state: &State, computer: &str, interfaces: &[Interface]) -> Choice {
    match interfaces {
        [] => Choice::None,
        [one] => Choice::Use {
            interface: one.clone(),
        },
        several => state
            .choices
            .get(computer)
            .and_then(|key| several.iter().find(|i| i.key.eq_ignore_ascii_case(key)))
            .map_or_else(
                || Choice::Ask {
                    interfaces: several.to_vec(),
                },
                |i| Choice::Use {
                    interface: i.clone(),
                },
            ),
    }
}

/// What [`prepare`] changed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Prepared {
    /// Paths moved to the stick's letter now.
    pub paths: usize,
    /// COM ports and sound devices set to the interface here.
    pub values: usize,
    /// The settings files that could not be rewritten.
    pub problems: Vec<String>,
}

/// Writes the stick's drive letter and the interface here into every program's settings, and
/// keeps in the state what they name now.
///
/// # Errors
///
/// The state could not be written.
pub fn prepare(
    root: &Path,
    state: &mut State,
    here: Option<&Interface>,
) -> Result<Prepared, String> {
    let mut done = Prepared::default();
    let letter = rewrite::letter_of(root).unwrap_or_default();
    let moves = if state.letter.is_empty() || letter.is_empty() || state.letter == letter {
        Vec::new()
    } else {
        vec![(
            format!("{}\\{}", state.letter, stick::PROGRAMS),
            format!("{letter}\\{}", stick::PROGRAMS),
        )]
    };
    let values = here
        .map(|h| interface::mapping(&state.written, h))
        .unwrap_or_default();
    if moves.is_empty() && values.is_empty() {
        return Ok(done);
    }
    for path in stick::settings_files(root, state) {
        let r = stick::rewrite_file(&path, |t| {
            let p = rewrite::replace_paths(t, &moves);
            let v = rewrite::replace_values(t, &values);
            done.paths += p;
            done.values += v;
            p + v
        });
        if let Err(e) = r {
            done.problems.push(e);
        }
    }
    if !moves.is_empty() {
        state.letter = letter;
    }
    if let Some(h) = here {
        state.written = vec![h.clone()];
    }
    state
        .write(root)
        .map_err(|e| format!("the stick's state: {e}"))?;
    Ok(done)
}

/// Starts a program from the stick.
///
/// # Errors
///
/// It is not on the stick, or Windows would not start it.
pub fn start(system: &dyn System, root: &Path, state: &State, index: usize) -> Result<u32, String> {
    let p = state.programs.get(index).ok_or("no such program")?;
    let dir = state.folder(root, p);
    let exe = dir.join(&p.exe);
    if !exe.is_file() {
        return Err(format!("{} is not on the stick", p.name));
    }
    system.start(&Launch {
        exe,
        args: Vec::new(),
        dir,
        env: Vec::new(),
    })
}

/// The stick's programs running, by their index, with their process IDs.
#[must_use]
pub fn running(system: &dyn System, root: &Path, state: &State) -> Vec<(usize, u32)> {
    let folders: Vec<String> = state
        .programs
        .iter()
        .map(|p| lower(&state.folder(root, p)))
        .collect();
    let mut out = Vec::new();
    for proc in system.processes() {
        let path = lower(&proc.path);
        if let Some(i) = folders
            .iter()
            .position(|f| path.starts_with(f.as_str()) && path[f.len()..].starts_with('\\'))
        {
            out.push((i, proc.pid));
        }
    }
    out.sort_unstable();
    out
}

fn lower(p: &Path) -> String {
    p.to_string_lossy().replace('/', "\\").to_ascii_lowercase()
}

/// Asks every program running from the stick to close, as its close box would: each may ask
/// to save, or keep a session going until it ends. Returns how many were asked.
#[must_use]
pub fn ask_all_to_close(system: &dyn System, root: &Path, state: &State) -> usize {
    running(system, root, state)
        .into_iter()
        .filter(|&(_, pid)| system.ask_to_close(pid).is_ok())
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::interface::tests::{digirig_laptop, ftdx10_home};
    use crate::stick::OnStick;
    use crate::system::Fake;
    use crate::testing::{tempdir, touch, write};

    fn stick_at(root: &Path) -> State {
        touch(&root.join("Programs/VARA/VARA.exe"), 10);
        write(
            &root.join("Programs/VARA/VARA.ini"),
            "[Soundcard]\r\nInput Device Name=Microphone (USB Audio CODEC)\r\nOutput Device Name=Speakers (USB Audio CODEC)\r\n",
        );
        touch(&root.join("Programs/VarAC/VarAC.exe"), 10);
        write(
            &root.join("Programs/VarAC/VarAC.ini"),
            "VarahfMainPath=E:\\Programs\\VARA\\VARA.exe\r\nRigCATport=COM6\r\n",
        );
        let home = interface::find(&ftdx10_home());
        let program = |recipe: &str, folder: &str, exe: &str| OnStick {
            recipe: recipe.into(),
            name: recipe.into(),
            folder: folder.into(),
            exe: exe.into(),
            version: None,
            home_folder: "C:\\X".into(),
        };
        State {
            format: stick::FORMAT,
            letter: "E:".into(),
            programs: vec![
                program("vara-hf", "Programs/VARA", "VARA.exe"),
                program("varac", "Programs/VarAC", "VarAC.exe"),
            ],
            written: home.clone(),
            home,
            ..State::default()
        }
    }

    #[test]
    fn the_laptops_interface_is_written_in_and_remembered() {
        let root = tempdir("launch");
        let mut state = stick_at(&root);
        let here = interface::find(&digirig_laptop());
        let Choice::Use { interface } = choose(&state, "LAPTOP", &here) else {
            panic!("one interface")
        };
        let done = prepare(&root, &mut state, Some(&interface)).expect("prepared");
        assert_eq!(done.values, 3, "{done:?}");
        let vara = std::fs::read_to_string(root.join("Programs/VARA/VARA.ini")).expect("ini");
        assert!(
            vara.contains("Input Device Name=Microphone (USB Audio Device)"),
            "{vara}"
        );
        let varac = std::fs::read_to_string(root.join("Programs/VarAC/VarAC.ini")).expect("ini");
        assert!(varac.contains("RigCATport=COM4"), "{varac}");
        assert_eq!(state.written, vec![interface.clone()]);
        assert_eq!(
            State::read(&root).map(|s| s.written),
            Some(vec![interface.clone()])
        );
        // the next start on the same laptop changes nothing
        let again = prepare(&root, &mut state, Some(&interface)).expect("prepared");
        assert_eq!(again, Prepared::default());
    }

    #[test]
    fn several_interfaces_ask_once_a_computer() {
        let state = stick_at(&tempdir("choose"));
        let mut both = interface::find(&digirig_laptop());
        both.extend(interface::find(&ftdx10_home()));
        assert!(matches!(
            choose(&state, "LAPTOP", &both),
            Choice::Ask { .. }
        ));
        let mut picked = state.clone();
        picked.choices.insert("LAPTOP".into(), both[1].key.clone());
        assert_eq!(
            choose(&picked, "LAPTOP", &both),
            Choice::Use {
                interface: both[1].clone()
            }
        );
        assert!(matches!(
            choose(&picked, "OTHER", &both),
            Choice::Ask { .. }
        ));
        assert_eq!(choose(&state, "LAPTOP", &[]), Choice::None);
    }

    #[test]
    fn programs_start_from_the_stick_and_are_asked_to_close() {
        let root = tempdir("start");
        let state = stick_at(&root);
        let fake = Fake::default();
        let pid = start(&fake, &root, &state, 1).expect("started");
        assert_eq!(running(&fake, &root, &state), vec![(1, pid)]);
        assert!(start(&fake, &root, &state, 7).is_err());
        assert_eq!(ask_all_to_close(&fake, &root, &state), 1);
        assert_eq!(running(&fake, &root, &state), Vec::new());
    }
}
