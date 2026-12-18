// SPDX-License-Identifier: MIT OR Apache-2.0
//! Portable mode: the client run from a USB stick (RadioPost Flash, its design's D3 and D7).
//!
//! A file named `portable` beside the program makes this copy keep everything in a `data`
//! folder beside itself: the home (identity, credential, mail, the log, the token an Aether on
//! another computer asks for) in `data/home`, saved attachments in `data/Downloads`, fetched
//! backups in `data/RadioPost backups`, terrain tiles in `data/terrain`, the propagation
//! engine's runs in `data/voacap`, and the window's browser data in `data/webview`. Nothing goes
//! to the user's home folder or `%LOCALAPPDATA%`, so a laptop the stick is plugged into keeps
//! nothing of RadioPost's once it is pulled out. Updates are off: a stick is refreshed from the
//! computer it was made on, since an update installed from the stick would go into the laptop's
//! own folders.
//!
//! The marker is read once, from the folder the running program is in. Its contents are not
//! read: an empty file is enough. A home given on the command line or by `RADIOPOST_HOME` still
//! wins over it.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The marker's name.
pub const MARKER: &str = "portable";

/// The folder beside the program that holds everything in portable mode.
pub const DATA: &str = "data";

/// What the Updates card and `radiopost update` say in portable mode.
pub const NO_UPDATES: &str = "This copy of RadioPost runs from a USB stick, and a stick is not \
     updated by itself: refresh it from the computer it was made on.";

/// The `data` folder when this copy runs portable; `None` when it is installed.
#[must_use]
pub fn data_dir() -> Option<&'static Path> {
    static DATA_DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    DATA_DIR
        .get_or_init(|| {
            let exe = std::env::current_exe().ok()?;
            data_dir_beside(exe.parent()?)
        })
        .as_deref()
}

/// Whether this copy runs portable.
#[must_use]
pub fn is_portable() -> bool {
    data_dir().is_some()
}

/// A folder inside `data`, in portable mode.
#[must_use]
pub fn folder(name: &str) -> Option<PathBuf> {
    data_dir().map(|dir| dir.join(name))
}

/// The `data` folder for a program in `program_dir`, when the marker is there.
#[must_use]
pub fn data_dir_beside(program_dir: &Path) -> Option<PathBuf> {
    program_dir
        .join(MARKER)
        .is_file()
        .then(|| program_dir.join(DATA))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("radiopost-portable-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch folder");
        dir
    }

    #[test]
    fn a_marker_beside_the_program_puts_the_data_beside_it_too() {
        let dir = scratch("marker");
        assert_eq!(data_dir_beside(&dir), None, "no marker, no portable mode");
        std::fs::write(dir.join(MARKER), b"").expect("marker");
        assert_eq!(data_dir_beside(&dir), Some(dir.join(DATA)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_named_portable_is_no_marker() {
        let dir = scratch("folder");
        std::fs::create_dir_all(dir.join(MARKER)).expect("folder");
        assert_eq!(data_dir_beside(&dir), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The test program is not portable: no marker beside it.
    #[test]
    fn an_installed_copy_is_not_portable() {
        assert!(!is_portable());
        assert_eq!(folder("home"), None);
    }
}
