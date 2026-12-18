// SPDX-License-Identifier: MIT OR Apache-2.0
//! What the tests share: a fresh folder, and files of a given size.

use std::path::{Path, PathBuf};

/// A fresh, empty folder for one test.
pub(crate) fn tempdir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("radiopost-flash-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a temporary folder");
    dir
}

/// A file of `bytes` bytes, its folders made.
pub(crate) fn touch(path: &Path, bytes: usize) {
    std::fs::create_dir_all(path.parent().expect("a parent")).expect("a folder");
    std::fs::write(path, vec![b'x'; bytes]).expect("a file");
}

/// A text file, its folders made.
pub(crate) fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().expect("a parent")).expect("a folder");
    std::fs::write(path, text).expect("a file");
}
