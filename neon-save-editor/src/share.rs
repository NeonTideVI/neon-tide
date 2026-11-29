//! Sharing a save's game data with the community file on the project's site.
//!
//! Nothing in here runs on its own: the program connects only when the user presses "Share" on
//! the menu screen and then confirms. What is sent is the save file as the game wrote it, over
//! HTTPS, to `https://neontidevi.netlify.app/api/share`. The site checks that it is a genuine
//! encrypted save (key, checksum, integrity seal), takes out only game data (vehicle part lists,
//! weapon kits and parts, item and slot hashes), and does not keep the file. The merged file is
//! public at `/api/data`.
//!
//! Only a save that passes the same checks here is sent. A file this program wrote is never sent:
//! it would carry the tool's own builds back as if the game had made them. Every file the
//! program writes is remembered by its SHA-256 for that (`remember_written`).

use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};

pub const HOST: &str = "neontidevi.netlify.app";
const PATH: &str = "/api/share";
const WRITTEN: &str = "written by neon tide.txt";

#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    #[default]
    Idle,
    /// The user pressed Share; waiting for them to confirm.
    Confirm,
    Sending,
    Done(String),
    Failed(String),
}

/// The SHA-256 of every save file this program wrote, in its own folder.
fn written_list(folder: Option<PathBuf>) -> Vec<String> {
    folder.and_then(|d| std::fs::read_to_string(d.join(WRITTEN)).ok()).map_or_else(Vec::new, |t| t.lines().map(str::to_string).collect())
}

/// Remember a file this program wrote, so it is never shared.
pub fn remember_written(folder: Option<PathBuf>, bytes: &[u8]) {
    let Some(dir) = folder else { return };
    let mut list = written_list(Some(dir.clone()));
    let hash = crate::update::sha256_hex(bytes);
    if !list.contains(&hash) {
        list.push(hash);
        let _ = std::fs::write(dir.join(WRITTEN), list.join("\n") + "\n");
    }
}

/// Why this file cannot be shared, or None when it can.
pub fn refusal(raw: &[u8], folder: Option<PathBuf>) -> Option<&'static str> {
    if !crate::codec::sealed(raw) {
        return Some("Only a save as the game wrote it can be shared: this file is unlocked, unsealed or failed its integrity check.");
    }
    if written_list(folder).contains(&crate::update::sha256_hex(raw)) {
        return Some("This file was written by Neon Tide, so it is not shared: play and save in the game first, then share the save the game wrote.");
    }
    None
}

/// The text of a "message" or "error" field in the site's small JSON answer.
fn field(json: &str, name: &str) -> Option<String> {
    let start = json.find(&format!("\"{name}\":\""))? + name.len() + 4;
    let mut out = String::new();
    let mut chars = json[start..].chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push(' '),
                'u' => {
                    let code: String = chars.by_ref().take(4).collect();
                    out.push(u32::from_str_radix(&code, 16).ok().and_then(char::from_u32).unwrap_or('?'));
                }
                other => out.push(other),
            },
            c => out.push(c),
        }
        if out.len() > 400 {
            break;
        }
    }
    Some(out)
}

/// Send one save file and say how the site answered.
pub fn send(raw: &[u8]) -> Result<String, String> {
    let unused = AtomicU64::new(0);
    let (status, body) = crate::update::http::request(HOST, "The Neon Tide site", "POST", PATH, Some((raw, "application/octet-stream")), 64 * 1024, &unused, &unused)?;
    let text = String::from_utf8_lossy(&body);
    match status {
        200 | 201 => Ok(field(&text, "message").unwrap_or_else(|| "Shared. Thank you.".to_string())),
        _ => Err(field(&text, "error").unwrap_or_else(|| format!("The site answered with an error ({status})."))),
    }
}

/// The share, run on its own thread so the window keeps drawing.
#[derive(Clone, Default)]
pub struct Sharer {
    state: Arc<Mutex<State>>,
}

impl Sharer {
    pub fn state(&self) -> State {
        self.state.lock().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn set(&self, to: State) {
        if let Ok(mut s) = self.state.lock() {
            *s = to;
        }
    }

    pub fn start(&self, raw: Vec<u8>) {
        if self.state() == State::Sending {
            return;
        }
        self.set(State::Sending);
        let me = self.clone();
        std::thread::spawn(move || {
            me.set(match send(&raw) {
                Ok(m) => State::Done(m),
                Err(e) => State::Failed(e),
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::field;

    #[test]
    fn reads_the_answer() {
        assert_eq!(field(r#"{"ok":true,"message":"Thank you. \"Added\"."}"#, "message").as_deref(), Some("Thank you. \"Added\"."));
        assert_eq!(field(r#"{"ok":false,"error":"Not accepted: the seal's wrong"}"#, "error").as_deref(), Some("Not accepted: the seal's wrong"));
        assert_eq!(field(r#"{"ok":true}"#, "message"), None);
    }
}
