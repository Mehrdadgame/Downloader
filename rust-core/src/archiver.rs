use crate::models::ExtractResult;
use flate2::read::GzDecoder;
use std::collections::HashSet;
use std::fs::{self, File};
use std::io;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use tar::Archive;
use zip::result::ZipError;
use zip::ZipArchive;

/// Check whether a filename looks like a supported extractable archive (skips non-first split volumes).
pub fn is_extractable_archive(path: &Path) -> bool {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if name.is_empty() {
        return false;
    }
    // Skip non-first split RAR parts (e.g. .part2.rar, .part03.rar)
    if let Some(pos) = name.rfind(".part") {
        let rest = &name[pos + 5..];
        if let Some((num_str, ext)) = rest.split_once('.') {
            if ext == "rar" && num_str.chars().all(|c| c.is_ascii_digit()) {
                if let Ok(n) = num_str.parse::<u32>() {
                    return n <= 1;
                }
            }
        }
    }
    name.ends_with(".zip")
        || name.ends_with(".rar")
        || name.ends_with(".7z")
        || name.ends_with(".tar")
        || name.ends_with(".tar.gz")
        || name.ends_with(".tgz")
        || name.ends_with(".tar.bz2")
        || name.ends_with(".tbz2")
        || name.ends_with(".tar.xz")
        || name.ends_with(".txz")
        || name.ends_with(".001")
}

/// Build a deduplicated, ordered list of candidate passwords from explicit sources only:
/// 1) manual user password, 2) hints published on the source webpage, 3) user's saved passwords.
/// Never performs brute-force or dictionary cracking.
pub fn build_password_candidates(
    manual: Option<&str>,
    page_hints: &[String],
    saved_passwords: &[String],
) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut push = |raw: &str| {
        let trimmed = raw.trim();
        if !trimmed.is_empty() && seen.insert(trimmed.to_string()) {
            out.push(trimmed.to_string());
        }
    };
    if let Some(m) = manual {
        push(m);
    }
    for h in page_hints {
        push(h);
    }
    for s in saved_passwords {
        push(s);
    }
    out
}

/// Compute a safe, non-colliding output folder `<dest_root>/<stem>`.
pub fn resolve_extract_folder(archive_path: &Path, dest_root: &Path) -> PathBuf {
    let raw_name = archive_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Extracted");
    let lower = raw_name.to_ascii_lowercase();
    let stem = if lower.ends_with(".tar.gz") {
        &raw_name[..raw_name.len() - 7]
    } else if lower.ends_with(".tar.bz2") {
        &raw_name[..raw_name.len() - 8]
    } else if lower.ends_with(".tar.xz") {
        &raw_name[..raw_name.len() - 7]
    } else if let Some(pos) = lower.rfind(".part") {
        let rest = &lower[pos + 5..];
        if rest.ends_with(".rar") {
            &raw_name[..pos]
        } else {
            archive_path.file_stem().and_then(|s| s.to_str()).unwrap_or("Extracted")
        }
    } else {
        archive_path.file_stem().and_then(|s| s.to_str()).unwrap_or("Extracted")
    };
    let safe_stem = {
        let cleaned = crate::utils::sanitize_filename(stem);
        if cleaned.is_empty() { "Extracted".to_string() } else { cleaned }
    };
    let mut candidate = dest_root.join(&safe_stem);
    if !candidate.exists() {
        return candidate;
    }
    for i in 1..1000 {
        let alt = dest_root.join(format!("{} ({})", safe_stem, i));
        if !alt.exists() {
            candidate = alt;
            break;
        }
    }
    candidate
}

pub fn extract_archive(
    archive_path: &Path,
    dest_root: Option<&Path>,
    manual_password: Option<&str>,
    page_hints: &[String],
    saved_passwords: &[String],
    delete_after: bool,
) -> ExtractResult {
    if !archive_path.exists() {
        return ExtractResult {
            success: false,
            extracted_path: None,
            files_count: 0,
            used_password: None,
            needs_password: false,
            tool_required: None,
            message: Some("Archive file does not exist on disk.".to_string()),
        };
    }

    let parent_dir = dest_root
        .filter(|p| !p.as_os_str().is_empty())
        .or_else(|| archive_path.parent())
        .unwrap_or_else(|| Path::new("."));
    if let Err(e) = fs::create_dir_all(parent_dir) {
        return ExtractResult {
            success: false,
            extracted_path: None,
            files_count: 0,
            used_password: None,
            needs_password: false,
            tool_required: None,
            message: Some(format!("Cannot create destination folder: {}", e)),
        };
    }

    let target_dir = resolve_extract_folder(archive_path, parent_dir);
    let candidates = build_password_candidates(manual_password, page_hints, saved_passwords);
    let name_lower = archive_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let result = if name_lower.ends_with(".zip") {
        let zip_res = extract_zip_pure_rust(archive_path, &target_dir, &candidates);
        if !zip_res.success && !zip_res.needs_password && find_tool("unar").is_some() {
            // Fallback to bundled unar for uncommon ZIP methods (e.g. Deflate64, BZip2, LZMA)
            extract_with_available_tool(archive_path, &target_dir, &candidates)
        } else {
            zip_res
        }
    } else if name_lower.ends_with(".tar") {
        extract_tar_plain(archive_path, &target_dir)
    } else if name_lower.ends_with(".tar.gz") || name_lower.ends_with(".tgz") {
        extract_tar_gz(archive_path, &target_dir)
    } else {
        extract_with_available_tool(archive_path, &target_dir, &candidates)
    };

    if result.success {
        // Avoid ugly double-nesting `<stem>/<stem>/...` when archive wraps everything in one folder
        let final_path = collapse_single_nested_dir(&target_dir);
        if delete_after {
            let _ = fs::remove_file(archive_path);
        }
        return ExtractResult {
            extracted_path: Some(final_path.to_string_lossy().to_string()),
            ..result
        };
    } else {
        // Clean up empty folder on failure
        let _ = fs::remove_dir(&target_dir);
        result
    }
}

/// Pure-Rust ZIP extraction supporting unencrypted, ZipCrypto, and AES-256 encrypted archives.
/// Zero subprocess spawning — 100% Mac App Store Sandbox compliant!
fn extract_zip_pure_rust(
    archive_path: &Path,
    target_dir: &Path,
    candidates: &[String],
) -> ExtractResult {
    // 1. Try unencrypted first
    match try_zip_with_password(archive_path, target_dir, None) {
        Ok(count) => {
            return ExtractResult {
                success: true,
                extracted_path: Some(target_dir.to_string_lossy().to_string()),
                files_count: count,
                used_password: None,
                needs_password: false,
                tool_required: None,
                message: None,
            };
        }
        Err(ZipAttemptErr::WrongPassword) => {}
        Err(ZipAttemptErr::Fatal(msg)) => {
            return ExtractResult {
                success: false,
                extracted_path: None,
                files_count: 0,
                used_password: None,
                needs_password: false,
                tool_required: None,
                message: Some(msg),
            };
        }
    }

    // 2. Try explicit candidate passwords (manual -> page hints -> user saved list)
    for pw in candidates {
        // Clean any partial output from a failed attempt before retrying
        let _ = fs::remove_dir_all(target_dir);
        match try_zip_with_password(archive_path, target_dir, Some(pw)) {
            Ok(count) => {
                return ExtractResult {
                    success: true,
                    extracted_path: Some(target_dir.to_string_lossy().to_string()),
                    files_count: count,
                    used_password: Some(pw.clone()),
                    needs_password: false,
                    tool_required: None,
                    message: None,
                };
            }
            Err(ZipAttemptErr::WrongPassword) => continue,
            Err(ZipAttemptErr::Fatal(msg)) => {
                return ExtractResult {
                    success: false,
                    extracted_path: None,
                    files_count: 0,
                    used_password: None,
                    needs_password: false,
                    tool_required: None,
                    message: Some(msg),
                };
            }
        }
    }

    let _ = fs::remove_dir_all(target_dir);
    ExtractResult {
        success: false,
        extracted_path: None,
        files_count: 0,
        used_password: None,
        needs_password: true,
        tool_required: None,
        message: Some(
            "This archive is password-protected and none of the detected or saved passwords matched."
                .to_string(),
        ),
    }
}

enum ZipAttemptErr {
    WrongPassword,
    Fatal(String),
}

fn try_zip_with_password(
    archive_path: &Path,
    target_dir: &Path,
    password: Option<&str>,
) -> Result<usize, ZipAttemptErr> {
    let file = File::open(archive_path).map_err(|e| ZipAttemptErr::Fatal(e.to_string()))?;
    let mut archive = ZipArchive::new(file).map_err(|e| ZipAttemptErr::Fatal(e.to_string()))?;
    fs::create_dir_all(target_dir).map_err(|e| ZipAttemptErr::Fatal(e.to_string()))?;

    let mut count = 0usize;
    for i in 0..archive.len() {
        let entry_result = match password {
            Some(pw) => archive.by_index_decrypt(i, pw.as_bytes()),
            None => archive.by_index(i),
        };
        let mut entry = match entry_result {
            Ok(e) => e,
            Err(ZipError::UnsupportedArchive(msg)) if msg.to_ascii_lowercase().contains("password") => {
                return Err(ZipAttemptErr::WrongPassword);
            }
            Err(ZipError::InvalidPassword) => {
                return Err(ZipAttemptErr::WrongPassword);
            }
            Err(e) => {
                let s = e.to_string().to_ascii_lowercase();
                if s.contains("password") || s.contains("invalid") {
                    return Err(ZipAttemptErr::WrongPassword);
                }
                return Err(ZipAttemptErr::Fatal(e.to_string()));
            }
        };

        // Zip-Slip guard: never allow entries to escape `target_dir`
        let Some(rel_path) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            continue;
        };
        let out_path = target_dir.join(rel_path);
        if entry.is_dir() {
            let _ = fs::create_dir_all(&out_path);
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent).map_err(|e| ZipAttemptErr::Fatal(e.to_string()))?;
            }
            let mut outfile =
                File::create(&out_path).map_err(|e| ZipAttemptErr::Fatal(e.to_string()))?;
            if let Err(e) = io::copy(&mut entry, &mut outfile) {
                let msg = e.to_string().to_ascii_lowercase();
                // ZipCrypto can fail CRC/auth check during read when password is wrong
                if password.is_some()
                    && (msg.contains("crc")
                        || msg.contains("invalid")
                        || msg.contains("password")
                        || msg.contains("decrypt")
                        || msg.contains("corrupt"))
                {
                    return Err(ZipAttemptErr::WrongPassword);
                }
                return Err(ZipAttemptErr::Fatal(e.to_string()));
            }
            count += 1;
        }
    }
    Ok(count)
}

fn extract_tar_plain(archive_path: &Path, target_dir: &Path) -> ExtractResult {
    let Ok(file) = File::open(archive_path) else {
        return fail("Cannot open TAR archive.");
    };
    unpack_tar(Archive::new(file), target_dir)
}

fn extract_tar_gz(archive_path: &Path, target_dir: &Path) -> ExtractResult {
    let Ok(file) = File::open(archive_path) else {
        return fail("Cannot open TAR.GZ archive.");
    };
    unpack_tar(Archive::new(GzDecoder::new(file)), target_dir)
}

fn unpack_tar<R: io::Read>(mut archive: Archive<R>, target_dir: &Path) -> ExtractResult {
    if let Err(e) = fs::create_dir_all(target_dir) {
        return fail(format!("Cannot create folder: {}", e));
    }
    let mut count = 0usize;
    let Ok(entries) = archive.entries() else {
        return fail("Failed reading TAR entries.");
    };
    for entry in entries.flatten() {
        let Ok(path) = entry.path() else { continue };
        // Zip-Slip guard
        if path
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::RootDir | Component::Prefix(_)))
        {
            continue;
        }
        let mut e = entry;
        if e.unpack_in(target_dir).unwrap_or(false) {
            count += 1;
        }
    }
    ExtractResult {
        success: true,
        extracted_path: Some(target_dir.to_string_lossy().to_string()),
        files_count: count,
        used_password: None,
        needs_password: false,
        tool_required: None,
        message: None,
    }
}

fn prepare_hidden_cmd(bin: &Path) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(bin);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Optional external extractor for RAR / 7Z / TAR.BZ2 / TAR.XZ using safe argv arrays (no shell).
/// Supports `unar`, `7zz`, `7z`, `unrar`, macOS `/usr/bin/bsdtar`, and Windows `tar.exe`.
fn extract_with_available_tool(
    archive_path: &Path,
    target_dir: &Path,
    candidates: &[String],
) -> ExtractResult {
    let _ = fs::create_dir_all(target_dir);

    // 1. Prefer `unar` (bundled inside Contents/Helpers/unar for App Sandbox compatibility, or Homebrew fallback)
    if let Some(bin) = find_tool("unar") {
        let attempts: Vec<Option<&str>> = std::iter::once(None)
            .chain(candidates.iter().map(|s| Some(s.as_str())))
            .collect();
        let mut last_error: Option<String> = None;
        let mut saw_password_error = false;
        for pw in attempts {
            let _ = fs::remove_dir_all(target_dir);
            let _ = fs::create_dir_all(target_dir);
            let mut cmd = prepare_hidden_cmd(&bin);
            cmd.arg("-force-overwrite")
                .arg("-no-directory")
                .arg("-quiet")
                .arg("-output-directory")
                .arg(target_dir);
            if let Some(p) = pw {
                cmd.arg("-password").arg(p);
            } else {
                cmd.arg("-password").arg("");
            }
            cmd.arg(archive_path);
            match cmd.output() {
                Ok(out) => {
                    if out.status.success() {
                        return ok_dir(target_dir, pw.map(|s| s.to_string()));
                    }
                    let combined = format!(
                        "{}\n{}",
                        String::from_utf8_lossy(&out.stdout),
                        String::from_utf8_lossy(&out.stderr)
                    );
                    let low = combined.to_ascii_lowercase();
                    let is_pw_err = low.contains("password")
                        || low.contains("passphrase")
                        || low.contains("decrypt")
                        || low.contains("encrypted");
                    if is_pw_err {
                        saw_password_error = true;
                        continue;
                    }
                    let trimmed = combined.trim();
                    last_error = Some(if trimmed.is_empty() {
                        format!("unar exited with status {}", out.status)
                    } else {
                        trimmed.to_string()
                    });
                    // Do not keep trying passwords if the error isn't password-related (e.g. missing .part2.rar)
                    break;
                }
                Err(e) => {
                    last_error = Some(format!(
                        "Could not execute unar ({}): {}",
                        bin.display(),
                        e
                    ));
                    break;
                }
            }
        }
        if saw_password_error {
            return needs_pw();
        }
        if let Some(msg) = last_error {
            return fail(msg);
        }
        return needs_pw();
    }

    // 2. Try `7zz` / `7z`
    if let Some(bin) = find_tool("7zz").or_else(|| find_tool("7z")) {
        let attempts: Vec<Option<&str>> = std::iter::once(None)
            .chain(candidates.iter().map(|s| Some(s.as_str())))
            .collect();
        for pw in attempts {
            let _ = fs::remove_dir_all(target_dir);
            let _ = fs::create_dir_all(target_dir);
            let mut cmd = prepare_hidden_cmd(&bin);
            cmd.arg("x").arg("-y").arg(format!("-o{}", target_dir.display()));
            if let Some(p) = pw {
                cmd.arg(format!("-p{}", p));
            } else {
                cmd.arg("-p");
            }
            cmd.arg(archive_path);
            if let Ok(out) = cmd.output() {
                if out.status.success() {
                    return ok_dir(target_dir, pw.map(|s| s.to_string()));
                }
                let err = String::from_utf8_lossy(&out.stderr).to_ascii_lowercase();
                if !err.contains("password") && !err.contains("wrong") && !err.contains("data error") && pw.is_some() {
                    return fail(err.trim().to_string());
                }
            }
        }
        return needs_pw();
    }

    // 3. Try `unrar`
    if let Some(bin) = find_tool("unrar") {
        let attempts: Vec<Option<&str>> = std::iter::once(None)
            .chain(candidates.iter().map(|s| Some(s.as_str())))
            .collect();
        for pw in attempts {
            let _ = fs::remove_dir_all(target_dir);
            let _ = fs::create_dir_all(target_dir);
            let mut cmd = prepare_hidden_cmd(&bin);
            cmd.arg("x").arg("-o+");
            if let Some(p) = pw {
                cmd.arg(format!("-p{}", p));
            } else {
                cmd.arg("-p-");
            }
            cmd.arg(archive_path).arg(target_dir);
            if let Ok(out) = cmd.output() {
                if out.status.success() {
                    return ok_dir(target_dir, pw.map(|s| s.to_string()));
                }
            }
        }
        return needs_pw();
    }

    // 4. Fallback to built-in `bsdtar` (macOS) or `tar.exe` (Windows 10/11) for unencrypted archives
    let bsdtar_candidates = [
        PathBuf::from("/usr/bin/bsdtar"),
        PathBuf::from(r"C:\Windows\System32\tar.exe"),
    ];
    if let Some(bsdtar) = bsdtar_candidates.iter().find(|p| p.exists()) {
        let out = prepare_hidden_cmd(bsdtar)
            .arg("-xf")
            .arg(archive_path)
            .arg("-C")
            .arg(target_dir)
            .output();
        if let Ok(o) = out {
            if o.status.success() {
                return ok_dir(target_dir, None);
            }
            let err = String::from_utf8_lossy(&o.stderr).to_string();
            let low = err.to_ascii_lowercase();
            if low.contains("passphrase") || low.contains("encrypted") || low.contains("password") {
                return ExtractResult {
                    success: false,
                    extracted_path: None,
                    files_count: 0,
                    used_password: None,
                    needs_password: true,
                    tool_required: Some("unar / 7z".to_string()),
                    message: Some(
                        "Encrypted RAR/7z archives require `unar` or `7-Zip` (`7z`) installed."
                            .to_string(),
                    ),
                };
            }
        }
    }

    ExtractResult {
        success: false,
        extracted_path: None,
        files_count: 0,
        used_password: None,
        needs_password: false,
        tool_required: Some("unar / 7z".to_string()),
        message: Some(
            "RAR/7z extraction requires `unar` or `7-Zip` (`7z`). ZIP and TAR.GZ are built-in."
                .to_string(),
        ),
    }
}

fn find_tool(name: &str) -> Option<PathBuf> {
    let exe_name = if cfg!(target_os = "windows") {
        format!("{}.exe", name)
    } else {
        name.to_string()
    };

    // 1. Check bundled helpers (macOS `Contents/Helpers/<name>`, Windows beside exe or `resources/`)
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let beside = dir.join(&exe_name);
            if beside.exists() {
                return Some(beside);
            }
            let res_dir = dir.join("resources").join(&exe_name);
            if res_dir.exists() {
                return Some(res_dir);
            }
            if let Some(contents_dir) = dir.parent() {
                let bundled = contents_dir.join("Helpers").join(&exe_name);
                if bundled.exists() {
                    return Some(bundled);
                }
            }
        }
    }

    // 2. Fallback to platform standard install paths
    #[cfg(target_os = "windows")]
    {
        let win_dirs = [
            r"C:\Program Files\7-Zip",
            r"C:\Program Files (x86)\7-Zip",
            r"C:\Program Files\WinRAR",
        ];
        for dir in win_dirs {
            let p = Path::new(dir).join(&exe_name);
            if p.exists() {
                return Some(p);
            }
        }
        if let Ok(path_var) = std::env::var("PATH") {
            for entry in std::env::split_paths(&path_var) {
                let p = entry.join(&exe_name);
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        for dir in ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"] {
            let p = Path::new(dir).join(&exe_name);
            if p.exists() {
                return Some(p);
            }
        }
    }
    None
}

fn ok_dir(dir: &Path, used_password: Option<String>) -> ExtractResult {
    let count = count_files(dir);
    ExtractResult {
        success: true,
        extracted_path: Some(dir.to_string_lossy().to_string()),
        files_count: count,
        used_password,
        needs_password: false,
        tool_required: None,
        message: None,
    }
}

fn count_files(dir: &Path) -> usize {
    let mut n = 0usize;
    if let Ok(rd) = fs::read_dir(dir) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_dir() {
                n += count_files(&p);
            } else {
                n += 1;
            }
        }
    }
    n
}

fn collapse_single_nested_dir(dir: &Path) -> PathBuf {
    let Ok(entries) = fs::read_dir(dir) else {
        return dir.to_path_buf();
    };
    let items: Vec<_> = entries
        .flatten()
        .filter(|e| e.file_name().to_str() != Some("__MACOSX"))
        .collect();
    if items.len() == 1 && items[0].path().is_dir() {
        return items[0].path();
    }
    dir.to_path_buf()
}

fn needs_pw() -> ExtractResult {
    ExtractResult {
        success: false,
        extracted_path: None,
        files_count: 0,
        used_password: None,
        needs_password: true,
        tool_required: None,
        message: Some(
            "Password required: none of the detected or saved passwords matched."
                .to_string(),
        ),
    }
}

fn fail(msg: impl Into<String>) -> ExtractResult {
    ExtractResult {
        success: false,
        extracted_path: None,
        files_count: 0,
        used_password: None,
        needs_password: false,
        tool_required: None,
        message: Some(msg.into()),
    }
}
