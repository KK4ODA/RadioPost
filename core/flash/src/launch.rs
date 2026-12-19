// SPDX-License-Identifier: MIT OR Apache-2.0
//! Starting the stick's programs on a laptop: the stick's drive letter and the radio interface
//! plugged in written into their settings first, then each program started from its folder on
//! the stick; and Eject, which asks them to close.

use std::path::Path;

use serde::Serialize;

use crate::interface::{self, Interface};
use crate::recipe::{FLASH_SETTINGS, Reach};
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

/// The window position VARA keeps in its settings (`[Position]`, in twips: 15 to a pixel at
/// Windows' usual scale) that is on any laptop's screen: its top left corner at least 400 by
/// 300 pixels inside a 1280 by 720 screen. The home computer's may be on a second monitor, or
/// past a laptop's edge, and VARA opens there, out of view.
const ON_SCREEN_TWIPS: (i64, i64) = (15 * (1280 - 400), 15 * (720 - 300));

/// Where a window put back on the screen goes: 40 pixels in from the top left corner.
const PUT_BACK_TWIPS: i64 = 15 * 40;

/// Puts a VARA window that would open off a laptop's screen back near its top left corner:
/// `Top Position` and `Left Position` of `[Position]`, both or neither. Returns the values
/// changed.
#[must_use]
pub fn bring_on_screen(text: &mut String) -> usize {
    // where each line starts, its length, the text before its `=`, its line ending, its value
    let mut found: Vec<(usize, usize, String, String, Option<i64>)> = Vec::new();
    let mut section = String::new();
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let bare = line.trim();
        if bare.starts_with('[') {
            section = bare.to_ascii_lowercase();
        } else if section == "[position]"
            && let Some((key, value)) = line.split_once('=')
            && (key.trim().eq_ignore_ascii_case("Top Position")
                || key.trim().eq_ignore_ascii_case("Left Position"))
        {
            let end = line[line.trim_end_matches(['\r', '\n']).len()..].to_owned();
            found.push((
                at,
                line.len(),
                key.to_owned(),
                end,
                value.trim().parse().ok(),
            ));
        }
        at += line.len();
    }
    let fits = |key: &str, v: Option<i64>| {
        let most = if key.trim().to_ascii_lowercase().starts_with("top") {
            ON_SCREEN_TWIPS.1
        } else {
            ON_SCREEN_TWIPS.0
        };
        v.is_some_and(|v| (0..=most).contains(&v))
    };
    if found.iter().all(|(_, _, key, _, v)| fits(key, *v)) {
        return 0;
    }
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for (start, len, key, end, _) in &found {
        out.push_str(&text[last..*start]);
        out.push_str(key);
        out.push('=');
        out.push_str(&PUT_BACK_TWIPS.to_string());
        out.push_str(end);
        last = start + len;
    }
    out.push_str(&text[last..]);
    *text = out;
    found.len()
}

/// Puts the window of a Visual Basic 6 program (VARA HF, VARA FM) back on this screen before it
/// starts: the settings files at the top of its folder. Returns the values changed.
///
/// # Errors
///
/// A settings file could not be read or written.
pub fn place_window(root: &Path, state: &State, index: usize) -> Result<usize, String> {
    let Some(p) = state.programs.get(index) else {
        return Ok(0);
    };
    if !crate::recipe::by_id(&p.recipe).is_some_and(|r| r.vb6) {
        return Ok(0);
    }
    let dir = state.folder(root, p);
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Ok(0);
    };
    let mut n = 0;
    for e in entries.flatten() {
        let path = e.path();
        let ini = path
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("ini"));
        if ini && path.is_file() {
            n += stick::rewrite_file(&path, bring_on_screen)?;
        }
    }
    Ok(n)
}

/// Starts a program from the stick, pointed at its settings there when it keeps them outside
/// its folder (an option, or `APPDATA`).
///
/// # Errors
///
/// It is not on the stick, or Windows would not start it.
pub fn start(system: &dyn System, root: &Path, state: &State, index: usize) -> Result<u32, String> {
    let p = state.programs.get(index).ok_or("no such program")?;
    let exe = state.exe(root, p);
    if !exe.is_file() {
        return Err(format!("{} is not on the stick", p.name));
    }
    let dir = exe
        .parent()
        .map_or_else(|| state.folder(root, p), Path::to_path_buf);
    let settings = state.folder(root, p).join(FLASH_SETTINGS);
    let at = settings.to_string_lossy().into_owned();
    let (mut args, mut env) = (Vec::new(), Vec::new());
    match crate::recipe::by_id(&p.recipe)
        .and_then(|r| r.outside.as_ref())
        .map(|o| &o.reach)
    {
        Some(Reach::Args(a)) => {
            args = a.iter().map(|x| x.replace("{}", &at)).collect();
        }
        Some(Reach::Env(var)) => env.push(((*var).to_owned(), at.clone())),
        Some(Reach::Swap(_)) | None => {}
    }
    if !args.is_empty() || !env.is_empty() {
        std::fs::create_dir_all(&settings).map_err(|e| format!("{at}: {e}"))?;
    }
    system.start(&Launch {
        exe,
        args,
        dir,
        env,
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
    fn a_vara_window_off_the_laptops_screen_is_put_back() {
        // the home computer's, on a monitor above and to the right (VARA.ini, 2026-12-18)
        let mut t =
            "[Setup]\r\nView=1\r\n[Position]\r\nTop Position=-11010\r\nLeft Position=16350\r\n"
                .to_string();
        assert_eq!(bring_on_screen(&mut t), 2);
        assert_eq!(
            t,
            "[Setup]\r\nView=1\r\n[Position]\r\nTop Position=600\r\nLeft Position=600\r\n"
        );
        // on any laptop's screen: kept where the member put it
        let mut kept = "[Position]\nTop Position=3000\nLeft Position=9000\n".to_string();
        assert_eq!(bring_on_screen(&mut kept), 0);
        // one past the edge puts both back; a key of another section is left alone
        let mut one = "[Other]\nTop Position=-5\n[Position]\nTop Position=100\nLeft Position=20000"
            .to_string();
        assert_eq!(bring_on_screen(&mut one), 2);
        assert_eq!(
            one,
            "[Other]\nTop Position=-5\n[Position]\nTop Position=600\nLeft Position=600"
        );
        let mut none = "[Setup]\nView=1\n".to_string();
        assert_eq!(bring_on_screen(&mut none), 0);
    }

    #[test]
    fn the_vara_ini_on_the_stick_is_put_on_screen_before_vara_starts() {
        let root = tempdir("place");
        let state = stick_at(&root);
        write(
            &root.join("Programs/VARA/VARA.ini"),
            "[Position]\r\nTop Position=-11010\r\nLeft Position=16350\r\n",
        );
        write(
            &root.join("Programs/VarAC/VarAC.ini"),
            "[Position]\r\nTop Position=-11010\r\n",
        );
        assert_eq!(place_window(&root, &state, 0), Ok(2));
        let vara = std::fs::read_to_string(root.join("Programs/VARA/VARA.ini")).expect("ini");
        assert!(vara.contains("Top Position=600\r\n"), "{vara}");
        // VarAC is no VB6 program: its settings are its own
        assert_eq!(place_window(&root, &state, 1), Ok(0));
        let varac = std::fs::read_to_string(root.join("Programs/VarAC/VarAC.ini")).expect("ini");
        assert!(varac.contains("-11010"), "{varac}");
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
    fn fl_programs_are_told_their_folder_and_chirp_its_appdata() {
        let root = tempdir("reach");
        touch(&root.join("Programs/Fldigi/fldigi.exe"), 10);
        touch(&root.join("Programs/CHIRP/chirpwx.exe"), 10);
        touch(&root.join("Programs/js8call/bin/js8call.exe"), 10);
        let program = |recipe: &str, folder: &str, exe: &str| OnStick {
            recipe: recipe.into(),
            name: recipe.into(),
            folder: folder.into(),
            exe: exe.into(),
            version: None,
            home_folder: "C:\\X".into(),
        };
        let state = State {
            format: stick::FORMAT,
            programs: vec![
                program("fldigi", "Programs/Fldigi", "fldigi.exe"),
                program("chirp", "Programs/CHIRP", "chirpwx.exe"),
                program("js8call", "Programs/js8call", "bin/js8call.exe"),
            ],
            ..State::default()
        };
        let fake = Fake::default();
        for i in 0..3 {
            start(&fake, &root, &state, i).expect("started");
        }
        let log = fake.log.lock().expect("log");
        let fl = root.join("Programs/Fldigi").join(FLASH_SETTINGS);
        assert_eq!(
            log.started[0].args,
            ["--home-dir".to_owned(), fl.to_string_lossy().into_owned()]
        );
        assert!(fl.is_dir(), "made for it");
        let chirp = root.join("Programs/CHIRP").join(FLASH_SETTINGS);
        assert_eq!(
            log.started[1].env,
            [("APPDATA".to_owned(), chirp.to_string_lossy().into_owned())]
        );
        assert_eq!(log.started[1].args, Vec::<String>::new());
        assert_eq!(
            log.started[2].exe,
            root.join("Programs/js8call/bin/js8call.exe")
        );
        assert_eq!(log.started[2].dir, root.join("Programs/js8call/bin"));
        assert_eq!(log.started[2].args, Vec::<String>::new());
        assert_eq!(log.started[2].env, Vec::new());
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
