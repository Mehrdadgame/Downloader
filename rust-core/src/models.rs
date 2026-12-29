use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileCategory {
    Videos,
    Audio,
    Images,
    Documents,
    Archives,
    Software,
    Code,
    Other,
}

impl FileCategory {
    pub fn folder_name(self) -> &'static str {
        match self {
            FileCategory::Videos => "Videos",
            FileCategory::Audio => "Audio",
            FileCategory::Images => "Images",
            FileCategory::Documents => "Documents",
            FileCategory::Archives => "Archives",
            FileCategory::Software => "Software",
            FileCategory::Code => "Code",
            FileCategory::Other => "Other",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DownloadStatus {
    Queued,
    Connecting,
    Downloading,
    Paused,
    Completed,
    Failed,
    Canceled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SegmentProgress {
    pub index: usize,
    pub start: u64,
    pub end: u64,
    pub downloaded: u64,
    pub completed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadItem {
    pub id: String,
    pub url: String,
    pub final_url: Option<String>,
    pub source_page: Option<String>,
    pub filename: String,
    pub save_path: String,
    pub part_path: String,
    pub category: FileCategory,
    pub content_type: Option<String>,
    pub status: DownloadStatus,
    pub total_bytes: Option<u64>,
    pub downloaded_bytes: u64,
    pub speed_bps: f64,
    pub eta_seconds: Option<f64>,
    pub accepts_ranges: bool,
    pub segments: Vec<SegmentProgress>,
    pub error_message: Option<String>,
    pub retries: u32,
    pub sha256: Option<String>,
    #[serde(default)]
    pub password_hints: Vec<String>,
    #[serde(default)]
    pub extracted_path: Option<String>,
    #[serde(default)]
    pub cookies: Option<String>,
    #[serde(default)]
    pub referer: Option<String>,
    #[serde(default)]
    pub custom_headers: Option<std::collections::HashMap<String, String>>,
    #[serde(default)]
    pub expected_sha256: Option<String>,
    #[serde(default)]
    pub source_label: Option<String>,
    #[serde(default)]
    pub etag: Option<String>,
    #[serde(default)]
    pub last_modified: Option<String>,
    pub created_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScannedLink {
    pub url: String,
    pub filename: String,
    pub extension: Option<String>,
    pub category: FileCategory,
    pub link_text: Option<String>,
    pub source_kind: String,
    pub size_bytes: Option<u64>,
    pub content_type: Option<String>,
    pub accepts_ranges: Option<bool>,
    pub is_duplicate: bool,
    pub is_asset_like: bool,
    #[serde(default)]
    pub from_target_section: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanOptions {
    #[serde(default)]
    pub include_page_assets: bool,
    #[serde(default)]
    pub include_images: bool,
    #[serde(default = "default_true")]
    pub deduplicate: bool,
    #[serde(default)]
    pub raw_html: Option<String>,
    #[serde(default)]
    pub regex_filter: Option<String>,
    #[serde(default)]
    pub categories: Option<Vec<FileCategory>>,
    #[serde(default)]
    pub user_agent: Option<String>,
    #[serde(default)]
    pub timeout_seconds: Option<u64>,
    #[serde(default)]
    pub max_pages: Option<usize>,
    #[serde(default)]
    pub cookies: Option<String>,
    #[serde(default)]
    pub referer: Option<String>,
}

fn default_true() -> bool {
    true
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self {
            include_page_assets: false,
            include_images: false,
            deduplicate: true,
            raw_html: None,
            regex_filter: None,
            categories: None,
            user_agent: None,
            timeout_seconds: Some(25),
            max_pages: Some(1),
            cookies: None,
            referer: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanResult {
    pub source_url: String,
    pub page_title: Option<String>,
    pub total_found: usize,
    pub links: Vec<ScannedLink>,
    pub warnings: Vec<String>,
    #[serde(default)]
    pub requires_browser: bool,
    #[serde(default)]
    pub gate_reason: Option<String>,
    #[serde(default)]
    pub target_fragment: Option<String>,
    #[serde(default)]
    pub detected_passwords: Vec<String>,
    #[serde(default)]
    pub pages_scanned: usize,
    #[serde(default)]
    pub is_directory_index: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProbeInfo {
    pub url: String,
    pub final_url: Option<String>,
    pub filename: Option<String>,
    pub content_type: Option<String>,
    pub total_bytes: Option<u64>,
    pub accepts_ranges: bool,
    pub status_code: Option<u16>,
    pub reachable: bool,
    pub error: Option<String>,
    #[serde(default)]
    pub etag: Option<String>,
    #[serde(default)]
    pub last_modified: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineConfig {
    pub default_download_dir: String,
    #[serde(default = "default_max_concurrent")]
    pub max_concurrent_downloads: usize,
    #[serde(default = "default_segments")]
    pub segments_per_download: usize,
    #[serde(default)]
    pub speed_limit_bps: u64,
    #[serde(default = "default_true")]
    pub auto_categorize_folders: bool,
    #[serde(default = "default_max_retries")]
    pub max_retries: u32,
    #[serde(default = "default_user_agent")]
    pub user_agent: String,
    #[serde(default = "default_true")]
    pub verify_checksum_on_complete: bool,
    #[serde(default = "default_true")]
    pub start_immediately: bool,
    #[serde(default)]
    pub auto_extract_archives: bool,
    #[serde(default)]
    pub delete_archive_after_extract: bool,
    #[serde(default)]
    pub default_extract_dir: Option<String>,
    #[serde(default)]
    pub saved_passwords: Vec<String>,
    #[serde(default)]
    pub proxy_url: Option<String>,
    #[serde(default = "default_true")]
    pub ai_bridge_enabled: bool,
    #[serde(default = "default_bridge_port")]
    pub ai_bridge_port: u16,
    #[serde(default)]
    pub ai_bridge_token: String,
}

fn default_bridge_port() -> u16 {
    47621
}

fn default_max_concurrent() -> usize {
    3
}
fn default_segments() -> usize {
    4
}
fn default_max_retries() -> u32 {
    3
}
pub fn default_user_agent() -> String {
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0) AppleWebKit/605.1.15 (KHTML, like Gecko) LinkHarbor/1.0".to_string()
}

impl EngineConfig {
    pub fn sanitize(&mut self) {
        self.max_concurrent_downloads = self.max_concurrent_downloads.clamp(1, 10);
        self.segments_per_download = self.segments_per_download.clamp(1, 32);
        self.max_retries = self.max_retries.clamp(0, 10);
        if self.user_agent.trim().is_empty() {
            self.user_agent = default_user_agent();
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnqueueItemInput {
    pub url: String,
    #[serde(default)]
    pub filename: Option<String>,
    #[serde(default)]
    pub source_page: Option<String>,
    #[serde(default)]
    pub category: Option<FileCategory>,
    #[serde(default)]
    pub expected_size: Option<u64>,
    #[serde(default)]
    pub content_type: Option<String>,
    #[serde(default)]
    pub password_hints: Vec<String>,
    #[serde(default)]
    pub cookies: Option<String>,
    #[serde(default)]
    pub referer: Option<String>,
    #[serde(default)]
    pub custom_headers: Option<std::collections::HashMap<String, String>>,
    #[serde(default)]
    pub expected_sha256: Option<String>,
    #[serde(default)]
    pub source_label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnqueueRequest {
    pub items: Vec<EnqueueItemInput>,
    #[serde(default)]
    pub destination_dir: Option<String>,
    #[serde(default)]
    pub start_paused: bool,
    #[serde(default)]
    pub auto_categorize: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineSnapshot {
    pub items: Vec<DownloadItem>,
    pub global_speed_bps: f64,
    pub active_count: usize,
    pub queued_count: usize,
    pub paused_count: usize,
    pub completed_count: usize,
    pub failed_count: usize,
    pub total_downloaded_bytes: u64,
    pub config: EngineConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedState {
    pub version: u32,
    pub items: Vec<DownloadItem>,
    pub config: EngineConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractRequest {
    pub id: String,
    #[serde(default)]
    pub destination_dir: Option<String>,
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default)]
    pub delete_after: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractResult {
    pub success: bool,
    pub extracted_path: Option<String>,
    pub files_count: usize,
    pub used_password: Option<String>,
    pub needs_password: bool,
    pub tool_required: Option<String>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FfiResponse<T> {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl<T> FfiResponse<T> {
    pub fn ok(data: T) -> Self {
        Self {
            ok: true,
            data: Some(data),
            error: None,
        }
    }

    pub fn err(msg: impl Into<String>) -> Self {
        Self {
            ok: false,
            data: None,
            error: Some(msg.into()),
        }
    }
}
