use linkharbor_core::mcp_bridge::{self, BridgeInfo, BRIDGE_INFO_FILE};
use linkharbor_core::models::EngineConfig;
use linkharbor_core::{build_http_client, downloader::DownloadManager, models, store::StateStore};
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

fn user_home_dir() -> Option<PathBuf> {
    std::env::var("HOME")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| std::env::var("USERPROFILE").ok().filter(|s| !s.trim().is_empty()))
        .map(PathBuf::from)
}

fn discover_state_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(custom) = std::env::var("LINKHARBOR_STATE_DIR") {
        if !custom.trim().is_empty() {
            dirs.push(PathBuf::from(custom));
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            dirs.push(PathBuf::from(appdata).join("LinkHarbor"));
        }
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            dirs.push(PathBuf::from(local).join("LinkHarbor"));
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(h) = user_home_dir() {
            // Sandboxed macOS App Container path (checked first!)
            dirs.push(h.join("Library/Containers/com.linkharbor.app/Data/Library/Application Support/LinkHarbor"));
            // Non-sandboxed fallback path
            dirs.push(h.join("Library/Application Support/LinkHarbor"));
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
            dirs.push(PathBuf::from(xdg).join("LinkHarbor"));
        }
        if let Some(h) = user_home_dir() {
            dirs.push(h.join(".local/share/LinkHarbor"));
        }
    }
    dirs
}

fn find_live_bridge() -> Option<BridgeInfo> {
    for dir in discover_state_dirs() {
        let path = dir.join(BRIDGE_INFO_FILE);
        if let Ok(bytes) = std::fs::read(&path) {
            if let Ok(info) = serde_json::from_slice::<BridgeInfo>(&bytes) {
                return Some(info);
            }
        }
    }
    None
}

async fn try_forward_to_live_app(
    http: &reqwest::Client,
    info: &BridgeInfo,
    name: &str,
    args: &Value,
) -> Option<Result<Value, String>> {
    let url = format!("http://{}:{}/mcp/call", info.host, info.port);
    let resp = http
        .post(&url)
        .header("Authorization", format!("Bearer {}", info.token))
        .json(&json!({ "name": name, "arguments": args }))
        .timeout(Duration::from_secs(1810))
        .send()
        .await
        .ok()?;
    if resp.status() == reqwest::StatusCode::UNAUTHORIZED {
        return None;
    }
    let val: Value = resp.json().await.ok()?;
    if val.get("ok").and_then(Value::as_bool) == Some(true) {
        Some(Ok(val.get("data").cloned().unwrap_or(Value::Null)))
    } else {
        Some(Err(val
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("Bridge error")
            .to_string()))
    }
}

fn standalone_state_dir() -> PathBuf {
    let dirs = discover_state_dirs();
    for d in &dirs {
        if d.exists() {
            return d.clone();
        }
    }
    dirs.last()
        .cloned()
        .unwrap_or_else(|| std::env::temp_dir().join("LinkHarbor"))
}

fn create_standalone_manager(rt: &tokio::runtime::Handle) -> Result<Arc<DownloadManager>, String> {
    let state_dir = standalone_state_dir();
    let store = StateStore::new(&state_dir)?;
    let dl_dir = user_home_dir()
        .map(|h| h.join("Downloads").join("LinkHarbor").to_string_lossy().into_owned())
        .unwrap_or_else(|| state_dir.join("Downloads").to_string_lossy().into_owned());
    let fallback = EngineConfig {
        default_download_dir: dl_dir,
        max_concurrent_downloads: 4,
        segments_per_download: 8,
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
        ai_bridge_enabled: false,
        ai_bridge_port: 47621,
        ai_bridge_token: String::new(),
    };
    let loaded_proxy = store.load(fallback.clone()).config.proxy_url;
    let client = build_http_client(loaded_proxy.as_deref()).or_else(|_| build_http_client(None))?;
    Ok(DownloadManager::new(client, store, fallback, rt))
}

fn write_rpc(msg: &Value) {
    let mut out = io::stdout().lock();
    if let Ok(line) = serde_json::to_string(msg) {
        let _ = writeln!(out, "{}", line);
        let _ = out.flush();
    }
}

fn main() {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(4)
        .enable_all()
        .build()
        .expect("Failed to create Tokio runtime");

    let http = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(2))
        .build()
        .expect("Failed to create HTTP client");

    let mut standalone: Option<Arc<DownloadManager>> = None;

    let stdin = io::stdin();
    for line in stdin.lock().lines() {
        let Ok(raw) = line else { break };
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(req) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        let id = req.get("id").cloned();
        let method = req.get("method").and_then(Value::as_str).unwrap_or("");

        // JSON-RPC notifications have no id and require no response.
        if id.is_none() {
            continue;
        }
        let id_val = id.unwrap();

        match method {
            "initialize" => {
                write_rpc(&json!({
                    "jsonrpc": "2.0",
                    "id": id_val,
                    "result": {
                        "protocolVersion": "2024-11-05",
                        "capabilities": { "tools": {} },
                        "serverInfo": {
                            "name": "linkharbor-mcp",
                            "version": env!("CARGO_PKG_VERSION")
                        }
                    }
                }));
            }
            "ping" => {
                write_rpc(&json!({ "jsonrpc": "2.0", "id": id_val, "result": {} }));
            }
            "tools/list" => {
                write_rpc(&json!({
                    "jsonrpc": "2.0",
                    "id": id_val,
                    "result": mcp_bridge::tool_definitions()
                }));
            }
            "tools/call" => {
                let params = req.get("params").cloned().unwrap_or_else(|| json!({}));
                let name = params.get("name").and_then(Value::as_str).unwrap_or("");
                let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));

                let outcome = rt.block_on(async {
                    if let Some(info) = find_live_bridge() {
                        if let Some(forwarded) =
                            try_forward_to_live_app(&http, &info, name, &args).await
                        {
                            return forwarded;
                        }
                    }
                    if standalone.is_none() {
                        standalone = Some(create_standalone_manager(rt.handle())?);
                    }
                    let mgr = standalone.as_ref().unwrap();
                    mcp_bridge::execute_tool(mgr, name, args).await
                });

                match outcome {
                    Ok(val) => {
                        let text = serde_json::to_string_pretty(&val).unwrap_or_default();
                        write_rpc(&json!({
                            "jsonrpc": "2.0",
                            "id": id_val,
                            "result": {
                                "content": [{ "type": "text", "text": text }],
                                "isError": false
                            }
                        }));
                    }
                    Err(err) => {
                        write_rpc(&json!({
                            "jsonrpc": "2.0",
                            "id": id_val,
                            "result": {
                                "content": [{ "type": "text", "text": err }],
                                "isError": true
                            }
                        }));
                    }
                }
            }
            _ => {
                write_rpc(&json!({
                    "jsonrpc": "2.0",
                    "id": id_val,
                    "error": {
                        "code": -32601,
                        "message": format!("Method not found: {}", method)
                    }
                }));
            }
        }
    }

    if let Some(mgr) = standalone {
        rt.block_on(mgr.shutdown());
    }
}
