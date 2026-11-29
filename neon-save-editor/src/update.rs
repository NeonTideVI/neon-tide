//! Looking for a newer version on the project's GitHub releases, and installing it.
//!
//! Nothing in here runs on its own. The program connects only when the user presses
//! "Check for updates" in the About panel, and downloads only when they then press "Update".
//!
//! What is fetched, both from the GitHub releases of the project over HTTPS:
//! - `latest.txt`: three lines, `version=`, `zip=` and `sha256=` (of NeonTide.exe), attached to
//!   the newest release (`releases/latest/download/latest.txt`);
//! - the release zip that file names, from the release tagged `v<version>`.
//!
//! GitHub answers both with a redirect to its own download host, which WinHTTP follows (HTTPS
//! only). Versions up to 0.5.14 asked the website (neontidevi.netlify.app) instead.
//!
//! The exe inside the zip must have exactly the published SHA-256, and a version that is not
//! higher than the running one is never installed.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Where the releases are. Only this host is asked; it redirects downloads to GitHub's own
/// download host.
pub const HOST: &str = "github.com";
/// The project's releases on GitHub.
const RELEASES: &str = "/NeonTideVI/neon-tide/releases";
const MANIFEST: &str = "latest.txt";
const EXE_NAME: &str = "NeonTide.exe";
const MAX_ZIP: usize = 256 << 20;
const MAX_EXE: usize = 512 << 20;

/// A release as `latest.txt` describes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    /// File name of the zip in the download folder.
    pub zip: String,
    /// SHA-256 of the NeonTide.exe inside it, lower-case hex.
    pub sha256: String,
}

fn parse_version(v: &str) -> Option<[u32; 3]> {
    let mut parts = v.split('.');
    let mut out = [0u32; 3];
    for slot in &mut out {
        let part = parts.next()?;
        if part.is_empty() || part.len() > 4 || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        *slot = part.parse().ok()?;
    }
    parts.next().is_none().then_some(out)
}

/// Whether version `a` is higher than version `b`. Anything unreadable is never "newer".
pub fn newer(a: &str, b: &str) -> bool {
    matches!((parse_version(a), parse_version(b)), (Some(x), Some(y)) if x > y)
}

/// Read `latest.txt`. Everything in it is checked: it comes from the network.
pub fn parse_manifest(text: &str) -> Result<Release, String> {
    let bad = || "The update information on GitHub could not be read.".to_string();
    let text = text.trim_start_matches('\u{feff}');
    let field = |key: &str| text.lines().filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim() == key).map(|(_, v)| v.trim().to_string());
    let version = field("version").filter(|v| parse_version(v).is_some()).ok_or_else(bad)?;
    let sha256 = field("sha256").map(|s| s.to_ascii_lowercase()).filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())).ok_or_else(bad)?;
    // The zip is a plain file name in the release: no path and no other site.
    let zip = field("zip").ok_or_else(bad)?;
    let plain = zip.len() > 4
        && zip.len() <= 80
        && zip.ends_with(".zip")
        && !zip.starts_with('.')
        && !zip.contains("..")
        && zip.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'));
    if !plain {
        return Err(bad());
    }
    Ok(Release { version, zip, sha256 })
}

/// SHA-256 of `data`, as lower-case hex.
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    fn block(h: &mut [u32; 8], chunk: &[u8]) {
        let mut w = [0u32; 64];
        for (i, b) in chunk.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let mut v = *h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [t1.wrapping_add(t2), v[0], v[1], v[2], v[3].wrapping_add(t1), v[4], v[5], v[6]];
        }
        for i in 0..8 {
            h[i] = h[i].wrapping_add(v[i]);
        }
    }
    let mut h: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let whole = data.len() / 64 * 64;
    for chunk in data[..whole].chunks_exact(64) {
        block(&mut h, chunk);
    }
    let mut tail = data[whole..].to_vec();
    tail.push(0x80);
    while tail.len() % 64 != 56 {
        tail.push(0);
    }
    tail.extend((data.len() as u64 * 8).to_be_bytes());
    for chunk in tail.chunks_exact(64) {
        block(&mut h, chunk);
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

/// The NeonTide.exe inside a release zip.
pub fn unzip_exe(zip: &[u8]) -> Result<Vec<u8>, String> {
    let bad = || "The downloaded file is not a readable zip.".to_string();
    let u16at = |o: usize| zip.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize).ok_or_else(bad);
    let u32at = |o: usize| zip.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize).ok_or_else(bad);
    if zip.len() < 22 {
        return Err(bad());
    }
    // The end record is the last thing in the file, apart from an optional comment.
    let end = (0..=zip.len() - 22).rev().take(66_000).find(|&o| zip[o..o + 4] == [0x50, 0x4b, 0x05, 0x06]).ok_or_else(bad)?;
    let count = u16at(end + 10)?;
    let mut at = u32at(end + 16)?;
    for _ in 0..count {
        if u32at(at)? != 0x0201_4b50 {
            return Err(bad());
        }
        let (method, packed, size) = (u16at(at + 10)?, u32at(at + 20)?, u32at(at + 24)?);
        let (name_len, extra_len, comment_len) = (u16at(at + 28)?, u16at(at + 30)?, u16at(at + 32)?);
        let local = u32at(at + 42)?;
        if zip.get(at + 46..at + 46 + name_len) == Some(EXE_NAME.as_bytes()) {
            if u32at(local)? != 0x0403_4b50 || size > MAX_EXE {
                return Err(bad());
            }
            let start = local + 30 + u16at(local + 26)? + u16at(local + 28)?;
            let data = zip.get(start..start + packed).ok_or_else(bad)?;
            let exe = match method {
                0 => data.to_vec(),
                8 => miniz_oxide::inflate::decompress_to_vec_with_limit(data, MAX_EXE).map_err(|_| bad())?,
                _ => return Err(bad()),
            };
            return if exe.len() == size { Ok(exe) } else { Err(bad()) };
        }
        at += 46 + name_len + extra_len + comment_len;
    }
    Err(format!("The download has no {EXE_NAME} in it."))
}

/// HTTPS requests with what Windows itself provides (WinHTTP): no extra library. Used for the
/// update check (GitHub) and for sharing a save's game data (`crate::share`, the project's site).
#[cfg(windows)]
pub(crate) mod http {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};
    use std::sync::atomic::{AtomicU64, Ordering};

    type Handle = *mut c_void;

    #[link(name = "winhttp", kind = "raw-dylib")]
    extern "system" {
        fn WinHttpOpen(agent: *const u16, access: u32, proxy: *const u16, bypass: *const u16, flags: u32) -> Handle;
        fn WinHttpSetTimeouts(handle: Handle, resolve: i32, connect: i32, send: i32, receive: i32) -> i32;
        fn WinHttpConnect(session: Handle, server: *const u16, port: u16, reserved: u32) -> Handle;
        fn WinHttpOpenRequest(connect: Handle, verb: *const u16, object: *const u16, version: *const u16, referrer: *const u16, accept: *const *const u16, flags: u32) -> Handle;
        fn WinHttpSendRequest(request: Handle, headers: *const u16, headers_len: u32, optional: *const c_void, optional_len: u32, total_len: u32, context: usize) -> i32;
        fn WinHttpReceiveResponse(request: Handle, reserved: *mut c_void) -> i32;
        fn WinHttpQueryHeaders(request: Handle, level: u32, name: *const u16, buffer: *mut c_void, len: *mut u32, index: *mut u32) -> i32;
        fn WinHttpReadData(request: Handle, buffer: *mut c_void, len: u32, read: *mut u32) -> i32;
        fn WinHttpCloseHandle(handle: Handle) -> i32;
    }

    const ACCESS_DEFAULT_PROXY: u32 = 0;
    const ACCESS_AUTOMATIC_PROXY: u32 = 4;
    const FLAG_SECURE: u32 = 0x0080_0000;
    /// Ask for the file itself, not a proxy's remembered copy.
    const FLAG_REFRESH: u32 = 0x0000_0100;
    const QUERY_NUMBER: u32 = 0x2000_0000;
    const QUERY_CONTENT_LENGTH: u32 = 5;
    const QUERY_STATUS_CODE: u32 = 19;

    struct Owned(Handle);
    impl Drop for Owned {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: the handle came from WinHTTP and is closed once.
                unsafe { WinHttpCloseHandle(self.0) };
            }
        }
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    fn unreachable(name: &str) -> String {
        let code = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
        format!("{name} could not be reached (Windows error {code}). Check the internet connection, or a firewall that blocks Neon Tide.")
    }

    /// The file at `path` on GitHub: at most `limit` bytes. `done` and `total` follow the
    /// download for a progress bar.
    pub fn get(path: &str, limit: usize, done: &AtomicU64, total: &AtomicU64) -> Result<Vec<u8>, String> {
        let (status, body) = request(super::HOST, "GitHub", "GET", path, None, limit, done, total)?;
        match status {
            200 => Ok(body),
            404 => Err("GitHub has no release with update information yet.".to_string()),
            status => Err(format!("GitHub answered with an error ({status}).")),
        }
    }

    /// One HTTPS request to `host` (`name` is how messages call it): the status and at most
    /// `limit` bytes of the answer. `body` is sent with its content type when given.
    #[allow(clippy::too_many_arguments)]
    pub fn request(
        host: &str,
        name: &str,
        verb: &str,
        path: &str,
        body: Option<(&[u8], &str)>,
        limit: usize,
        done: &AtomicU64,
        total: &AtomicU64,
    ) -> Result<(u32, Vec<u8>), String> {
        let unreachable_site = || unreachable(name);
        let (agent, host, verb, object) = (wide(concat!("NeonTide/", env!("CARGO_PKG_VERSION"))), wide(host), wide(verb), wide(path));
        let headers = body.map(|(_, kind)| {
            wide(&format!(
                "Content-Type: {kind}
"
            ))
        });
        // SAFETY: every pointer passed is a NUL-terminated buffer or a local that outlives the
        // call, and each handle is closed by its `Owned` when this function returns.
        unsafe {
            let mut session = WinHttpOpen(agent.as_ptr(), ACCESS_AUTOMATIC_PROXY, null(), null(), 0);
            if session.is_null() {
                // Windows before 8.1 does not know the automatic setting.
                session = WinHttpOpen(agent.as_ptr(), ACCESS_DEFAULT_PROXY, null(), null(), 0);
            }
            let session = Owned(session);
            if session.0.is_null() {
                return Err(unreachable_site());
            }
            WinHttpSetTimeouts(session.0, 15_000, 15_000, 30_000, 30_000);
            let connect = Owned(WinHttpConnect(session.0, host.as_ptr(), 443, 0));
            if connect.0.is_null() {
                return Err(unreachable_site());
            }
            let request = Owned(WinHttpOpenRequest(connect.0, verb.as_ptr(), object.as_ptr(), null(), null(), null(), FLAG_SECURE | FLAG_REFRESH));
            let (head, head_len) = headers.as_ref().map_or((null(), 0), |h| (h.as_ptr(), u32::MAX));
            let (data, data_len) = body.map_or((null(), 0), |(b, _)| (b.as_ptr().cast::<c_void>(), b.len() as u32));
            if request.0.is_null() || WinHttpSendRequest(request.0, head, head_len, data, data_len, data_len, 0) == 0 || WinHttpReceiveResponse(request.0, null_mut()) == 0 {
                return Err(unreachable_site());
            }
            let number = |level: u32| {
                let (mut value, mut len) = (0u32, 4u32);
                (WinHttpQueryHeaders(request.0, level | QUERY_NUMBER, null(), (&mut value as *mut u32).cast(), &mut len, null_mut()) != 0).then_some(value)
            };
            let status = number(QUERY_STATUS_CODE).unwrap_or(0);
            let too_big = || "The answer is larger than expected, so it was stopped.".to_string();
            if let Some(length) = number(QUERY_CONTENT_LENGTH) {
                if length as usize > limit {
                    return Err(too_big());
                }
                total.store(length as u64, Ordering::Relaxed);
            }
            let mut out = Vec::new();
            let mut buffer = vec![0u8; 64 * 1024];
            loop {
                let mut got = 0u32;
                if WinHttpReadData(request.0, buffer.as_mut_ptr().cast(), buffer.len() as u32, &mut got) == 0 {
                    return Err(unreachable_site());
                }
                if got == 0 {
                    return Ok((status, out));
                }
                out.extend_from_slice(&buffer[..got as usize]);
                if out.len() > limit {
                    return Err(too_big());
                }
                done.store(out.len() as u64, Ordering::Relaxed);
            }
        }
    }
}

#[cfg(not(windows))]
pub(crate) mod http {
    use std::sync::atomic::AtomicU64;
    pub fn get(_path: &str, _limit: usize, _done: &AtomicU64, _total: &AtomicU64) -> Result<Vec<u8>, String> {
        Err("Updates from inside the program are only available on Windows.".to_string())
    }
    #[allow(clippy::too_many_arguments)]
    pub fn request(
        _host: &str,
        _name: &str,
        _verb: &str,
        _path: &str,
        _body: Option<(&[u8], &str)>,
        _limit: usize,
        _done: &AtomicU64,
        _total: &AtomicU64,
    ) -> Result<(u32, Vec<u8>), String> {
        Err("Connecting is only available on Windows.".to_string())
    }
}

/// What the newest GitHub release says the latest version is.
pub fn latest() -> Result<Release, String> {
    let unused = AtomicU64::new(0);
    let text = http::get(&format!("{RELEASES}/latest/download/{MANIFEST}"), 4096, &unused, &unused)?;
    parse_manifest(&String::from_utf8_lossy(&text))
}

/// Download a release and return its NeonTide.exe, after checking it is the published file.
pub fn download(release: &Release, done: &AtomicU64, total: &AtomicU64) -> Result<Vec<u8>, String> {
    // The version passed `parse_version` (digits and dots) and the zip name is a plain file name.
    let zip = http::get(&format!("{RELEASES}/download/v{}/{}", release.version, release.zip), MAX_ZIP, done, total)?;
    let exe = unzip_exe(&zip)?;
    if sha256_hex(&exe) != release.sha256 {
        return Err("The download does not match the published SHA-256, so it was not installed.".to_string());
    }
    Ok(exe)
}

/// The files an update leaves beside the program: the new exe while it is written, and the one
/// that was running.
fn beside() -> Option<(std::path::PathBuf, std::path::PathBuf, std::path::PathBuf)> {
    let exe = std::env::current_exe().ok()?;
    Some((exe.with_extension("new.exe"), exe.with_extension("old.exe"), exe))
}

/// Put `bytes` in the place of the running program. Windows lets a running exe be renamed, so
/// the old one steps aside as `.old.exe` and is removed the next time the program starts.
fn replace_running(bytes: &[u8]) -> Result<(), String> {
    let cannot = |e: std::io::Error| format!("The new version could not be written next to the program ({e}). Download it from the GitHub releases instead.");
    let (new, old, exe) = beside().ok_or("The program could not find its own file.")?;
    std::fs::write(&new, bytes).map_err(cannot)?;
    let _ = std::fs::remove_file(&old);
    if let Err(e) = std::fs::rename(&exe, &old) {
        let _ = std::fs::remove_file(&new);
        return Err(cannot(e));
    }
    if let Err(e) = std::fs::rename(&new, &exe) {
        let _ = std::fs::rename(&old, &exe);
        let _ = std::fs::remove_file(&new);
        return Err(cannot(e));
    }
    Ok(())
}

/// Remove what an earlier update left beside the program. Called when the program starts.
pub fn cleanup() {
    if let Some((new, old, _)) = beside() {
        let _ = std::fs::remove_file(new);
        let _ = std::fs::remove_file(old);
    }
}

/// Start the program again (the updated file is in its place by then).
pub fn restart() -> bool {
    std::env::current_exe().ok().and_then(|exe| std::process::Command::new(exe).spawn().ok()).is_some()
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    /// Nothing asked yet: no connection has been made.
    #[default]
    Idle,
    Checking,
    /// GitHub has nothing newer.
    Current,
    Available(Release),
    Downloading(Release),
    /// The new exe is in place; it runs from the next start.
    Installed(Release),
    Failed(String),
}

/// The update check and download, run on their own thread so the window keeps drawing.
#[derive(Clone, Default)]
pub struct Updater {
    state: Arc<Mutex<State>>,
    done: Arc<AtomicU64>,
    total: Arc<AtomicU64>,
}

impl Updater {
    pub fn state(&self) -> State {
        self.state.lock().map(|s| s.clone()).unwrap_or_default()
    }

    fn set(state: &Mutex<State>, to: State) {
        if let Ok(mut s) = state.lock() {
            *s = to;
        }
    }

    /// Bytes downloaded so far, and the size of the download when GitHub told it.
    pub fn progress(&self) -> (u64, u64) {
        (self.done.load(Ordering::Relaxed), self.total.load(Ordering::Relaxed))
    }

    /// Ask GitHub for the latest version.
    pub fn check(&self) {
        if matches!(self.state(), State::Checking | State::Downloading(_)) {
            return;
        }
        Self::set(&self.state, State::Checking);
        let state = self.state.clone();
        std::thread::spawn(move || {
            let found = match latest() {
                Ok(release) if newer(&release.version, VERSION) => State::Available(release),
                Ok(_) => State::Current,
                Err(e) => State::Failed(e),
            };
            Self::set(&state, found);
        });
    }

    /// Download `release` and put it in the place of the running program.
    pub fn install(&self, release: Release) {
        if matches!(self.state(), State::Checking | State::Downloading(_)) || !newer(&release.version, VERSION) {
            return;
        }
        self.done.store(0, Ordering::Relaxed);
        self.total.store(0, Ordering::Relaxed);
        Self::set(&self.state, State::Downloading(release.clone()));
        let (state, done, total) = (self.state.clone(), self.done.clone(), self.total.clone());
        std::thread::spawn(move || {
            let result = download(&release, &done, &total).and_then(|exe| replace_running(&exe));
            Self::set(
                &state,
                match result {
                    Ok(()) => State::Installed(release),
                    Err(e) => State::Failed(e),
                },
            );
        });
    }
}
