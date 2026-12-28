use crate::models::FileCategory;
use once_cell::sync::Lazy;
use percent_encoding::percent_decode_str;
use regex::Regex;
use std::path::{Path, PathBuf};
use url::Url;

static RE_CD_FILENAME_STAR: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r#"(?i)filename\*\s*=\s*(?:UTF-8|utf-8)''([^;\r\n]+)"#).expect("valid regex")
});
static RE_CD_FILENAME: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r#"(?i)filename\s*=\s*(?:"([^"\r\n]+)"|([^;\r\n]+))"#).expect("valid regex")
});
static RE_TRACKER_NAME: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r#"(?i)(?:^|[_./-])(pixel|beacon|spacer|tracking|analytics|1x1|blank|clear|favicon|apple-touch-icon)(?:$|[_./-])"#)
        .expect("valid regex")
});

/// Returns true for HTTP/HTTPS URLs that can be downloaded or scanned.
pub fn is_http_url_str(candidate: &str) -> bool {
    let trimmed = candidate.trim();
    if trimmed.is_empty() || trimmed.len() > 4096 {
        return false;
    }
    match Url::parse(trimmed) {
        Ok(u) => matches!(u.scheme(), "http" | "https") && u.host_str().is_some(),
        Err(_) => false,
    }
}

/// Normalize a URL for deduplication (removes fragment, normalizes host casing, trims trailing slash on root).
pub fn canonical_url(raw: &str) -> String {
    let trimmed = raw.trim();
    let Ok(mut parsed) = Url::parse(trimmed) else {
        return trimmed.to_string();
    };
    parsed.set_fragment(None);
    if let Some(host) = parsed.host_str().map(|h| h.to_ascii_lowercase()) {
        let _ = parsed.set_host(Some(&host));
    }
    parsed.to_string()
}

/// Parse filename from an HTTP Content-Disposition header (supports RFC 5987 UTF-8 Persian/Unicode names).
pub fn parse_content_disposition(header_val: &str) -> Option<String> {
    if let Some(caps) = RE_CD_FILENAME_STAR.captures(header_val) {
        if let Some(m) = caps.get(1) {
            let decoded = percent_decode_str(m.as_str().trim())
                .decode_utf8_lossy()
                .to_string();
            let clean = sanitize_filename(&decoded);
            if !clean.is_empty() {
                return Some(clean);
            }
        }
    }
    if let Some(caps) = RE_CD_FILENAME.captures(header_val) {
        let raw = caps.get(1).or_else(|| caps.get(2)).map(|m| m.as_str().trim());
        if let Some(name) = raw {
            let decoded = percent_decode_str(name).decode_utf8_lossy().to_string();
            let clean = sanitize_filename(&decoded);
            if !clean.is_empty() {
                return Some(clean);
            }
        }
    }
    None
}

/// Derive a clean, safe filename from a URL (and optional MIME/extension fallback).
pub fn filename_from_url(raw_url: &str, content_type: Option<&str>) -> String {
    if let Ok(parsed) = Url::parse(raw_url) {
        if let Some(segments) = parsed.path_segments() {
            if let Some(last) = segments.last().filter(|s| !s.is_empty()) {
                let decoded = percent_decode_str(last).decode_utf8_lossy().to_string();
                let sanitized = sanitize_filename(&decoded);
                if !sanitized.is_empty() && sanitized != "." && sanitized != ".." {
                    if extension_of(&sanitized).is_none() {
                        if let Some(ext) = content_type.and_then(extension_for_mime) {
                            return format!("{}.{}", sanitized, ext);
                        }
                    }
                    return sanitized;
                }
            }
        }
        // Check common query params like ?file=report.pdf or ?filename=...
        for (k, v) in parsed.query_pairs() {
            if matches!(k.to_ascii_lowercase().as_str(), "file" | "filename" | "name" | "download")
            {
                let sanitized = sanitize_filename(&v);
                if !sanitized.is_empty() {
                    return sanitized;
                }
            }
        }
        if let Some(host) = parsed.host_str() {
            let ext = content_type.and_then(extension_for_mime).unwrap_or("bin");
            return sanitize_filename(&format!("download-{}.{}", host, ext));
        }
    }
    "download.bin".to_string()
}

/// Remove illegal filesystem characters while preserving Unicode (including Persian/Arabic script).
pub fn sanitize_filename(raw: &str) -> String {
    let base = raw.trim().replace('\\', "/");
    let leaf = base.rsplit('/').next().unwrap_or(&base);
    let mut out = String::with_capacity(leaf.len());
    for ch in leaf.chars() {
        if ch.is_control() || matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
            out.push('_');
        } else {
            out.push(ch);
        }
    }
    let trimmed = out.trim_matches(|c: char| c.is_whitespace() || c == '.');
    let collapsed = trimmed
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if collapsed.is_empty() {
        return String::new();
    }
    // Limit filename byte length safely below macOS APFS 255-byte component limit
    truncate_utf8_bytes(&collapsed, 200)
}

fn truncate_utf8_bytes(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_string();
    }
    // Preserve extension if present
    if let Some((stem, ext)) = s.rsplit_once('.') {
        if ext.len() <= 16 && !stem.is_empty() {
            let allowed_stem = max_bytes.saturating_sub(ext.len() + 1);
            let mut end = allowed_stem.min(stem.len());
            while end > 0 && !stem.is_char_boundary(end) {
                end -= 1;
            }
            if end > 0 {
                return format!("{}.{}", &stem[..end], ext);
            }
        }
    }
    let mut end = max_bytes.min(s.len());
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_string()
}

pub fn extension_of(filename: &str) -> Option<String> {
    let (_, ext) = filename.rsplit_once('.')?;
    let clean = ext.trim().to_ascii_lowercase();
    if clean.is_empty() || clean.len() > 12 || !clean.chars().all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    Some(clean)
}

pub fn extension_from_url(raw_url: &str) -> Option<String> {
    let parsed = Url::parse(raw_url).ok()?;
    let last = parsed.path_segments()?.last()?;
    let decoded = percent_decode_str(last).decode_utf8_lossy();
    extension_of(&decoded)
}

pub fn extension_for_mime(mime: &str) -> Option<&'static str> {
    let core = mime.split(';').next()?.trim().to_ascii_lowercase();
    match core.as_str() {
        "application/pdf" => Some("pdf"),
        "application/zip" | "application/x-zip-compressed" => Some("zip"),
        "application/gzip" | "application/x-gzip" => Some("gz"),
        "application/x-tar" => Some("tar"),
        "application/x-7z-compressed" => Some("7z"),
        "application/vnd.rar" | "application/x-rar-compressed" => Some("rar"),
        "application/x-apple-diskimage" => Some("dmg"),
        "application/json" => Some("json"),
        "application/xml" | "text/xml" => Some("xml"),
        "text/plain" => Some("txt"),
        "text/csv" => Some("csv"),
        "text/markdown" => Some("md"),
        "text/html" => Some("html"),
        "image/jpeg" => Some("jpg"),
        "image/png" => Some("png"),
        "image/webp" => Some("webp"),
        "image/gif" => Some("gif"),
        "image/svg+xml" => Some("svg"),
        "image/avif" => Some("avif"),
        "image/heic" => Some("heic"),
        "audio/mpeg" => Some("mp3"),
        "audio/mp4" | "audio/x-m4a" => Some("m4a"),
        "audio/wav" | "audio/x-wav" => Some("wav"),
        "audio/flac" => Some("flac"),
        "audio/ogg" => Some("ogg"),
        "audio/aac" => Some("aac"),
        "video/mp4" => Some("mp4"),
        "video/webm" => Some("webm"),
        "video/quicktime" => Some("mov"),
        "video/x-matroska" => Some("mkv"),
        "video/x-msvideo" => Some("avi"),
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document" => Some("docx"),
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" => Some("xlsx"),
        "application/vnd.openxmlformats-officedocument.presentationml.presentation" => Some("pptx"),
        "application/epub+zip" => Some("epub"),
        _ => None,
    }
}

pub fn classify_category(ext: Option<&str>, content_type: Option<&str>) -> FileCategory {
    if let Some(e) = ext {
        match e.to_ascii_lowercase().as_str() {
            "mp4" | "mkv" | "mov" | "avi" | "webm" | "flv" | "wmv" | "m4v" | "mpg" | "mpeg"
            | "ts" => return FileCategory::Videos,
            "mp3" | "wav" | "flac" | "aac" | "m4a" | "ogg" | "opus" | "wma" | "aiff" | "alac" => {
                return FileCategory::Audio
            }
            "jpg" | "jpeg" | "png" | "gif" | "webp" | "svg" | "bmp" | "tiff" | "tif" | "avif"
            | "heic" | "heif" | "ico" | "psd" | "raw" | "dng" => return FileCategory::Images,
            "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "ods" | "odp"
            | "rtf" | "txt" | "md" | "epub" | "mobi" | "csv" | "pages" | "numbers" | "key"
            | "djvu" => return FileCategory::Documents,
            "zip" | "rar" | "7z" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "zst" | "lz4" | "iso"
            | "cab" | "r00" | "r01" | "r02" | "001" | "002" | "003" => return FileCategory::Archives,
            "dmg" | "pkg" | "app" | "exe" | "msi" | "deb" | "rpm" | "apk" | "ipa" | "appimage"
            | "bin" => return FileCategory::Software,
            "json" | "yaml" | "yml" | "toml" | "xml" | "sql" | "rs" | "swift" | "py" | "js"
            | "mjs" | "css" | "html" | "htm" | "sh" | "c" | "cpp" | "h" | "go" | "java" | "kt"
            | "wasm" | "parquet" => return FileCategory::Code,
            _ => {}
        }
    }
    if let Some(ct) = content_type {
        let low = ct.to_ascii_lowercase();
        if low.starts_with("video/") {
            return FileCategory::Videos;
        }
        if low.starts_with("audio/") {
            return FileCategory::Audio;
        }
        if low.starts_with("image/") {
            return FileCategory::Images;
        }
        if low.contains("pdf") || low.contains("word") || low.contains("epub") || low.contains("text/csv") {
            return FileCategory::Documents;
        }
        if low.contains("zip") || low.contains("tar") || low.contains("compressed") || low.contains("rar") {
            return FileCategory::Archives;
        }
        if low.contains("apple-diskimage") || low.contains("octet-stream") {
            return FileCategory::Software;
        }
    }
    FileCategory::Other
}

/// Returns true for typical web boilerplate assets (CSS, JS, fonts, tracking pixels, favicons).
pub fn is_page_asset(url: &str, ext: Option<&str>, source_kind: &str) -> bool {
    if matches!(ext, Some("css" | "js" | "mjs" | "map" | "woff" | "woff2" | "ttf" | "otf" | "eot" | "ico" | "webmanifest")) {
        return true;
    }
    if matches!(source_kind, "link_stylesheet" | "link_icon") {
        return true;
    }
    if RE_TRACKER_NAME.is_match(url) {
        return true;
    }
    false
}

/// Returns true if a URL looks like a likely downloadable file (by extension, including split archives).
pub fn has_downloadable_extension(ext: Option<&str>) -> bool {
    let Some(e) = ext else { return false };
    if matches!(
        e,
        "mp4" | "mkv" | "mov" | "avi" | "webm" | "m4v"
            | "mp3" | "wav" | "flac" | "aac" | "m4a" | "ogg" | "opus"
            | "jpg" | "jpeg" | "png" | "gif" | "webp" | "svg" | "avif" | "heic" | "psd" | "tif" | "tiff"
            | "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "epub" | "mobi" | "rtf" | "txt" | "csv" | "md" | "djvu"
            | "zip" | "rar" | "7z" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "zst" | "iso"
            | "dmg" | "pkg" | "exe" | "msi" | "deb" | "rpm" | "apk" | "appimage"
            | "json" | "xml" | "parquet" | "sql"
    ) {
        return true;
    }
    // Split archive volumes like .001, .002, .r00, .r01
    if e.len() == 3 && e.chars().all(|c| c.is_ascii_digit()) {
        return true;
    }
    if e.len() == 3 && e.starts_with('r') && e[1..].chars().all(|c| c.is_ascii_digit()) {
        return true;
    }
    false
}

/// Resolve a non-colliding output path inside `dir` (e.g. `report.pdf` -> `report (1).pdf`).
pub fn resolve_unique_path(dir: &Path, desired_filename: &str) -> PathBuf {
    let clean = {
        let s = sanitize_filename(desired_filename);
        if s.is_empty() {
            "download.bin".to_string()
        } else {
            s
        }
    };
    let candidate = dir.join(&clean);
    if !candidate.exists() && !part_path_for(&candidate).exists() {
        return candidate;
    }
    let (stem, ext) = match clean.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() && e.len() <= 12 => (s.to_string(), Some(e.to_string())),
        _ => (clean.clone(), None),
    };
    for i in 1..10_000 {
        let name = match &ext {
            Some(e) => format!("{} ({}).{}", stem, i, e),
            None => format!("{} ({})", stem, i),
        };
        let p = dir.join(name);
        if !p.exists() && !part_path_for(&p).exists() {
            return p;
        }
    }
    dir.join(format!("{}-{}", uuid::Uuid::new_v4(), clean))
}

pub fn part_path_for(target: &Path) -> PathBuf {
    let mut os = target.as_os_str().to_os_string();
    os.push(".lhpart");
    PathBuf::from(os)
}

/// Detect multi-part archive group key and part number (e.g. `Game.part03.rar` -> `("Game", 3)`, `arch.7z.002` -> `("arch.7z", 2)`).
pub fn multipart_info(filename: &str) -> Option<(String, u32)> {
    let lower = filename.to_ascii_lowercase();
    if let Some(pos) = lower.rfind(".part") {
        let rest = &lower[pos + 5..];
        if let Some((num_str, ext)) = rest.split_once('.') {
            if matches!(ext, "rar" | "zip" | "7z")
                && !num_str.is_empty()
                && num_str.chars().all(|c| c.is_ascii_digit())
            {
                if let Ok(n) = num_str.parse::<u32>() {
                    return Some((filename[..pos].to_string(), n));
                }
            }
        }
    }
    if let Some((stem, ext)) = filename.rsplit_once('.') {
        if ext.len() == 3 && ext.chars().all(|c| c.is_ascii_digit()) {
            if let Ok(n) = ext.parse::<u32>() {
                if n >= 1 {
                    return Some((stem.to_string(), n));
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_utf8_content_disposition() {
        let h = "attachment; filename*=UTF-8''%DA%AF%D8%B2%D8%A7%D8%B1%D8%B4%202026.pdf";
        assert_eq!(parse_content_disposition(h).as_deref(), Some("گزارش 2026.pdf"));
    }

    #[test]
    fn parses_quoted_content_disposition() {
        let h = r#"attachment; filename="archive-v1.2.zip""#;
        assert_eq!(parse_content_disposition(h).as_deref(), Some("archive-v1.2.zip"));
    }

    #[test]
    fn sanitizes_preserving_persian() {
        assert_eq!(sanitize_filename("  کتاب/فصل:اول?.pdf  "), "فصل_اول_.pdf");
        assert_eq!(sanitize_filename("کتاب:فصل أول?.pdf"), "کتاب_فصل أول_.pdf");
        assert_eq!(sanitize_filename("../../evil:name?.pdf"), "evil_name_.pdf");
    }

    #[test]
    fn classifies_categories() {
        assert_eq!(classify_category(Some("mp4"), None), FileCategory::Videos);
        assert_eq!(classify_category(Some("pdf"), None), FileCategory::Documents);
        assert_eq!(classify_category(Some("tar"), None), FileCategory::Archives);
        assert_eq!(classify_category(Some("dmg"), None), FileCategory::Software);
        assert_eq!(classify_category(None, Some("audio/mpeg")), FileCategory::Audio);
    }

    #[test]
    fn parses_multipart_archives() {
        assert_eq!(multipart_info("Game.part01.rar"), Some(("Game".to_string(), 1)));
        assert_eq!(multipart_info("Game.part13.rar"), Some(("Game".to_string(), 13)));
        assert_eq!(multipart_info("backup.7z.002"), Some(("backup.7z".to_string(), 2)));
        assert_eq!(multipart_info("single.rar"), None);
    }
}
