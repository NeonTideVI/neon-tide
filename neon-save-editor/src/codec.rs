//! SARC / ASAV v1 container: AES-256-CTR + PKCS#7 + raw LZ4 block, header checksum and
//! 32-byte integrity trailer. Same constants and pipeline as GTA-6-Save-decrypt's gta6_save_tool.py.

use aes::Aes256;
use ctr::cipher::{KeyIvInit, StreamCipher};

type AesCtr = ctr::Ctr128BE<Aes256>;
pub type Res<T> = Result<T, String>;

pub const HDR: usize = 0x170;
const TAG: usize = 32;
const SEED: u32 = 0x4BF6_72ED;
const ENCRYPTED: u32 = 0x80;
const INTEGRITY: u32 = 0x100;
const OFF_CLEAR: usize = 0x18;
const OFF_DECODED: usize = 0x1C;
const OFF_CSUM: usize = 0x160;
const OFF_STORED: usize = 0x168;

const KEY_HEX: &str = "76a15074d1daeea87a1d19efac61e8bab3cce5a19658c5f5cb998d2261919eb2";
const IV_HEX: &str = "6370edc3c58aa56eaac4550b68556e06";
const INNER: [u32; 8] = [0x4710EAAA, 0x037CCC2C, 0x6F0951E4, 0xF47E5CAB, 0x4336B48A, 0xD406CCBD, 0xFFB06142, 0x3AB12B69];
const OUTER: [u32; 8] = [0x249F1D72, 0x38AF7FB4, 0xFB751A8B, 0x18CC9974, 0x1983CA88, 0x9600194A, 0x1F423665, 0x81B17751];
const K256: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
    0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
    0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
    0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

fn unhex<const N: usize>(s: &str) -> [u8; N] {
    let mut out = [0u8; N];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).expect("hex constant");
    }
    out
}

fn ctr_crypt(data: &mut [u8]) {
    let key: [u8; 32] = unhex(KEY_HEX);
    let iv: [u8; 16] = unhex(IV_HEX);
    let mut c = AesCtr::new(&key.into(), &iv.into());
    c.apply_keystream(data);
}

fn sha256_compress(st: &mut [u32; 8], block: &[u8]) {
    let mut w = [0u32; 64];
    for i in 0..16 {
        w[i] = u32::from_be_bytes([block[4 * i], block[4 * i + 1], block[4 * i + 2], block[4 * i + 3]]);
    }
    for i in 16..64 {
        let (x, y) = (w[i - 15], w[i - 2]);
        let s0 = x.rotate_right(7) ^ x.rotate_right(18) ^ (x >> 3);
        let s1 = y.rotate_right(17) ^ y.rotate_right(19) ^ (y >> 10);
        w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
    }
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *st;
    for i in 0..64 {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ (!e & g);
        let t1 = h.wrapping_add(s1).wrapping_add(ch).wrapping_add(K256[i]).wrapping_add(w[i]);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(t1);
        d = c;
        c = b;
        b = a;
        a = t1.wrapping_add(s0.wrapping_add(maj));
    }
    for (s, v) in st.iter_mut().zip([a, b, c, d, e, f, g, h]) {
        *s = s.wrapping_add(v);
    }
}

/// SHA-256 continued from a state that has already absorbed one 64-byte block.
fn sha256_resume(init: &[u32; 8], msg: &[u8]) -> [u8; 32] {
    let mut st = *init;
    let total = 64 + msg.len() as u64;
    let mut padded = msg.to_vec();
    padded.push(0x80);
    while (padded.len() + 8) % 64 != 0 {
        padded.push(0);
    }
    padded.extend_from_slice(&(total * 8).to_be_bytes());
    for block in padded.chunks_exact(64) {
        sha256_compress(&mut st, block);
    }
    let mut out = [0u8; 32];
    for (i, v) in st.iter().enumerate() {
        out[4 * i..4 * i + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}

fn save_tag(covered: &[u8]) -> [u8; 32] {
    sha256_resume(&OUTER, &sha256_resume(&INNER, covered))
}

/// Jenkins one-at-a-time over signed bytes, seeded.
fn joaat_signed(data: &[u8]) -> u32 {
    let mut x = SEED;
    for &c in data {
        x = x.wrapping_add(c as i8 as i32 as u32);
        x = x.wrapping_add(x << 10);
        x ^= x >> 6;
    }
    x = x.wrapping_add(x << 3);
    x ^= x >> 11;
    x.wrapping_add(x << 15)
}

fn header_checksum(raw: &[u8]) -> u32 {
    let mut h = raw[..HDR].to_vec();
    h[OFF_CSUM..OFF_CSUM + 4].fill(0);
    joaat_signed(&h)
}

fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

fn put_u32(b: &mut [u8], o: usize, v: u32) {
    b[o..o + 4].copy_from_slice(&v.to_le_bytes());
}

struct Header {
    flags: u32,
    clear: usize,
    decoded: usize,
    stored: usize,
    title: String,
    slot: String,
    checksum_ok: bool,
}

fn parse_header(raw: &[u8]) -> Res<Header> {
    if raw.len() < HDR || &raw[..4] != b"ASAV" {
        return Err("This is not a SARC save (the ASAV signature is missing).".into());
    }
    if u32_at(raw, 0x14) as usize != HDR {
        return Err("Unexpected save header size.".into());
    }
    let title16: Vec<u16> = raw[0x28..0x128].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    let slot: Vec<u8> = raw[0x128..0x160].iter().copied().take_while(|&c| c != 0).collect();
    Ok(Header {
        flags: u32_at(raw, 0x10),
        clear: u32_at(raw, OFF_CLEAR) as usize,
        decoded: u32_at(raw, OFF_DECODED) as usize,
        stored: u32_at(raw, OFF_STORED) as usize,
        title: String::from_utf16_lossy(&title16),
        slot: String::from_utf8_lossy(&slot).into_owned(),
        checksum_ok: u32_at(raw, OFF_CSUM) == header_checksum(raw),
    })
}

fn trailer_size(flags: u32) -> usize {
    if flags & (ENCRYPTED | INTEGRITY) != 0 {
        TAG
    } else {
        0
    }
}

pub struct Decrypted {
    pub jsav: Vec<u8>,
    pub title: String,
    pub slot: String,
    /// Header checksum, integrity trailer, padding and size fields all check out.
    pub intact: bool,
}

pub fn decrypt(raw: &[u8]) -> Res<Decrypted> {
    let h = parse_header(raw)?;
    let tr = trailer_size(h.flags);
    let end = h.stored;
    if end > raw.len() || end < HDR + tr {
        return Err("The save is truncated (stored length does not fit the file).".into());
    }
    let mut payload = raw[HDR..end - tr].to_vec();
    let mut intact = h.checksum_ok;
    if h.flags & INTEGRITY != 0 {
        intact &= save_tag(&raw[..end - TAG])[..] == raw[end - TAG..end];
    }
    if h.flags & ENCRYPTED != 0 {
        if payload.is_empty() || payload.len() % 16 != 0 {
            return Err("Encrypted payload has an invalid length.".into());
        }
        ctr_crypt(&mut payload);
        let n = *payload.last().unwrap() as usize;
        let pad_ok = (1..=16).contains(&n) && payload[payload.len() - n..].iter().all(|&b| b as usize == n);
        if !pad_ok {
            return Err("Decryption produced invalid padding. Wrong game version or damaged save.".into());
        }
        payload.truncate(payload.len() - n);
    }
    intact &= HDR + payload.len() == h.clear;
    let want = h.decoded.checked_sub(HDR).ok_or("Bad decoded size in header.")?;
    let jsav = lz4_flex::block::decompress(&payload, want).map_err(|e| format!("LZ4 decompression failed: {e}"))?;
    intact &= jsav.len() == want;
    if jsav.len() < 16 || &jsav[..4] != b"JSAV" {
        return Err("Decrypted data is not a JSAV document.".into());
    }
    Ok(Decrypted { jsav, title: h.title, slot: h.slot, intact })
}

/// True for a save the game encrypted and sealed, with every check passing: the only kind that can
/// be shared (`crate::share`). An unlocked or unsealed file is never one.
pub fn sealed(raw: &[u8]) -> bool {
    parse_header(raw).is_ok_and(|h| h.flags & ENCRYPTED != 0 && h.flags & INTEGRITY != 0) && decrypt(raw).is_ok_and(|d| d.intact)
}

/// Build a new SARC from a JSAV blob, using the original save as the header template.
/// The result is decrypted again and compared before it is returned.
pub fn encrypt(jsav: &[u8], template: &[u8]) -> Res<Vec<u8>> {
    let h = parse_header(template)?;
    let comp = lz4_flex::block::compress(jsav);
    let tr = trailer_size(h.flags);
    let mut ct = comp.clone();
    if h.flags & ENCRYPTED != 0 {
        let n = 16 - ct.len() % 16;
        ct.extend(std::iter::repeat(n as u8).take(n));
        ctr_crypt(&mut ct);
    }
    let new_end = HDR + ct.len() + tr;
    let old_end = h.stored;
    let out_size = if template.len() > old_end && template.len() > new_end { template.len() } else { new_end };
    let mut out = vec![0u8; out_size];
    let n = out_size.min(template.len());
    out[..n].copy_from_slice(&template[..n]);

    let mut hd = template[..HDR].to_vec();
    put_u32(&mut hd, OFF_CLEAR, (HDR + comp.len()) as u32);
    if h.flags & ENCRYPTED != 0 {
        put_u32(&mut hd, OFF_DECODED, (HDR + jsav.len()) as u32);
    }
    put_u32(&mut hd, OFF_STORED, new_end as u32);
    let cs = header_checksum(&hd);
    put_u32(&mut hd, OFF_CSUM, cs);
    out[..HDR].copy_from_slice(&hd);
    out[HDR..HDR + ct.len()].copy_from_slice(&ct);
    if tr != 0 && old_end >= TAG && old_end <= template.len() {
        out[new_end - TAG..new_end].copy_from_slice(&template[old_end - TAG..old_end]);
    }
    if h.flags & INTEGRITY != 0 {
        let tag = save_tag(&out[..new_end - TAG]);
        out[new_end - TAG..new_end].copy_from_slice(&tag);
    }

    let back = decrypt(&out)?;
    if !back.intact || back.jsav != jsav {
        return Err("Round-trip check failed: the new save does not decrypt back to the edited data.".into());
    }
    Ok(out)
}
