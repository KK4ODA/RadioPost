// SPDX-License-Identifier: MIT OR Apache-2.0
//! What Flash asks of Windows, behind one trait: the programs installed, the known folders, the
//! devices present, the drives, the processes running, and starting and closing a program.
//!
//! [`crate::windows::Windows`] answers from the registry and from Windows PowerShell's own
//! commands; [`Fake`] answers from a JSON file, for the tests and for running the panel on another
//! system. Files themselves are read and written with the standard library in both, so the tests
//! work on real folders.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

/// A program in Windows' uninstall list (the machine's, its 32-bit view, and the user's).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Installed {
    /// `DisplayName`.
    pub name: String,
    /// `DisplayVersion`, as the installer wrote it.
    #[serde(default)]
    pub version: Option<String>,
    /// `InstallLocation`, when the installer wrote one.
    #[serde(default)]
    pub location: Option<PathBuf>,
    /// `DisplayIcon`, which names the program file for many installers that leave the location
    /// out.
    #[serde(default)]
    pub icon: Option<PathBuf>,
}

/// A shortcut on the desktop or in the Start menu.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shortcut {
    /// The shortcut's own name, less `.lnk`.
    pub name: String,
    /// The program it starts.
    pub target: PathBuf,
    /// What it starts it with.
    #[serde(default)]
    pub args: String,
}

/// A device Windows has present, as Device Manager lists it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    /// The instance ID (`USB\VID_10C4&PID_EA60\0001`, `SWD\MMDEVAPI\{0.0.1.00000000}.{…}`).
    pub id: String,
    /// The setup class (`Ports`, `AudioEndpoint`, `MEDIA`, `USB`, …).
    #[serde(default)]
    pub class: String,
    /// The friendly name (`Silicon Labs CP210x USB to UART Bridge (COM9)`).
    #[serde(default)]
    pub name: String,
    /// The parent's instance ID.
    #[serde(default)]
    pub parent: Option<String>,
    /// Whether its driver started (`OK`); a device with none reads `Error` or `Unknown`.
    #[serde(default = "ok")]
    pub ok: bool,
}

fn ok() -> bool {
    true
}

/// Whether BitLocker protects a drive.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Protection {
    /// On, or still encrypting (what is copied is encrypted as it is written).
    On,
    /// Off.
    Off,
    /// Locked: BitLocker protects it and it is not unlocked yet.
    Locked,
    /// Windows did not say (a Home edition, or a drive it cannot protect).
    #[default]
    Unknown,
}

/// A drive the stick may be.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Drive {
    /// Its root, `E:\`.
    pub root: PathBuf,
    /// Its label.
    #[serde(default)]
    pub label: String,
    /// Whether Windows calls it removable.
    #[serde(default)]
    pub removable: bool,
    /// Bytes free; none while locked.
    #[serde(default)]
    pub free: Option<u64>,
    /// Bytes in all; none while locked.
    #[serde(default)]
    pub size: Option<u64>,
    /// BitLocker.
    #[serde(default)]
    pub protection: Protection,
}

/// A process running, with the program it runs when Windows tells this user.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Process {
    /// Its process ID.
    pub pid: u32,
    /// The program file.
    pub path: PathBuf,
}

/// A COM class a program's control registered (the `CLSID` key's parts Flash reads).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComClass {
    /// `{…}`.
    pub clsid: String,
    /// `ProgID`, when it has one.
    #[serde(default)]
    pub progid: Option<String>,
    /// The class `HKCR\<progid>\CLSID` names: a ProgID goes in a manifest only on that class.
    #[serde(default)]
    pub progid_owner: Option<String>,
    /// `ThreadingModel`; `Apartment` when unsaid.
    #[serde(default)]
    pub threading: Option<String>,
    /// Its type library.
    #[serde(default)]
    pub typelib: Option<String>,
    /// Whether it is an ActiveX control (a `Control` key).
    #[serde(default)]
    pub control: bool,
}

/// A type library a control's file registered.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TypeLib {
    /// `{…}`.
    pub id: String,
    /// Its version key (`1.2`).
    pub version: String,
    /// Its `FLAGS`, as a number.
    #[serde(default)]
    pub flags: u32,
}

/// A control's file and what it registered on this computer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComFile {
    /// The file's name, upper case (`MSWINSCK.OCX`).
    pub name: String,
    /// Where it is registered from (`C:\Windows\SysWOW64\MSWINSCK.OCX`).
    pub path: PathBuf,
    /// Its classes.
    pub classes: Vec<ComClass>,
    /// Its type libraries.
    pub typelibs: Vec<TypeLib>,
}

/// A folder Windows names for the user or the machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Known {
    /// `%LOCALAPPDATA%`.
    LocalAppData,
    /// `%APPDATA%`.
    AppData,
    /// `%ProgramData%`.
    ProgramData,
    /// `%ProgramFiles%`.
    ProgramFiles,
    /// `%ProgramFiles(x86)%`.
    ProgramFilesX86,
    /// `%USERPROFILE%`.
    Profile,
    /// The system drive's root, `C:\`.
    SystemRoot,
}

/// A program to start.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Launch {
    /// The program file.
    pub exe: PathBuf,
    /// Its arguments.
    pub args: Vec<String>,
    /// The folder it starts in.
    pub dir: PathBuf,
    /// Environment variables set for it alone.
    pub env: Vec<(String, String)>,
}

/// What Flash asks of the computer it runs on.
pub trait System: Send + Sync {
    /// The uninstall list.
    fn installed(&self) -> Vec<Installed>;
    /// A known folder.
    fn folder(&self, known: Known) -> Option<PathBuf>;
    /// The shortcuts on the desktop and in the Start menu, the user's and everyone's.
    fn shortcuts(&self) -> Vec<Shortcut>;
    /// The devices present.
    fn devices(&self) -> Vec<Device>;
    /// The drives a stick may be (removable ones, and the one Flash runs from).
    fn drives(&self) -> Vec<Drive>;
    /// The Windows edition's name (`Windows 11 Pro`).
    fn edition(&self) -> String;
    /// The computer's name.
    fn computer(&self) -> String;
    /// A program file's product version.
    fn file_version(&self, exe: &Path) -> Option<String>;
    /// The processes this user can see.
    fn processes(&self) -> Vec<Process>;
    /// Starts a program; its process ID.
    ///
    /// # Errors
    ///
    /// Windows refused to start it (a security agent, a missing file).
    fn start(&self, launch: &Launch) -> Result<u32, String>;
    /// Asks a process to close, as its window's close box does.
    ///
    /// # Errors
    ///
    /// The request could not be made.
    fn ask_to_close(&self, pid: u32) -> Result<(), String>;
    /// Opens a web page in the laptop's browser.
    ///
    /// # Errors
    ///
    /// It could not be opened.
    fn open_page(&self, url: &str) -> Result<(), String>;
    /// What this computer registered for the control files named (upper case): the files it
    /// registered, with their classes. A name it did not register is left out.
    fn com_files(&self, names: &[String]) -> Vec<ComFile>;
    /// Opens Windows' own Turn on BitLocker for a drive.
    ///
    /// # Errors
    ///
    /// It could not be opened.
    fn open_bitlocker(&self, root: &Path) -> Result<(), String>;
    /// Ejects a drive once this program has closed (Flash runs from the drive it ejects).
    ///
    /// # Errors
    ///
    /// It could not be arranged.
    fn eject_after_exit(&self, root: &Path) -> Result<(), String>;
    /// What went wrong the last time this computer was asked something (PowerShell refused or
    /// gave no answer in time), for the page to say; none once an answer came again.
    fn trouble(&self) -> Option<String> {
        None
    }
}

/// A computer described in JSON: for the tests, and for showing the panel on another system.
#[derive(Debug, Default, Deserialize)]
pub struct Fake {
    /// The uninstall list.
    #[serde(default)]
    pub installed: Vec<Installed>,
    /// `%LOCALAPPDATA%` and the others, by their variable's name.
    #[serde(default)]
    pub folders: std::collections::BTreeMap<String, PathBuf>,
    /// Devices present.
    #[serde(default)]
    pub devices: Vec<Device>,
    /// Drives.
    #[serde(default)]
    pub drives: Vec<Drive>,
    /// The edition.
    #[serde(default)]
    pub edition: String,
    /// The computer's name.
    #[serde(default)]
    pub computer: String,
    /// Program files' versions, by path.
    #[serde(default)]
    pub versions: std::collections::BTreeMap<PathBuf, String>,
    /// Control files registered.
    #[serde(default)]
    pub com: Vec<ComFile>,
    /// Shortcuts.
    #[serde(default)]
    pub shortcuts: Vec<Shortcut>,
    /// What it was asked to start and close, and what runs.
    #[serde(skip)]
    pub log: Mutex<FakeLog>,
}

/// What a [`Fake`] was asked.
#[derive(Debug, Default)]
pub struct FakeLog {
    /// Programs started, in order.
    pub started: Vec<Launch>,
    /// Processes running (started and not yet closed).
    pub running: Vec<Process>,
    /// Processes asked to close.
    pub closed: Vec<u32>,
    /// Processes that do not close when asked.
    pub stubborn: Vec<u32>,
    /// Web pages opened in the browser.
    pub pages: Vec<String>,
}

impl Fake {
    /// Reads one from JSON.
    ///
    /// # Errors
    ///
    /// The JSON does not describe a computer.
    pub fn from_json(text: &str) -> Result<Fake, String> {
        serde_json::from_str(text).map_err(|e| format!("not a computer's description: {e}"))
    }
}

impl System for Fake {
    fn installed(&self) -> Vec<Installed> {
        self.installed.clone()
    }

    fn folder(&self, known: Known) -> Option<PathBuf> {
        let name = match known {
            Known::LocalAppData => "LOCALAPPDATA",
            Known::AppData => "APPDATA",
            Known::ProgramData => "ProgramData",
            Known::ProgramFiles => "ProgramFiles",
            Known::ProgramFilesX86 => "ProgramFiles(x86)",
            Known::Profile => "USERPROFILE",
            Known::SystemRoot => "SystemDrive",
        };
        self.folders.get(name).cloned()
    }

    fn shortcuts(&self) -> Vec<Shortcut> {
        self.shortcuts.clone()
    }

    fn devices(&self) -> Vec<Device> {
        self.devices.clone()
    }

    fn drives(&self) -> Vec<Drive> {
        self.drives.clone()
    }

    fn edition(&self) -> String {
        self.edition.clone()
    }

    fn computer(&self) -> String {
        self.computer.clone()
    }

    fn file_version(&self, exe: &Path) -> Option<String> {
        self.versions.get(exe).cloned()
    }

    fn processes(&self) -> Vec<Process> {
        self.log.lock().expect("the fake's log").running.clone()
    }

    fn start(&self, launch: &Launch) -> Result<u32, String> {
        if !launch.exe.is_file() {
            return Err(format!("{} is not there", launch.exe.display()));
        }
        let mut log = self.log.lock().expect("the fake's log");
        let pid = 1000 + u32::try_from(log.started.len()).unwrap_or(0);
        log.started.push(launch.clone());
        log.running.push(Process {
            pid,
            path: launch.exe.clone(),
        });
        Ok(pid)
    }

    fn ask_to_close(&self, pid: u32) -> Result<(), String> {
        let mut log = self.log.lock().expect("the fake's log");
        log.closed.push(pid);
        if !log.stubborn.contains(&pid) {
            log.running.retain(|p| p.pid != pid);
        }
        Ok(())
    }

    fn open_page(&self, url: &str) -> Result<(), String> {
        self.log
            .lock()
            .expect("the fake's log")
            .pages
            .push(url.to_owned());
        Ok(())
    }

    fn com_files(&self, names: &[String]) -> Vec<ComFile> {
        self.com
            .iter()
            .filter(|f| names.contains(&f.name))
            .cloned()
            .collect()
    }

    fn open_bitlocker(&self, _root: &Path) -> Result<(), String> {
        Ok(())
    }

    fn eject_after_exit(&self, _root: &Path) -> Result<(), String> {
        Ok(())
    }
}
