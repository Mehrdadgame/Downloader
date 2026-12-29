pub mod archiver;
pub mod downloader;
pub mod huggingface;
pub mod mcp_bridge;
pub mod media;
pub mod models;
pub mod prober;
pub mod scraper;
pub mod store;
pub mod torrent;
pub mod utils;

use downloader::DownloadManager;
use models::{EngineConfig, EnqueueRequest, ExtractRequest, FfiResponse, ScanOptions};
use reqwest::Client;
use serde::Serialize;
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::runtime::Runtime;

pub struct EngineHandle {
    runtime: Runtime,
    manager: Arc<DownloadManager>,
    state_dir: PathBuf,
    bridge_task: Option<tokio::task::JoinHandle<()>>,
}

impl EngineHandle {
    pub fn manager(&self) -> Arc<DownloadManager> {
        Arc::clone(&self.manager)
    }

    pub fn runtime_handle(&self) -> &tokio::runtime::Handle {
        self.runtime.handle()
    }

    pub fn state_dir(&self) -> &std::path::Path {
        &self.state_dir
    }

    pub fn shutdown_sync(&self) {
        if let Some(ref task) = self.bridge_task {
            task.abort();
        }
        mcp_bridge::remove_bridge_info(&self.state_dir);
        self.runtime.block_on(self.manager.shutdown());
    }
}

pub fn build_http_client(proxy_url: Option<&str>) -> Result<Client, String> {
    let mut builder = Client::builder()
        .redirect(reqwest::redirect::Policy::limited(12))
        .connect_timeout(std::time::Duration::from_secs(15))
        .pool_max_idle_per_host(32)
        .pool_idle_timeout(std::time::Duration::from_secs(90))
        .tcp_nodelay(true)
        .tcp_keepalive(std::time::Duration::from_secs(30))
        .http2_adaptive_window(true)
        .http2_initial_stream_window_size(Some(4 * 1024 * 1024))
        .http2_initial_connection_window_size(Some(16 * 1024 * 1024));

    if let Some(raw) = proxy_url.map(str::trim).filter(|s| !s.is_empty()) {
        let proxy = reqwest::Proxy::all(raw)
            .map_err(|e| format!("Invalid proxy URL '{}': {}", raw, e))?;
        builder = builder.proxy(proxy);
    }

    builder
        .build()
        .map_err(|e| format!("Failed to initialize HTTP client: {}", e))
}

pub fn create_engine(state_dir: PathBuf, config: Option<EngineConfig>) -> Result<EngineHandle, String> {
    let workers = std::thread::available_parallelism()
        .map(|n| n.get().clamp(4, 8))
        .unwrap_or(4);
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(workers)
        .enable_all()
        .thread_name("lh-engine")
        .build()
        .map_err(|e| format!("Failed to start Tokio runtime: {}", e))?;

    let store = store::StateStore::new(&state_dir)?;
    let mut fallback = config.unwrap_or_else(|| EngineConfig {
        default_download_dir: state_dir
            .join("Downloads")
            .to_string_lossy()
            .to_string(),
        max_concurrent_downloads: 3,
        segments_per_download: 4,
        speed_limit_bps: 0,
        auto_categorize_folders: true,
        max_retries: 3,
        user_agent: models::default_user_agent(),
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
    });
    fallback.sanitize();
    let loaded_state = store.load(fallback.clone());
    let loaded_proxy = loaded_state.config.proxy_url.clone();
    let client = build_http_client(loaded_proxy.as_deref())
        .or_else(|_| build_http_client(None))?;
    let manager = DownloadManager::new(client, store, fallback, runtime.handle());

    // Ensure a cryptographically random 256-bit local token exists for AI / MCP bridge auth
    let mut active_cfg = runtime.block_on(manager.config());
    if active_cfg.ai_bridge_token.trim().len() < 16 {
        active_cfg.ai_bridge_token = format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        );
        let _ = runtime.block_on(manager.update_config(active_cfg.clone()));
    }

    let bridge_task = if active_cfg.ai_bridge_enabled {
        Some(mcp_bridge::spawn_local_bridge(
            Arc::clone(&manager),
            state_dir.clone(),
            active_cfg.ai_bridge_port,
            active_cfg.ai_bridge_token.clone(),
            runtime.handle(),
        ))
    } else {
        mcp_bridge::remove_bridge_info(&state_dir);
        None
    };

    Ok(EngineHandle {
        runtime,
        manager,
        state_dir,
        bridge_task,
    })
}

fn to_json_cstr<T: Serialize>(resp: FfiResponse<T>) -> *mut c_char {
    let json = serde_json::to_string(&resp)
        .unwrap_or_else(|e| format!(r#"{{"ok":false,"error":"serialization error: {}"}}"#, e));
    CString::new(json).unwrap_or_else(|_| {
        CString::new(r#"{"ok":false,"error":"nul byte in response"}"#).expect("static cstr")
    }).into_raw()
}

fn ffi_err(msg: impl Into<String>) -> *mut c_char {
    to_json_cstr::<serde_json::Value>(FfiResponse::err(msg))
}

unsafe fn read_cstr(ptr: *const c_char) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    Some(CStr::from_ptr(ptr).to_string_lossy().into_owned())
}

fn with_handle<F>(handle: *mut EngineHandle, f: F) -> *mut c_char
where
    F: FnOnce(&EngineHandle) -> *mut c_char,
{
    if handle.is_null() {
        return ffi_err("Engine handle is null");
    }
    match catch_unwind(AssertUnwindSafe(|| {
        let engine = unsafe { &*handle };
        f(engine)
    })) {
        Ok(ptr) => ptr,
        Err(_) => ffi_err("Internal engine panic caught safely"),
    }
}

#[no_mangle]
pub extern "C" fn lh_engine_new(
    state_dir: *const c_char,
    config_json: *const c_char,
) -> *mut EngineHandle {
    let res = catch_unwind(|| unsafe {
        let dir_str = match read_cstr(state_dir) {
            Some(s) if !s.trim().is_empty() => s,
            _ => return std::ptr::null_mut(),
        };
        let cfg: Option<EngineConfig> = read_cstr(config_json)
            .and_then(|s| if s.trim().is_empty() { None } else { serde_json::from_str(&s).ok() });
        match create_engine(PathBuf::from(dir_str), cfg) {
            Ok(engine) => Box::into_raw(Box::new(engine)),
            Err(_) => std::ptr::null_mut(),
        }
    });
    res.unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "C" fn lh_engine_free(handle: *mut EngineHandle) {
    if handle.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| unsafe {
        let engine = Box::from_raw(handle);
        if let Some(ref task) = engine.bridge_task {
            task.abort();
        }
        mcp_bridge::remove_bridge_info(&engine.state_dir);
        engine.runtime.block_on(engine.manager.shutdown());
        drop(engine);
    }));
}

#[no_mangle]
pub extern "C" fn lh_string_free(ptr: *mut c_char) {
    if ptr.is_null() {
        return;
    }
    unsafe {
        let _ = CString::from_raw(ptr);
    }
}

#[no_mangle]
pub extern "C" fn lh_scan_page(
    handle: *mut EngineHandle,
    page_url: *const c_char,
    options_json: *const c_char,
) -> *mut c_char {
    with_handle(handle, |engine| {
        let Some(url_str) = (unsafe { read_cstr(page_url) }) else {
            return ffi_err("Missing page_url");
        };
        let options: ScanOptions = unsafe { read_cstr(options_json) }
            .and_then(|s| if s.trim().is_empty() { None } else { Some(s) })
            .map(|s| serde_json::from_str(&s))
            .transpose()
            .unwrap_or_default()
            .unwrap_or_default();

        let res = engine.runtime.block_on(async {
            let existing = engine.manager.existing_urls().await;
            let cfg = engine.manager.config().await;
            let client = engine.manager.client().await;
            scraper::scan_page(
                &client,
                &url_str,
                &options,
                &existing,
                &cfg.user_agent,
            )
            .await
        });
        match res {
            Ok(data) => to_json_cstr(FfiResponse::ok(data)),
            Err(e) => ffi_err(e),
        }
    })
}

#[no_mangle]
pub extern "C" fn lh_probe_links(
    handle: *mut EngineHandle,
    urls_json: *const c_char,
) -> *mut c_char {
    with_handle(handle, |engine| {
        let Some(raw) = (unsafe { read_cstr(urls_json) }) else {
            return ffi_err("Missing urls_json");
        };
        let urls: Vec<String> = match serde_json::from_str(&raw) {
            Ok(u) => u,
            Err(e) => return ffi_err(format!("Invalid urls_json: {}", e)),
        };
        let data = engine.runtime.block_on(async {
            let cfg = engine.manager.config().await;
            let client = engine.manager.client().await;
            prober::probe_many(&client, urls, &cfg.user_agent, 8).await
        });
        to_json_cstr(FfiResponse::ok(data))
    })
}

#[no_mangle]
pub extern "C" fn lh_enqueue_downloads(
    handle: *mut EngineHandle,
    request_json: *const c_char,
) -> *mut c_char {
    with_handle(handle, |engine| {
        let Some(raw) = (unsafe { read_cstr(request_json) }) else {
            return ffi_err("Missing request_json");
        };
        let req: EnqueueRequest = match serde_json::from_str(&raw) {
            Ok(r) => r,
            Err(e) => return ffi_err(format!("Invalid request_json: {}", e)),
        };
        let res = engine.runtime.block_on(engine.manager.enqueue(req));
        match res {
            Ok(items) => to_json_cstr(FfiResponse::ok(items)),
            Err(e) => ffi_err(e),
        }
    })
}

#[no_mangle]
pub extern "C" fn lh_pause_download(handle: *mut EngineHandle, id: *const c_char) -> *mut c_char {
    with_handle(handle, |engine| {
        let Some(id_str) = (unsafe { read_cstr(id) }) else {
            return ffi_err("Missing id");
        };
        match engine.runtime.block_on(engine.manager.pause(&id_str)) {
            Ok(found) => to_json_cstr(FfiResponse::ok(found)),
            Err(e) => ffi_err(e),
        }
    })
}

#[no_mangle]
pub extern "C" fn lh_resume_download(handle: *mut EngineHandle, id: *const c_char) -> *mut c_char {
    with_handle(handle, |engine| {
        let Some(id_str) = (unsafe { read_cstr(id) }) else {
            return ffi_err("Missing id");
        };
        match engine.runtime.block_on(engine.manager.resume(&id_str)) {
            Ok(found) => to_json_cstr(FfiResponse::ok(found)),
            Err(e) => ffi_err(e),
        }
    })
}

#[no_mangle]
pub extern "C" fn lh_cancel_download(
    handle: *mut EngineHandle,
    id: *const c_char,
    delete_partial: bool,
) -> *mut c_char {
    with_handle(handle, |engine| {
        let Some(id_str) = (unsafe { read_cstr(id) }) else {
            return ffi_err("Missing id");
        };
        match engine
            .runtime
            .block_on(engine.manager.cancel(&id_str, delete_partial))
        {
            Ok(found) => to_json_cstr(FfiResponse::ok(found)),
            Err(e) => ffi_err(e),
        }
    })
}

#[no_mangle]
pub extern "C" fn lh_retry_download(handle: *mut EngineHandle, id: *const c_char) -> *mut c_char {
    with_handle(handle, |engine| {
        let Some(id_str) = (unsafe { read_cstr(id) }) else {
            return ffi_err("Missing id");
        };
        match engine.runtime.block_on(engine.manager.retry(&id_str)) {
            Ok(found) => to_json_cstr(FfiResponse::ok(found)),
            Err(e) => ffi_err(e),
        }
    })
}

#[no_mangle]
pub extern "C" fn lh_remove_download(
    handle: *mut EngineHandle,
    id: *const c_char,
    delete_file: bool,
) -> *mut c_char {
    with_handle(handle, |engine| {
        let Some(id_str) = (unsafe { read_cstr(id) }) else {
            return ffi_err("Missing id");
        };
        match engine
            .runtime
            .block_on(engine.manager.remove(&id_str, delete_file))
        {
            Ok(found) => to_json_cstr(FfiResponse::ok(found)),
            Err(e) => ffi_err(e),
        }
    })
}

#[no_mangle]
pub extern "C" fn lh_pause_all(handle: *mut EngineHandle) -> *mut c_char {
    with_handle(handle, |engine| match engine.runtime.block_on(engine.manager.pause_all()) {
        Ok(n) => to_json_cstr(FfiResponse::ok(n)),
        Err(e) => ffi_err(e),
    })
}

#[no_mangle]
pub extern "C" fn lh_resume_all(handle: *mut EngineHandle) -> *mut c_char {
    with_handle(handle, |engine| match engine.runtime.block_on(engine.manager.resume_all()) {
        Ok(n) => to_json_cstr(FfiResponse::ok(n)),
        Err(e) => ffi_err(e),
    })
}

#[no_mangle]
pub extern "C" fn lh_clear_completed(handle: *mut EngineHandle) -> *mut c_char {
    with_handle(handle, |engine| match engine.runtime.block_on(engine.manager.clear_completed()) {
        Ok(n) => to_json_cstr(FfiResponse::ok(n)),
        Err(e) => ffi_err(e),
    })
}

#[no_mangle]
pub extern "C" fn lh_verify_sha256(handle: *mut EngineHandle, id: *const c_char) -> *mut c_char {
    with_handle(handle, |engine| {
        let Some(id_str) = (unsafe { read_cstr(id) }) else {
            return ffi_err("Missing id");
        };
        match engine.runtime.block_on(engine.manager.verify_sha256(&id_str)) {
            Ok(hash) => to_json_cstr(FfiResponse::ok(hash)),
            Err(e) => ffi_err(e),
        }
    })
}

#[no_mangle]
pub extern "C" fn lh_extract_archive(
    handle: *mut EngineHandle,
    request_json: *const c_char,
) -> *mut c_char {
    with_handle(handle, |engine| {
        let Some(raw) = (unsafe { read_cstr(request_json) }) else {
            return ffi_err("Missing request_json");
        };
        let req: ExtractRequest = match serde_json::from_str(&raw) {
            Ok(r) => r,
            Err(e) => return ffi_err(format!("Invalid request_json: {}", e)),
        };
        match engine.runtime.block_on(engine.manager.extract_archive(req)) {
            Ok(res) => to_json_cstr(FfiResponse::ok(res)),
            Err(e) => ffi_err(e),
        }
    })
}

#[no_mangle]
pub extern "C" fn lh_refresh_download_url(
    handle: *mut EngineHandle,
    id: *const c_char,
    new_url: *const c_char,
    cookies: *const c_char,
) -> *mut c_char {
    with_handle(handle, |engine| {
        let Some(id_str) = (unsafe { read_cstr(id) }) else {
            return ffi_err("Missing id");
        };
        let Some(url_str) = (unsafe { read_cstr(new_url) }) else {
            return ffi_err("Missing new_url");
        };
        let cookie_opt = unsafe { read_cstr(cookies) }.filter(|s| !s.trim().is_empty());
        match engine
            .runtime
            .block_on(engine.manager.refresh_url(&id_str, &url_str, cookie_opt))
        {
            Ok(found) => to_json_cstr(FfiResponse::ok(found)),
            Err(e) => ffi_err(e),
        }
    })
}

#[no_mangle]
pub extern "C" fn lh_update_config(
    handle: *mut EngineHandle,
    config_json: *const c_char,
) -> *mut c_char {
    with_handle(handle, |engine| {
        let Some(raw) = (unsafe { read_cstr(config_json) }) else {
            return ffi_err("Missing config_json");
        };
        let cfg: EngineConfig = match serde_json::from_str(&raw) {
            Ok(c) => c,
            Err(e) => return ffi_err(format!("Invalid config_json: {}", e)),
        };
        match engine.runtime.block_on(engine.manager.update_config(cfg)) {
            Ok(updated) => to_json_cstr(FfiResponse::ok(updated)),
            Err(e) => ffi_err(e),
        }
    })
}

#[no_mangle]
pub extern "C" fn lh_snapshot(handle: *mut EngineHandle) -> *mut c_char {
    with_handle(handle, |engine| {
        let snap = engine.runtime.block_on(engine.manager.snapshot());
        to_json_cstr(FfiResponse::ok(snap))
    })
}

#[no_mangle]
pub extern "C" fn lh_export_history(
    handle: *mut EngineHandle,
    format: *const c_char,
) -> *mut c_char {
    with_handle(handle, |engine| {
        let fmt = unsafe { read_cstr(format) }.unwrap_or_else(|| "json".to_string());
        match engine.runtime.block_on(engine.manager.export_history(&fmt)) {
            Ok(text) => to_json_cstr(FfiResponse::ok(text)),
            Err(e) => ffi_err(e),
        }
    })
}

#[no_mangle]
pub extern "C" fn lh_shutdown(handle: *mut EngineHandle) -> *mut c_char {
    with_handle(handle, |engine| {
        mcp_bridge::remove_bridge_info(&engine.state_dir);
        engine.runtime.block_on(engine.manager.shutdown());
        to_json_cstr(FfiResponse::ok(true))
    })
}

#[no_mangle]
pub extern "C" fn lh_is_http_url(candidate: *const c_char) -> bool {
    catch_unwind(|| unsafe {
        read_cstr(candidate)
            .map(|s| utils::is_http_url_str(&s))
            .unwrap_or(false)
    })
    .unwrap_or(false)
}

#[no_mangle]
pub extern "C" fn lh_hf_list_files(handle: *mut EngineHandle, request_json: *const c_char) -> *mut c_char {
    with_handle(handle, |engine| {
        let Some(raw) = (unsafe { read_cstr(request_json) }) else {
            return ffi_err("Missing request_json");
        };
        let v: serde_json::Value = match serde_json::from_str(&raw) {
            Ok(x) => x,
            Err(e) => return ffi_err(format!("Invalid request_json: {}", e)),
        };
        let repo = v.get("repo").and_then(serde_json::Value::as_str).unwrap_or("");
        let mirror = v.get("mirror").and_then(serde_json::Value::as_str);
        let token = v.get("token").and_then(serde_json::Value::as_str);
        let res = engine.runtime.block_on(async {
            let client = engine.manager.client().await;
            let cfg = engine.manager.config().await;
            huggingface::list_model_files(&client, repo, mirror, token, &cfg.user_agent).await
        });
        match res {
            Ok(info) => to_json_cstr(FfiResponse::ok(info)),
            Err(e) => ffi_err(e),
        }
    })
}

#[no_mangle]
pub extern "C" fn lh_parse_torrent(source: *const c_char) -> *mut c_char {
    match catch_unwind(|| unsafe {
        let Some(src) = read_cstr(source) else {
            return ffi_err("Missing source");
        };
        let res = if torrent::is_magnet_uri(&src) {
            torrent::parse_magnet_uri(&src)
        } else {
            torrent::parse_torrent_file(std::path::Path::new(&src))
        };
        match res {
            Ok(meta) => to_json_cstr(FfiResponse::ok(meta)),
            Err(e) => ffi_err(e),
        }
    }) {
        Ok(ptr) => ptr,
        Err(_) => ffi_err("Internal panic parsing torrent"),
    }
}

#[no_mangle]
pub extern "C" fn lh_enqueue_torrent(handle: *mut EngineHandle, request_json: *const c_char) -> *mut c_char {
    with_handle(handle, |engine| {
        let Some(raw) = (unsafe { read_cstr(request_json) }) else {
            return ffi_err("Missing request_json");
        };
        let v: serde_json::Value = match serde_json::from_str(&raw) {
            Ok(x) => x,
            Err(e) => return ffi_err(format!("Invalid request_json: {}", e)),
        };
        let src = v.get("source").and_then(serde_json::Value::as_str).unwrap_or("");
        let dest = v.get("destination_dir").and_then(serde_json::Value::as_str);
        match engine.runtime.block_on(engine.manager.enqueue_torrent(src, dest)) {
            Ok(item) => to_json_cstr(FfiResponse::ok(item)),
            Err(e) => ffi_err(e),
        }
    })
}

#[no_mangle]
pub extern "C" fn lh_probe_media(url: *const c_char) -> *mut c_char {
    match catch_unwind(|| unsafe {
        let Some(u) = read_cstr(url) else {
            return ffi_err("Missing url");
        };
        match media::probe_media(&u) {
            Ok(info) => to_json_cstr(FfiResponse::ok(info)),
            Err(e) => ffi_err(e),
        }
    }) {
        Ok(ptr) => ptr,
        Err(_) => ffi_err("Internal panic probing media"),
    }
}

#[no_mangle]
pub extern "C" fn lh_enqueue_media(handle: *mut EngineHandle, request_json: *const c_char) -> *mut c_char {
    with_handle(handle, |engine| {
        let Some(raw) = (unsafe { read_cstr(request_json) }) else {
            return ffi_err("Missing request_json");
        };
        let v: serde_json::Value = match serde_json::from_str(&raw) {
            Ok(x) => x,
            Err(e) => return ffi_err(format!("Invalid request_json: {}", e)),
        };
        let url = v.get("url").and_then(serde_json::Value::as_str).unwrap_or("");
        let title = v.get("title").and_then(serde_json::Value::as_str);
        let fmt = v.get("format_id").and_then(serde_json::Value::as_str);
        let audio = v.get("audio_only").and_then(serde_json::Value::as_bool).unwrap_or(false);
        let dest = v.get("destination_dir").and_then(serde_json::Value::as_str);
        match engine.runtime.block_on(engine.manager.enqueue_media(url, title, fmt, audio, dest)) {
            Ok(item) => to_json_cstr(FfiResponse::ok(item)),
            Err(e) => ffi_err(e),
        }
    })
}

#[no_mangle]
pub extern "C" fn lh_tool_status() -> *mut c_char {
    to_json_cstr(FfiResponse::ok(serde_json::json!({
        "aria2c": torrent::find_aria2c().is_some(),
        "ytdlp": media::find_ytdlp().is_some(),
    })))
}
