// SPDX-License-Identifier: MIT OR Apache-2.0
//! A station's backups to a folder, and its restore (design 10 §7).
//!
//! A backup is the whole gateway folder, the station's post office in it, less the logs, any
//! `backups/` folder and the backup's own settings, as a zip sealed with the operator's
//! passphrase in the post office's backup format ([`backups::seal`]). It goes to a folder the
//! operator names (a USB stick, a second disk) as `radiopost-station-<callsign>-<YYYY-MM-DD>.rpbackup`,
//! and the folder keeps the newest [`KEPT`] of that name. The gateway checks every hour and backs
//! up once the last backup is a day old ([`hourly`]).
//!
//! The passphrase is kept in the gateway's folder (`backup.json`, its owner's alone), so the
//! nightly backup needs nobody: the station's disk holds the post office's key unsealed anyway,
//! and the seal protects the copy that leaves. It never goes into a backup, and [`state`] never
//! gives it back.

use std::io::{Cursor, Read as _, Write as _};
use std::path::{Component, Path, PathBuf};

use radiopost_postoffice::backups;
use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};

use crate::station::Settings;

/// Backups of one station kept in the folder.
pub const KEPT: usize = 7;

/// How old the last backup may be before the hourly check makes another.
pub const EVERY_S: u64 = 24 * 3600;

/// The settings' file in the gateway's folder.
const SETTINGS: &str = "backup.json";

/// A backup file's name starts with this.
const PREFIX: &str = "radiopost-station-";

/// And ends with this.
const SUFFIX: &str = ".rpbackup";

/// What `backup.json` holds.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
struct Kept {
    /// Where backups go.
    #[serde(default)]
    folder: String,
    /// The passphrase they are sealed with.
    #[serde(default)]
    passphrase: String,
    /// The last backup written: when (Unix seconds), its file and size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last: Option<Last>,
    /// The last failure, and when, cleared by a backup that goes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    failed: Option<Failed>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct Last {
    at: u64,
    file: String,
    bytes: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct Failed {
    at: u64,
    why: String,
}

fn load(dir: &Path) -> Kept {
    std::fs::read(dir.join(SETTINGS))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn save(dir: &Path, kept: &Kept) -> Result<(), String> {
    let path = dir.join(SETTINGS);
    let part = path.with_extension("part");
    let text = serde_json::to_vec_pretty(kept).map_err(|e| e.to_string())?;
    std::fs::write(&part, text).map_err(|e| format!("{}: {e}", part.display()))?;
    private(&part);
    std::fs::rename(&part, &path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Readable by its owner only.
fn private(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    let _ = path;
}

/// Whether a file of the gateway's folder, by its name there (`/` between parts), stays out of a
/// backup: logs, backups and the backup's own settings.
fn left_out(name: &str) -> bool {
    let file = name.rsplit('/').next().unwrap_or(name).to_ascii_lowercase();
    let extension = |ext: &str| {
        Path::new(&file)
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case(ext))
    };
    name.split('/').any(|part| part == "backups")
        || file == SETTINGS
        || extension("part")
        || extension("log")
        || file.contains(".log.")
}

/// The gateway folder `dir` as a zip, less what [`left_out`] names.
///
/// # Errors
///
/// A file could not be read, or `dir` holds no gateway.
pub fn archive(dir: &Path) -> Result<Vec<u8>, String> {
    if !dir.join("gateway.json").is_file() {
        return Err(format!("{} holds no gateway", dir.display()));
    }
    let mut files = Vec::new();
    gather(dir, "", &mut files)?;
    files.sort();
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .unix_permissions(0o600);
    for name in &files {
        let path = dir.join(name);
        let data = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        zip.start_file(name.as_str(), options)
            .map_err(|e| e.to_string())?;
        zip.write_all(&data).map_err(|e| e.to_string())?;
    }
    let note = format!(
        "A backup of a RadioPost station: the gateway's folder with its post office, by \
         radiopost-gateway {}.\n\
         key.hex and post-office/key.hex are the station's keys: keep this file as you would a \
         password.\n\
         Restore it in RadioPost Gateway (Restore a station from a backup), or with:\n\
         radiopost-gateway --dir DIR restore FILE\n",
        env!("CARGO_PKG_VERSION")
    );
    zip.start_file("README.txt", options.unix_permissions(0o644))
        .map_err(|e| e.to_string())?;
    zip.write_all(note.as_bytes()).map_err(|e| e.to_string())?;
    zip.finish()
        .map(Cursor::into_inner)
        .map_err(|e| e.to_string())
}

fn gather(dir: &Path, under: &str, files: &mut Vec<String>) -> Result<(), String> {
    let here = dir.join(under);
    let entries = std::fs::read_dir(&here).map_err(|e| format!("{}: {e}", here.display()))?;
    for entry in entries.flatten() {
        let Some(file) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let name = if under.is_empty() {
            file
        } else {
            format!("{under}/{file}")
        };
        if left_out(&name) {
            continue;
        }
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            gather(dir, &name, files)?;
        } else if kind.is_file() {
            files.push(name);
        }
    }
    Ok(())
}

/// Sets where backups go and, when given, the passphrase they are sealed with (kept otherwise).
///
/// # Errors
///
/// A folder that is not an absolute path, a passphrase shorter than
/// [`backups::MIN_PASSPHRASE`], or no passphrase at all yet.
pub fn set(dir: &Path, folder: &str, passphrase: Option<&str>) -> Result<(), String> {
    let folder = folder.trim();
    if !Path::new(folder).is_absolute() {
        return Err(
            "the folder for backups is a whole path (D:\\RadioPost backups, /media/stick)".into(),
        );
    }
    let mut kept = load(dir);
    if let Some(p) = passphrase.filter(|p| !p.is_empty()) {
        if p.chars().count() < backups::MIN_PASSPHRASE {
            return Err(format!(
                "a passphrase of {} characters or more",
                backups::MIN_PASSPHRASE
            ));
        }
        p.clone_into(&mut kept.passphrase);
    }
    if kept.passphrase.is_empty() {
        return Err("a passphrase for the backups".into());
    }
    folder.clone_into(&mut kept.folder);
    save(dir, &kept)
}

/// A backup now, at `now` (Unix seconds): written to the folder, the oldest beyond [`KEPT`]
/// removed. Returns the state as [`state`] gives it.
///
/// # Errors
///
/// No folder or passphrase set, the folder is not there, or the backup could not be made or
/// written. The failure is kept for [`state`].
pub fn now(dir: &Path, now: u64) -> Result<Json, String> {
    let mut kept = load(dir);
    match write(dir, &kept, now) {
        Ok(last) => {
            kept.last = Some(last);
            kept.failed = None;
            save(dir, &kept)?;
            Ok(state(dir))
        }
        Err(why) => {
            kept.failed = Some(Failed {
                at: now,
                why: why.clone(),
            });
            let _ = save(dir, &kept);
            Err(why)
        }
    }
}

fn write(dir: &Path, kept: &Kept, now: u64) -> Result<Last, String> {
    if kept.folder.is_empty() || kept.passphrase.is_empty() {
        return Err("no folder or passphrase set for backups".into());
    }
    let folder = PathBuf::from(&kept.folder);
    if !folder.is_dir() {
        return Err(format!(
            "the folder {} is not there (a USB stick taken out?)",
            folder.display()
        ));
    }
    let callsign = Settings::load(dir)?.callsign;
    let stem = format!("{PREFIX}{}-", file_safe(&callsign));
    let file = format!("{stem}{}{SUFFIX}", radiopost::forms::ymd(now / 86_400));
    let sealed = backups::seal(&archive(dir)?, &kept.passphrase)?;
    let path = folder.join(&file);
    let part = folder.join(format!("{file}.part"));
    std::fs::write(&part, &sealed).map_err(|e| format!("{}: {e}", part.display()))?;
    std::fs::rename(&part, &path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut ours: Vec<String> = std::fs::read_dir(&folder)
        .map_err(|e| e.to_string())?
        .flatten()
        .filter_map(|e| e.file_name().to_str().map(str::to_owned))
        .filter(|n| n.starts_with(&stem) && n.ends_with(SUFFIX))
        .collect();
    // the date in the name sorts as the calendar does
    ours.sort_unstable_by(|a, b| b.cmp(a));
    for old in ours.into_iter().skip(KEPT) {
        let _ = std::fs::remove_file(folder.join(old));
    }
    Ok(Last {
        at: now,
        file,
        bytes: sealed.len() as u64,
    })
}

/// A callsign as part of a file name: letters, digits and `-`.
fn file_safe(callsign: &str) -> String {
    callsign
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c.to_ascii_uppercase()
            } else {
                '-'
            }
        })
        .collect()
}

/// Whether a backup is due at `now`: a folder and passphrase are set, and the last backup is
/// [`EVERY_S`] old or more, or there is none.
#[must_use]
pub fn due(dir: &Path, now: u64) -> bool {
    let kept = load(dir);
    !kept.folder.is_empty()
        && !kept.passphrase.is_empty()
        && kept
            .last
            .is_none_or(|l| now.saturating_sub(l.at) >= EVERY_S)
}

/// The hourly check: a backup when one is due. A failure is kept for [`state`] and stops nothing.
pub fn hourly(dir: &Path, now: u64) {
    if due(dir, now) {
        let _ = self::now(dir, now);
    }
}

/// The Backups box's state: the folder, whether a passphrase is set (never the passphrase), the
/// last backup and the last failure.
#[must_use]
pub fn state(dir: &Path) -> Json {
    let kept = load(dir);
    json!({
        "folder": kept.folder,
        "passphrase_set": !kept.passphrase.is_empty(),
        "last": kept.last.map(|l| json!({
            "at": l.at,
            "file": l.file,
            "bytes": l.bytes,
            "path": Path::new(&kept.folder).join(&l.file).display().to_string(),
        })),
        "failed": kept.failed.map(|f| json!({"at": f.at, "why": f.why})),
        "every_s": EVERY_S,
        "kept": KEPT,
    })
}

/// Whether `dir` holds a gateway or a post office already, which a restore will not overwrite.
fn set_up(dir: &Path) -> bool {
    [
        "gateway.json",
        "credential.hex",
        "key.hex",
        "post-office/key.hex",
    ]
    .iter()
    .any(|f| dir.join(f).exists())
}

/// Restores the backup `file` (its bytes) into `dir`, opened with `passphrase`. Every name is
/// checked before anything is written, so a refusal writes nothing. Returns the files written.
///
/// # Errors
///
/// `dir` holds a gateway or post office already, the passphrase is wrong, or the file is not a
/// station's backup.
pub fn restore(dir: &Path, file: &[u8], passphrase: &str) -> Result<Vec<String>, String> {
    if set_up(dir) {
        return Err(format!(
            "{} holds a gateway already: a station is restored into an empty folder",
            dir.display()
        ));
    }
    let zip = backups::open(file, Some(passphrase))?;
    let mut archive =
        zip::ZipArchive::new(Cursor::new(zip)).map_err(|e| format!("not a backup: {e}"))?;
    let mut entries = Vec::new();
    for i in 0..archive.len() {
        let mut f = archive.by_index(i).map_err(|e| e.to_string())?;
        let name = f.name().to_owned();
        if f.is_dir() || name == "README.txt" {
            continue;
        }
        let inside = Path::new(&name)
            .components()
            .all(|c| matches!(c, Component::Normal(_)));
        if !inside || name.contains('\\') || left_out(&name) {
            return Err(format!("the backup names a file it may not: {name:?}"));
        }
        let mut data = Vec::new();
        f.read_to_end(&mut data).map_err(|e| e.to_string())?;
        entries.push((name, data));
    }
    for needed in ["gateway.json", "key.hex", "post-office/key.hex"] {
        if !entries.iter().any(|(n, _)| n == needed) {
            return Err(format!("not a station's backup: it holds no {needed}"));
        }
    }
    let mut written = Vec::new();
    for (name, data) in entries {
        let path = dir.join(&name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        std::fs::write(&path, &data).map_err(|e| format!("{}: {e}", path.display()))?;
        private(&path);
        written.push(name);
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logs_backups_and_the_passphrase_stay_out() {
        for name in [
            "gateway.log",
            "gateway.log.old",
            "backups/x.zip",
            "post-office/backups/radiopost-2026-12-24.zip",
            "backup.json",
            "store.json.part",
        ] {
            assert!(left_out(name), "{name}");
        }
        for name in [
            "gateway.json",
            "key.hex",
            "post-office/state.json",
            "post-office/held/abc",
            "logbook.json",
        ] {
            assert!(!left_out(name), "{name}");
        }
    }

    #[test]
    fn a_callsign_makes_a_safe_file_name() {
        assert_eq!(file_safe("n0call-10"), "N0CALL-10");
        assert_eq!(file_safe("G4ABC/P"), "G4ABC-P");
    }
}
