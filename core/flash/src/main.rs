// SPDX-License-Identifier: MIT OR Apache-2.0
//! `radiopost-flash`: serves Flash's window in a browser, for trying it without the desktop
//! window and on other systems.
//!
//! ```text
//! radiopost-flash [--port N] [--fake COMPUTER.json] [--stick FOLDER] [--ui FOLDER]
//! ```
//!
//! On Windows it asks this computer; elsewhere it needs `--fake`, a computer described in JSON
//! (`radiopost_flash::system::Fake`). The stick is the folder it runs from when that folder
//! holds a stick's state, or `--stick`. `--ui` serves the page from a folder instead of the copy
//! built in.

use std::path::PathBuf;
use std::sync::Arc;

use radiopost_flash::panel::Panel;
use radiopost_flash::system::{Fake, System};

fn usage() -> ! {
    eprintln!(
        "usage: radiopost-flash [--port N] [--fake COMPUTER.json] [--stick FOLDER] [--ui FOLDER]"
    );
    std::process::exit(2);
}

fn main() {
    let mut port = 8623u16;
    let mut fake: Option<PathBuf> = None;
    let mut stick: Option<PathBuf> = None;
    let mut ui: Option<PathBuf> = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().unwrap_or_else(|| usage());
        match arg.as_str() {
            "--port" => port = value().parse().unwrap_or_else(|_| usage()),
            "--fake" => fake = Some(value().into()),
            "--stick" => stick = Some(value().into()),
            "--ui" => ui = Some(value().into()),
            _ => usage(),
        }
    }
    let system: Arc<dyn System> = match fake {
        Some(path) => {
            let text = std::fs::read_to_string(&path).unwrap_or_else(|e| {
                eprintln!("radiopost-flash: cannot read {}: {e}", path.display());
                std::process::exit(1);
            });
            Arc::new(Fake::from_json(&text).unwrap_or_else(|e| {
                eprintln!("radiopost-flash: {e}");
                std::process::exit(1);
            }))
        }
        None => this_computer(),
    };
    let stick = stick.or_else(|| {
        std::env::current_exe()
            .ok()
            .and_then(|exe| radiopost_flash::stick::of(&exe))
    });
    let panel = Panel::new(system, stick, ui);
    let addr = panel
        .clone()
        .start(&format!("127.0.0.1:{port}"))
        .or_else(|_| panel.clone().start("127.0.0.1:0"))
        .unwrap_or_else(|e| {
            eprintln!("radiopost-flash: {e}");
            std::process::exit(1);
        });
    println!("RadioPost Flash at http://{addr}/");
    loop {
        std::thread::park();
    }
}

#[cfg(windows)]
fn this_computer() -> Arc<dyn System> {
    Arc::new(radiopost_flash::windows::Windows::new())
}

#[cfg(not(windows))]
fn this_computer() -> Arc<dyn System> {
    eprintln!("radiopost-flash: only Windows can be asked; give --fake COMPUTER.json");
    std::process::exit(2);
}
