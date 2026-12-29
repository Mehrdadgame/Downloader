mod harness;

use harness::HarnessStatus;
use linkharbor_core::huggingface::{self, HfModelInfo};
use linkharbor_core::media::{self, MediaProbeResult};
use linkharbor_core::models::{
    DownloadItem, EngineConfig, EngineSnapshot, EnqueueRequest, ExtractRequest, ExtractResult,
    ProbeInfo, ScanOptions, ScanResult,
};
use linkharbor_core::torrent::{self, TorrentMetadata};
use linkharbor_core::{create_engine, prober, scraper, EngineHandle};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager, RunEvent, State, WebviewUrl, WebviewWindowBuilder};

struct AppEngine {
    handle: Arc<Mutex<Option<EngineHandle>>>,
}

impl AppEngine {
    fn manager(&self) -> Result<Arc<linkharbor_core::downloader::DownloadManager>, String> {
        let guard = self.handle.lock().map_err(|_| "Engine lock poisoned".to_string())?;
        guard
            .as_ref()
            .map(EngineHandle::manager)
            .ok_or_else(|| "Engine not initialized".to_string())
    }
}

#[derive(Serialize)]
struct BridgeStatus {
    enabled: bool,
    port: u16,
    mcp_binary_path: String,
    json_snippet: String,
    toml_snippet: String,
}

#[tauri::command]
async fn get_snapshot(state: State<'_, AppEngine>) -> Result<EngineSnapshot, String> {
    let mgr = state.manager()?;
    Ok(mgr.snapshot().await)
}

#[tauri::command]
async fn get_config(state: State<'_, AppEngine>) -> Result<EngineConfig, String> {
    let mgr = state.manager()?;
    Ok(mgr.config().await)
}

#[tauri::command]
async fn update_config(
    state: State<'_, AppEngine>,
    config: EngineConfig,
) -> Result<EngineConfig, String> {
    let mgr = state.manager()?;
    mgr.update_config(config).await
}

#[tauri::command]
async fn scan_page(
    state: State<'_, AppEngine>,
    url: String,
    options: Option<ScanOptions>,
) -> Result<ScanResult, String> {
    let mgr = state.manager()?;
    let cfg = mgr.config().await;
    let client = mgr.client().await;
    let existing = mgr.existing_urls().await;
    let opts = options.unwrap_or_default();
    scraper::scan_page(&client, &url, &opts, &existing, &cfg.user_agent).await
}

#[tauri::command]
async fn probe_links(
    state: State<'_, AppEngine>,
    urls: Vec<String>,
) -> Result<Vec<ProbeInfo>, String> {
    let mgr = state.manager()?;
    let cfg = mgr.config().await;
    let client = mgr.client().await;
    Ok(prober::probe_many(&client, urls, &cfg.user_agent, 8).await)
}

#[tauri::command]
async fn enqueue_downloads(
    state: State<'_, AppEngine>,
    request: EnqueueRequest,
) -> Result<Vec<DownloadItem>, String> {
    let mgr = state.manager()?;
    mgr.enqueue(request).await
}

#[tauri::command]
async fn pause_download(state: State<'_, AppEngine>, id: String) -> Result<bool, String> {
    state.manager()?.pause(&id).await
}

#[tauri::command]
async fn resume_download(state: State<'_, AppEngine>, id: String) -> Result<bool, String> {
    state.manager()?.resume(&id).await
}

#[tauri::command]
async fn cancel_download(
    state: State<'_, AppEngine>,
    id: String,
    delete_partial: bool,
) -> Result<bool, String> {
    state.manager()?.cancel(&id, delete_partial).await
}

#[tauri::command]
async fn retry_download(state: State<'_, AppEngine>, id: String) -> Result<bool, String> {
    state.manager()?.retry(&id).await
}

#[tauri::command]
async fn remove_download(
    state: State<'_, AppEngine>,
    id: String,
    delete_file: bool,
) -> Result<bool, String> {
    state.manager()?.remove(&id, delete_file).await
}

#[tauri::command]
async fn pause_all(state: State<'_, AppEngine>) -> Result<usize, String> {
    state.manager()?.pause_all().await
}

#[tauri::command]
async fn resume_all(state: State<'_, AppEngine>) -> Result<usize, String> {
    state.manager()?.resume_all().await
}

#[tauri::command]
async fn clear_completed(state: State<'_, AppEngine>) -> Result<usize, String> {
    state.manager()?.clear_completed().await
}

#[tauri::command]
async fn refresh_download_url(
    state: State<'_, AppEngine>,
    id: String,
    new_url: String,
    cookies: Option<String>,
) -> Result<bool, String> {
    state.manager()?.refresh_url(&id, &new_url, cookies).await
}

#[tauri::command]
async fn verify_sha256(state: State<'_, AppEngine>, id: String) -> Result<String, String> {
    state.manager()?.verify_sha256(&id).await
}

#[tauri::command]
async fn extract_archive(
    state: State<'_, AppEngine>,
    request: ExtractRequest,
) -> Result<ExtractResult, String> {
    state.manager()?.extract_archive(request).await
}

#[tauri::command]
fn pick_folder() -> Option<String> {
    rfd::FileDialog::new()
        .pick_folder()
        .map(|p| p.to_string_lossy().into_owned())
}

#[tauri::command]
fn open_file(path: String) -> Result<(), String> {
    let p = Path::new(&path);
    if !p.exists() {
        return Err("File does not exist on disk.".to_string());
    }
    #[cfg(target_os = "windows")]
    {
        Command::new("explorer.exe")
            .arg(&path)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open").arg(&path).spawn().map_err(|e| e.to_string())?;
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        Command::new("xdg-open").arg(&path).spawn().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn reveal_in_folder(path: String) -> Result<(), String> {
    let p = Path::new(&path);
    #[cfg(target_os = "windows")]
    {
        if p.exists() {
            Command::new("explorer.exe")
                .arg(format!("/select,{}", path))
                .spawn()
                .map_err(|e| e.to_string())?;
        } else if let Some(parent) = p.parent() {
            Command::new("explorer.exe")
                .arg(parent)
                .spawn()
                .map_err(|e| e.to_string())?;
        }
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .args(["-R", &path])
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        if let Some(parent) = p.parent() {
            Command::new("xdg-open")
                .arg(parent)
                .spawn()
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[tauri::command]
fn open_url(url: String) -> Result<(), String> {
    let parsed = url::Url::parse(&url).map_err(|e| e.to_string())?;
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return Err("Only http/https URLs are allowed.".to_string());
    }
    #[cfg(target_os = "windows")]
    {
        Command::new("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", parsed.as_str()])
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(parsed.as_str())
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(parsed.as_str())
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Opens a real interactive WebView2 child window for JS-rendered or authenticated download pages.
#[tauri::command]
async fn open_browser_window(app: AppHandle, url: String) -> Result<(), String> {
    let parsed = url::Url::parse(&url).map_err(|e| e.to_string())?;
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return Err("Only http/https URLs are allowed.".to_string());
    }
    let label = format!("browser-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis());
    WebviewWindowBuilder::new(&app, label, WebviewUrl::External(parsed))
        .title("LinkHarbor Browser (WebView2)")
        .inner_size(1100.0, 740.0)
        .center()
        .build()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn list_ai_harnesses() -> Vec<HarnessStatus> {
    harness::list_harnesses()
}

#[tauri::command]
fn connect_ai_harness(id: String) -> Result<HarnessStatus, String> {
    harness::set_harness_connection(&id, true)
}

#[tauri::command]
fn disconnect_ai_harness(id: String) -> Result<HarnessStatus, String> {
    harness::set_harness_connection(&id, false)
}

#[tauri::command]
async fn get_mcp_bridge_info(state: State<'_, AppEngine>) -> Result<BridgeStatus, String> {
    let cfg = state.manager()?.config().await;
    let bin = harness::mcp_binary_path().to_string_lossy().into_owned();
    let json_snippet = harness::merge_json("", &bin, true)?;
    let toml_snippet = harness::merge_toml("", &bin, true);
    Ok(BridgeStatus {
        enabled: cfg.ai_bridge_enabled,
        port: cfg.ai_bridge_port,
        mcp_binary_path: bin,
        json_snippet,
        toml_snippet,
    })
}

#[derive(Serialize)]
struct ToolStatus {
    aria2c: bool,
    ytdlp: bool,
}

#[tauri::command]
fn get_tool_status() -> ToolStatus {
    ToolStatus {
        aria2c: torrent::find_aria2c().is_some(),
        ytdlp: media::find_ytdlp().is_some(),
    }
}

#[tauri::command]
async fn hf_list_files(
    state: State<'_, AppEngine>,
    repo: String,
    mirror: Option<String>,
    token: Option<String>,
) -> Result<HfModelInfo, String> {
    let mgr = state.manager()?;
    let client = mgr.client().await;
    let cfg = mgr.config().await;
    huggingface::list_model_files(&client, &repo, mirror.as_deref(), token.as_deref(), &cfg.user_agent).await
}

#[tauri::command]
fn parse_torrent(source: String) -> Result<TorrentMetadata, String> {
    let trimmed = source.trim();
    if torrent::is_magnet_uri(trimmed) {
        torrent::parse_magnet_uri(trimmed)
    } else {
        torrent::parse_torrent_file(Path::new(trimmed))
    }
}

#[tauri::command]
async fn enqueue_torrent(
    state: State<'_, AppEngine>,
    source: String,
    destination_dir: Option<String>,
) -> Result<DownloadItem, String> {
    state.manager()?.enqueue_torrent(&source, destination_dir.as_deref()).await
}

#[tauri::command]
fn probe_media(url: String) -> Result<MediaProbeResult, String> {
    media::probe_media(&url)
}

#[tauri::command]
async fn enqueue_media(
    state: State<'_, AppEngine>,
    url: String,
    title: Option<String>,
    format_id: Option<String>,
    audio_only: bool,
    destination_dir: Option<String>,
) -> Result<DownloadItem, String> {
    state.manager()?.enqueue_media(&url, title.as_deref(), format_id.as_deref(), audio_only, destination_dir.as_deref()).await
}

#[tauri::command]
fn pick_torrent_file() -> Option<String> {
    rfd::FileDialog::new()
        .add_filter("BitTorrent", &["torrent"])
        .pick_file()
        .map(|p| p.to_string_lossy().into_owned())
}

fn default_download_dir(state_dir: &Path) -> PathBuf {
    std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .map(|h| PathBuf::from(h).join("Downloads").join("LinkHarbor"))
        .unwrap_or_else(|_| state_dir.join("Downloads"))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .setup(|app| {
            let state_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("LinkHarbor"));
            let _ = std::fs::create_dir_all(&state_dir);

            let dl_dir = default_download_dir(&state_dir);
            let default_cfg = EngineConfig {
                default_download_dir: dl_dir.to_string_lossy().into_owned(),
                max_concurrent_downloads: 4,
                segments_per_download: 8,
                speed_limit_bps: 0,
                auto_categorize_folders: true,
                max_retries: 3,
                user_agent: linkharbor_core::models::default_user_agent(),
                verify_checksum_on_complete: true,
                start_immediately: true,
                auto_extract_archives: false,
                delete_archive_after_extract: false,
                default_extract_dir: None,
                saved_passwords: Vec::new(),
                proxy_url: None,
                ai_bridge_enabled: true,
                ai_bridge_port: 47621,
                ai_bridge_token: String::new(),
            };
            let engine = create_engine(state_dir, Some(default_cfg))
                .expect("Failed to start LinkHarbor Rust core engine");
            app.manage(AppEngine {
                handle: Arc::new(Mutex::new(Some(engine))),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            get_config,
            update_config,
            scan_page,
            probe_links,
            enqueue_downloads,
            pause_download,
            resume_download,
            cancel_download,
            retry_download,
            remove_download,
            pause_all,
            resume_all,
            clear_completed,
            refresh_download_url,
            verify_sha256,
            extract_archive,
            pick_folder,
            open_file,
            reveal_in_folder,
            open_url,
            open_browser_window,
            list_ai_harnesses,
            connect_ai_harness,
            disconnect_ai_harness,
            get_mcp_bridge_info,
            get_tool_status,
            hf_list_files,
            parse_torrent,
            enqueue_torrent,
            probe_media,
            enqueue_media,
            pick_torrent_file,
        ])
        .build(tauri::generate_context!())
        .expect("Error building LinkHarbor Windows application");

    app.run(|app_handle, event| {
        if matches!(event, RunEvent::Exit) {
            if let Some(state) = app_handle.try_state::<AppEngine>() {
                if let Ok(mut guard) = state.handle.lock() {
                    if let Some(engine) = guard.take() {
                        engine.shutdown_sync();
                    }
                }
            }
        }
    });
}
