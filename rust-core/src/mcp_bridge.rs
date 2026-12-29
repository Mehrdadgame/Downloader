use crate::archiver;
use crate::downloader::DownloadManager;
use crate::models::{
    DownloadStatus, EnqueueItemInput, EnqueueRequest, ExtractRequest, ScanOptions,
};
use crate::prober;
use crate::scraper;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

pub const BRIDGE_INFO_FILE: &str = "mcp_bridge.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BridgeInfo {
    pub host: String,
    pub port: u16,
    pub token: String,
    pub version: String,
}

/// Write owner-only (`0600`) bridge discovery info so `linkharbor-mcp` can connect live to the open app.
pub fn write_bridge_info(state_dir: &Path, info: &BridgeInfo) -> Result<(), String> {
    fs::create_dir_all(state_dir).map_err(|e| e.to_string())?;
    let path = state_dir.join(BRIDGE_INFO_FILE);
    let data = serde_json::to_vec_pretty(info).map_err(|e| e.to_string())?;
    fs::write(&path, data).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

pub fn remove_bridge_info(state_dir: &Path) {
    let _ = fs::remove_file(state_dir.join(BRIDGE_INFO_FILE));
}

fn user_home_dir() -> Option<PathBuf> {
    std::env::var("HOME")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| std::env::var("USERPROFILE").ok().filter(|s| !s.trim().is_empty()))
        .map(PathBuf::from)
}

/// Validate destination path requested by an AI harness (blocks traversal and sensitive dirs).
pub fn validate_safe_destination(raw: &str, default_dir: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(default_dir.to_string());
    }
    let expanded = if let Some(rest) = trimmed.strip_prefix("~/").or_else(|| trimmed.strip_prefix("~\\")) {
        if let Some(home) = user_home_dir() {
            home.join(rest)
        } else {
            PathBuf::from(trimmed)
        }
    } else {
        PathBuf::from(trimmed)
    };
    if !expanded.is_absolute() {
        return Err("destination_dir must be an absolute path (or start with ~/ ).".to_string());
    }
    if expanded
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        return Err("destination_dir must not contain '..' path traversal.".to_string());
    }
    let s = expanded.to_string_lossy();
    let blocked_unix = [
        "/etc",
        "/System",
        "/Library",
        "/usr",
        "/bin",
        "/sbin",
        "/var",
        "/private/etc",
    ];
    if blocked_unix
        .iter()
        .any(|p| s.as_ref() == *p || s.starts_with(&format!("{}/", p)))
    {
        return Err(format!(
            "Refusing to write to sensitive system path '{}'.",
            s
        ));
    }
    // Block Windows system directories case-insensitively (even when validated cross-platform)
    let norm_win = s.replace('/', "\\").to_ascii_lowercase();
    let win_prefixes = [
        "c:\\windows",
        "c:\\program files",
        "c:\\program files (x86)",
        "c:\\programdata",
        "c:\\system volume information",
    ];
    if win_prefixes
        .iter()
        .any(|p| norm_win == *p || norm_win.starts_with(&format!("{}\\", p)))
    {
        return Err(format!(
            "Refusing to write to sensitive system path '{}'.",
            s
        ));
    }
    // Block hidden dotfiles/dirs inside home directory like ~/.ssh, ~/.gnupg, ~/.aws, ~/.config
    if let Some(home) = user_home_dir() {
        if let Ok(rel) = expanded.strip_prefix(&home) {
            if let Some(Component::Normal(first)) = rel.components().next() {
                let first_s = first.to_string_lossy();
                if first_s.starts_with('.') {
                    return Err(format!(
                        "Refusing to write inside hidden home directory '~/{}'.",
                        first_s
                    ));
                }
            }
        }
    }
    Ok(s.into_owned())
}

/// Constant-time string comparison for Bearer token verification.
pub fn secure_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in ab.iter().zip(bb.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Canonical MCP `tools/list` schema shared between live bridge & standalone `linkharbor-mcp`.
pub fn tool_definitions() -> Value {
    json!({
        "tools": [
            {
                "name": "scan_page",
                "description": "Scan a webpage URL (or raw HTML / Index of / directory) to discover downloadable files, sizes, categories, pagination, and explicit archive password hints.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "url": { "type": "string", "description": "HTTP(S) webpage URL (supports #fragment like #dlbox)." },
                        "raw_html": { "type": "string", "description": "Optional raw HTML to scan locally." },
                        "include_images": { "type": "boolean", "default": false },
                        "include_page_assets": { "type": "boolean", "default": false },
                        "max_pages": { "type": "integer", "minimum": 1, "maximum": 10, "default": 1 },
                        "regex_filter": { "type": "string" }
                    },
                    "required": ["url"]
                }
            },
            {
                "name": "probe_links",
                "description": "Concurrently HEAD/Range-probe URLs to inspect exact file sizes, server filenames, MIME types, and resumability before downloading.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "urls": { "type": "array", "items": { "type": "string" } }
                    },
                    "required": ["urls"]
                }
            },
            {
                "name": "enqueue_downloads",
                "description": "Add one or more HTTP(S) download URLs to LinkHarbor's multi-segment Rust download queue.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "items": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "url": { "type": "string" },
                                    "filename": { "type": "string" },
                                    "expected_sha256": { "type": "string" },
                                    "password_hints": { "type": "array", "items": { "type": "string" } },
                                    "referer": { "type": "string" }
                                },
                                "required": ["url"]
                            }
                        },
                        "destination_dir": { "type": "string" },
                        "auto_categorize": { "type": "boolean" },
                        "start_paused": { "type": "boolean", "default": false }
                    },
                    "required": ["items"]
                }
            },
            {
                "name": "download_and_wait",
                "description": "Queue a single file, wait until it completes (saving agent polling tokens), optionally verify expected_sha256, and optionally extract if it is an archive.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "url": { "type": "string" },
                        "filename": { "type": "string" },
                        "destination_dir": { "type": "string" },
                        "expected_sha256": { "type": "string" },
                        "extract": { "type": "boolean", "default": false },
                        "password": { "type": "string" },
                        "timeout_secs": { "type": "integer", "minimum": 5, "maximum": 1800, "default": 300 }
                    },
                    "required": ["url"]
                }
            },
            {
                "name": "smart_scan_and_download",
                "description": "One-shot helper: scan a webpage (optionally across multiple pages), filter by extensions or regex, and either preview (dry_run) or enqueue all matching downloads.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "url": { "type": "string" },
                        "extensions": { "type": "array", "items": { "type": "string" }, "description": "Filter extensions e.g. [\"pdf\", \"zip\", \"rar\"]." },
                        "regex_filter": { "type": "string" },
                        "max_pages": { "type": "integer", "minimum": 1, "maximum": 10, "default": 1 },
                        "include_images": { "type": "boolean", "default": false },
                        "destination_dir": { "type": "string" },
                        "dry_run": { "type": "boolean", "default": false }
                    },
                    "required": ["url"]
                }
            },
            {
                "name": "list_downloads",
                "description": "List LinkHarbor downloads with live progress, speed (bytes/sec), ETA, save paths, and SHA-256 status.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "status": { "type": "string", "enum": ["all", "active", "queued", "paused", "completed", "failed"] }
                    }
                }
            },
            {
                "name": "control_download",
                "description": "Control downloads: pause, resume, cancel, retry, remove, pause_all, resume_all, clear_completed, or refresh_url (replace an expired link while preserving partial bytes).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "action": {
                            "type": "string",
                            "enum": ["pause", "resume", "cancel", "retry", "remove", "pause_all", "resume_all", "clear_completed", "refresh_url"]
                        },
                        "id": { "type": "string" },
                        "new_url": { "type": "string" },
                        "delete_file": { "type": "boolean", "default": false }
                    },
                    "required": ["action"]
                }
            },
            {
                "name": "extract_archive",
                "description": "Extract a completed ZIP (incl. AES-256), TAR, TAR.GZ, RAR, or 7z archive into a folder using explicit page password hints, saved passwords, or a supplied password.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "id": { "type": "string" },
                        "destination_dir": { "type": "string" },
                        "password": { "type": "string" },
                        "delete_after": { "type": "boolean" }
                    },
                    "required": ["id"]
                }
            },
            {
                "name": "verify_sha256",
                "description": "Compute SHA-256 checksum for a completed download and optionally compare it against expected_sha256.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "id": { "type": "string" },
                        "expected_sha256": { "type": "string" }
                    },
                    "required": ["id"]
                }
            },
            {
                "name": "fetch_huggingface_model",
                "description": "List or download AI model files (GGUF, Safetensors) from Hugging Face with automatic LFS SHA-256 verification and optional mirror/token support.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "repo": { "type": "string", "description": "Repo ID like Qwen/Qwen3-8B or full huggingface.co URL." },
                        "mirror": { "type": "string" },
                        "token": { "type": "string" },
                        "filter": { "type": "string", "description": "Optional filename substring like Q4_K_M." },
                        "dry_run": { "type": "boolean", "default": true },
                        "destination_dir": { "type": "string" }
                    },
                    "required": ["repo"]
                }
            },
            {
                "name": "download_torrent",
                "description": "Parse and download a .torrent file path or magnet:? URI using LinkHarbor's torrent parser and aria2c.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "source": { "type": "string", "description": "magnet:? URI or local .torrent file path." },
                        "destination_dir": { "type": "string" },
                        "dry_run": { "type": "boolean", "default": false }
                    },
                    "required": ["source"]
                }
            }
        ]
    })
}

/// Execute an MCP tool call directly against a `DownloadManager`.
pub async fn execute_tool(
    manager: &Arc<DownloadManager>,
    name: &str,
    args: Value,
) -> Result<Value, String> {
    let cfg = manager.config().await;
    match name {
        "scan_page" => {
            let url = args
                .get("url")
                .and_then(Value::as_str)
                .ok_or_else(|| "Missing required 'url'".to_string())?;
            let opts = ScanOptions {
                include_images: args.get("include_images").and_then(Value::as_bool).unwrap_or(false),
                include_page_assets: args.get("include_page_assets").and_then(Value::as_bool).unwrap_or(false),
                deduplicate: true,
                raw_html: args.get("raw_html").and_then(Value::as_str).map(|s| s.to_string()),
                regex_filter: args.get("regex_filter").and_then(Value::as_str).map(|s| s.to_string()),
                max_pages: args.get("max_pages").and_then(Value::as_u64).map(|n| n as usize),
                ..Default::default()
            };
            let existing = manager.existing_urls().await;
            let client = manager.client().await;
            let res = scraper::scan_page(&client, url, &opts, &existing, &cfg.user_agent).await?;
            serde_json::to_value(res).map_err(|e| e.to_string())
        }
        "probe_links" => {
            let urls: Vec<String> = args
                .get("urls")
                .and_then(Value::as_array)
                .ok_or_else(|| "Missing required 'urls' array".to_string())?
                .iter()
                .filter_map(Value::as_str)
                .map(|s| s.to_string())
                .collect();
            let client = manager.client().await;
            let res = prober::probe_many(&client, urls, &cfg.user_agent, 8).await;
            serde_json::to_value(res).map_err(|e| e.to_string())
        }
        "enqueue_downloads" => {
            let raw_items = args
                .get("items")
                .and_then(Value::as_array)
                .ok_or_else(|| "Missing required 'items' array".to_string())?;
            let dest_opt = match args.get("destination_dir").and_then(Value::as_str) {
                Some(d) => Some(validate_safe_destination(d, &cfg.default_download_dir)?),
                None => None,
            };
            let mut items = Vec::with_capacity(raw_items.len());
            for entry in raw_items {
                let Some(u) = entry.get("url").and_then(Value::as_str) else { continue };
                let hints = entry
                    .get("password_hints")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(Value::as_str).map(|s| s.to_string()).collect())
                    .unwrap_or_default();
                items.push(EnqueueItemInput {
                    url: u.to_string(),
                    filename: entry.get("filename").and_then(Value::as_str).map(|s| s.to_string()),
                    source_page: entry.get("referer").and_then(Value::as_str).map(|s| s.to_string()),
                    category: None,
                    expected_size: None,
                    content_type: None,
                    password_hints: hints,
                    cookies: None,
                    referer: entry.get("referer").and_then(Value::as_str).map(|s| s.to_string()),
                    custom_headers: None,
                    expected_sha256: entry.get("expected_sha256").and_then(Value::as_str).map(|s| s.to_lowercase()),
                    source_label: Some("AI".to_string()),
                });
            }
            let created = manager
                .enqueue(EnqueueRequest {
                    items,
                    destination_dir: dest_opt,
                    start_paused: args.get("start_paused").and_then(Value::as_bool).unwrap_or(false),
                    auto_categorize: args.get("auto_categorize").and_then(Value::as_bool),
                })
                .await?;
            serde_json::to_value(created).map_err(|e| e.to_string())
        }
        "download_and_wait" => {
            let url = args
                .get("url")
                .and_then(Value::as_str)
                .ok_or_else(|| "Missing required 'url'".to_string())?;
            let dest_opt = match args.get("destination_dir").and_then(Value::as_str) {
                Some(d) => Some(validate_safe_destination(d, &cfg.default_download_dir)?),
                None => None,
            };
            let expected_sha = args
                .get("expected_sha256")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_ascii_lowercase())
                .filter(|s| !s.is_empty());
            let should_extract = args.get("extract").and_then(Value::as_bool).unwrap_or(false);
            let manual_pw = args.get("password").and_then(Value::as_str).map(|s| s.to_string());
            let timeout_secs = args.get("timeout_secs").and_then(Value::as_u64).unwrap_or(300).clamp(5, 1800);

            let created = manager
                .enqueue(EnqueueRequest {
                    items: vec![EnqueueItemInput {
                        url: url.to_string(),
                        filename: args.get("filename").and_then(Value::as_str).map(|s| s.to_string()),
                        source_page: None,
                        category: None,
                        expected_size: None,
                        content_type: None,
                        password_hints: Vec::new(),
                        cookies: None,
                        referer: None,
                        custom_headers: None,
                        expected_sha256: expected_sha.clone(),
                        source_label: Some("AI".to_string()),
                    }],
                    destination_dir: dest_opt.clone(),
                    start_paused: false,
                    auto_categorize: None,
                })
                .await?;
            let item = created
                .into_iter()
                .next()
                .ok_or_else(|| "Failed to enqueue URL (check http/https scheme)".to_string())?;
            let id = item.id.clone();

            let deadline = tokio::time::Instant::now() + Duration::from_secs(timeout_secs);
            let final_item = loop {
                if tokio::time::Instant::now() > deadline {
                    return Err(format!(
                        "Timed out waiting for download {} after {}s (it is still in LinkHarbor's queue).",
                        id, timeout_secs
                    ));
                }
                let snap = manager.snapshot().await;
                if let Some(cur) = snap.items.into_iter().find(|i| i.id == id) {
                    match cur.status {
                        DownloadStatus::Completed => break cur,
                        DownloadStatus::Failed | DownloadStatus::Canceled => {
                            return Err(cur.error_message.unwrap_or_else(|| "Download failed".to_string()));
                        }
                        _ => {}
                    }
                } else {
                    return Err("Download was removed before completing.".to_string());
                }
                tokio::time::sleep(Duration::from_millis(250)).await;
            };

            let actual_sha = if final_item.sha256.is_some() {
                final_item.sha256.clone()
            } else if expected_sha.is_some() {
                manager.verify_sha256(&id).await.ok()
            } else {
                None
            };
            let sha_verified = match (&expected_sha, &actual_sha) {
                (Some(exp), Some(act)) => Some(exp == act),
                _ => None,
            };

            let extract_res = if should_extract
                && archiver::is_extractable_archive(Path::new(&final_item.save_path))
            {
                Some(
                    manager
                        .extract_archive(ExtractRequest {
                            id: id.clone(),
                            destination_dir: dest_opt,
                            password: manual_pw,
                            delete_after: None,
                        })
                        .await?,
                )
            } else {
                None
            };

            Ok(json!({
                "id": final_item.id,
                "filename": final_item.filename,
                "save_path": final_item.save_path,
                "size_bytes": final_item.total_bytes.unwrap_or(final_item.downloaded_bytes),
                "sha256": actual_sha,
                "expected_sha256": expected_sha,
                "sha256_verified": sha_verified,
                "extracted": extract_res,
            }))
        }
        "smart_scan_and_download" => {
            let url = args
                .get("url")
                .and_then(Value::as_str)
                .ok_or_else(|| "Missing required 'url'".to_string())?;
            let dry_run = args.get("dry_run").and_then(Value::as_bool).unwrap_or(false);
            let ext_filter: Vec<String> = args
                .get("extensions")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(|s| s.trim_start_matches('.').to_ascii_lowercase())
                        .collect()
                })
                .unwrap_or_default();
            let opts = ScanOptions {
                include_images: args.get("include_images").and_then(Value::as_bool).unwrap_or(false),
                deduplicate: true,
                regex_filter: args.get("regex_filter").and_then(Value::as_str).map(|s| s.to_string()),
                max_pages: args.get("max_pages").and_then(Value::as_u64).map(|n| n as usize),
                ..Default::default()
            };
            let existing = manager.existing_urls().await;
            let client = manager.client().await;
            let scan = scraper::scan_page(&client, url, &opts, &existing, &cfg.user_agent).await?;
            let matched: Vec<_> = scan
                .links
                .into_iter()
                .filter(|l| {
                    if ext_filter.is_empty() {
                        return true;
                    }
                    l.extension
                        .as_deref()
                        .map(|e| ext_filter.contains(&e.to_ascii_lowercase()))
                        .unwrap_or(false)
                })
                .collect();

            if dry_run {
                return Ok(json!({
                    "dry_run": true,
                    "page_title": scan.page_title,
                    "pages_scanned": scan.pages_scanned,
                    "requires_browser": scan.requires_browser,
                    "detected_passwords": scan.detected_passwords,
                    "matched_count": matched.len(),
                    "links": matched,
                }));
            }

            let dest_opt = match args.get("destination_dir").and_then(Value::as_str) {
                Some(d) => Some(validate_safe_destination(d, &cfg.default_download_dir)?),
                None => None,
            };
            let hints = scan.detected_passwords.clone();
            let inputs = matched
                .iter()
                .map(|l| EnqueueItemInput {
                    url: l.url.clone(),
                    filename: Some(l.filename.clone()),
                    source_page: Some(scan.source_url.clone()),
                    category: Some(l.category),
                    expected_size: l.size_bytes,
                    content_type: l.content_type.clone(),
                    password_hints: hints.clone(),
                    cookies: None,
                    referer: Some(scan.source_url.clone()),
                    custom_headers: None,
                    expected_sha256: None,
                    source_label: Some("AI".to_string()),
                })
                .collect();
            let created = manager
                .enqueue(EnqueueRequest {
                    items: inputs,
                    destination_dir: dest_opt,
                    start_paused: false,
                    auto_categorize: None,
                })
                .await?;
            Ok(json!({
                "page_title": scan.page_title,
                "pages_scanned": scan.pages_scanned,
                "requires_browser": scan.requires_browser,
                "detected_passwords": scan.detected_passwords,
                "enqueued_count": created.len(),
                "items": created,
            }))
        }
        "list_downloads" => {
            let status_filter = args
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("all")
                .to_ascii_lowercase();
            let snap = manager.snapshot().await;
            let items: Vec<_> = snap
                .items
                .into_iter()
                .filter(|i| match status_filter.as_str() {
                    "active" => matches!(i.status, DownloadStatus::Connecting | DownloadStatus::Downloading),
                    "queued" => i.status == DownloadStatus::Queued,
                    "paused" => i.status == DownloadStatus::Paused,
                    "completed" => i.status == DownloadStatus::Completed,
                    "failed" => matches!(i.status, DownloadStatus::Failed | DownloadStatus::Canceled),
                    _ => true,
                })
                .collect();
            Ok(json!({
                "global_speed_bps": snap.global_speed_bps,
                "active_count": snap.active_count,
                "queued_count": snap.queued_count,
                "paused_count": snap.paused_count,
                "completed_count": snap.completed_count,
                "failed_count": snap.failed_count,
                "items": items,
            }))
        }
        "control_download" => {
            let action = args
                .get("action")
                .and_then(Value::as_str)
                .ok_or_else(|| "Missing required 'action'".to_string())?;
            let id = args.get("id").and_then(Value::as_str).unwrap_or("");
            match action {
                "pause" => Ok(json!({ "ok": manager.pause(id).await? })),
                "resume" => Ok(json!({ "ok": manager.resume(id).await? })),
                "retry" => Ok(json!({ "ok": manager.retry(id).await? })),
                "cancel" => Ok(json!({ "ok": manager.cancel(id, args.get("delete_file").and_then(Value::as_bool).unwrap_or(false)).await? })),
                "remove" => Ok(json!({ "ok": manager.remove(id, args.get("delete_file").and_then(Value::as_bool).unwrap_or(false)).await? })),
                "pause_all" => Ok(json!({ "count": manager.pause_all().await? })),
                "resume_all" => Ok(json!({ "count": manager.resume_all().await? })),
                "clear_completed" => Ok(json!({ "removed": manager.clear_completed().await? })),
                "refresh_url" => {
                    let new_url = args
                        .get("new_url")
                        .and_then(Value::as_str)
                        .ok_or_else(|| "Missing 'new_url' for refresh_url".to_string())?;
                    Ok(json!({ "ok": manager.refresh_url(id, new_url, None).await? }))
                }
                other => Err(format!("Unsupported action '{}'", other)),
            }
        }
        "extract_archive" => {
            let id = args
                .get("id")
                .and_then(Value::as_str)
                .ok_or_else(|| "Missing required 'id'".to_string())?;
            let dest_opt = match args.get("destination_dir").and_then(Value::as_str) {
                Some(d) => Some(validate_safe_destination(d, &cfg.default_download_dir)?),
                None => None,
            };
            let res = manager
                .extract_archive(ExtractRequest {
                    id: id.to_string(),
                    destination_dir: dest_opt,
                    password: args.get("password").and_then(Value::as_str).map(|s| s.to_string()),
                    delete_after: args.get("delete_after").and_then(Value::as_bool),
                })
                .await?;
            serde_json::to_value(res).map_err(|e| e.to_string())
        }
        "verify_sha256" => {
            let id = args
                .get("id")
                .and_then(Value::as_str)
                .ok_or_else(|| "Missing required 'id'".to_string())?;
            let hash = manager.verify_sha256(id).await?;
            let expected = args
                .get("expected_sha256")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_ascii_lowercase())
                .filter(|s| !s.is_empty());
            let verified = expected.as_ref().map(|e| e == &hash);
            Ok(json!({
                "id": id,
                "sha256": hash,
                "expected_sha256": expected,
                "sha256_verified": verified,
            }))
        }
        "fetch_huggingface_model" => {
            let repo = args
                .get("repo")
                .and_then(Value::as_str)
                .ok_or_else(|| "Missing required 'repo'".to_string())?;
            let mirror = args.get("mirror").and_then(Value::as_str);
            let token = args.get("token").and_then(Value::as_str);
            let filter = args.get("filter").and_then(Value::as_str).map(|s| s.to_ascii_lowercase());
            let dry_run = args.get("dry_run").and_then(Value::as_bool).unwrap_or(true);
            let client = manager.client().await;
            let info = crate::huggingface::list_model_files(&client, repo, mirror, token, &cfg.user_agent).await?;
            let matched: Vec<_> = info
                .files
                .into_iter()
                .filter(|f| filter.as_ref().map(|q| f.filename.to_ascii_lowercase().contains(q)).unwrap_or(true))
                .collect();
            if dry_run {
                return Ok(json!({
                    "dry_run": true,
                    "repo_id": info.repo_id,
                    "revision": info.revision,
                    "host": info.host,
                    "files": matched,
                }));
            }
            let dest_opt = match args.get("destination_dir").and_then(Value::as_str) {
                Some(d) => Some(validate_safe_destination(d, &cfg.default_download_dir)?),
                None => None,
            };
            let mut headers = std::collections::HashMap::new();
            if let Some(tok) = token.map(str::trim).filter(|s| !s.is_empty()) {
                headers.insert("Authorization".to_string(), format!("Bearer {}", tok));
            }
            let inputs = matched
                .iter()
                .map(|f| EnqueueItemInput {
                    url: f.download_url.clone(),
                    filename: Some(f.filename.clone()),
                    source_page: Some(format!("{}/{}", info.host, info.repo_id)),
                    category: Some(crate::models::FileCategory::Code),
                    expected_size: if f.size_bytes > 0 { Some(f.size_bytes) } else { None },
                    content_type: None,
                    password_hints: Vec::new(),
                    cookies: None,
                    referer: None,
                    custom_headers: if headers.is_empty() { None } else { Some(headers.clone()) },
                    expected_sha256: f.sha256.clone(),
                    source_label: Some("AI".to_string()),
                })
                .collect();
            let created = manager
                .enqueue(EnqueueRequest {
                    items: inputs,
                    destination_dir: dest_opt,
                    start_paused: false,
                    auto_categorize: Some(false),
                })
                .await?;
            Ok(json!({
                "repo_id": info.repo_id,
                "enqueued_count": created.len(),
                "items": created,
            }))
        }
        "download_torrent" => {
            let source = args
                .get("source")
                .and_then(Value::as_str)
                .ok_or_else(|| "Missing required 'source'".to_string())?;
            let dry_run = args.get("dry_run").and_then(Value::as_bool).unwrap_or(false);
            if dry_run {
                let meta = if crate::torrent::is_magnet_uri(source) {
                    crate::torrent::parse_magnet_uri(source)?
                } else {
                    crate::torrent::parse_torrent_file(Path::new(source))?
                };
                return serde_json::to_value(meta).map_err(|e| e.to_string());
            }
            let dest_opt = match args.get("destination_dir").and_then(Value::as_str) {
                Some(d) => Some(validate_safe_destination(d, &cfg.default_download_dir)?),
                None => None,
            };
            let item = manager.enqueue_torrent(source, dest_opt.as_deref()).await?;
            serde_json::to_value(item).map_err(|e| e.to_string())
        }
        other => Err(format!("Unknown MCP tool '{}'", other)),
    }
}

/// Start a minimal, dependency-free HTTP JSON bridge strictly on `127.0.0.1:<port>`.
/// Requires `Authorization: Bearer <token>` on every request.
pub fn spawn_local_bridge(
    manager: Arc<DownloadManager>,
    state_dir: PathBuf,
    port: u16,
    token: String,
    runtime_handle: &tokio::runtime::Handle,
) -> tokio::task::JoinHandle<()> {
    runtime_handle.spawn(async move {
        let addr = format!("127.0.0.1:{}", port);
        let listener = match TcpListener::bind(&addr).await {
            Ok(l) => l,
            Err(_) => match TcpListener::bind("127.0.0.1:0").await {
                Ok(l) => l,
                Err(_) => return,
            },
        };
        let actual_port = listener.local_addr().map(|a| a.port()).unwrap_or(port);
        let info = BridgeInfo {
            host: "127.0.0.1".to_string(),
            port: actual_port,
            token: token.clone(),
            version: env!("CARGO_PKG_VERSION").to_string(),
        };
        let _ = write_bridge_info(&state_dir, &info);

        loop {
            let Ok((socket, _)) = listener.accept().await else {
                break;
            };
            let mgr = Arc::clone(&manager);
            let tok = token.clone();
            tokio::spawn(async move {
                let _ = handle_bridge_conn(socket, mgr, tok).await;
            });
        }
    })
}

async fn handle_bridge_conn(
    mut socket: TcpStream,
    manager: Arc<DownloadManager>,
    expected_token: String,
) -> Result<(), ()> {
    let mut buf = Vec::with_capacity(8192);
    let mut tmp = [0u8; 4096];
    let header_end = loop {
        let n = socket.read(&mut tmp).await.map_err(|_| ())?;
        if n == 0 {
            return Ok(());
        }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos;
        }
        if buf.len() > 64 * 1024 {
            return send_json(&mut socket, 413, &json!({ "ok": false, "error": "Headers too large" })).await;
        }
    };

    let header_str = String::from_utf8_lossy(&buf[..header_end]).into_owned();
    let mut lines = header_str.lines();
    let request_line = lines.next().unwrap_or("");
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("/").to_string();

    let mut content_length = 0usize;
    let mut auth_header: Option<String> = None;
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            let kl = k.trim().to_ascii_lowercase();
            if kl == "content-length" {
                content_length = v.trim().parse().unwrap_or(0);
            } else if kl == "authorization" {
                auth_header = Some(v.trim().to_string());
            }
        }
    }

    let provided_token = auth_header
        .as_deref()
        .and_then(|h| h.strip_prefix("Bearer ").or_else(|| h.strip_prefix("bearer ")))
        .unwrap_or("");
    if !secure_eq(provided_token, &expected_token) {
        return send_json(&mut socket, 401, &json!({ "ok": false, "error": "Unauthorized" })).await;
    }

    if content_length > 2 * 1024 * 1024 {
        return send_json(&mut socket, 413, &json!({ "ok": false, "error": "Body too large" })).await;
    }

    let body_start = header_end + 4;
    while buf.len() - body_start < content_length {
        let n = socket.read(&mut tmp).await.map_err(|_| ())?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&tmp[..n]);
    }
    let body_bytes = &buf[body_start..buf.len().min(body_start + content_length)];

    match (method.as_str(), path.as_str()) {
        ("GET", "/health") => {
            send_json(&mut socket, 200, &json!({ "ok": true, "version": env!("CARGO_PKG_VERSION") })).await
        }
        ("GET", "/mcp/tools") => send_json(&mut socket, 200, &tool_definitions()).await,
        ("POST", "/mcp/call") => {
            let parsed: Value = match serde_json::from_slice(body_bytes) {
                Ok(v) => v,
                Err(e) => return send_json(&mut socket, 400, &json!({ "ok": false, "error": e.to_string() })).await,
            };
            let tool = parsed.get("name").and_then(Value::as_str).unwrap_or("");
            let args = parsed.get("arguments").cloned().unwrap_or_else(|| json!({}));
            match execute_tool(&manager, tool, args).await {
                Ok(data) => send_json(&mut socket, 200, &json!({ "ok": true, "data": data })).await,
                Err(err) => send_json(&mut socket, 200, &json!({ "ok": false, "error": err })).await,
            }
        }
        _ => send_json(&mut socket, 404, &json!({ "ok": false, "error": "Not found" })).await,
    }
}

async fn send_json(socket: &mut TcpStream, status: u16, val: &Value) -> Result<(), ()> {
    let body = serde_json::to_vec(val).unwrap_or_else(|_| b"{}".to_vec());
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        413 => "Payload Too Large",
        _ => "Error",
    };
    let head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        status,
        reason,
        body.len()
    );
    socket.write_all(head.as_bytes()).await.map_err(|_| ())?;
    socket.write_all(&body).await.map_err(|_| ())?;
    let _ = socket.flush().await;
    Ok(())
}
