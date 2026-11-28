//! Artwork and data files: the logo, portraits, vehicle pictures and the extra map cells.
//!
//! Everything in the `assets` folder beside the project is built into the exe (see build.rs), so
//! the program works on its own. A file with the same name in an `assets` folder next to the
//! program, or in the working directory, is used instead of the built-in copy.

use std::borrow::Cow;
use std::path::PathBuf;

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/embedded.rs"));
}

fn dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(d) = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("assets"))) {
        dirs.push(d);
    }
    if let Ok(cwd) = std::env::current_dir() {
        dirs.push(cwd.join("assets"));
    }
    dirs
}

/// The contents of `<stem>.<ext>` for the first extension that exists, with that extension.
/// `stem` uses forward slashes, as in `vehicles/ganado`.
pub fn find(stem: &str, extensions: &[&'static str]) -> Option<(Cow<'static, [u8]>, &'static str)> {
    for dir in dirs() {
        for ext in extensions {
            if let Ok(data) = std::fs::read(dir.join(format!("{stem}.{ext}"))) {
                return Some((Cow::Owned(data), ext));
            }
        }
    }
    for ext in extensions {
        let name = format!("{stem}.{ext}");
        if let Some(file) = embedded::FILES.iter().find(|f| f.0 == name) {
            return Some((Cow::Borrowed(file.1), ext));
        }
    }
    None
}
