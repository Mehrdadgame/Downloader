use regex::Regex;
use reqwest::header::{AUTHORIZATION, USER_AGENT};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

pub const DEFAULT_HF_HOST: &str = "https://huggingface.co";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HfModelFile {
    pub path: String,
    pub filename: String,
    pub size_bytes: u64,
    pub sha256: Option<String>,
    pub download_url: String,
    pub is_gguf: bool,
    pub is_safetensors: bool,
    pub quant_label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HfModelInfo {
    pub repo_id: String,
    pub revision: String,
    pub host: String,
    pub files: Vec<HfModelFile>,
}

/// Normalize inputs like `Qwen/Qwen3-8B` or `https://huggingface.co/Qwen/Qwen3-8B/tree/main`
/// into `(host, repo_id, revision)`.
pub fn parse_hf_input(input: &str, mirror_host: Option<&str>) -> Result<(String, String, String), String> {
    let raw = input.trim().trim_end_matches('/');
    if raw.is_empty() {
        return Err("Enter a Hugging Face repo ID (e.g. Qwen/Qwen3-8B) or URL.".to_string());
    }

    let default_host = mirror_host
        .map(str::trim)
        .filter(|s| !s.is_empty() && (s.starts_with("https://") || s.starts_with("http://")))
        .map(|s| s.trim_end_matches('/').to_string())
        .unwrap_or_else(|| DEFAULT_HF_HOST.to_string());

    if let Ok(parsed) = url::Url::parse(raw) {
        if parsed.scheme() == "http" || parsed.scheme() == "https" {
            let host = format!(
                "{}://{}",
                parsed.scheme(),
                parsed.host_str().unwrap_or("huggingface.co")
            );
            let segs: Vec<&str> = parsed
                .path_segments()
                .map(|c| c.filter(|s| !s.is_empty()).collect())
                .unwrap_or_default();
            if segs.len() < 2 {
                return Err("Invalid Hugging Face URL (expected /owner/repo).".to_string());
            }
            let repo_id = format!("{}/{}", segs[0], segs[1]);
            let revision = if segs.len() >= 4 && (segs[2] == "tree" || segs[2] == "resolve") {
                segs[3].to_string()
            } else {
                "main".to_string()
            };
            let use_host = if mirror_host.map(|m| !m.trim().is_empty()).unwrap_or(false) {
                default_host
            } else {
                host
            };
            return Ok((use_host, repo_id, revision));
        }
    }

    let parts: Vec<&str> = raw.split('/').filter(|s| !s.is_empty()).collect();
    if parts.len() != 2 {
        return Err("Expected Hugging Face repo format 'owner/model-name'.".to_string());
    }
    Ok((default_host, format!("{}/{}", parts[0], parts[1]), "main".to_string()))
}

pub fn detect_quant_label(name: &str) -> Option<String> {
    let re = Regex::new(r"(?i)(Q[2-8]_[A-Z0-9_]+|IQ[1-4]_[A-Z0-9_]+|BF16|FP16|F16|F32)").ok()?;
    re.find(name).map(|m| m.as_str().to_ascii_uppercase())
}

pub fn parse_tree_json(host: &str, repo_id: &str, revision: &str, body: &Value) -> Vec<HfModelFile> {
    let Some(arr) = body.as_array() else {
        return Vec::new();
    };
    let mut files = Vec::new();
    for entry in arr {
        if entry.get("type").and_then(Value::as_str) != Some("file") {
            continue;
        }
        let Some(path) = entry.get("path").and_then(Value::as_str) else {
            continue;
        };
        let filename = path.rsplit('/').next().unwrap_or(path).to_string();
        let lower = filename.to_ascii_lowercase();
        let lfs_size = entry.pointer("/lfs/size").and_then(Value::as_u64);
        let size_bytes = lfs_size
            .or_else(|| entry.get("size").and_then(Value::as_u64))
            .unwrap_or(0);
        let sha256 = entry
            .pointer("/lfs/oid")
            .and_then(Value::as_str)
            .map(|s| s.to_ascii_lowercase())
            .filter(|s| s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit()));
        let download_url = format!("{}/{}/resolve/{}/{}", host, repo_id, revision, path);
        let is_gguf = lower.ends_with(".gguf");
        let is_safetensors = lower.ends_with(".safetensors");
        files.push(HfModelFile {
            path: path.to_string(),
            quant_label: detect_quant_label(&filename),
            filename,
            size_bytes,
            sha256,
            download_url,
            is_gguf,
            is_safetensors,
        });
    }
    files.sort_by(|a, b| {
        let rank = |f: &HfModelFile| {
            if f.is_gguf {
                0
            } else if f.is_safetensors {
                1
            } else {
                2
            }
        };
        rank(a).cmp(&rank(b)).then_with(|| a.filename.cmp(&b.filename))
    });
    files
}

pub async fn list_model_files(
    client: &Client,
    input: &str,
    mirror_host: Option<&str>,
    hf_token: Option<&str>,
    user_agent: &str,
) -> Result<HfModelInfo, String> {
    let (host, repo_id, revision) = parse_hf_input(input, mirror_host)?;
    let api_url = format!("{}/api/models/{}/tree/{}", host, repo_id, revision);
    let mut req = client
        .get(&api_url)
        .header(USER_AGENT, user_agent)
        .timeout(Duration::from_secs(20));
    if let Some(tok) = hf_token.map(str::trim).filter(|s| !s.is_empty()) {
        req = req.header(AUTHORIZATION, format!("Bearer {}", tok));
    }
    let resp = req
        .send()
        .await
        .map_err(|e| format!("Failed contacting Hugging Face API: {}", e))?;
    if !resp.status().is_success() {
        return Err(format!(
            "Hugging Face API returned HTTP {} for '{}'. For gated models, supply an HF token.",
            resp.status(),
            repo_id
        ));
    }
    let json: Value = resp
        .json()
        .await
        .map_err(|e| format!("Invalid Hugging Face JSON response: {}", e))?;
    let files = parse_tree_json(&host, &repo_id, &revision, &json);
    Ok(HfModelInfo {
        repo_id,
        revision,
        host,
        files,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_repo_and_urls_with_mirror() {
        let (h, r, rev) = parse_hf_input("Qwen/Qwen3-8B", None).unwrap();
        assert_eq!(h, "https://huggingface.co");
        assert_eq!(r, "Qwen/Qwen3-8B");
        assert_eq!(rev, "main");

        let (h2, r2, rev2) = parse_hf_input(
            "https://huggingface.co/unsloth/Llama-3.2-3B-GGUF/tree/v1",
            Some("https://hf-mirror.com/"),
        )
        .unwrap();
        assert_eq!(h2, "https://hf-mirror.com");
        assert_eq!(r2, "unsloth/Llama-3.2-3B-GGUF");
        assert_eq!(rev2, "v1");
    }

    #[test]
    fn parses_tree_and_extracts_sha256_and_quant() {
        let sample = serde_json::json!([
            {"type":"file","path":"README.md","size":1200},
            {"type":"file","path":"model-Q4_K_M.gguf","lfs":{"size":4800000000u64,"oid":"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"}}
        ]);
        let files = parse_tree_json("https://huggingface.co", "org/model", "main", &sample);
        assert_eq!(files.len(), 2);
        assert!(files[0].is_gguf);
        assert_eq!(files[0].quant_label.as_deref(), Some("Q4_K_M"));
        assert_eq!(files[0].size_bytes, 4800000000);
        assert!(files[0].sha256.is_some());
    }
}
