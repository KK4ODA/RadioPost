// SPDX-License-Identifier: MIT OR Apache-2.0
//! Visual Basic 6 programs (VARA HF, VARA FM) on a laptop that never registered their controls.
//!
//! A VB6 program loads its ActiveX controls by class ID, which Windows looks up in the registry;
//! registering them takes admin rights. Windows also reads a manifest beside the program
//! (`VARA.exe.manifest`) that names each control's file and classes ("registration-free COM"),
//! and then loads them from the program's own folder. Flash copies each control the program
//! names, from where the home computer registered it, beside the program, and writes that
//! manifest from what the home computer's registry says of them. The bench of 2026-12-17 found
//! the rule that keeps Windows from refusing it: a ProgID may appear once, so it goes only on the
//! class that `HKCR\<ProgID>\CLSID` names.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::Path;

use crate::system::{ComFile, System};

/// The control files a program names: `*.ocx` in its program file (as ASCII or UTF-16), and the
/// `.ocx` and `.dll` files its installer put in an `OCX` folder beside it. Upper case, sorted.
#[must_use]
pub fn control_names(exe: &[u8], ocx_folder: &[String]) -> Vec<String> {
    let mut names: BTreeSet<String> = BTreeSet::new();
    let ascii: String = exe
        .iter()
        .map(|&b| if b.is_ascii() { char::from(b) } else { '\0' })
        .collect();
    let wide: String = exe
        .chunks_exact(2)
        .map(|c| {
            if c[1] == 0 && c[0].is_ascii() {
                char::from(c[0])
            } else {
                '\0'
            }
        })
        .collect();
    let odd: String = exe
        .get(1..)
        .unwrap_or_default()
        .chunks_exact(2)
        .map(|c| {
            if c[1] == 0 && c[0].is_ascii() {
                char::from(c[0])
            } else {
                '\0'
            }
        })
        .collect();
    for text in [ascii, wide, odd] {
        let upper = text.to_ascii_uppercase();
        let mut from = 0;
        while let Some(at) = upper[from..].find(".OCX") {
            let end = from + at;
            let start = upper[..end]
                .rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .map_or(0, |i| i + 1);
            if end > start {
                names.insert(format!("{}.OCX", &upper[start..end]));
            }
            from = end + 4;
        }
    }
    for n in ocx_folder {
        let ext = Path::new(n).extension().unwrap_or_default();
        if ext.eq_ignore_ascii_case("ocx") || ext.eq_ignore_ascii_case("dll") {
            names.insert(n.to_ascii_uppercase());
        }
    }
    names.into_iter().collect()
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn flags(n: u32) -> String {
    [
        (1, "restricted"),
        (2, "control"),
        (4, "hidden"),
        (8, "hasdiskimage"),
    ]
    .iter()
    .filter(|(bit, _)| n & bit != 0)
    .map(|(_, name)| *name)
    .collect::<Vec<_>>()
    .join(",")
}

/// The manifest for a program whose controls are `files`.
#[must_use]
pub fn manifest(files: &[ComFile]) -> String {
    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n");
    out.push_str(
        "<!-- Written by RadioPost Flash. Registration-free COM: the controls below load from this folder. -->\r\n",
    );
    out.push_str(
        "<assembly xmlns=\"urn:schemas-microsoft-com:asm.v1\" manifestVersion=\"1.0\">\r\n",
    );
    out.push_str("  <assemblyIdentity type=\"win32\" name=\"RadioPostFlash.Portable\" version=\"1.0.0.0\"/>\r\n");
    let mut progids: BTreeSet<String> = BTreeSet::new();
    for f in files {
        let _ = write!(out, "  <file name=\"{}\">\r\n", escape(&f.name));
        for t in &f.typelibs {
            let fl = flags(t.flags);
            let fl = if fl.is_empty() {
                String::new()
            } else {
                format!(" flags=\"{fl}\"")
            };
            let _ = write!(
                out,
                "    <typelib tlbid=\"{}\" version=\"{}\" helpdir=\"\"{fl}/>\r\n",
                escape(&t.id),
                escape(&t.version)
            );
        }
        for c in &f.classes {
            let threading = c
                .threading
                .as_deref()
                .filter(|t| !t.is_empty())
                .unwrap_or("Apartment");
            let _ = write!(
                out,
                "    <comClass clsid=\"{}\" threadingModel=\"{}\"",
                escape(&c.clsid),
                escape(threading)
            );
            if let Some(t) = c.typelib.as_deref().filter(|t| !t.is_empty()) {
                let _ = write!(out, " tlbid=\"{}\"", escape(t));
            }
            let owns = c
                .progid_owner
                .as_deref()
                .is_some_and(|o| o.eq_ignore_ascii_case(&c.clsid));
            if let Some(p) = c.progid.as_deref().filter(|p| !p.is_empty())
                && owns
                && progids.insert(p.to_ascii_lowercase())
            {
                let _ = write!(out, " progid=\"{}\"", escape(p));
            }
            if c.control {
                out.push_str(
                    " miscStatus=\"\" miscStatusContent=\"recomposeonresize,cantlinkinside,insideout,activatewhenvisible,setclientsitefirst\"",
                );
            }
            out.push_str("/>\r\n");
        }
        out.push_str("  </file>\r\n");
    }
    out.push_str("</assembly>\r\n");
    out
}

/// Makes a VB6 program on the stick run unregistered: its controls copied beside it from where
/// the home computer registered them (or from its own `OCX` folder), and its manifest.
///
/// # Errors
///
/// A control could not be found or copied, or the manifest could not be written.
pub fn travel(system: &dyn System, exe: &Path) -> Result<(), String> {
    let dir = exe.parent().ok_or("no folder")?;
    let bytes = std::fs::read(exe).map_err(|e| format!("{}: {e}", exe.display()))?;
    let ocx_dir = dir.join("OCX");
    let in_ocx: Vec<String> = std::fs::read_dir(&ocx_dir)
        .map(|r| {
            r.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    let names = control_names(&bytes, &in_ocx);
    if names.is_empty() {
        return Ok(());
    }
    let files = system.com_files(&names);
    let mut missing = Vec::new();
    for f in &files {
        let dst = dir.join(&f.name);
        if dst.is_file() {
            continue;
        }
        let from_ocx = in_ocx
            .iter()
            .find(|n| n.eq_ignore_ascii_case(&f.name))
            .map(|n| ocx_dir.join(n));
        let copied = std::fs::copy(&f.path, &dst)
            .or_else(|e| from_ocx.as_ref().map_or(Err(e), |o| std::fs::copy(o, &dst)));
        if copied.is_err() {
            missing.push(f.name.clone());
        }
    }
    if !missing.is_empty() {
        return Err(format!(
            "these controls could not be copied: {}",
            missing.join(", ")
        ));
    }
    if files.is_empty() {
        return Ok(());
    }
    let mut path = exe.as_os_str().to_owned();
    path.push(".manifest");
    crate::rewrite::write_whole(Path::new(&path), manifest(&files).as_bytes())
        .map_err(|e| format!("the manifest: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::{ComClass, TypeLib};

    #[test]
    fn controls_are_read_from_the_program_file() {
        let mut exe = b"MZ\0\0junk MSWINSCK.OCX\0more mscomctl.ocx\0".to_vec();
        for u in "C:\\Windows\\SysWOW64\\MSCHRT20.OCX".encode_utf16() {
            exe.extend_from_slice(&u.to_le_bytes());
        }
        let names = control_names(&exe, &["MSSTDFMT.DLL".into(), "readme.txt".into()]);
        assert_eq!(
            names,
            [
                "MSCHRT20.OCX",
                "MSCOMCTL.OCX",
                "MSSTDFMT.DLL",
                "MSWINSCK.OCX"
            ]
        );
    }

    #[test]
    fn a_progid_goes_once_on_the_class_it_names() {
        let class = |clsid: &str, owner: &str, control: bool| ComClass {
            clsid: clsid.into(),
            progid: Some("MSWinsock.Winsock.1".into()),
            progid_owner: Some(owner.into()),
            threading: None,
            typelib: Some("{T}".into()),
            control,
        };
        let files = [ComFile {
            name: "MSWINSCK.OCX".into(),
            path: "C:\\Windows\\SysWOW64\\MSWINSCK.OCX".into(),
            classes: vec![
                class("{A}", "{B}", false),
                class("{B}", "{B}", true),
                class("{C}", "{c}", false),
            ],
            typelibs: vec![TypeLib {
                id: "{T}".into(),
                version: "1.0".into(),
                flags: 2,
            }],
        }];
        let m = manifest(&files);
        assert_eq!(m.matches("progid=").count(), 1);
        assert!(m.contains(
            "<comClass clsid=\"{B}\" threadingModel=\"Apartment\" tlbid=\"{T}\" progid=\"MSWinsock.Winsock.1\" miscStatus"
        ));
        assert!(m.contains("<comClass clsid=\"{A}\" threadingModel=\"Apartment\" tlbid=\"{T}\"/>"));
        assert!(
            m.contains("<typelib tlbid=\"{T}\" version=\"1.0\" helpdir=\"\" flags=\"control\"/>")
        );
    }
}
