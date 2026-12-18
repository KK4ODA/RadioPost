// SPDX-License-Identifier: MIT OR Apache-2.0
//! Rewriting the programs' settings files: their paths, and the COM port and sound card they
//! name. Files are read whatever their encoding (UTF-8, UTF-16 with its mark, or a Windows code
//! page, read byte for byte) and written back in it, every other byte as it was.

use std::path::Path;

use crate::interface::plain_endpoint;

/// A settings file's text and how it was encoded.
#[derive(Debug)]
pub struct Text {
    /// The text.
    pub text: String,
    kind: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Utf8,
    Utf16,
    /// A Windows code page: each byte one character (U+0000 to U+00FF).
    Bytes,
}

impl Text {
    /// Reads a file.
    ///
    /// # Errors
    ///
    /// It could not be read.
    pub fn read(path: &Path) -> std::io::Result<Text> {
        Ok(Text::from_bytes(&std::fs::read(path)?))
    }

    /// Reads bytes.
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Text {
        if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
            let units: Vec<u16> = rest
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            if let Ok(text) = String::from_utf16(&units) {
                return Text {
                    text,
                    kind: Kind::Utf16,
                };
            }
        }
        match std::str::from_utf8(bytes) {
            Ok(t) => Text {
                text: t.to_owned(),
                kind: Kind::Utf8,
            },
            Err(_) => Text {
                text: bytes.iter().map(|&b| char::from(b)).collect(),
                kind: Kind::Bytes,
            },
        }
    }

    /// The bytes to write; none when the text no longer fits the file's code page.
    #[must_use]
    pub fn to_bytes(&self) -> Option<Vec<u8>> {
        match self.kind {
            Kind::Utf8 => Some(self.text.clone().into_bytes()),
            Kind::Utf16 => {
                let mut out = vec![0xFF, 0xFE];
                for u in self.text.encode_utf16() {
                    out.extend_from_slice(&u.to_le_bytes());
                }
                Some(out)
            }
            Kind::Bytes => self.text.chars().map(|c| u8::try_from(c).ok()).collect(),
        }
    }

    /// Writes it back, through a file beside it, so a pulled stick never leaves half a file.
    ///
    /// # Errors
    ///
    /// It could not be written, or no longer fits its code page.
    pub fn write(&self, path: &Path) -> std::io::Result<()> {
        let bytes = self.to_bytes().ok_or_else(|| {
            std::io::Error::other(format!(
                "{} would hold a character its code page does not have",
                path.display()
            ))
        })?;
        write_whole(path, &bytes)
    }
}

/// Writes a file through a file beside it, renamed over it once whole.
///
/// # Errors
///
/// It could not be written.
pub fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut beside = path.as_os_str().to_owned();
    beside.push(".flash-new");
    let beside = std::path::PathBuf::from(beside);
    std::fs::write(&beside, bytes)?;
    std::fs::rename(&beside, path)
}

fn is_sep(c: char) -> bool {
    c == '\\' || c == '/'
}

fn same_char(a: char, b: char) -> bool {
    (is_sep(a) && is_sep(b)) || a.eq_ignore_ascii_case(&b)
}

/// Whether a path ends here: what follows cannot continue a folder's name.
fn ends_path(next: Option<char>) -> bool {
    next.is_none_or(|c| !(c.is_alphanumeric() || matches!(c, '_' | '-' | '.')))
}

/// Replaces each folder in `pairs` with its new place wherever the text names it or a path
/// inside it: case does not matter, `\` and `/` read alike, and the longest folder wins where
/// two start alike (`C:\VARA FM` before `C:\VARA`). The new place is written with the
/// separator the text used. Returns how many it replaced.
pub fn replace_paths(text: &mut String, pairs: &[(String, String)]) -> usize {
    let mut pairs: Vec<(Vec<char>, &str)> = pairs
        .iter()
        .filter(|(f, _)| !f.is_empty())
        .map(|(f, t)| (f.trim_end_matches(is_sep).chars().collect(), t.as_str()))
        .collect();
    pairs.sort_by_key(|a| std::cmp::Reverse(a.0.len()));
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut n = 0;
    let mut i = 0;
    'outer: while i < chars.len() {
        for (from, to) in &pairs {
            let end = i + from.len();
            if end <= chars.len()
                && (i == 0 || !chars[i - 1].is_alphanumeric())
                && chars[i..end]
                    .iter()
                    .zip(from)
                    .all(|(&a, &b)| same_char(a, b))
                && ends_path(chars.get(end).copied())
            {
                let sep = chars[i..end]
                    .iter()
                    .copied()
                    .find(|&c| is_sep(c))
                    .unwrap_or('\\');
                out.extend(
                    to.trim_end_matches(is_sep)
                        .chars()
                        .map(|c| if is_sep(c) { sep } else { c }),
                );
                n += 1;
                i = end;
                continue 'outer;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    if n > 0 {
        *text = out;
    }
    n
}

/// The longest name Windows' older sound interface (MME, which VARA uses) gives a device.
pub const MME_LONGEST: usize = 31;

/// Whether a value in a file names the same COM port or sound device as `from`: a COM port by
/// its name, a sound device whatever Windows' instance number, and cut to MME's 31 characters.
/// `Some(true)` when the value was cut so.
fn same_value(value: &str, from: &str) -> Option<bool> {
    if value.eq_ignore_ascii_case(from) {
        return Some(false);
    }
    if !from.contains('(') {
        return None;
    }
    let plain = plain_endpoint(from);
    if plain_endpoint(value).eq_ignore_ascii_case(&plain) {
        return Some(false);
    }
    if value.chars().count() > MME_LONGEST {
        return None;
    }
    // MME cut the name to 31 characters, and its name may carry an instance number the
    // endpoint's does not
    let numbered = (1..=9).filter_map(|k| {
        let (a, b) = (plain.find('(')?, plain.rfind(')')?);
        (a < b).then(|| format!("{}({k}- {}", &plain[..a], &plain[a + 1..]))
    });
    let cut = [from.to_owned(), plain.clone()]
        .into_iter()
        .chain(numbered)
        .filter(|f| f.chars().count() > MME_LONGEST)
        .any(|f| {
            f.chars()
                .take(MME_LONGEST)
                .collect::<String>()
                .trim_end()
                .eq_ignore_ascii_case(value.trim_end())
        });
    cut.then_some(true)
}

/// Replaces whole values: a value runs from after `=` (spaces trimmed) or an opening quote to
/// the closing quote or the line's end. Each that names one of `pairs`' first members is
/// replaced by its second. Returns how many it replaced.
pub fn replace_values(text: &mut String, pairs: &[(String, String)]) -> usize {
    let mut n = 0;
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let (body, end) = match line.strip_suffix("\r\n") {
            Some(b) => (b, "\r\n"),
            None => line.strip_suffix('\n').map_or((line, ""), |b| (b, "\n")),
        };
        out.push_str(&replace_in_line(body, pairs, &mut n));
        out.push_str(end);
    }
    if n > 0 {
        *text = out;
    }
    n
}

fn replace_in_line(line: &str, pairs: &[(String, String)], n: &mut usize) -> String {
    let mut out = String::new();
    let mut rest = line;
    loop {
        let quote = rest.find('"');
        let equals = rest.find('=');
        match (quote, equals) {
            (Some(q), e) if e.is_none_or(|e| q < e) => {
                let Some(close) = rest[q + 1..].find('"') else {
                    out.push_str(rest);
                    return out;
                };
                let value = &rest[q + 1..q + 1 + close];
                out.push_str(&rest[..=q]);
                out.push_str(&swap(value, pairs, n));
                out.push('"');
                rest = &rest[q + close + 2..];
            }
            (_, Some(e)) => {
                out.push_str(&rest[..=e]);
                let after = &rest[e + 1..];
                let trimmed = after.trim_start();
                let lead = &after[..after.len() - trimmed.len()];
                out.push_str(lead);
                if trimmed.starts_with('"') {
                    rest = trimmed;
                    continue;
                }
                let value = trimmed.trim_end();
                out.push_str(&swap(value, pairs, n));
                out.push_str(&trimmed[value.len()..]);
                return out;
            }
            _ => {
                out.push_str(rest);
                return out;
            }
        }
    }
}

fn swap(value: &str, pairs: &[(String, String)], n: &mut usize) -> String {
    for (from, to) in pairs {
        if let Some(cut) = same_value(value, from) {
            *n += 1;
            return if cut {
                to.chars()
                    .take(MME_LONGEST)
                    .collect::<String>()
                    .trim_end()
                    .to_owned()
            } else {
                to.clone()
            };
        }
    }
    value.to_owned()
}

/// The drive letter part of a path (`E:`), upper case.
#[must_use]
pub fn letter_of(path: &Path) -> Option<String> {
    let text = path.to_string_lossy();
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(l), Some(':')) if l.is_ascii_alphabetic() => {
            Some(format!("{}:", l.to_ascii_uppercase()))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(p: &[(&str, &str)]) -> Vec<(String, String)> {
        p.iter()
            .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
            .collect()
    }

    #[test]
    fn paths_move_to_the_stick_longest_first() {
        let mut t = "Vara Program File=C:\\VARA\\VARA.exe\r\nFM=c:/vara fm/VARAFM.exe\r\nOther=C:\\VARAX\\a.exe\r\n".to_owned();
        let n = replace_paths(
            &mut t,
            &pairs(&[
                ("C:\\VARA", "E:\\Programs\\VARA"),
                ("C:\\VARA FM\\", "E:\\Programs\\VARA FM"),
            ]),
        );
        assert_eq!(n, 2);
        assert_eq!(
            t,
            "Vara Program File=E:\\Programs\\VARA\\VARA.exe\r\nFM=E:/Programs/VARA FM/VARAFM.exe\r\nOther=C:\\VARAX\\a.exe\r\n"
        );
    }

    #[test]
    fn values_change_whole_and_only_whole() {
        let mut t = "[Vara]\nControl Port=COM6\nPTT Port = COM60\nSoundcard In=Microphone (2- USB Audio CODEC)\nname = \"Speakers (USB Audio CODEC)\"\nNote=COM6 is the radio\n".to_owned();
        let n = replace_values(
            &mut t,
            &pairs(&[
                ("COM6", "COM4"),
                (
                    "Microphone (USB Audio CODEC)",
                    "Microphone (USB Audio Device)",
                ),
                ("Speakers (USB Audio CODEC)", "Speakers (USB Audio Device)"),
            ]),
        );
        assert_eq!(n, 3);
        assert_eq!(
            t,
            "[Vara]\nControl Port=COM4\nPTT Port = COM60\nSoundcard In=Microphone (USB Audio Device)\nname = \"Speakers (USB Audio Device)\"\nNote=COM6 is the radio\n"
        );
    }

    #[test]
    fn an_mme_name_cut_short_is_found_and_written_cut() {
        // MME's name for "Microphone (2- USB Audio Device)", cut to 31 characters
        let mut t = "In=Microphone (2- USB Audio Device\n".to_owned();
        let n = replace_values(
            &mut t,
            &pairs(&[(
                "Microphone (USB Audio Device)",
                "Microphone (Realtek High Definition Audio)",
            )]),
        );
        assert_eq!(n, 1);
        assert_eq!(t, "In=Microphone (Realtek High Defini\n");
    }

    #[test]
    fn files_keep_their_encoding() {
        let latin = b"Name=Jos\xe9\r\nPort=COM6\r\n";
        let mut t = Text::from_bytes(latin);
        assert_eq!(replace_values(&mut t.text, &pairs(&[("COM6", "COM4")])), 1);
        assert_eq!(
            t.to_bytes().expect("bytes"),
            b"Name=Jos\xe9\r\nPort=COM4\r\n".to_vec()
        );
        let mut wide = vec![0xFF, 0xFE];
        for u in "Port=COM6".encode_utf16() {
            wide.extend_from_slice(&u.to_le_bytes());
        }
        let mut t = Text::from_bytes(&wide);
        assert_eq!(t.text, "Port=COM6");
        replace_values(&mut t.text, &pairs(&[("COM6", "COM12")]));
        assert_eq!(
            Text::from_bytes(&t.to_bytes().expect("bytes")).text,
            "Port=COM12"
        );
    }

    #[test]
    fn a_letter_is_read_from_a_root() {
        assert_eq!(letter_of(Path::new("e:\\")), Some("E:".into()));
        assert_eq!(letter_of(Path::new("/mnt/x")), None);
    }
}
