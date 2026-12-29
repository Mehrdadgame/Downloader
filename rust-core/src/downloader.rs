use crate::archiver;
use crate::models::{
    DownloadItem, DownloadStatus, EngineConfig, EngineSnapshot, EnqueueRequest, ExtractRequest,
    ExtractResult, FileCategory, SegmentProgress,
};
use crate::store::StateStore;
use crate::utils::{
    classify_category, extension_from_url, extension_of, filename_from_url, part_path_for,
    resolve_unique_path,
};
use chrono::Utc;
use futures_util::StreamExt;
use reqwest::header::{RANGE, USER_AGENT};
use reqwest::Client;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::SeekFrom;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::fs::{self, OpenOptions};
use tokio::io::{AsyncSeekExt, AsyncWriteExt};
use tokio::sync::{watch, Mutex, Notify, RwLock};
use uuid::Uuid;

const MIN_SEGMENTED_SIZE: u64 = 256 * 1024; // 256 KiB threshold for multi-segment split
const MIN_STEAL_SPLIT_BYTES: u64 = 1024 * 1024; // 1 MiB min remaining chunk before dynamic work-stealing split
const IO_BUFFER_SIZE: usize = 1024 * 1024; // 1 MiB write batching buffer (slashes APFS/NTFS syscalls)
const PROGRESS_FLUSH_BYTES: u64 = 1024 * 1024;
const PROGRESS_FLUSH_MS: u64 = 200;
const CHUNK_TIMEOUT_SECS: u64 = 45;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlSignal {
    Run,
    Pause,
    Cancel { delete_partial: bool },
}

pub struct RateLimiter {
    limit_bps: AtomicU64,
    state: Mutex<Instant>,
}

impl RateLimiter {
    pub fn new(limit_bps: u64) -> Self {
        Self {
            limit_bps: AtomicU64::new(limit_bps),
            state: Mutex::new(Instant::now()),
        }
    }

    pub fn set_limit(&self, limit_bps: u64) {
        self.limit_bps.store(limit_bps, Ordering::Relaxed);
    }

    pub async fn consume(&self, bytes: usize) {
        let limit = self.limit_bps.load(Ordering::Relaxed);
        if limit == 0 || bytes == 0 {
            return;
        }
        let needed = Duration::from_secs_f64((bytes as f64) / (limit as f64));
        let wait_until = {
            let mut next_allowed = self.state.lock().await;
            let now = Instant::now();
            let base = if *next_allowed > now { *next_allowed } else { now };
            let target = base + needed;
            // Cap burst backlog so resuming after idle or lowering limit doesn't stall excessively
            let max_ahead = Duration::from_secs(2);
            *next_allowed = if target > now + max_ahead {
                now + max_ahead
            } else {
                target
            };
            base
        };
        let now = Instant::now();
        if wait_until > now {
            tokio::time::sleep(wait_until - now).await;
        }
    }
}

struct SpeedMeter {
    last_time: Instant,
    last_bytes: u64,
    smoothed_bps: f64,
}

impl SpeedMeter {
    fn new(initial_bytes: u64) -> Self {
        Self {
            last_time: Instant::now(),
            last_bytes: initial_bytes,
            smoothed_bps: 0.0,
        }
    }

    fn sample(&mut self, current_bytes: u64) -> f64 {
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_time).as_secs_f64();
        if elapsed >= 0.2 {
            let delta = current_bytes.saturating_sub(self.last_bytes) as f64;
            let instant_bps = delta / elapsed;
            if self.smoothed_bps <= 0.0 {
                self.smoothed_bps = instant_bps;
            } else {
                self.smoothed_bps = self.smoothed_bps * 0.65 + instant_bps * 0.35;
            }
            self.last_time = now;
            self.last_bytes = current_bytes;
        }
        self.smoothed_bps
    }
}

struct InnerState {
    items: Vec<DownloadItem>,
    config: EngineConfig,
    controls: HashMap<String, watch::Sender<ControlSignal>>,
    speed_meters: HashMap<String, SpeedMeter>,
}

pub struct DownloadManager {
    client: RwLock<Client>,
    store: Arc<StateStore>,
    inner: Arc<RwLock<InnerState>>,
    rate_limiter: Arc<RateLimiter>,
    dispatch_notify: Arc<Notify>,
    dirty: Arc<AtomicBool>,
    shutting_down: Arc<AtomicBool>,
}

impl DownloadManager {
    pub fn new(
        client: Client,
        store: StateStore,
        fallback_config: EngineConfig,
        runtime_handle: &tokio::runtime::Handle,
    ) -> Arc<Self> {
        let loaded = store.load(fallback_config);
        let rate_limiter = Arc::new(RateLimiter::new(loaded.config.speed_limit_bps));
        let inner = Arc::new(RwLock::new(InnerState {
            items: loaded.items,
            config: loaded.config,
            controls: HashMap::new(),
            speed_meters: HashMap::new(),
        }));

        let mgr = Arc::new(Self {
            client: RwLock::new(client),
            store: Arc::new(store),
            inner,
            rate_limiter,
            dispatch_notify: Arc::new(Notify::new()),
            dirty: Arc::new(AtomicBool::new(false)),
            shutting_down: Arc::new(AtomicBool::new(false)),
        });

        // Background persistence & speed-tick loop
        let persist_mgr = Arc::clone(&mgr);
        runtime_handle.spawn(async move {
            let mut ticker = tokio::time::interval(Duration::from_millis(250));
            let mut ticks_since_save = 0u32;
            loop {
                ticker.tick().await;
                if persist_mgr.shutting_down.load(Ordering::Relaxed) {
                    break;
                }
                persist_mgr.update_live_speeds().await;
                ticks_since_save += 1;
                if ticks_since_save >= 4 && persist_mgr.dirty.swap(false, Ordering::AcqRel) {
                    ticks_since_save = 0;
                    let _ = persist_mgr.persist_now().await;
                }
            }
        });

        // Background scheduler loop
        let sched_mgr = Arc::clone(&mgr);
        runtime_handle.spawn(async move {
            loop {
                if sched_mgr.shutting_down.load(Ordering::Relaxed) {
                    break;
                }
                sched_mgr.dispatch_queued().await;
                sched_mgr.dispatch_notify.notified().await;
            }
        });

        mgr
    }

    pub async fn client(&self) -> Client {
        self.client.read().await.clone()
    }

    pub async fn existing_urls(&self) -> std::collections::HashSet<String> {
        let guard = self.inner.read().await;
        StateStore::existing_canonical_urls(&guard.items)
    }

    pub async fn config(&self) -> EngineConfig {
        self.inner.read().await.config.clone()
    }

    pub async fn update_config(&self, mut next: EngineConfig) -> Result<EngineConfig, String> {
        next.sanitize();
        if !next.default_download_dir.is_empty() {
            let _ = fs::create_dir_all(&next.default_download_dir).await;
        }
        let proxy_changed = {
            let guard = self.inner.read().await;
            guard.config.proxy_url != next.proxy_url
        };
        if proxy_changed {
            let rebuilt = crate::build_http_client(next.proxy_url.as_deref())?;
            *self.client.write().await = rebuilt;
        }
        self.rate_limiter.set_limit(next.speed_limit_bps);
        {
            let mut guard = self.inner.write().await;
            guard.config = next.clone();
        }
        self.persist_now().await?;
        self.dispatch_notify.notify_one();
        Ok(next)
    }

    pub async fn enqueue(self: &Arc<Self>, req: EnqueueRequest) -> Result<Vec<DownloadItem>, String> {
        let (dest_root, auto_cat, start_paused_default) = {
            let guard = self.inner.read().await;
            let root = req
                .destination_dir
                .clone()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| guard.config.default_download_dir.clone());
            let auto_cat = req
                .auto_categorize
                .unwrap_or(guard.config.auto_categorize_folders);
            (root, auto_cat, !guard.config.start_immediately)
        };

        let start_paused = req.start_paused || start_paused_default;
        let mut created = Vec::new();

        {
            let mut guard = self.inner.write().await;
            for input in req.items {
                let raw_url = input.url.trim();
                if !crate::utils::is_http_url_str(raw_url) {
                    continue;
                }
                let filename = input
                    .filename
                    .as_deref()
                    .map(crate::utils::sanitize_filename)
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| {
                        filename_from_url(raw_url, input.content_type.as_deref())
                    });
                let ext = extension_of(&filename).or_else(|| extension_from_url(raw_url));
                let category = input
                    .category
                    .unwrap_or_else(|| classify_category(ext.as_deref(), input.content_type.as_deref()));

                let target_dir = if auto_cat {
                    PathBuf::from(&dest_root).join(category.folder_name())
                } else {
                    PathBuf::from(&dest_root)
                };
                if let Err(e) = std::fs::create_dir_all(&target_dir) {
                    return Err(format!(
                        "Could not create download folder '{}': {}",
                        target_dir.display(),
                        e
                    ));
                }

                let target_path = resolve_unique_path(&target_dir, &filename);
                let final_filename = target_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(&filename)
                    .to_string();
                let part_path = part_path_for(&target_path);

                let item = DownloadItem {
                    id: Uuid::new_v4().to_string(),
                    url: raw_url.to_string(),
                    final_url: None,
                    source_page: input.source_page.clone(),
                    filename: final_filename,
                    save_path: target_path.to_string_lossy().to_string(),
                    part_path: part_path.to_string_lossy().to_string(),
                    category,
                    content_type: input.content_type.clone(),
                    status: if start_paused {
                        DownloadStatus::Paused
                    } else {
                        DownloadStatus::Queued
                    },
                    total_bytes: input.expected_size,
                    downloaded_bytes: 0,
                    speed_bps: 0.0,
                    eta_seconds: None,
                    accepts_ranges: false,
                    segments: Vec::new(),
                    error_message: None,
                    retries: 0,
                    sha256: None,
                    password_hints: input.password_hints.clone(),
                    extracted_path: None,
                    cookies: input.cookies.clone(),
                    referer: input.referer.clone().or_else(|| input.source_page.clone()),
                    custom_headers: input.custom_headers.clone(),
                    expected_sha256: input.expected_sha256.clone(),
                    source_label: input.source_label.clone(),
                    etag: None,
                    last_modified: None,
                    created_at: Utc::now(),
                    completed_at: None,
                };
                guard.items.insert(0, item.clone());
                created.push(item);
            }
        }

        self.persist_now().await?;
        self.dispatch_notify.notify_one();
        Ok(created)
    }

    pub async fn pause(&self, id: &str) -> Result<bool, String> {
        let found = {
            let mut guard = self.inner.write().await;
            if let Some(tx) = guard.controls.get(id) {
                let _ = tx.send(ControlSignal::Pause);
            }
            if let Some(item) = guard.items.iter_mut().find(|i| i.id == id) {
                if matches!(
                    item.status,
                    DownloadStatus::Queued
                        | DownloadStatus::Connecting
                        | DownloadStatus::Downloading
                ) {
                    item.status = DownloadStatus::Paused;
                    item.speed_bps = 0.0;
                    item.eta_seconds = None;
                    guard.speed_meters.remove(id);
                }
                true
            } else {
                false
            }
        };
        if found {
            self.persist_now().await?;
        }
        Ok(found)
    }

    pub async fn resume(&self, id: &str) -> Result<bool, String> {
        let found = {
            let mut guard = self.inner.write().await;
            if let Some(item) = guard.items.iter_mut().find(|i| i.id == id) {
                if matches!(
                    item.status,
                    DownloadStatus::Paused | DownloadStatus::Failed | DownloadStatus::Canceled
                ) {
                    if item.status == DownloadStatus::Canceled {
                        item.downloaded_bytes = 0;
                        item.segments.clear();
                    }
                    item.status = DownloadStatus::Queued;
                    item.error_message = None;
                    item.retries = 0;
                }
                true
            } else {
                false
            }
        };
        if found {
            self.persist_now().await?;
            self.dispatch_notify.notify_one();
        }
        Ok(found)
    }

    pub async fn retry(&self, id: &str) -> Result<bool, String> {
        self.resume(id).await
    }

    /// Replace an expired URL (and optional fresh cookies) while preserving partial file bytes & segments.
    pub async fn refresh_url(
        &self,
        id: &str,
        new_url: &str,
        cookies: Option<String>,
    ) -> Result<bool, String> {
        let trimmed = new_url.trim();
        if !crate::utils::is_http_url_str(trimmed) {
            return Err("Invalid HTTP/HTTPS replacement URL.".to_string());
        }
        let found = {
            let mut guard = self.inner.write().await;
            if let Some(tx) = guard.controls.get(id) {
                let _ = tx.send(ControlSignal::Pause);
            }
            if let Some(item) = guard.items.iter_mut().find(|i| i.id == id) {
                item.url = trimmed.to_string();
                item.final_url = None;
                if let Some(c) = cookies.filter(|s| !s.trim().is_empty()) {
                    item.cookies = Some(c);
                }
                item.status = DownloadStatus::Queued;
                item.error_message = None;
                item.retries = 0;
                true
            } else {
                false
            }
        };
        if found {
            self.persist_now().await?;
            self.dispatch_notify.notify_one();
        }
        Ok(found)
    }

    pub async fn cancel(&self, id: &str, delete_partial: bool) -> Result<bool, String> {
        let part_to_delete = {
            let mut guard = self.inner.write().await;
            if let Some(tx) = guard.controls.get(id) {
                let _ = tx.send(ControlSignal::Cancel { delete_partial });
            }
            let part = if let Some(item) = guard.items.iter_mut().find(|i| i.id == id) {
                let p = item.part_path.clone();
                if item.status != DownloadStatus::Completed {
                    item.status = DownloadStatus::Canceled;
                    item.speed_bps = 0.0;
                    item.eta_seconds = None;
                    if delete_partial {
                        item.downloaded_bytes = 0;
                        item.segments.clear();
                    }
                    Some(Some(p))
                } else {
                    Some(None)
                }
            } else {
                None
            };
            let Some(part_opt) = part else {
                return Ok(false);
            };
            guard.speed_meters.remove(id);
            part_opt
        };
        if delete_partial {
            if let Some(p) = part_to_delete {
                let _ = fs::remove_file(&p).await;
            }
        }
        self.persist_now().await?;
        self.dispatch_notify.notify_one();
        Ok(true)
    }

    pub async fn remove(&self, id: &str, delete_file: bool) -> Result<bool, String> {
        let paths = {
            let mut guard = self.inner.write().await;
            if let Some(tx) = guard.controls.remove(id) {
                let _ = tx.send(ControlSignal::Cancel {
                    delete_partial: true,
                });
            }
            guard.speed_meters.remove(id);
            if let Some(pos) = guard.items.iter().position(|i| i.id == id) {
                let removed = guard.items.remove(pos);
                Some((removed.save_path, removed.part_path))
            } else {
                None
            }
        };
        if let Some((save_path, part_path)) = paths {
            let _ = fs::remove_file(&part_path).await;
            if delete_file {
                let _ = fs::remove_file(&save_path).await;
            }
            self.persist_now().await?;
            self.dispatch_notify.notify_one();
            return Ok(true);
        }
        Ok(false)
    }

    pub async fn pause_all(&self) -> Result<usize, String> {
        let count = {
            let mut guard = self.inner.write().await;
            let mut n = 0usize;
            for tx in guard.controls.values() {
                let _ = tx.send(ControlSignal::Pause);
            }
            for item in &mut guard.items {
                if matches!(
                    item.status,
                    DownloadStatus::Queued
                        | DownloadStatus::Connecting
                        | DownloadStatus::Downloading
                ) {
                    item.status = DownloadStatus::Paused;
                    item.speed_bps = 0.0;
                    item.eta_seconds = None;
                    n += 1;
                }
            }
            guard.speed_meters.clear();
            n
        };
        self.persist_now().await?;
        Ok(count)
    }

    pub async fn resume_all(&self) -> Result<usize, String> {
        let count = {
            let mut guard = self.inner.write().await;
            let mut n = 0usize;
            for item in &mut guard.items {
                if matches!(item.status, DownloadStatus::Paused | DownloadStatus::Failed) {
                    item.status = DownloadStatus::Queued;
                    item.error_message = None;
                    item.retries = 0;
                    n += 1;
                }
            }
            n
        };
        self.persist_now().await?;
        self.dispatch_notify.notify_one();
        Ok(count)
    }

    pub async fn clear_completed(&self) -> Result<usize, String> {
        let removed = {
            let mut guard = self.inner.write().await;
            let before = guard.items.len();
            guard
                .items
                .retain(|i| i.status != DownloadStatus::Completed && i.status != DownloadStatus::Canceled);
            before - guard.items.len()
        };
        self.persist_now().await?;
        Ok(removed)
    }

    pub async fn verify_sha256(&self, id: &str) -> Result<String, String> {
        let save_path = {
            let guard = self.inner.read().await;
            let item = guard
                .items
                .iter()
                .find(|i| i.id == id)
                .ok_or_else(|| "Download not found".to_string())?;
            if item.status != DownloadStatus::Completed {
                return Err("File is not completed yet".to_string());
            }
            item.save_path.clone()
        };
        let hash = compute_file_sha256(Path::new(&save_path)).await?;
        {
            let mut guard = self.inner.write().await;
            if let Some(item) = guard.items.iter_mut().find(|i| i.id == id) {
                item.sha256 = Some(hash.clone());
            }
        }
        self.persist_now().await?;
        Ok(hash)
    }

    pub async fn extract_archive(&self, req: ExtractRequest) -> Result<ExtractResult, String> {
        let (save_path, hints, saved_pws, default_dir, default_delete) = {
            let guard = self.inner.read().await;
            let item = guard
                .items
                .iter()
                .find(|i| i.id == req.id)
                .ok_or_else(|| "Download not found".to_string())?;
            if item.status != DownloadStatus::Completed {
                return Err("File is not completed yet".to_string());
            }
            (
                PathBuf::from(&item.save_path),
                item.password_hints.clone(),
                guard.config.saved_passwords.clone(),
                guard.config.default_extract_dir.clone(),
                guard.config.delete_archive_after_extract,
            )
        };

        let dest_root = req
            .destination_dir
            .filter(|s| !s.trim().is_empty())
            .or(default_dir)
            .map(PathBuf::from);
        let manual_pw = req.password.filter(|s| !s.trim().is_empty());
        let delete_after = req.delete_after.unwrap_or(default_delete);

        let res = tokio::task::spawn_blocking(move || {
            archiver::extract_archive(
                &save_path,
                dest_root.as_deref(),
                manual_pw.as_deref(),
                &hints,
                &saved_pws,
                delete_after,
            )
        })
        .await
        .map_err(|e| format!("Extraction task failed: {}", e))?;

        if res.success {
            let mut guard = self.inner.write().await;
            if let Some(item) = guard.items.iter_mut().find(|i| i.id == req.id) {
                item.extracted_path = res.extracted_path.clone();
            }
            drop(guard);
            let _ = self.persist_now().await;
        }
        Ok(res)
    }

    pub async fn snapshot(&self) -> EngineSnapshot {
        let guard = self.inner.read().await;
        let mut active_count = 0usize;
        let mut queued_count = 0usize;
        let mut paused_count = 0usize;
        let mut completed_count = 0usize;
        let mut failed_count = 0usize;
        let mut global_speed_bps = 0.0f64;
        let mut total_downloaded_bytes = 0u64;

        for item in &guard.items {
            total_downloaded_bytes = total_downloaded_bytes.saturating_add(item.downloaded_bytes);
            match item.status {
                DownloadStatus::Connecting | DownloadStatus::Downloading => {
                    active_count += 1;
                    global_speed_bps += item.speed_bps;
                }
                DownloadStatus::Queued => queued_count += 1,
                DownloadStatus::Paused => paused_count += 1,
                DownloadStatus::Completed => completed_count += 1,
                DownloadStatus::Failed => failed_count += 1,
                DownloadStatus::Canceled => {}
            }
        }

        EngineSnapshot {
            items: guard.items.clone(),
            global_speed_bps,
            active_count,
            queued_count,
            paused_count,
            completed_count,
            failed_count,
            total_downloaded_bytes,
            config: guard.config.clone(),
        }
    }

    pub async fn export_history(&self, format: &str) -> Result<String, String> {
        let guard = self.inner.read().await;
        match format.trim().to_ascii_lowercase().as_str() {
            "csv" => {
                let mut out = String::from("id,filename,url,category,status,downloaded_bytes,total_bytes,save_path,sha256,created_at,completed_at\n");
                for item in &guard.items {
                    out.push_str(&format!(
                        "{},{},{},{:?},{:?},{},{},{},{},{},{}\n",
                        csv_escape(&item.id),
                        csv_escape(&item.filename),
                        csv_escape(&item.url),
                        item.category,
                        item.status,
                        item.downloaded_bytes,
                        item.total_bytes.map(|n| n.to_string()).unwrap_or_default(),
                        csv_escape(&item.save_path),
                        csv_escape(item.sha256.as_deref().unwrap_or("")),
                        csv_escape(&item.created_at.to_rfc3339()),
                        csv_escape(
                            &item.completed_at.map(|d| d.to_rfc3339()).unwrap_or_default()
                        ),
                    ));
                }
                Ok(out)
            }
            _ => serde_json::to_string_pretty(&guard.items)
                .map_err(|e| format!("Failed to serialize history: {}", e)),
        }
    }

    /// Enqueue a `.torrent` file path or `magnet:?` URI using detected `aria2c`, tracking live progress in the queue.
    pub async fn enqueue_torrent(
        self: &Arc<Self>,
        source: &str,
        destination_dir: Option<&str>,
    ) -> Result<DownloadItem, String> {
        let trimmed = source.trim();
        let meta = if crate::torrent::is_magnet_uri(trimmed) {
            crate::torrent::parse_magnet_uri(trimmed)?
        } else {
            crate::torrent::parse_torrent_file(Path::new(trimmed))?
        };
        let mut cmd = crate::torrent::run_aria2c_command(
            trimmed,
            &{
                let cfg = self.config().await;
                let base = destination_dir
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from(&cfg.default_download_dir));
                let _ = std::fs::create_dir_all(&base);
                base
            },
        )?;
        let cfg = self.config().await;
        let dest_root = destination_dir
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(&cfg.default_download_dir));
        let _ = std::fs::create_dir_all(&dest_root);

        let item = DownloadItem {
            id: Uuid::new_v4().to_string(),
            url: trimmed.to_string(),
            final_url: None,
            source_page: None,
            filename: crate::utils::sanitize_filename(&meta.name),
            save_path: dest_root.join(crate::utils::sanitize_filename(&meta.name)).to_string_lossy().to_string(),
            part_path: dest_root.to_string_lossy().to_string(),
            category: FileCategory::Other,
            content_type: Some("application/x-bittorrent".to_string()),
            status: DownloadStatus::Downloading,
            total_bytes: if meta.total_bytes > 0 { Some(meta.total_bytes) } else { None },
            downloaded_bytes: 0,
            speed_bps: 0.0,
            eta_seconds: None,
            accepts_ranges: false,
            segments: Vec::new(),
            error_message: None,
            retries: 0,
            sha256: meta.info_hash.clone(),
            password_hints: Vec::new(),
            extracted_path: None,
            cookies: None,
            referer: None,
            custom_headers: None,
            expected_sha256: None,
            source_label: Some("Torrent".to_string()),
            etag: None,
            last_modified: None,
            created_at: Utc::now(),
            completed_at: None,
        };
        let id = item.id.clone();
        let total = meta.total_bytes;
        {
            let mut guard = self.inner.write().await;
            guard.items.insert(0, item.clone());
        }
        self.dirty.store(true, Ordering::Release);

        let mgr = Arc::clone(self);
        let id_bg = id.clone();
        std::thread::spawn(move || {
            use std::io::{BufRead, BufReader};
            use std::process::Stdio;
            cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
            let mut child = match cmd.spawn() {
                Ok(c) => c,
                Err(e) => {
                    let rt_inner = Arc::clone(&mgr.inner);
                    let d = Arc::clone(&mgr.dirty);
                    let _ = tokio::runtime::Builder::new_current_thread().enable_all().build().map(|rt| {
                        rt.block_on(async {
                            let mut g = rt_inner.write().await;
                            if let Some(i) = g.items.iter_mut().find(|x| x.id == id_bg) {
                                i.status = DownloadStatus::Failed;
                                i.error_message = Some(format!("Failed spawning aria2c: {}", e));
                            }
                            d.store(true, Ordering::Release);
                        });
                    });
                    return;
                }
            };
            let rt_opt = tokio::runtime::Builder::new_current_thread().enable_all().build().ok();
            if let Some(stdout) = child.stdout.take() {
                for line in BufReader::new(stdout).lines().flatten() {
                    if let Some((pct, speed)) = crate::torrent::parse_aria2c_progress(&line) {
                        if let Some(ref rt) = rt_opt {
                            rt.block_on(async {
                                let mut g = mgr.inner.write().await;
                                if let Some(i) = g.items.iter_mut().find(|x| x.id == id_bg) {
                                    i.speed_bps = speed;
                                    if total > 0 {
                                        i.downloaded_bytes = ((pct / 100.0) * total as f64) as u64;
                                    } else {
                                        i.total_bytes = Some(100);
                                        i.downloaded_bytes = pct as u64;
                                    }
                                }
                                mgr.dirty.store(true, Ordering::Release);
                            });
                        }
                    }
                }
            }
            let status = child.wait();
            if let Some(ref rt) = rt_opt {
                rt.block_on(async {
                    let mut g = mgr.inner.write().await;
                    if let Some(i) = g.items.iter_mut().find(|x| x.id == id_bg) {
                        i.speed_bps = 0.0;
                        match status {
                            Ok(s) if s.success() => {
                                i.status = DownloadStatus::Completed;
                                i.completed_at = Some(Utc::now());
                                if let Some(t) = i.total_bytes {
                                    i.downloaded_bytes = t;
                                }
                            }
                            Ok(s) => {
                                i.status = DownloadStatus::Failed;
                                i.error_message = Some(format!("aria2c exited with status {}", s));
                            }
                            Err(e) => {
                                i.status = DownloadStatus::Failed;
                                i.error_message = Some(e.to_string());
                            }
                        }
                    }
                    mgr.dirty.store(true, Ordering::Release);
                });
            }
        });
        Ok(item)
    }

    /// Enqueue a video/audio download via `yt-dlp` (with optional format ID or MP3 extraction).
    pub async fn enqueue_media(
        self: &Arc<Self>,
        url: &str,
        title: Option<&str>,
        format_id: Option<&str>,
        audio_only: bool,
        destination_dir: Option<&str>,
    ) -> Result<DownloadItem, String> {
        let cfg = self.config().await;
        let sub = if audio_only { "Audio" } else { "Videos" };
        let base = destination_dir
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(&cfg.default_download_dir));
        let dest_root = if cfg.auto_categorize_folders { base.join(sub) } else { base };
        let _ = std::fs::create_dir_all(&dest_root);
        let mut cmd = crate::media::build_ytdlp_download_cmd(url, &dest_root, format_id, audio_only)?;
        let display_name = crate::utils::sanitize_filename(
            title
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(if audio_only { "media.mp3" } else { "video.mp4" }),
        );
        let item = DownloadItem {
            id: Uuid::new_v4().to_string(),
            url: url.trim().to_string(),
            final_url: None,
            source_page: Some(url.trim().to_string()),
            filename: display_name.clone(),
            save_path: dest_root.join(&display_name).to_string_lossy().to_string(),
            part_path: dest_root.to_string_lossy().to_string(),
            category: if audio_only { FileCategory::Audio } else { FileCategory::Videos },
            content_type: Some(if audio_only { "audio/mpeg" } else { "video/mp4" }.to_string()),
            status: DownloadStatus::Downloading,
            total_bytes: Some(100),
            downloaded_bytes: 0,
            speed_bps: 0.0,
            eta_seconds: None,
            accepts_ranges: false,
            segments: Vec::new(),
            error_message: None,
            retries: 0,
            sha256: None,
            password_hints: Vec::new(),
            extracted_path: None,
            cookies: None,
            referer: None,
            custom_headers: None,
            expected_sha256: None,
            source_label: Some("Media".to_string()),
            etag: None,
            last_modified: None,
            created_at: Utc::now(),
            completed_at: None,
        };
        let id_bg = item.id.clone();
        {
            let mut guard = self.inner.write().await;
            guard.items.insert(0, item.clone());
        }
        self.dirty.store(true, Ordering::Release);

        let mgr = Arc::clone(self);
        std::thread::spawn(move || {
            use std::io::{BufRead, BufReader};
            use std::process::Stdio;
            cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
            let rt_opt = tokio::runtime::Builder::new_current_thread().enable_all().build().ok();
            let mut child = match cmd.spawn() {
                Ok(c) => c,
                Err(e) => {
                    if let Some(ref rt) = rt_opt {
                        rt.block_on(async {
                            let mut g = mgr.inner.write().await;
                            if let Some(i) = g.items.iter_mut().find(|x| x.id == id_bg) {
                                i.status = DownloadStatus::Failed;
                                i.error_message = Some(format!("Failed spawning yt-dlp: {}", e));
                            }
                            mgr.dirty.store(true, Ordering::Release);
                        });
                    }
                    return;
                }
            };
            if let Some(stdout) = child.stdout.take() {
                for line in BufReader::new(stdout).lines().flatten() {
                    if let Some(pct) = crate::media::parse_ytdlp_progress(&line) {
                        if let Some(ref rt) = rt_opt {
                            rt.block_on(async {
                                let mut g = mgr.inner.write().await;
                                if let Some(i) = g.items.iter_mut().find(|x| x.id == id_bg) {
                                    i.total_bytes = Some(100);
                                    i.downloaded_bytes = pct.clamp(0.0, 100.0) as u64;
                                }
                                mgr.dirty.store(true, Ordering::Release);
                            });
                        }
                    }
                }
            }
            let status = child.wait();
            if let Some(ref rt) = rt_opt {
                rt.block_on(async {
                    let mut g = mgr.inner.write().await;
                    if let Some(i) = g.items.iter_mut().find(|x| x.id == id_bg) {
                        match status {
                            Ok(s) if s.success() => {
                                i.status = DownloadStatus::Completed;
                                i.downloaded_bytes = i.total_bytes.unwrap_or(100);
                                i.completed_at = Some(Utc::now());
                            }
                            Ok(s) => {
                                i.status = DownloadStatus::Failed;
                                i.error_message = Some(format!("yt-dlp exited with status {}", s));
                            }
                            Err(e) => {
                                i.status = DownloadStatus::Failed;
                                i.error_message = Some(e.to_string());
                            }
                        }
                    }
                    mgr.dirty.store(true, Ordering::Release);
                });
            }
        });
        Ok(item)
    }

    pub async fn shutdown(&self) {
        self.shutting_down.store(true, Ordering::Release);
        let controls: Vec<watch::Sender<ControlSignal>> = {
            let mut guard = self.inner.write().await;
            for item in &mut guard.items {
                if matches!(
                    item.status,
                    DownloadStatus::Downloading | DownloadStatus::Connecting
                ) {
                    item.status = DownloadStatus::Paused;
                    item.speed_bps = 0.0;
                    item.eta_seconds = None;
                }
            }
            guard.controls.values().cloned().collect()
        };
        for tx in controls {
            let _ = tx.send(ControlSignal::Pause);
        }
        self.dispatch_notify.notify_waiters();
        tokio::time::sleep(Duration::from_millis(80)).await;
        let _ = self.persist_now().await;
    }

    async fn update_live_speeds(&self) {
        let mut guard = self.inner.write().await;
        let active_data: Vec<(String, u64, Option<u64>)> = guard
            .items
            .iter()
            .filter(|i| matches!(i.status, DownloadStatus::Downloading))
            .map(|i| (i.id.clone(), i.downloaded_bytes, i.total_bytes))
            .collect();

        for (id, downloaded, total) in active_data {
            let meter = guard
                .speed_meters
                .entry(id.clone())
                .or_insert_with(|| SpeedMeter::new(downloaded));
            let bps = meter.sample(downloaded);
            if let Some(item) = guard.items.iter_mut().find(|i| i.id == id) {
                item.speed_bps = bps;
                item.eta_seconds = match (total, bps > 1.0) {
                    (Some(t), true) if t >= downloaded => Some((t - downloaded) as f64 / bps),
                    _ => None,
                };
            }
        }
    }

    async fn persist_now(&self) -> Result<(), String> {
        let (items, config) = {
            let guard = self.inner.read().await;
            (guard.items.clone(), guard.config.clone())
        };
        self.store.save(&items, &config)
    }

    async fn dispatch_queued(self: &Arc<Self>) {
        if self.shutting_down.load(Ordering::Relaxed) {
            return;
        }
        let to_start: Vec<(String, watch::Receiver<ControlSignal>)> = {
            let mut guard = self.inner.write().await;
            let max_conc = guard.config.max_concurrent_downloads;
            let current_active = guard.controls.len();
            if current_active >= max_conc {
                return;
            }
            let available = max_conc - current_active;
            let mut started = Vec::new();
            // Pick oldest queued items first (tail of Vec since new items insert at 0)
            let queued_ids: Vec<String> = guard
                .items
                .iter()
                .rev()
                .filter(|i| i.status == DownloadStatus::Queued && !guard.controls.contains_key(&i.id))
                .take(available)
                .map(|i| i.id.clone())
                .collect();
            for id in queued_ids {
                let (tx, rx) = watch::channel(ControlSignal::Run);
                guard.controls.insert(id.clone(), tx);
                if let Some(item) = guard.items.iter_mut().find(|i| i.id == id) {
                    item.status = DownloadStatus::Connecting;
                    item.error_message = None;
                }
                started.push((id, rx));
            }
            started
        };

        if !to_start.is_empty() {
            self.dirty.store(true, Ordering::Release);
        }

        for (id, rx) in to_start {
            let mgr = Arc::clone(self);
            tokio::spawn(async move {
                mgr.run_download_task(id.clone(), rx).await;
                {
                    let mut guard = mgr.inner.write().await;
                    guard.controls.remove(&id);
                    guard.speed_meters.remove(&id);
                }
                let _ = mgr.persist_now().await;
                mgr.dispatch_notify.notify_one();
            });
        }
    }

    async fn run_download_task(
        self: &Arc<Self>,
        id: String,
        mut rx: watch::Receiver<ControlSignal>,
    ) {
        let (item_snapshot, config) = {
            let guard = self.inner.read().await;
            let Some(item) = guard.items.iter().find(|i| i.id == id).cloned() else {
                return;
            };
            (item, guard.config.clone())
        };

        let mut retries = item_snapshot.retries;
        loop {
            if let Some(sig) = check_stop(&rx) {
                self.apply_stop_signal(&id, sig).await;
                return;
            }

            let result = self.execute_single_attempt(&id, &config, &mut rx).await;
            match result {
                Ok(()) => return,
                Err(AttemptError::Stopped(sig)) => {
                    self.apply_stop_signal(&id, sig).await;
                    return;
                }
                Err(AttemptError::Fatal(msg)) => {
                    let mut guard = self.inner.write().await;
                    if let Some(item) = guard.items.iter_mut().find(|i| i.id == id) {
                        item.status = DownloadStatus::Failed;
                        item.speed_bps = 0.0;
                        item.eta_seconds = None;
                        item.error_message = Some(msg);
                    }
                    return;
                }
                Err(AttemptError::FallbackSingle) => {
                    let mut guard = self.inner.write().await;
                    if let Some(item) = guard.items.iter_mut().find(|i| i.id == id) {
                        item.status = DownloadStatus::Failed;
                        item.speed_bps = 0.0;
                        item.eta_seconds = None;
                        item.error_message = Some("Server refused range request".to_string());
                    }
                    return;
                }
                Err(AttemptError::Transient(msg)) => {
                    if retries >= config.max_retries {
                        let mut guard = self.inner.write().await;
                        if let Some(item) = guard.items.iter_mut().find(|i| i.id == id) {
                            item.status = DownloadStatus::Failed;
                            item.speed_bps = 0.0;
                            item.eta_seconds = None;
                            item.error_message = Some(msg);
                        }
                        return;
                    }
                    retries += 1;
                    {
                        let mut guard = self.inner.write().await;
                        if let Some(item) = guard.items.iter_mut().find(|i| i.id == id) {
                            item.retries = retries;
                            item.status = DownloadStatus::Connecting;
                            item.error_message = Some(format!("Retrying ({}/{}): {}", retries, config.max_retries, msg));
                        }
                    }
                    let backoff = Duration::from_secs(2u64.pow(retries.min(4)));
                    tokio::select! {
                        _ = tokio::time::sleep(backoff) => {},
                        _ = rx.changed() => {
                            if let Some(sig) = check_stop(&rx) {
                                self.apply_stop_signal(&id, sig).await;
                                return;
                            }
                        }
                    }
                }
            }
        }
    }

    async fn apply_stop_signal(&self, id: &str, sig: ControlSignal) {
        let mut part_to_remove: Option<String> = None;
        {
            let mut guard = self.inner.write().await;
            if let Some(item) = guard.items.iter_mut().find(|i| i.id == id) {
                if item.status == DownloadStatus::Completed {
                    return;
                }
                item.speed_bps = 0.0;
                item.eta_seconds = None;
                match sig {
                    ControlSignal::Pause => item.status = DownloadStatus::Paused,
                    ControlSignal::Cancel { delete_partial } => {
                        item.status = DownloadStatus::Canceled;
                        if delete_partial {
                            part_to_remove = Some(item.part_path.clone());
                            item.downloaded_bytes = 0;
                            item.segments.clear();
                        }
                    }
                    ControlSignal::Run => {}
                }
            }
        }
        if let Some(p) = part_to_remove {
            let _ = fs::remove_file(&p).await;
        }
    }

    async fn execute_single_attempt(
        self: &Arc<Self>,
        id: &str,
        config: &EngineConfig,
        rx: &mut watch::Receiver<ControlSignal>,
    ) -> Result<(), AttemptError> {
        let item = {
            let guard = self.inner.read().await;
            guard
                .items
                .iter()
                .find(|i| i.id == id)
                .cloned()
                .ok_or_else(|| AttemptError::Fatal("Download removed".to_string()))?
        };

        let target_url = item.final_url.clone().unwrap_or_else(|| item.url.clone());
        let part_path = PathBuf::from(&item.part_path);
        let save_path = PathBuf::from(&item.save_path);

        if let Some(parent) = save_path.parent() {
            fs::create_dir_all(parent)
                .await
                .map_err(|e| AttemptError::Fatal(format!("Cannot access destination folder: {}", e)))?;
        }

        // Crash-safe resume: probe whenever resuming a file that lacks ETag/Last-Modified metadata,
        // or re-verify if partial bytes exist so changed server files never silently corrupt.
        let part_exists = part_path.exists();
        let client = self.client().await;
        let probe = crate::prober::probe_url_with_headers(
            &client,
            &target_url,
            &config.user_agent,
            item.cookies.as_deref(),
            item.referer.as_deref(),
        )
        .await;
        if let Some(sig) = check_stop(rx) {
            return Err(AttemptError::Stopped(sig));
        }

        let etag_changed = match (item.etag.as_deref(), probe.etag.as_deref()) {
            (Some(old), Some(new)) if !old.is_empty() && !new.is_empty() => old != new,
            _ => false,
        };
        let lm_changed = match (item.last_modified.as_deref(), probe.last_modified.as_deref()) {
            (Some(old), Some(new)) if !old.is_empty() && !new.is_empty() => old != new,
            _ => false,
        };
        let size_changed = match (item.total_bytes, probe.total_bytes) {
            (Some(old), Some(new)) if old > 0 && new > 0 => old != new,
            _ => false,
        };
        let remote_changed = part_exists && item.downloaded_bytes > 0 && (etag_changed || lm_changed || size_changed);
        if remote_changed {
            let _ = fs::remove_file(&part_path).await;
        }

        let part_exists = part_path.exists() && !remote_changed;
        let (effective_url, total_bytes, accepts_ranges, content_type, probed_filename, fresh_etag, fresh_lm) = (
            probe.final_url.clone().unwrap_or(target_url),
            probe.total_bytes.or(if remote_changed { None } else { item.total_bytes }),
            probe.accepts_ranges,
            probe.content_type.clone().or(item.content_type.clone()),
            probe.filename,
            probe.etag.or(if remote_changed { None } else { item.etag.clone() }),
            probe.last_modified.or(if remote_changed { None } else { item.last_modified.clone() }),
        );

        // If the probe returned a richer Content-Disposition filename and we haven't started writing yet,
        // upgrade the filename & destination cleanly!
        let (final_save_path, final_part_path, final_filename, final_category) =
            if !part_exists && item.downloaded_bytes == 0 {
                if let Some(ref discovered_name) = probed_filename {
                    if !discovered_name.is_empty() && discovered_name != &item.filename {
                        let ext = extension_of(discovered_name)
                            .or_else(|| extension_from_url(&effective_url));
                        let cat: FileCategory =
                            classify_category(ext.as_deref(), content_type.as_deref());
                        let base_dir = if config.auto_categorize_folders {
                            save_path
                                .parent()
                                .and_then(|p| p.parent())
                                .filter(|_| {
                                    save_path
                                        .parent()
                                        .and_then(|p| p.file_name())
                                        .and_then(|n| n.to_str())
                                        == Some(item.category.folder_name())
                                })
                                .map(|root| root.join(cat.folder_name()))
                                .unwrap_or_else(|| {
                                    save_path
                                        .parent()
                                        .map(Path::to_path_buf)
                                        .unwrap_or_else(|| PathBuf::from(&config.default_download_dir))
                                })
                        } else {
                            save_path
                                .parent()
                                .map(Path::to_path_buf)
                                .unwrap_or_else(|| PathBuf::from(&config.default_download_dir))
                        };
                        let _ = std::fs::create_dir_all(&base_dir);
                        let unique = resolve_unique_path(&base_dir, discovered_name);
                        let name = unique
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or(discovered_name)
                            .to_string();
                        let part = part_path_for(&unique);
                        (unique, part, name, cat)
                    } else {
                        (save_path, part_path, item.filename.clone(), item.category)
                    }
                } else {
                    (save_path, part_path, item.filename.clone(), item.category)
                }
            } else {
                (save_path, part_path, item.filename.clone(), item.category)
            };

        let mut segments = if part_exists && accepts_ranges && !item.segments.is_empty() {
            // Keep existing segment progress when resuming!
            item.segments.clone()
        } else {
            Vec::new()
        };

        let can_segment = accepts_ranges
            && total_bytes.map(|t| t >= MIN_SEGMENTED_SIZE).unwrap_or(false)
            && config.segments_per_download > 1;

        if can_segment && segments.is_empty() {
            let total = total_bytes.expect("checked above");
            let seg_count = recommended_segment_count(total, config.segments_per_download);
            segments = build_segments(total, seg_count);
        }

        // Reset progress if partial file vanished or server doesn't support resuming
        let initial_downloaded = if !part_exists || (!accepts_ranges && !segments.is_empty()) {
            segments = if can_segment {
                let total = total_bytes.expect("checked");
                build_segments(total, recommended_segment_count(total, config.segments_per_download))
            } else {
                Vec::new()
            };
            0
        } else if !segments.is_empty() {
            segments.iter().map(|s| s.downloaded).sum()
        } else {
            item.downloaded_bytes
        };

        {
            let mut guard = self.inner.write().await;
            if let Some(i) = guard.items.iter_mut().find(|i| i.id == id) {
                i.final_url = Some(effective_url.clone());
                i.filename = final_filename;
                i.save_path = final_save_path.to_string_lossy().to_string();
                i.part_path = final_part_path.to_string_lossy().to_string();
                i.category = final_category;
                i.content_type = content_type;
                i.total_bytes = total_bytes;
                i.accepts_ranges = accepts_ranges;
                i.segments = segments.clone();
                i.downloaded_bytes = initial_downloaded;
                i.etag = fresh_etag;
                i.last_modified = fresh_lm;
                i.status = DownloadStatus::Downloading;
            }
            guard.speed_meters.insert(id.to_string(), SpeedMeter::new(initial_downloaded));
        }
        self.dirty.store(true, Ordering::Release);

        // Execute either multi-segment parallel download or single stream
        if can_segment && segments.len() > 1 {
            let total = total_bytes.expect("checked above");
            let seg_res = self
                .download_segmented(
                    id,
                    &effective_url,
                    &final_part_path,
                    total,
                    segments,
                    config.segments_per_download,
                    &config.user_agent,
                    item.cookies.as_deref(),
                    item.referer.as_deref(),
                    item.custom_headers.as_ref(),
                    rx,
                )
                .await;
            match seg_res {
                Ok(()) => {}
                Err(AttemptError::FallbackSingle) => {
                    // Server claimed range support but refused 206; reset cleanly and stream single connection
                    {
                        let mut guard = self.inner.write().await;
                        if let Some(i) = guard.items.iter_mut().find(|i| i.id == id) {
                            i.segments.clear();
                            i.accepts_ranges = false;
                            i.downloaded_bytes = 0;
                        }
                        guard.speed_meters.insert(id.to_string(), SpeedMeter::new(0));
                    }
                    self.download_single(
                        id,
                        &effective_url,
                        &final_part_path,
                        false,
                        0,
                        &config.user_agent,
                        item.cookies.as_deref(),
                        item.referer.as_deref(),
                        item.custom_headers.as_ref(),
                        rx,
                    )
                    .await?;
                }
                Err(AttemptError::Transient(msg)) => {
                    // Only fall back immediately if zero bytes were committed (e.g., an HTTP/2 CDN
                    // rejecting the initial multi-stream burst). Otherwise retry segmented resume.
                    let committed_bytes = {
                        let guard = self.inner.read().await;
                        guard
                            .items
                            .iter()
                            .find(|i| i.id == id)
                            .map(|i| i.downloaded_bytes)
                            .unwrap_or(0)
                    };
                    if committed_bytes > 0 {
                        return Err(AttemptError::Transient(msg));
                    }
                    {
                        let mut guard = self.inner.write().await;
                        if let Some(i) = guard.items.iter_mut().find(|i| i.id == id) {
                            i.segments.clear();
                            i.downloaded_bytes = 0;
                        }
                        guard.speed_meters.insert(id.to_string(), SpeedMeter::new(0));
                    }
                    self.download_single(
                        id,
                        &effective_url,
                        &final_part_path,
                        false,
                        0,
                        &config.user_agent,
                        item.cookies.as_deref(),
                        item.referer.as_deref(),
                        item.custom_headers.as_ref(),
                        rx,
                    )
                    .await?;
                }
                Err(other) => return Err(other),
            }
        } else {
            let resume_from = if part_exists && accepts_ranges {
                fs::metadata(&final_part_path)
                    .await
                    .map(|m| m.len())
                    .unwrap_or(0)
            } else {
                0
            };
            self.download_single(
                id,
                &effective_url,
                &final_part_path,
                accepts_ranges && resume_from > 0,
                resume_from,
                &config.user_agent,
                item.cookies.as_deref(),
                item.referer.as_deref(),
                item.custom_headers.as_ref(),
                rx,
            )
            .await?;
        }

        // Atomically finalize `.lhpart` -> final destination path
        fs::rename(&final_part_path, &final_save_path)
            .await
            .map_err(|e| AttemptError::Fatal(format!("Failed finalizing file: {}", e)))?;

        let final_size = fs::metadata(&final_save_path)
            .await
            .map(|m| m.len())
            .ok();

        let hash = if config.verify_checksum_on_complete
            && final_size.map(|s| s <= 512 * 1024 * 1024).unwrap_or(false)
        {
            compute_file_sha256(&final_save_path).await.ok()
        } else {
            None
        };

        {
            let mut guard = self.inner.write().await;
            if let Some(i) = guard.items.iter_mut().find(|i| i.id == id) {
                i.status = DownloadStatus::Completed;
                if let Some(sz) = final_size {
                    i.downloaded_bytes = sz;
                    i.total_bytes = Some(sz);
                }
                for s in &mut i.segments {
                    s.completed = true;
                    s.downloaded = (s.end - s.start) + 1;
                }
                i.speed_bps = 0.0;
                i.eta_seconds = Some(0.0);
                i.error_message = None;
                i.sha256 = hash;
                i.completed_at = Some(Utc::now());
            }
        }
        self.dirty.store(true, Ordering::Release);

        // Optional smart automatic archive extraction (waits until ALL multi-part siblings finish!)
        if config.auto_extract_archives {
            let extract_target_id = {
                let guard = self.inner.read().await;
                let completed_item = guard.items.iter().find(|i| i.id == id);
                if let Some(cur) = completed_item {
                    if let Some((group_stem, _)) = crate::utils::multipart_info(&cur.filename) {
                        let parent = Path::new(&cur.save_path).parent().map(Path::to_path_buf);
                        let siblings: Vec<&DownloadItem> = guard
                            .items
                            .iter()
                            .filter(|other| {
                                Path::new(&other.save_path).parent().map(Path::to_path_buf) == parent
                                    && crate::utils::multipart_info(&other.filename)
                                        .map(|(s, _)| s.eq_ignore_ascii_case(&group_stem))
                                        .unwrap_or(false)
                            })
                            .collect();
                        let all_done = !siblings.is_empty()
                            && siblings.iter().all(|s| s.status == DownloadStatus::Completed);
                        if all_done {
                            siblings
                                .iter()
                                .find(|s| {
                                    crate::utils::multipart_info(&s.filename)
                                        .map(|(_, num)| num == 1)
                                        .unwrap_or(false)
                                        && s.extracted_path.is_none()
                                })
                                .map(|s| s.id.clone())
                        } else {
                            None
                        }
                    } else if archiver::is_extractable_archive(&final_save_path) {
                        Some(id.to_string())
                    } else {
                        None
                    }
                } else {
                    None
                }
            };
            if let Some(target_id) = extract_target_id {
                let _ = self
                    .extract_archive(ExtractRequest {
                        id: target_id,
                        destination_dir: config.default_extract_dir.clone(),
                        password: None,
                        delete_after: Some(config.delete_archive_after_extract),
                    })
                    .await;
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    async fn download_segmented(
        self: &Arc<Self>,
        id: &str,
        url: &str,
        part_path: &Path,
        total_bytes: u64,
        segments: Vec<SegmentProgress>,
        max_workers: usize,
        user_agent: &str,
        cookies: Option<&str>,
        referer: Option<&str>,
        custom_headers: Option<&HashMap<String, String>>,
        rx: &mut watch::Receiver<ControlSignal>,
    ) -> Result<(), AttemptError> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(part_path)
            .await
            .map_err(|e| AttemptError::Fatal(format!("Cannot create temp file: {}", e)))?;
        file.set_len(total_bytes)
            .await
            .map_err(|e| AttemptError::Fatal(format!("Cannot pre-allocate temp file: {}", e)))?;
        drop(file);

        // Shared pool supporting dynamic work-stealing (mid-download chunk splitting!)
        let pool = Arc::new(Mutex::new(
            segments
                .into_iter()
                .map(|seg| {
                    let expected = seg.end - seg.start + 1;
                    let done = seg.completed || seg.downloaded >= expected;
                    LiveSegment {
                        index: seg.index,
                        start: seg.start,
                        active: false,
                        state: Arc::new(Mutex::new(SegmentBounds {
                            end: seg.end,
                            written: if done { expected } else { seg.downloaded },
                            completed: done,
                        })),
                    }
                })
                .collect::<Vec<_>>(),
        ));

        let worker_count = max_workers.max(1).min(32);
        let mut handles = Vec::with_capacity(worker_count);

        let base_client = self.client().await;
        for _ in 0..worker_count {
            let client = base_client.clone();
            let url_c = url.to_string();
            let part_c = part_path.to_path_buf();
            let ua_c = user_agent.to_string();
            let cookies_c = cookies.map(|s| s.to_string());
            let referer_c = referer.map(|s| s.to_string());
            let headers_c = custom_headers.cloned();
            let inner_c = Arc::clone(&self.inner);
            let limiter_c = Arc::clone(&self.rate_limiter);
            let dirty_c = Arc::clone(&self.dirty);
            let pool_c = Arc::clone(&pool);
            let id_c = id.to_string();
            let mut seg_rx = rx.clone();

            handles.push(tokio::spawn(async move {
                // Reusable 256 KiB batch write buffer slashes APFS syscalls by ~30x
                let mut write_buf: Vec<u8> = Vec::with_capacity(IO_BUFFER_SIZE);

                loop {
                    if let Some(sig) = check_stop(&seg_rx) {
                        return Err(AttemptError::Stopped(sig));
                    }
                    let Some((seg_idx, seg_start, seg_bounds)) =
                        claim_or_steal_segment(&pool_c).await
                    else {
                        return Ok(());
                    };

                    // Snapshot current start/end cleanly
                    let (start_offset, initial_written, target_end) = {
                        let b = seg_bounds.lock().await;
                        if b.completed || seg_start + b.written > b.end {
                            drop(b);
                            mark_segment_inactive(&pool_c, seg_idx).await;
                            continue;
                        }
                        (seg_start + b.written, b.written, b.end)
                    };

                    let range_header = format!("bytes={}-{}", start_offset, target_end);
                    let mut req_builder = client
                        .get(&url_c)
                        .header(USER_AGENT, &ua_c)
                        .header(RANGE, range_header)
                        .timeout(Duration::from_secs(CHUNK_TIMEOUT_SECS));
                    req_builder = apply_extra_headers(
                        req_builder,
                        cookies_c.as_deref(),
                        referer_c.as_deref(),
                        headers_c.as_ref(),
                    );
                    let resp = match req_builder.send().await
                    {
                        Ok(r) => r,
                        Err(e) => {
                            mark_segment_inactive(&pool_c, seg_idx).await;
                            return Err(AttemptError::Transient(format!(
                                "Segment {} failed: {}",
                                seg_idx, e
                            )));
                        }
                    };

                    if resp.status() == reqwest::StatusCode::OK && seg_idx == 0 && initial_written == 0 {
                        return Err(AttemptError::FallbackSingle);
                    }
                    if resp.status() != reqwest::StatusCode::PARTIAL_CONTENT {
                        return Err(AttemptError::FallbackSingle);
                    }

                    let mut seg_file = match OpenOptions::new().write(true).open(&part_c).await {
                        Ok(f) => f,
                        Err(e) => {
                            mark_segment_inactive(&pool_c, seg_idx).await;
                            return Err(AttemptError::Fatal(format!("Cannot open temp file: {}", e)));
                        }
                    };

                    let mut stream = resp.bytes_stream();
                    write_buf.clear();
                    let mut last_flush = Instant::now();
                    let mut pending_progress = 0u64;
                    let mut reached_end = false;
                    let mut stream_err: Option<AttemptError> = None;

                    loop {
                        if let Some(sig) = check_stop(&seg_rx) {
                            let _ = flush_buffered_segment(
                                &mut seg_file,
                                seg_start,
                                &seg_bounds,
                                &mut write_buf,
                            )
                            .await;
                            sync_all_segments(&pool_c, &inner_c, &id_c, &dirty_c).await;
                            mark_segment_inactive(&pool_c, seg_idx).await;
                            return Err(AttemptError::Stopped(sig));
                        }

                        let next_chunk = tokio::select! {
                            c = stream.next() => c,
                            _ = seg_rx.changed() => {
                                if let Some(sig) = check_stop(&seg_rx) {
                                    let _ = flush_buffered_segment(
                                        &mut seg_file,
                                        seg_start,
                                        &seg_bounds,
                                        &mut write_buf,
                                    ).await;
                                    sync_all_segments(&pool_c, &inner_c, &id_c, &dirty_c).await;
                                    mark_segment_inactive(&pool_c, seg_idx).await;
                                    return Err(AttemptError::Stopped(sig));
                                }
                                continue;
                            }
                        };

                        match next_chunk {
                            Some(Ok(bytes)) => {
                                limiter_c.consume(bytes.len()).await;
                                write_buf.extend_from_slice(&bytes);
                                pending_progress += bytes.len() as u64;

                                if write_buf.len() >= IO_BUFFER_SIZE
                                    || last_flush.elapsed() >= Duration::from_millis(PROGRESS_FLUSH_MS)
                                {
                                    match flush_buffered_segment(
                                        &mut seg_file,
                                        seg_start,
                                        &seg_bounds,
                                        &mut write_buf,
                                    )
                                    .await
                                    {
                                        Ok(done) => reached_end = done,
                                        Err(e) => {
                                            stream_err = Some(e);
                                            break;
                                        }
                                    }
                                    if pending_progress >= PROGRESS_FLUSH_BYTES
                                        || last_flush.elapsed() >= Duration::from_millis(PROGRESS_FLUSH_MS)
                                    {
                                        sync_all_segments(&pool_c, &inner_c, &id_c, &dirty_c).await;
                                        pending_progress = 0;
                                    }
                                    last_flush = Instant::now();
                                    if reached_end {
                                        break;
                                    }
                                }
                            }
                            Some(Err(e)) => {
                                stream_err = Some(AttemptError::Transient(format!(
                                    "Stream error: {}",
                                    e
                                )));
                                break;
                            }
                            None => break,
                        }
                    }

                    // Drain any remaining bytes in write_buf cleanly
                    match flush_buffered_segment(
                        &mut seg_file,
                        seg_start,
                        &seg_bounds,
                        &mut write_buf,
                    )
                    .await
                    {
                        Ok(done) => reached_end = reached_end || done,
                        Err(e) => {
                            if stream_err.is_none() {
                                stream_err = Some(e);
                            }
                        }
                    }
                    let _ = seg_file.flush().await;
                    sync_all_segments(&pool_c, &inner_c, &id_c, &dirty_c).await;
                    mark_segment_inactive(&pool_c, seg_idx).await;

                    if let Some(err) = stream_err {
                        return Err(err);
                    }
                    if !reached_end {
                        let b = seg_bounds.lock().await;
                        let expected = b.end - seg_start + 1;
                        if b.written < expected {
                            return Err(AttemptError::Transient(format!(
                                "Segment {} ended early ({}/{})",
                                seg_idx, b.written, expected
                            )));
                        }
                    }
                    // Loop around and immediately steal half of the slowest remaining segment!
                }
            }));
        }

        let mut first_err: Option<AttemptError> = None;
        for handle in handles {
            match handle.await {
                Ok(Ok(())) => {}
                Ok(Err(e)) => {
                    if first_err.is_none() {
                        first_err = Some(e);
                    }
                }
                Err(join_err) => {
                    if first_err.is_none() {
                        first_err = Some(AttemptError::Transient(format!(
                            "Segment join error: {}",
                            join_err
                        )));
                    }
                }
            }
        }
        sync_all_segments(&pool, &self.inner, id, &self.dirty).await;
        if let Some(err) = first_err {
            return Err(err);
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    async fn download_single(
        self: &Arc<Self>,
        id: &str,
        url: &str,
        part_path: &Path,
        resume: bool,
        resume_from: u64,
        user_agent: &str,
        cookies: Option<&str>,
        referer: Option<&str>,
        custom_headers: Option<&HashMap<String, String>>,
        rx: &mut watch::Receiver<ControlSignal>,
    ) -> Result<(), AttemptError> {
        let client = self.client().await;
        let mut req = client
            .get(url)
            .header(USER_AGENT, user_agent)
            .timeout(Duration::from_secs(CHUNK_TIMEOUT_SECS * 4));
        req = apply_extra_headers(req, cookies, referer, custom_headers);
        if resume && resume_from > 0 {
            req = req.header(RANGE, format!("bytes={}-", resume_from));
        }

        let resp = req
            .send()
            .await
            .map_err(|e| AttemptError::Transient(format!("Request failed: {}", e)))?;

        let status = resp.status();
        if !status.is_success() {
            if status.is_client_error() && status != reqwest::StatusCode::TOO_MANY_REQUESTS {
                return Err(AttemptError::Fatal(format!("Server returned HTTP {}", status)));
            }
            return Err(AttemptError::Transient(format!("Server returned HTTP {}", status)));
        }

        let actually_resumed = resume && status == reqwest::StatusCode::PARTIAL_CONTENT;
        let mut file = if actually_resumed {
            let mut f = OpenOptions::new()
                .write(true)
                .open(part_path)
                .await
                .map_err(|e| AttemptError::Fatal(format!("Cannot reopen temp file: {}", e)))?;
            f.seek(SeekFrom::Start(resume_from))
                .await
                .map_err(|e| AttemptError::Fatal(format!("Seek failed: {}", e)))?;
            f
        } else {
            OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .open(part_path)
                .await
                .map_err(|e| AttemptError::Fatal(format!("Cannot create temp file: {}", e)))?
        };

        let mut downloaded = if actually_resumed { resume_from } else { 0 };
        if !actually_resumed {
            if let Some(len) = resp.content_length() {
                let mut guard = self.inner.write().await;
                if let Some(item) = guard.items.iter_mut().find(|i| i.id == id) {
                    item.total_bytes = Some(len);
                    item.downloaded_bytes = 0;
                }
            }
        }

        let mut stream = resp.bytes_stream();
        let mut last_flush = Instant::now();
        let mut pending = 0u64;
        let mut write_buf: Vec<u8> = Vec::with_capacity(IO_BUFFER_SIZE);

        loop {
            if let Some(sig) = check_stop(rx) {
                if !write_buf.is_empty() {
                    let _ = file.write_all(&write_buf).await;
                    write_buf.clear();
                }
                let _ = file.flush().await;
                self.set_single_progress(id, downloaded).await;
                return Err(AttemptError::Stopped(sig));
            }
            let next_chunk = tokio::select! {
                c = stream.next() => c,
                _ = rx.changed() => {
                    if let Some(sig) = check_stop(rx) {
                        if !write_buf.is_empty() {
                            let _ = file.write_all(&write_buf).await;
                            write_buf.clear();
                        }
                        let _ = file.flush().await;
                        self.set_single_progress(id, downloaded).await;
                        return Err(AttemptError::Stopped(sig));
                    }
                    continue;
                }
            };
            match next_chunk {
                Some(Ok(bytes)) => {
                    self.rate_limiter.consume(bytes.len()).await;
                    write_buf.extend_from_slice(&bytes);
                    downloaded += bytes.len() as u64;
                    pending += bytes.len() as u64;
                    if write_buf.len() >= IO_BUFFER_SIZE
                        || last_flush.elapsed() >= Duration::from_millis(PROGRESS_FLUSH_MS)
                    {
                        file.write_all(&write_buf)
                            .await
                            .map_err(|e| AttemptError::Fatal(format!("Disk write error: {}", e)))?;
                        write_buf.clear();
                        if pending >= PROGRESS_FLUSH_BYTES
                            || last_flush.elapsed() >= Duration::from_millis(PROGRESS_FLUSH_MS)
                        {
                            self.set_single_progress(id, downloaded).await;
                            pending = 0;
                        }
                        last_flush = Instant::now();
                    }
                }
                Some(Err(e)) => {
                    if !write_buf.is_empty() {
                        let _ = file.write_all(&write_buf).await;
                        write_buf.clear();
                    }
                    let _ = file.flush().await;
                    self.set_single_progress(id, downloaded).await;
                    return Err(AttemptError::Transient(format!("Stream interrupted: {}", e)));
                }
                None => break,
            }
        }

        if !write_buf.is_empty() {
            file.write_all(&write_buf)
                .await
                .map_err(|e| AttemptError::Fatal(format!("Disk write error: {}", e)))?;
            write_buf.clear();
        }
        file.flush()
            .await
            .map_err(|e| AttemptError::Fatal(format!("Disk flush error: {}", e)))?;
        self.set_single_progress(id, downloaded).await;
        Ok(())
    }

    async fn set_single_progress(&self, id: &str, downloaded: u64) {
        let mut guard = self.inner.write().await;
        if let Some(item) = guard.items.iter_mut().find(|i| i.id == id) {
            item.downloaded_bytes = downloaded;
        }
        self.dirty.store(true, Ordering::Release);
    }
}

struct SegmentBounds {
    end: u64,
    written: u64,
    completed: bool,
}

struct LiveSegment {
    index: usize,
    start: u64,
    active: bool,
    state: Arc<Mutex<SegmentBounds>>,
}

/// Claim an idle unfinished segment, or dynamically split the largest active segment in half (work-stealing!).
async fn claim_or_steal_segment(
    pool: &Mutex<Vec<LiveSegment>>,
) -> Option<(usize, u64, Arc<Mutex<SegmentBounds>>)> {
    let mut list = pool.lock().await;

    // 1. Prefer any unclaimed unfinished segment first.
    for seg in list.iter_mut() {
        if !seg.active {
            let b = seg.state.lock().await;
            let expected = b.end.saturating_sub(seg.start) + 1;
            if !b.completed && b.written < expected {
                seg.active = true;
                return Some((seg.index, seg.start, Arc::clone(&seg.state)));
            }
        }
    }

    // 2. Work-stealing: split the upper half of the largest remaining active segment (>= 1 MiB).
    let mut best_pos: Option<usize> = None;
    let mut best_remaining: u64 = 0;
    for (pos, seg) in list.iter().enumerate() {
        let b = seg.state.lock().await;
        let expected = b.end.saturating_sub(seg.start) + 1;
        let rem = expected.saturating_sub(b.written);
        if !b.completed && rem >= MIN_STEAL_SPLIT_BYTES && rem > best_remaining {
            best_remaining = rem;
            best_pos = Some(pos);
        }
    }

    if let Some(pos) = best_pos {
        let new_idx = list.len();
        let victim_start = list[pos].start;
        let split_res = {
            let mut vb = list[pos].state.lock().await;
            let expected = vb.end.saturating_sub(victim_start) + 1;
            let rem = expected.saturating_sub(vb.written);
            if vb.completed || rem < MIN_STEAL_SPLIT_BYTES {
                None
            } else {
                let mid = victim_start + vb.written + (rem / 2) - 1;
                let old_end = vb.end;
                vb.end = mid;
                Some((mid + 1, old_end))
            }
        };
        if let Some((new_start, new_end)) = split_res {
            let new_state = Arc::new(Mutex::new(SegmentBounds {
                end: new_end,
                written: 0,
                completed: false,
            }));
            list.push(LiveSegment {
                index: new_idx,
                start: new_start,
                active: true,
                state: Arc::clone(&new_state),
            });
            return Some((new_idx, new_start, new_state));
        }
    }

    None
}

async fn mark_segment_inactive(pool: &Mutex<Vec<LiveSegment>>, seg_idx: usize) {
    let mut list = pool.lock().await;
    if let Some(seg) = list.iter_mut().find(|s| s.index == seg_idx) {
        seg.active = false;
    }
}

/// Write `write_buf` at the exact locked segment position, trimming if another worker stole the upper half.
/// Returns `true` when the segment has reached its (possibly shrunk) `end` boundary.
async fn flush_buffered_segment(
    seg_file: &mut fs::File,
    seg_start: u64,
    bounds_mutex: &Mutex<SegmentBounds>,
    write_buf: &mut Vec<u8>,
) -> Result<bool, AttemptError> {
    let mut b = bounds_mutex.lock().await;
    let max_len = b.end.saturating_sub(seg_start) + 1;
    let remaining = max_len.saturating_sub(b.written);
    if remaining == 0 {
        b.completed = true;
        write_buf.clear();
        return Ok(true);
    }
    if !write_buf.is_empty() {
        let take = (write_buf.len() as u64).min(remaining) as usize;
        let offset = seg_start + b.written;
        seg_file
            .seek(SeekFrom::Start(offset))
            .await
            .map_err(|e| AttemptError::Fatal(format!("Seek failed: {}", e)))?;
        seg_file
            .write_all(&write_buf[..take])
            .await
            .map_err(|e| AttemptError::Fatal(format!("Write error: {}", e)))?;
        b.written += take as u64;
        write_buf.clear();
    }
    let done = b.written >= max_len;
    if done {
        b.completed = true;
    }
    Ok(done)
}

async fn sync_all_segments(
    pool: &Mutex<Vec<LiveSegment>>,
    inner: &RwLock<InnerState>,
    id: &str,
    dirty: &AtomicBool,
) {
    let snapshot: Vec<SegmentProgress> = {
        let list = pool.lock().await;
        let mut out = Vec::with_capacity(list.len());
        for seg in list.iter() {
            let b = seg.state.lock().await;
            out.push(SegmentProgress {
                index: seg.index,
                start: seg.start,
                end: b.end,
                downloaded: b.written,
                completed: b.completed,
            });
        }
        out
    };
    let total_done: u64 = snapshot.iter().map(|s| s.downloaded).sum();
    let mut guard = inner.write().await;
    if let Some(item) = guard.items.iter_mut().find(|i| i.id == id) {
        item.segments = snapshot;
        item.downloaded_bytes = total_done;
    }
    dirty.store(true, Ordering::Release);
}

fn recommended_segment_count(total_bytes: u64, user_max: usize) -> usize {
    let max_c = user_max.clamp(1, 32);
    if total_bytes < MIN_SEGMENTED_SIZE {
        return 1;
    }
    if total_bytes < 768 * 1024 {
        return max_c.min(2);
    }
    if total_bytes < 8 * 1024 * 1024 {
        return max_c.min(4);
    }
    if total_bytes < 64 * 1024 * 1024 {
        return max_c.min(8);
    }
    if total_bytes < 256 * 1024 * 1024 {
        return max_c.min(16);
    }
    max_c
}

fn build_segments(total_bytes: u64, count: usize) -> Vec<SegmentProgress> {
    let count = count.max(1) as u64;
    let base = total_bytes / count;
    let mut segments = Vec::with_capacity(count as usize);
    let mut cursor = 0u64;
    for idx in 0..count {
        let end = if idx + 1 == count {
            total_bytes - 1
        } else {
            cursor + base - 1
        };
        segments.push(SegmentProgress {
            index: idx as usize,
            start: cursor,
            end,
            downloaded: 0,
            completed: false,
        });
        cursor = end + 1;
    }
    segments
}

fn check_stop(rx: &watch::Receiver<ControlSignal>) -> Option<ControlSignal> {
    match *rx.borrow() {
        ControlSignal::Run => None,
        other => Some(other),
    }
}

enum AttemptError {
    Stopped(ControlSignal),
    FallbackSingle,
    Transient(String),
    Fatal(String),
}

pub async fn compute_file_sha256(path: &Path) -> Result<String, String> {
    let owned = path.to_path_buf();
    tokio::task::spawn_blocking(move || {
        use std::io::Read;
        let mut file = std::fs::File::open(&owned)
            .map_err(|e| format!("Failed opening file for checksum: {}", e))?;
        let mut hasher = Sha256::new();
        let mut buf = vec![0u8; 1024 * 1024];
        loop {
            let n = file
                .read(&mut buf)
                .map_err(|e| format!("Failed reading file for checksum: {}", e))?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        Ok(hex::encode(hasher.finalize()))
    })
    .await
    .map_err(|e| format!("Checksum task panicked: {}", e))?
}

fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn apply_extra_headers(
    mut req: reqwest::RequestBuilder,
    cookies: Option<&str>,
    referer: Option<&str>,
    custom_headers: Option<&HashMap<String, String>>,
) -> reqwest::RequestBuilder {
    if let Some(c) = cookies.map(str::trim).filter(|s| !s.is_empty()) {
        req = req.header(reqwest::header::COOKIE, c);
    }
    if let Some(r) = referer.map(str::trim).filter(|s| !s.is_empty()) {
        req = req.header(reqwest::header::REFERER, r);
    }
    if let Some(map) = custom_headers {
        for (k, v) in map {
            if let (Ok(hn), Ok(hv)) = (
                reqwest::header::HeaderName::from_bytes(k.trim().as_bytes()),
                reqwest::header::HeaderValue::from_str(v.trim()),
            ) {
                req = req.header(hn, hv);
            }
        }
    }
    req
}
