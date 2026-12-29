use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaFormat {
    pub format_id: String,
    pub ext: String,
    pub resolution: String,
    pub filesize_bytes: Option<u64>,
    pub has_video: bool,
    pub has_audio: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaProbeResult {
    pub url: String,
    pub title: String,
    pub duration_secs: Option<u64>,
    pub thumbnail: Option<String>,
    pub formats: Vec<MediaFormat>,
    pub ytdlp_available: bool,
    pub ytdlp_path: Option<String>,
}

pub fn find_ytdlp() -> Option<PathBuf> {
    let exe_name = if cfg!(target_os = "windows") {
        "yt-dlp.exe"
    } else {
        "yt-dlp"
    };
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for cand in [dir.join(exe_name), dir.join("resources").join(exe_name)] {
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

fn hidden_cmd(bin: &Path) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(bin);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd
}

pub fn probe_media(url: &str) -> Result<MediaProbeResult, String> {
    if !crate::utils::is_http_url_str(url) {
        return Err("Only http/https video URLs are supported.".to_string());
    }
    let Some(bin) = find_ytdlp() else {
        let hint = if cfg!(target_os = "windows") {
            "Install yt-dlp with: winget install yt-dlp.yt-dlp"
        } else {
            "Install yt-dlp with: brew install yt-dlp"
        };
        return Err(format!("yt-dlp not found. {}", hint));
    };
    let out = hidden_cmd(&bin)
        .args(["-J", "--no-playlist", "--no-warnings", url.trim()])
        .output()
        .map_err(|e| format!("Failed launching yt-dlp: {}", e))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("yt-dlp failed: {}", err.trim()));
    }
    let val: Value =
        serde_json::from_slice(&out.stdout).map_err(|e| format!("Invalid yt-dlp JSON: {}", e))?;
    let title = val
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("Video")
        .to_string();
    let duration_secs = val.get("duration").and_then(Value::as_f64).map(|d| d as u64);
    let thumbnail = val.get("thumbnail").and_then(Value::as_str).map(|s| s.to_string());

    let mut formats = Vec::new();
    if let Some(arr) = val.get("formats").and_then(Value::as_array) {
        for f in arr {
            let Some(fid) = f.get("format_id").and_then(Value::as_str) else { continue };
            let ext = f.get("ext").and_then(Value::as_str).unwrap_or("mp4").to_string();
            let vcodec = f.get("vcodec").and_then(Value::as_str).unwrap_or("none");
            let acodec = f.get("acodec").and_then(Value::as_str).unwrap_or("none");
            let has_video = vcodec != "none";
            let has_audio = acodec != "none";
            let height = f.get("height").and_then(Value::as_u64);
            let resolution = match (has_video, height) {
                (true, Some(h)) => format!("{}p", h),
                (true, None) => "video".to_string(),
                (false, _) => "audio only".to_string(),
            };
            let filesize_bytes = f
                .get("filesize")
                .and_then(Value::as_u64)
                .or_else(|| f.get("filesize_approx").and_then(Value::as_u64));
            formats.push(MediaFormat {
                format_id: fid.to_string(),
                ext,
                resolution,
                filesize_bytes,
                has_video,
                has_audio,
            });
        }
    }
    Ok(MediaProbeResult {
        url: url.trim().to_string(),
        title,
        duration_secs,
        thumbnail,
        formats,
        ytdlp_available: true,
        ytdlp_path: Some(bin.to_string_lossy().into_owned()),
    })
}

pub fn build_ytdlp_download_cmd(
    url: &str,
    dest_dir: &Path,
    format_id: Option<&str>,
    audio_only: bool,
) -> Result<Command, String> {
    if !crate::utils::is_http_url_str(url) {
        return Err("Only http/https video URLs are supported.".to_string());
    }
    let bin = find_ytdlp().ok_or_else(|| {
        if cfg!(target_os = "windows") {
            "yt-dlp not found. Install with: winget install yt-dlp.yt-dlp".to_string()
        } else {
            "yt-dlp not found. Install with: brew install yt-dlp".to_string()
        }
    })?;
    let mut cmd = hidden_cmd(&bin);
    cmd.arg("--newline")
        .arg("--no-playlist")
        .arg("-o")
        .arg(dest_dir.join("%(title).150s.%(ext)s"));
    if audio_only {
        cmd.args(["-x", "--audio-format", "mp3"]);
    } else if let Some(fid) = format_id.filter(|s| !s.trim().is_empty()) {
        cmd.arg("-f").arg(format!("{}+bestaudio/best", fid.trim()));
    } else {
        cmd.arg("-f").arg("bv*+ba/b");
    }
    cmd.arg(url.trim());
    Ok(cmd)
}

pub fn parse_ytdlp_progress(line: &str) -> Option<f64> {
    let re = Regex::new(r"\[download\]\s+(\d{1,3}(?:\.\d+)?)%").ok()?;
    re.captures(line)?.get(1)?.as_str().parse::<f64>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ytdlp_progress() {
        assert_eq!(parse_ytdlp_progress("[download]  47.2% of ~120.50MiB at  6.32MiB/s ETA 00:10"), Some(47.2));
        assert_eq!(parse_ytdlp_progress("[download] 100% of 12.00MiB in 00:02"), Some(100.0));
        assert_eq!(parse_ytdlp_progress("unrelated line"), None);
    }
}
