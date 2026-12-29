use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TorrentFileEntry {
    pub path: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TorrentMetadata {
    pub name: String,
    pub info_hash: Option<String>,
    pub total_bytes: u64,
    pub trackers: Vec<String>,
    pub files: Vec<TorrentFileEntry>,
    pub is_magnet: bool,
    pub aria2c_available: bool,
    pub aria2c_path: Option<String>,
}

pub fn is_magnet_uri(s: &str) -> bool {
    s.trim().to_ascii_lowercase().starts_with("magnet:?xt=")
}

pub fn find_aria2c() -> Option<PathBuf> {
    let exe_name = if cfg!(target_os = "windows") {
        "aria2c.exe"
    } else {
        "aria2c"
    };
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for cand in [
                dir.join(exe_name),
                dir.join("resources").join(exe_name),
            ] {
                if cand.exists() {
                    return Some(cand);
                }
            }
            if let Some(contents) = dir.parent() {
                let bundled = contents.join("Helpers").join(exe_name);
                if bundled.exists() {
                    return Some(bundled);
                }
            }
        }
    }
    #[cfg(target_os = "windows")]
    {
        for dir in [r"C:\Program Files\aria2", r"C:\Program Files (x86)\aria2"] {
            let p = Path::new(dir).join(exe_name);
            if p.exists() {
                return Some(p);
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        for dir in ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"] {
            let p = Path::new(dir).join(exe_name);
            if p.exists() {
                return Some(p);
            }
        }
    }
    if let Ok(path_var) = std::env::var("PATH") {
        for entry in std::env::split_paths(&path_var) {
            let p = entry.join(exe_name);
            if p.exists() {
                return Some(p);
            }
        }
    }
    None
}

pub fn parse_magnet_uri(uri: &str) -> Result<TorrentMetadata, String> {
    let trimmed = uri.trim();
    if !is_magnet_uri(trimmed) {
        return Err("Invalid magnet URI (expected magnet:?xt=...).".to_string());
    }
    let query = trimmed.split_once('?').map(|(_, q)| q).unwrap_or("");
    let mut name = None;
    let mut info_hash = None;
    let mut trackers = Vec::new();
    for pair in query.split('&') {
        let Some((k, v)) = pair.split_once('=') else { continue };
        let decoded = percent_encoding::percent_decode_str(&v.replace('+', " "))
            .decode_utf8_lossy()
            .into_owned();
        match k {
            "xt" => {
                if let Some(h) = decoded.strip_prefix("urn:btih:").or_else(|| decoded.strip_prefix("urn:btmh:1220")) {
                    info_hash = Some(h.to_ascii_lowercase());
                }
            }
            "dn" => {
                if !decoded.trim().is_empty() {
                    name = Some(decoded.trim().to_string());
                }
            }
            "tr" => {
                if !decoded.trim().is_empty() && !trackers.contains(&decoded) {
                    trackers.push(decoded);
                }
            }
            _ => {}
        }
    }
    let aria = find_aria2c();
    Ok(TorrentMetadata {
        name: name.unwrap_or_else(|| {
            info_hash
                .as_deref()
                .map(|h| format!("torrent-{}", &h[..h.len().min(8)]))
                .unwrap_or_else(|| "Magnet Download".to_string())
        }),
        info_hash,
        total_bytes: 0,
        trackers,
        files: Vec::new(),
        is_magnet: true,
        aria2c_available: aria.is_some(),
        aria2c_path: aria.map(|p| p.to_string_lossy().into_owned()),
    })
}

/// Minimal pure-Rust Bencode decoder returning parsed value and raw byte spans for `info_hash`.
#[derive(Debug, Clone)]
enum BVal {
    Int(i64),
    Bytes(Vec<u8>),
    List(Vec<BVal>),
    Dict(BTreeMap<Vec<u8>, (BVal, usize, usize)>),
}

fn parse_bencode(data: &[u8], pos: &mut usize) -> Result<BVal, String> {
    if *pos >= data.len() {
        return Err("Unexpected end of bencode data".to_string());
    }
    match data[*pos] {
        b'i' => {
            *pos += 1;
            let end = data[*pos..].iter().position(|&b| b == b'e').ok_or("Unterminated int")?;
            let s = std::str::from_utf8(&data[*pos..*pos + end]).map_err(|e| e.to_string())?;
            let n = s.parse::<i64>().map_err(|e| e.to_string())?;
            *pos += end + 1;
            Ok(BVal::Int(n))
        }
        b'l' => {
            *pos += 1;
            let mut list = Vec::new();
            while *pos < data.len() && data[*pos] != b'e' {
                list.push(parse_bencode(data, pos)?);
            }
            if *pos >= data.len() { return Err("Unterminated list".to_string()); }
            *pos += 1;
            Ok(BVal::List(list))
        }
        b'd' => {
            *pos += 1;
            let mut map = BTreeMap::new();
            while *pos < data.len() && data[*pos] != b'e' {
                let key = match parse_bencode(data, pos)? {
                    BVal::Bytes(b) => b,
                    _ => return Err("Bencode dict key must be bytes".to_string()),
                };
                let start = *pos;
                let val = parse_bencode(data, pos)?;
                let end = *pos;
                map.insert(key, (val, start, end));
            }
            if *pos >= data.len() { return Err("Unterminated dict".to_string()); }
            *pos += 1;
            Ok(BVal::Dict(map))
        }
        b'0'..=b'9' => {
            let colon = data[*pos..].iter().position(|&b| b == b':').ok_or("Missing ':' in string")?;
            let len_s = std::str::from_utf8(&data[*pos..*pos + colon]).map_err(|e| e.to_string())?;
            let len = len_s.parse::<usize>().map_err(|e| e.to_string())?;
            *pos += colon + 1;
            if *pos + len > data.len() {
                return Err("Truncated bencode string".to_string());
            }
            let bytes = data[*pos..*pos + len].to_vec();
            *pos += len;
            Ok(BVal::Bytes(bytes))
        }
        other => Err(format!("Unexpected bencode byte: {}", other)),
    }
}

/// Pure-Rust FIPS 180-4 SHA-1 strictly for computing BitTorrent `info_hash` (zero extra deps).
pub fn sha1_hex(input: &[u8]) -> String {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let bit_len = (input.len() as u64).wrapping_mul(8);
    let mut msg = input.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[i * 4], chunk[i * 4 + 1], chunk[i * 4 + 2], chunk[i * 4 + 3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for i in 0..80 {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A827999u32),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1u32),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDCu32),
                _ => (b ^ c ^ d, 0xCA62C1D6u32),
            };
            let temp = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(w[i]);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }
    h.iter().map(|x| format!("{:08x}", x)).collect()
}

pub fn parse_torrent_bytes(data: &[u8]) -> Result<TorrentMetadata, String> {
    let mut pos = 0usize;
    let root = match parse_bencode(data, &mut pos)? {
        BVal::Dict(m) => m,
        _ => return Err("Torrent file root must be a bencode dictionary.".to_string()),
    };

    let mut trackers = Vec::new();
    if let Some((BVal::Bytes(b), _, _)) = root.get(b"announce".as_slice()) {
        trackers.push(String::from_utf8_lossy(b).into_owned());
    }
    if let Some((BVal::List(tiers), _, _)) = root.get(b"announce-list".as_slice()) {
        for tier in tiers {
            if let BVal::List(urls) = tier {
                for u in urls {
                    if let BVal::Bytes(b) = u {
                        let s = String::from_utf8_lossy(b).into_owned();
                        if !trackers.contains(&s) {
                            trackers.push(s);
                        }
                    }
                }
            }
        }
    }

    let (info, info_start, info_end) = match root.get(b"info".as_slice()) {
        Some((BVal::Dict(m), s, e)) => (m, *s, *e),
        _ => return Err("Torrent file missing 'info' dictionary.".to_string()),
    };
    let info_hash = Some(sha1_hex(&data[info_start..info_end]));

    let name = info
        .get(b"name".as_slice())
        .and_then(|(v, _, _)| match v {
            BVal::Bytes(b) => Some(String::from_utf8_lossy(b).into_owned()),
            _ => None,
        })
        .unwrap_or_else(|| "Torrent".to_string());

    let mut files = Vec::new();
    let mut total_bytes = 0u64;
    if let Some((BVal::List(flist), _, _)) = info.get(b"files".as_slice()) {
        for entry in flist {
            if let BVal::Dict(fd) = entry {
                let len = fd
                    .get(b"length".as_slice())
                    .and_then(|(v, _, _)| match v {
                        BVal::Int(n) if *n >= 0 => Some(*n as u64),
                        _ => None,
                    })
                    .unwrap_or(0);
                let path = fd
                    .get(b"path".as_slice())
                    .and_then(|(v, _, _)| match v {
                        BVal::List(parts) => Some(
                            parts
                                .iter()
                                .filter_map(|p| match p {
                                    BVal::Bytes(b) => Some(String::from_utf8_lossy(b).into_owned()),
                                    _ => None,
                                })
                                .collect::<Vec<_>>()
                                .join("/"),
                        ),
                        _ => None,
                    })
                    .unwrap_or_else(|| "file".to_string());
                total_bytes = total_bytes.saturating_add(len);
                files.push(TorrentFileEntry { path, size_bytes: len });
            }
        }
    } else if let Some((BVal::Int(len), _, _)) = info.get(b"length".as_slice()) {
        let sz = (*len).max(0) as u64;
        total_bytes = sz;
        files.push(TorrentFileEntry {
            path: name.clone(),
            size_bytes: sz,
        });
    }

    let aria = find_aria2c();
    Ok(TorrentMetadata {
        name,
        info_hash,
        total_bytes,
        trackers,
        files,
        is_magnet: false,
        aria2c_available: aria.is_some(),
        aria2c_path: aria.map(|p| p.to_string_lossy().into_owned()),
    })
}

pub fn parse_torrent_file(path: &Path) -> Result<TorrentMetadata, String> {
    let bytes = std::fs::read(path)
        .map_err(|e| format!("Cannot read torrent file '{}': {}", path.display(), e))?;
    parse_torrent_bytes(&bytes)
}

/// Download a `.torrent` file path or `magnet:?` URI using `aria2c` (no shell, stops seeding at 0s).
pub fn run_aria2c_command(source: &str, dest_dir: &Path) -> Result<Command, String> {
    let bin = find_aria2c().ok_or_else(|| {
        if cfg!(target_os = "windows") {
            "BitTorrent downloads require aria2c. Install it with: winget install aria2.aria2".to_string()
        } else {
            "BitTorrent downloads require aria2c. Install it with: brew install aria2".to_string()
        }
    })?;
    let mut cmd = Command::new(bin);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd.arg("--seed-time=0")
        .arg("--follow-torrent=true")
        .arg("--summary-interval=1")
        .arg("--console-log-level=notice")
        .arg("--dir")
        .arg(dest_dir)
        .arg(source);
    Ok(cmd)
}

/// Parse one aria2c progress line into `(downloaded_pct, speed_bps)`.
pub fn parse_aria2c_progress(line: &str) -> Option<(f64, f64)> {
    let re_pct = Regex::new(r"\((\d{1,3})%\)").ok()?;
    let pct = re_pct
        .captures(line)?
        .get(1)?
        .as_str()
        .parse::<f64>()
        .ok()?
        .clamp(0.0, 100.0);
    let re_dl = Regex::new(r"DL:([0-9.]+)(KiB|MiB|GiB|KB|MB|GB|B)").ok()?;
    let speed = re_dl
        .captures(line)
        .and_then(|c| {
            let v: f64 = c.get(1)?.as_str().parse().ok()?;
            let mult = match c.get(2)?.as_str() {
                "GiB" | "GB" => 1024.0 * 1024.0 * 1024.0,
                "MiB" | "MB" => 1024.0 * 1024.0,
                "KiB" | "KB" => 1024.0,
                _ => 1.0,
            };
            Some(v * mult)
        })
        .unwrap_or(0.0);
    Some((pct, speed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha1_matches_fips_vector() {
        assert_eq!(sha1_hex(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
    }

    #[test]
    fn parses_magnet_and_torrent_bencode() {
        let m = parse_magnet_uri("magnet:?xt=urn:btih:0123456789ABCDEF0123456789abcdef01234567&dn=Ubuntu+ISO&tr=udp%3A%2F%2Ftracker.example.org%3A6969").unwrap();
        assert_eq!(m.name, "Ubuntu ISO");
        assert_eq!(m.info_hash.as_deref(), Some("0123456789abcdef0123456789abcdef01234567"));
        assert_eq!(m.trackers.len(), 1);

        // Minimal single-file torrent bencode
        let torrent = b"d8:announce26:http://tracker.example/ann4:infod6:lengthi4096e4:name8:test.iso12:piece lengthi16384e6:pieces20:01234567890123456789ee";
        let meta = parse_torrent_bytes(torrent).unwrap();
        assert_eq!(meta.name, "test.iso");
        assert_eq!(meta.total_bytes, 4096);
        assert_eq!(meta.files.len(), 1);
        assert_eq!(meta.info_hash.as_ref().unwrap().len(), 40);
    }

    #[test]
    fn parses_aria2c_progress_lines() {
        let (pct, spd) = parse_aria2c_progress("[#abc123 12MiB/100MiB(12%) CN:8 DL:4.5MiB ETA:19s]").unwrap();
        assert_eq!(pct, 12.0);
        assert!((spd - 4.5 * 1024.0 * 1024.0).abs() < 10.0);
    }
}
