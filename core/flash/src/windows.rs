// SPDX-License-Identifier: MIT OR Apache-2.0
//! [`System`] on Windows: the registry through `winreg`, and what the registry does not hold
//! (devices, drives, processes, file versions) from Windows PowerShell's own commands.
//!
//! PowerShell is asked with `-EncodedCommand`, so no quoting of the script can go wrong, and
//! writes its answer as JSON to a file of Flash's own in the temp folder, deleted once read: a
//! managed laptop may run PowerShell in Constrained Language mode, where setting the console's
//! encoding is refused but `ConvertTo-Json` and `Set-Content` work. Nothing here needs admin
//! rights. The page asks for processes every second and for devices and drives often, so those
//! answers are kept a few seconds and refreshed on a thread of their own.

use std::collections::HashMap;
use std::os::windows::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Deserialize;
use winreg::RegKey;
use winreg::enums::{HKEY_CLASSES_ROOT, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

use crate::system::{
    ComClass, ComFile, Device, Drive, Installed, Known, Launch, Process, Protection, Shortcut,
    System, TypeLib,
};

/// No console window flashes up for a helper program.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// `CREATE_NEW_CONSOLE`: a console program started by Flash gets a window of its own.
const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;

const UNINSTALL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
const UNINSTALL_32: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";

/// An answer kept for a while and refreshed in the background once it is older.
struct Kept<T> {
    every: Duration,
    slot: Arc<Mutex<Option<(Instant, T)>>>,
    busy: Arc<AtomicBool>,
    fetch: fn() -> T,
}

impl<T: Clone + Send + 'static> Kept<T> {
    fn new(every: Duration, fetch: fn() -> T) -> Kept<T> {
        Kept {
            every,
            slot: Arc::new(Mutex::new(None)),
            busy: Arc::new(AtomicBool::new(false)),
            fetch,
        }
    }

    fn get(&self) -> T {
        {
            let slot = self
                .slot
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some((at, value)) = slot.as_ref() {
                if at.elapsed() > self.every && !self.busy.swap(true, Ordering::SeqCst) {
                    let (slot, busy, fetch) =
                        (Arc::clone(&self.slot), Arc::clone(&self.busy), self.fetch);
                    std::thread::spawn(move || {
                        let value = fetch();
                        *slot
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner) =
                            Some((Instant::now(), value));
                        busy.store(false, Ordering::SeqCst);
                    });
                }
                return value.clone();
            }
        }
        let value = (self.fetch)();
        *self
            .slot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) =
            Some((Instant::now(), value.clone()));
        value
    }
}

/// This computer.
pub struct Windows {
    devices: Kept<Vec<Device>>,
    drives: Kept<Vec<Drive>>,
    processes: Kept<Vec<Process>>,
    versions: Mutex<HashMap<PathBuf, Option<String>>>,
}

impl Default for Windows {
    fn default() -> Self {
        Windows::new()
    }
}

impl Windows {
    /// Asks nothing yet: each answer is fetched when first wanted.
    #[must_use]
    pub fn new() -> Windows {
        Windows {
            devices: Kept::new(Duration::from_secs(8), read_devices),
            drives: Kept::new(Duration::from_secs(3), read_drives),
            processes: Kept::new(Duration::from_secs(2), read_processes),
            versions: Mutex::new(HashMap::new()),
        }
    }
}

fn powershell_exe() -> PathBuf {
    let root =
        std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
    let exe = root.join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    if exe.is_file() {
        exe
    } else {
        PathBuf::from("powershell.exe")
    }
}

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// The script as `-EncodedCommand` takes it: UTF-16LE, then base64.
fn encoded(script: &str) -> String {
    let bytes: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, &b)| n | u32::from(b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(BASE64[((n >> (18 - 6 * i)) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// `C:\` from `C:`.
fn root_of(drive: &std::ffi::OsStr) -> PathBuf {
    let mut root = drive.to_owned();
    root.push("\\");
    PathBuf::from(root)
}

fn powershell_command(script: &str) -> Command {
    let mut command = Command::new(powershell_exe());
    command
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-EncodedCommand",
            &encoded(script),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW);
    if let Some(drive) = std::env::var_os("SystemDrive") {
        command.current_dir(root_of(&drive));
    }
    command
}

static ASKED: AtomicU32 = AtomicU32::new(0);

/// The longest a question to PowerShell may take: on a managed laptop endpoint security may
/// hold it, and a request waiting on it had left the page with nothing to show.
const ASK_LIMIT: Duration = Duration::from_secs(20);

/// What went wrong with the last question, said on the page.
static TROUBLE: Mutex<Option<String>> = Mutex::new(None);

fn say_trouble(what: Option<String>) {
    *TROUBLE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = what;
}

/// Runs a script whose answer it writes with `Set-Content -LiteralPath $env:FLASH_OUT`, and reads
/// that answer back. `env` are variables for the script (paths go this way, never in its text).
fn ask(script: &str, env: &[(&str, &str)]) -> Option<String> {
    let n = ASKED.fetch_add(1, Ordering::SeqCst);
    let out = std::env::temp_dir().join(format!("radiopost-flash-{}-{n}.json", std::process::id()));
    let full = format!(
        "$ErrorActionPreference = 'SilentlyContinue'\n& {{\n{script}\n}} | Set-Content -LiteralPath $env:FLASH_OUT -Encoding UTF8"
    );
    let mut command = powershell_command(&full);
    command.env("FLASH_OUT", &out);
    for (k, v) in env {
        command.env(k, v);
    }
    let finished = match command.spawn() {
        Ok(mut child) => {
            let began = Instant::now();
            loop {
                match child.try_wait() {
                    Ok(Some(_)) => break Ok(()),
                    Ok(None) if began.elapsed() < ASK_LIMIT => {
                        std::thread::sleep(Duration::from_millis(50));
                    }
                    Ok(None) => {
                        let _ = child.kill();
                        let _ = child.wait();
                        break Err(format!(
                            "PowerShell gave no answer in {} s (security software on this computer may be holding it)",
                            ASK_LIMIT.as_secs()
                        ));
                    }
                    Err(e) => break Err(format!("PowerShell could not be watched: {e}")),
                }
            }
        }
        Err(e) => Err(format!("Windows did not start PowerShell: {e}")),
    };
    let text = std::fs::read(&out).ok();
    let _ = std::fs::remove_file(&out);
    if let Err(e) = finished {
        say_trouble(Some(e));
        return None;
    }
    if text.is_none() {
        say_trouble(Some(
            "PowerShell ran but wrote no answer (it may be blocked or restricted here)".into(),
        ));
        return None;
    }
    say_trouble(None);
    let text = String::from_utf8_lossy(&text?).into_owned();
    Some(text.trim_start_matches('\u{feff}').trim().to_owned())
}

/// A JSON answer that is one object or a list of them (PowerShell writes a list of one as the
/// object).
fn list<T: for<'de> Deserialize<'de>>(text: Option<String>) -> Vec<T> {
    let Some(text) = text.filter(|t| !t.is_empty()) else {
        return Vec::new();
    };
    serde_json::from_str::<Vec<T>>(&text)
        .or_else(|_| serde_json::from_str::<T>(&text).map(|one| vec![one]))
        .unwrap_or_default()
}

#[derive(Deserialize)]
struct RawDevice {
    id: String,
    #[serde(default)]
    class: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    parent: Option<String>,
    #[serde(default)]
    ok: bool,
}

fn read_devices() -> Vec<Device> {
    let script = r"
$d = @(Get-PnpDevice -PresentOnly | Where-Object {
    $_.InstanceId -like 'USB*' -or $_.InstanceId -like 'SWD\MMDEVAPI*' -or $_.InstanceId -like 'FTDIBUS*' -or
    $_.Class -eq 'Ports' -or $_.Class -eq 'MEDIA' -or $_.Class -eq 'AudioEndpoint' })
$p = @{}
if ($d.Count -gt 0) {
    Get-PnpDeviceProperty -InstanceId $d.InstanceId -KeyName DEVPKEY_Device_Parent | ForEach-Object { $p[$_.InstanceId] = [string]$_.Data }
}
$out = foreach ($x in $d) {
    [pscustomobject]@{ id = [string]$x.InstanceId; class = [string]$x.Class; name = [string]$x.FriendlyName;
        parent = $p[$x.InstanceId]; ok = ([string]$x.Status -eq 'OK') }
}
ConvertTo-Json -InputObject @($out) -Compress";
    list::<RawDevice>(ask(script, &[]))
        .into_iter()
        .map(|d| Device {
            id: d.id,
            class: d.class.unwrap_or_default(),
            name: d.name.unwrap_or_default(),
            parent: d.parent.filter(|p| !p.is_empty()),
            ok: d.ok,
        })
        .collect()
}

#[derive(Deserialize)]
struct RawDrive {
    root: String,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    removable: bool,
    #[serde(default)]
    free: Option<u64>,
    #[serde(default)]
    size: Option<u64>,
    #[serde(default)]
    bitlocker: Option<i64>,
}

/// Explorer's `System.Volume.BitLockerProtection`: 1 on, 3 encrypting, 5 suspended (encrypted,
/// key in the clear until resumed: treated as on, Windows' own icon shows it so), 6 locked, 2, 4
/// and 8 off or on the way there.
fn protection(value: Option<i64>) -> Protection {
    match value {
        Some(1 | 3 | 5) => Protection::On,
        Some(6) => Protection::Locked,
        Some(2 | 4 | 8) => Protection::Off,
        _ => Protection::Unknown,
    }
}

fn read_drives() -> Vec<Drive> {
    let script = r"
$sh = $null
try { $sh = New-Object -ComObject Shell.Application } catch { }
$out = foreach ($v in Get-CimInstance Win32_LogicalDisk) {
    $b = $null
    if ($sh) { try { $b = $sh.NameSpace($v.DeviceID + '\').Self.ExtendedProperty('System.Volume.BitLockerProtection') } catch { } }
    [pscustomobject]@{ root = $v.DeviceID + '\'; label = [string]$v.VolumeName; removable = ($v.DriveType -eq 2);
        free = $v.FreeSpace; size = $v.Size; bitlocker = $b }
}
ConvertTo-Json -InputObject @($out) -Compress";
    list::<RawDrive>(ask(script, &[]))
        .into_iter()
        .map(|d| {
            let protection = protection(d.bitlocker);
            Drive {
                root: PathBuf::from(d.root),
                label: d.label.unwrap_or_default(),
                removable: d.removable,
                free: d.free.filter(|_| protection != Protection::Locked),
                size: d.size.filter(|_| protection != Protection::Locked),
                protection,
            }
        })
        .collect()
}

#[derive(Deserialize)]
struct RawShortcut {
    name: String,
    #[serde(default)]
    target: String,
    #[serde(default)]
    args: String,
}

fn read_shortcuts() -> Vec<Shortcut> {
    let script = r"
$sh = New-Object -ComObject WScript.Shell
$dirs = foreach ($n in 'Desktop', 'CommonDesktopDirectory', 'Programs', 'CommonPrograms') { [Environment]::GetFolderPath($n) }
$out = foreach ($d in $dirs) {
  if ($d -and (Test-Path -LiteralPath $d)) {
    foreach ($f in Get-ChildItem -LiteralPath $d -Filter *.lnk -Recurse -ErrorAction SilentlyContinue) {
      $l = $sh.CreateShortcut($f.FullName)
      [pscustomobject]@{ name = $f.BaseName; target = [string]$l.TargetPath; args = [string]$l.Arguments }
    }
  }
}
ConvertTo-Json -InputObject @($out) -Compress";
    list::<RawShortcut>(ask(script, &[]))
        .into_iter()
        .filter(|s| !s.target.is_empty())
        .map(|s| Shortcut {
            name: s.name,
            target: PathBuf::from(s.target),
            args: s.args,
        })
        .collect()
}

#[derive(Deserialize)]
struct RawProcess {
    pid: u32,
    path: String,
}

fn read_processes() -> Vec<Process> {
    let script = r"
$out = foreach ($x in Get-Process) { if ($x.Path) { [pscustomobject]@{ pid = $x.Id; path = [string]$x.Path } } }
ConvertTo-Json -InputObject @($out) -Compress";
    list::<RawProcess>(ask(script, &[]))
        .into_iter()
        .map(|p| Process {
            pid: p.pid,
            path: PathBuf::from(p.path),
        })
        .collect()
}

/// `%SystemRoot%\x` with the variables this process has.
fn expand(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(a) = rest.find('%') {
        let Some(b) = rest[a + 1..].find('%') else {
            break;
        };
        let name = &rest[a + 1..a + 1 + b];
        out.push_str(&rest[..a]);
        match std::env::var(name) {
            Ok(v) if !name.is_empty() => out.push_str(&v),
            _ => out.push_str(&rest[a..=a + 1 + b]),
        }
        rest = &rest[a + 2 + b..];
    }
    out.push_str(rest);
    out
}

/// A registry path value as a path: quotes, arguments after the program and an icon's `,0` cut.
fn path_value(text: &str) -> Option<PathBuf> {
    let t = text.trim();
    let t = if let Some(inner) = t.strip_prefix('"') {
        inner.split('"').next().unwrap_or_default()
    } else {
        t.split(',').next().unwrap_or_default()
    };
    let t = expand(t.trim());
    (!t.is_empty()).then(|| PathBuf::from(t))
}

fn string(key: &RegKey, name: &str) -> Option<String> {
    key.get_value::<String, _>(name)
        .ok()
        .filter(|s| !s.trim().is_empty())
}

fn file_name_upper(path: &str) -> String {
    path.trim()
        .trim_matches('"')
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase()
}

fn typelib(classes_root: &RegKey, id: &str, file: &str) -> Option<TypeLib> {
    for root in ["TypeLib", r"WOW6432Node\TypeLib"] {
        let Ok(lib) = classes_root.open_subkey(format!(r"{root}\{id}")) else {
            continue;
        };
        for version in lib.enum_keys().filter_map(Result::ok) {
            let Ok(win32) = lib.open_subkey(format!(r"{version}\0\win32")) else {
                continue;
            };
            let Some(path) = string(&win32, "") else {
                continue;
            };
            if file_name_upper(&path) != file {
                continue;
            }
            let flags = lib
                .open_subkey(format!(r"{version}\FLAGS"))
                .ok()
                .and_then(|f| string(&f, ""))
                .and_then(|t| t.trim().parse().ok())
                .unwrap_or(0);
            return Some(TypeLib {
                id: id.to_owned(),
                version,
                flags,
            });
        }
    }
    None
}

impl System for Windows {
    fn installed(&self) -> Vec<Installed> {
        let mut out = Vec::new();
        let places = [
            (HKEY_LOCAL_MACHINE, UNINSTALL),
            (HKEY_LOCAL_MACHINE, UNINSTALL_32),
            (HKEY_CURRENT_USER, UNINSTALL),
        ];
        for (hive, path) in places {
            let Ok(list) = RegKey::predef(hive).open_subkey(path) else {
                continue;
            };
            for name in list.enum_keys().filter_map(Result::ok) {
                let Ok(entry) = list.open_subkey(&name) else {
                    continue;
                };
                let Some(display) = string(&entry, "DisplayName") else {
                    continue;
                };
                out.push(Installed {
                    name: display,
                    version: string(&entry, "DisplayVersion"),
                    location: string(&entry, "InstallLocation").and_then(|l| path_value(&l)),
                    icon: string(&entry, "DisplayIcon").and_then(|l| path_value(&l)),
                });
            }
        }
        out
    }

    fn folder(&self, known: Known) -> Option<PathBuf> {
        let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
        match known {
            Known::LocalAppData => var("LOCALAPPDATA"),
            Known::AppData => var("APPDATA"),
            Known::ProgramData => var("ProgramData"),
            Known::ProgramFiles => var("ProgramW6432").or_else(|| var("ProgramFiles")),
            Known::ProgramFilesX86 => var("ProgramFiles(x86)"),
            Known::Profile => var("USERPROFILE"),
            Known::SystemRoot => std::env::var_os("SystemDrive").map(|d| root_of(&d)),
        }
    }

    fn shortcuts(&self) -> Vec<Shortcut> {
        read_shortcuts()
    }

    fn devices(&self) -> Vec<Device> {
        self.devices.get()
    }

    fn drives(&self) -> Vec<Drive> {
        self.drives.get()
    }

    fn edition(&self) -> String {
        let Ok(key) = RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
        else {
            return String::new();
        };
        let mut name = string(&key, "ProductName").unwrap_or_else(|| "Windows".into());
        // Windows 11 still calls itself Windows 10 here; its build number tells them apart
        let build: u32 = string(&key, "CurrentBuildNumber")
            .and_then(|b| b.parse().ok())
            .unwrap_or(0);
        if build >= 22_000 {
            name = name.replace("Windows 10", "Windows 11");
        }
        // the Home edition's ID is Core (CoreSingleLanguage, CoreN, …)
        let id = string(&key, "EditionID").unwrap_or_default();
        if id.starts_with("Core") && !name.to_ascii_lowercase().contains("home") {
            name.push_str(" Home");
        }
        name
    }

    fn computer(&self) -> String {
        std::env::var("COMPUTERNAME").unwrap_or_default()
    }

    fn file_version(&self, exe: &Path) -> Option<String> {
        let mut versions = self
            .versions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(v) = versions.get(exe) {
            return v.clone();
        }
        let path = exe.to_string_lossy();
        let version = ask(
            "(Get-Item -LiteralPath $env:FLASH_PATH).VersionInfo.ProductVersion",
            &[("FLASH_PATH", &path)],
        )
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty());
        versions.insert(exe.to_owned(), version.clone());
        version
    }

    fn processes(&self) -> Vec<Process> {
        self.processes.get()
    }

    fn start(&self, launch: &Launch) -> Result<u32, String> {
        let child = Command::new(&launch.exe)
            .args(&launch.args)
            .current_dir(&launch.dir)
            .envs(launch.env.iter().map(|(k, v)| (k, v)))
            // A console program (Graywolf) gets a console of its own and writes to it. Flash
            // has no console, so the handles it passes on are empty, and Windows gives such a
            // program its new console's handles in their place. Handles to NUL, as passed
            // before, left Graywolf's window blank (2026-12-19). A program with a window
            // ignores both.
            .creation_flags(CREATE_NEW_CONSOLE)
            .spawn()
            .map_err(|e| format!("Windows did not start {}: {e}", launch.exe.display()))?;
        let pid = child.id();
        // the program outlives this handle; Flash finds it again among the processes
        drop(child);
        // a program just started is in the next list of processes, not the one kept
        *self
            .processes
            .slot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        Ok(pid)
    }

    fn open_page(&self, url: &str) -> Result<(), String> {
        // File Explorer hands a web address to the browser Windows has for it
        Command::new("explorer.exe")
            .arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("could not open {url}: {e}"))
    }

    fn ask_to_close(&self, pid: u32) -> Result<(), String> {
        // taskkill without /F sends the window a close, as its close box does: the program
        // saves its settings, and may ask its own questions first
        let status = Command::new("taskkill")
            .args(["/PID", &pid.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|e| format!("could not ask it to close: {e}"))?;
        *self
            .processes
            .slot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        if status.success() {
            Ok(())
        } else {
            Err(format!("Windows would not ask process {pid} to close"))
        }
    }

    fn com_files(&self, names: &[String]) -> Vec<ComFile> {
        let classes_root = RegKey::predef(HKEY_CLASSES_ROOT);
        let Ok(clsids) = classes_root
            .open_subkey(r"WOW6432Node\CLSID")
            .or_else(|_| classes_root.open_subkey("CLSID"))
        else {
            return Vec::new();
        };
        let mut files: Vec<ComFile> = Vec::new();
        for id in clsids.enum_keys().filter_map(Result::ok) {
            // some keys refuse a normal user; those are skipped
            let Ok(server) = clsids.open_subkey(format!(r"{id}\InprocServer32")) else {
                continue;
            };
            let Some(path) = string(&server, "") else {
                continue;
            };
            let file = file_name_upper(&path);
            if !names.contains(&file) {
                continue;
            }
            let sub = |name: &str| clsids.open_subkey(format!(r"{id}\{name}")).ok();
            let progid = sub("ProgID").and_then(|k| string(&k, ""));
            let progid_owner = progid
                .as_ref()
                .and_then(|p| classes_root.open_subkey(format!(r"{p}\CLSID")).ok())
                .and_then(|k| string(&k, ""));
            let class = ComClass {
                clsid: id.clone(),
                progid,
                progid_owner,
                threading: string(&server, "ThreadingModel"),
                typelib: sub("TypeLib").and_then(|k| string(&k, "")),
                control: sub("Control").is_some(),
            };
            let at = if let Some(i) = files.iter().position(|f| f.name == file) {
                i
            } else {
                files.push(ComFile {
                    name: file.clone(),
                    path: path_value(&path).unwrap_or_default(),
                    classes: Vec::new(),
                    typelibs: Vec::new(),
                });
                files.len() - 1
            };
            let entry = &mut files[at];
            if let Some(lib) = &class.typelib {
                if !entry.typelibs.iter().any(|t| &t.id == lib) {
                    if let Some(t) = typelib(&classes_root, lib, &file) {
                        entry.typelibs.push(t);
                    }
                }
            }
            entry.classes.push(class);
        }
        files
    }

    fn open_bitlocker(&self, _root: &Path) -> Result<(), String> {
        // Manage BitLocker lists every drive with its own Turn on BitLocker
        Command::new("control.exe")
            .args(["/name", "Microsoft.BitLockerDriveEncryption"])
            .spawn()
            .map(drop)
            .map_err(|e| format!("could not open Manage BitLocker: {e}"))
    }

    fn trouble(&self) -> Option<String> {
        TROUBLE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    fn eject_after_exit(&self, root: &Path) -> Result<(), String> {
        let letter = crate::rewrite::letter_of(root).ok_or("not a drive")?;
        // a helper outside the stick waits for Flash to close, then asks Explorer to eject it, as
        // the drive's own Eject does
        let script = format!(
            "Start-Sleep -Seconds 5\n(New-Object -ComObject Shell.Application).Namespace(17).ParseName('{letter}:').InvokeVerb('Eject')"
        );
        powershell_command(&script)
            .spawn()
            .map(drop)
            .map_err(|e| format!("could not arrange the eject: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_is_encoded_as_powershell_reads_it() {
        // PowerShell's own: [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes('dir'))
        assert_eq!(encoded("dir"), "ZABpAHIA");
        assert_eq!(encoded("ab"), "YQBiAA==");
    }

    #[test]
    fn registry_paths_are_read_as_paths() {
        assert_eq!(
            path_value("\"C:\\VARA\\VARA.exe\",0"),
            Some(PathBuf::from("C:\\VARA\\VARA.exe"))
        );
        assert_eq!(
            path_value("C:\\VarAC\\VarAC.exe,0"),
            Some(PathBuf::from("C:\\VarAC\\VarAC.exe"))
        );
        assert_eq!(
            file_name_upper("\"C:\\Windows\\SysWOW64\\mswinsck.ocx\""),
            "MSWINSCK.OCX"
        );
    }
}
