// SPDX-License-Identifier: MIT OR Apache-2.0
//! RadioPost Flash, the window: Flash's panel (`app/flash/ui`) in a window of its own.
//!
//! One program file does both of Flash's jobs. At home it makes a stick: it looks for the
//! programs on this computer and copies them, set up, to a USB stick, itself among them as
//! `Start here - RadioPost Flash.exe`. Run from the stick on another laptop, it shows the stick's programs,
//! writes the laptop's radio interface into them, starts them, and lets the stick go (Eject).
//!
//! The panel's server runs in this process on the loopback interface, as `radiopost-flash` serves
//! it, and the window shows it; the page talks only to that server (no Tauri commands). On a
//! stick the window keeps its browser data on the stick (`Settings/webview`), so nothing of it
//! stays on the laptop. Once Eject has closed every program, the window closes itself and
//! Windows' own Eject lets the stick go a few seconds later. Closing the window while programs
//! from the stick still run asks first.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use radiopost_flash::launch;
use radiopost_flash::panel::Panel;
use radiopost_flash::stick::{self, State};
use radiopost_flash::system::System;
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

/// The panel's port, the same as `radiopost-flash`'s; another free port when that one is taken.
const PORT: u16 = 8623;

/// What Flash asks of this computer.
#[cfg(windows)]
fn this_computer() -> Arc<dyn System> {
    Arc::new(radiopost_flash::windows::Windows::new())
}

/// Elsewhere (the window tried on Linux): a computer described in the JSON file
/// `RADIOPOST_FLASH_FAKE` names, or one with nothing on it.
#[cfg(not(windows))]
fn this_computer() -> Arc<dyn System> {
    let fake = std::env::var_os("RADIOPOST_FLASH_FAKE")
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| radiopost_flash::system::Fake::from_json(&t).ok())
        .unwrap_or_default();
    Arc::new(fake)
}

/// The panel started for `system`, on the stick `stick` when Flash runs from one.
fn start(system: Arc<dyn System>, stick: Option<PathBuf>) -> Result<(SocketAddr, Panel), String> {
    let panel = Panel::new(system, stick, None);
    let at = panel
        .clone()
        .start(&format!("127.0.0.1:{PORT}"))
        .or_else(|_| panel.clone().start("127.0.0.1:0"))?;
    Ok((at, panel))
}

/// How many of the stick's programs run now; none when Flash runs at home.
fn still_running(system: &dyn System, stick: Option<&PathBuf>) -> usize {
    let Some(root) = stick else { return 0 };
    State::read(root).map_or(0, |state| launch::running(system, root, &state).len())
}

fn main() {
    let system = this_computer();
    let stick = std::env::current_exe().ok().and_then(|exe| stick::of(&exe));
    let (at, panel) = match start(Arc::clone(&system), stick.clone()) {
        Ok(started) => started,
        Err(e) => {
            eprintln!("RadioPost Flash: the panel cannot start: {e}");
            std::process::exit(1);
        }
    };
    let url = format!("http://{at}/");
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            let mut builder =
                WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url.parse()?))
                    .title("RadioPost Flash")
                    .inner_size(820.0, 720.0)
                    .min_inner_size(420.0, 480.0);
            if let Some(root) = &stick {
                builder = builder.data_directory(root.join("Settings").join("webview"));
            }
            let window = builder.build()?;
            // Eject went through: the window closes, and the stick is let go after
            let handle = app.handle().clone();
            let released = panel.clone();
            std::thread::spawn(move || {
                while !released.released() {
                    std::thread::sleep(Duration::from_millis(250));
                }
                handle.exit(0);
            });
            let asking = window.clone();
            window.on_window_event(move |event| {
                let WindowEvent::CloseRequested { api, .. } = event else {
                    return;
                };
                let n = still_running(system.as_ref(), stick.as_ref());
                if n == 0 {
                    return;
                }
                api.prevent_close();
                let window = asking.clone();
                let what = if n == 1 {
                    "A program from the stick is still running.".to_owned()
                } else {
                    format!("{n} programs from the stick are still running.")
                };
                asking
                    .app_handle()
                    .dialog()
                    .message(format!(
                        "{what} Eject closes them and lets the stick go. Close RadioPost Flash \
                         anyway?"
                    ))
                    .title("RadioPost Flash")
                    .kind(MessageDialogKind::Warning)
                    .buttons(MessageDialogButtons::OkCancelCustom(
                        "Close".into(),
                        "Keep it open".into(),
                    ))
                    .show(move |close| {
                        if close {
                            let _ = window.destroy();
                        }
                    });
            });
            Ok(())
        })
        .build(tauri::generate_context!());
    match app {
        Ok(app) => app.run(|_, _| {}),
        Err(e) => {
            eprintln!("RadioPost Flash: the window cannot open: {e}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::sync::Arc;

    use radiopost_flash::system::Fake;

    use super::start;

    /// The window's page is Flash's panel; a second copy takes another port.
    #[test]
    fn the_panel_the_window_shows() {
        let (at, _) = start(Arc::new(Fake::default()), None).expect("the panel starts");
        assert!(at.ip().is_loopback());
        let mut s = TcpStream::connect(at).expect("the panel answers");
        write!(
            s,
            "GET / HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n",
            at.port()
        )
        .expect("sent");
        let mut page = String::new();
        s.read_to_string(&mut page).expect("read");
        assert!(page.contains("<title>RadioPost Flash</title>"), "{page}");
        let (other, _) = start(Arc::new(Fake::default()), None).expect("another port");
        assert_ne!(other, at);
    }
}
