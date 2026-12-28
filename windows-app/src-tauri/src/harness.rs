use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HarnessStatus {
    pub id: String,
    pub display_name: String,
    pub config_path: String,
    pub display_path: String,
    pub is_toml: bool,
    pub connected: bool,
    pub detected: bool,
}

fn user_home_dir() -> PathBuf {
    std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
}

#[cfg(target_os = "windows")]
fn appdata_dir() -> PathBuf {
    std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| user_home_dir().join("AppData").join("Roaming"))
}

pub fn mcp_binary_path() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidates = if cfg!(target_os = "windows") {
                vec![
                    dir.join("linkharbor-mcp.exe"),
                    dir.join("helpers").join("linkharbor-mcp.exe"),
                    dir.join("linkharbor-mcp-x86_64-pc-windows-msvc.exe"),
                ]
            } else {
                vec![
                    dir.join("linkharbor-mcp"),
                    dir.join("..").join("Helpers").join("linkharbor-mcp"),
                ]
            };
            for c in candidates {
                if c.exists() {
                    return c;
                }
            }
            return dir.join(if cfg!(target_os = "windows") {
                "linkharbor-mcp.exe"
            } else {
                "linkharbor-mcp"
            });
        }
    }
    PathBuf::from("linkharbor-mcp.exe")
}

struct HarnessSpec {
    id: &'static str,
    display_name: &'static str,
    path: PathBuf,
    display_path: &'static str,
    is_toml: bool,
}

fn specs() -> Vec<HarnessSpec> {
    let h = user_home_dir();
    #[cfg(target_os = "windows")]
    let claude_desktop = appdata_dir().join("Claude").join("claude_desktop_config.json");
    #[cfg(target_os = "macos")]
    let claude_desktop = h
        .join("Library")
        .join("Application Support")
        .join("Claude")
        .join("claude_desktop_config.json");
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let claude_desktop = h.join(".config").join("Claude").join("claude_desktop_config.json");

    vec![
        HarnessSpec {
            id: "antigravity",
            display_name: "Antigravity",
            path: h.join(".gemini").join("config").join("mcp_config.json"),
            display_path: if cfg!(target_os = "windows") {
                r"%USERPROFILE%\.gemini\config\mcp_config.json"
            } else {
                "~/.gemini/config/mcp_config.json"
            },
            is_toml: false,
        },
        HarnessSpec {
            id: "codex",
            display_name: "Codex CLI",
            path: h.join(".codex").join("config.toml"),
            display_path: if cfg!(target_os = "windows") {
                r"%USERPROFILE%\.codex\config.toml"
            } else {
                "~/.codex/config.toml"
            },
            is_toml: true,
        },
        HarnessSpec {
            id: "claudeDesktop",
            display_name: "Claude Desktop",
            path: claude_desktop,
            display_path: if cfg!(target_os = "windows") {
                r"%APPDATA%\Claude\claude_desktop_config.json"
            } else {
                "~/Library/Application Support/Claude/claude_desktop_config.json"
            },
            is_toml: false,
        },
        HarnessSpec {
            id: "claudeCode",
            display_name: "Claude Code",
            path: h.join(".claude.json"),
            display_path: if cfg!(target_os = "windows") {
                r"%USERPROFILE%\.claude.json"
            } else {
                "~/.claude.json"
            },
            is_toml: false,
        },
        HarnessSpec {
            id: "cursor",
            display_name: "Cursor",
            path: h.join(".cursor").join("mcp.json"),
            display_path: if cfg!(target_os = "windows") {
                r"%USERPROFILE%\.cursor\mcp.json"
            } else {
                "~/.cursor/mcp.json"
            },
            is_toml: false,
        },
    ]
}

fn file_contains_linkharbor(path: &PathBuf) -> bool {
    fs::read_to_string(path)
        .map(|s| s.contains("linkharbor"))
        .unwrap_or(false)
}

pub fn list_harnesses() -> Vec<HarnessStatus> {
    specs()
        .into_iter()
        .map(|s| {
            let detected = s.path.exists()
                || s.path.parent().map(|p| p.exists()).unwrap_or(false);
            let connected = file_contains_linkharbor(&s.path);
            HarnessStatus {
                id: s.id.to_string(),
                display_name: s.display_name.to_string(),
                config_path: s.path.to_string_lossy().into_owned(),
                display_path: s.display_path.to_string(),
                is_toml: s.is_toml,
                connected,
                detected,
            }
        })
        .collect()
}

/// Non-destructive JSON merge preserving all existing `mcpServers` entries.
pub fn merge_json(existing: &str, bin: &str, add: bool) -> Result<String, String> {
    let trimmed = existing.trim();
    let mut root: Value = if trimmed.is_empty() {
        json!({})
    } else {
        serde_json::from_str(trimmed).map_err(|e| format!("Invalid existing JSON: {}", e))?
    };
    let obj = root
        .as_object_mut()
        .ok_or_else(|| "Existing JSON root must be an object.".to_string())?;
    let servers = obj
        .entry("mcpServers")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or_else(|| "Existing 'mcpServers' field must be an object.".to_string())?;
    if add {
        servers.insert(
            "linkharbor".to_string(),
            json!({ "command": bin, "args": [] }),
        );
    } else {
        servers.remove("linkharbor");
    }
    let mut out = serde_json::to_string_pretty(&root).map_err(|e| e.to_string())?;
    out.push('\n');
    Ok(out)
}

/// Non-destructive TOML merge for Codex CLI (`[mcp_servers.linkharbor]`).
pub fn merge_toml(existing: &str, bin: &str, add: bool) -> String {
    let mut kept: Vec<&str> = Vec::new();
    let mut skipping = false;
    for line in existing.lines() {
        let t = line.trim();
        if t == "[mcp_servers.linkharbor]" {
            skipping = true;
            continue;
        }
        if skipping && t.starts_with('[') && t.ends_with(']') {
            skipping = false;
        }
        if !skipping {
            kept.push(line);
        }
    }
    while kept.last().map(|l| l.trim().is_empty()).unwrap_or(false) {
        kept.pop();
    }
    let mut out = kept.join("\n");
    if add {
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        let escaped = bin.replace('\\', "\\\\").replace('"', "\\\"");
        out.push_str(&format!(
            "[mcp_servers.linkharbor]\ncommand = \"{}\"\nargs = []\n",
            escaped
        ));
    } else if !out.is_empty() {
        out.push('\n');
    }
    out
}

pub fn set_harness_connection(id: &str, connect: bool) -> Result<HarnessStatus, String> {
    let spec = specs()
        .into_iter()
        .find(|s| s.id == id)
        .ok_or_else(|| format!("Unknown AI harness '{}'", id))?;
    let bin = mcp_binary_path().to_string_lossy().into_owned();

    if let Some(parent) = spec.path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Cannot create config directory '{}': {}", parent.display(), e))?;
    }

    let existing = if spec.path.exists() {
        let raw = fs::read_to_string(&spec.path)
            .map_err(|e| format!("Cannot read '{}': {}", spec.path.display(), e))?;
        let backup = spec.path.with_extension(format!(
            "{}.bak",
            spec.path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("cfg")
        ));
        let _ = fs::write(&backup, &raw);
        raw
    } else {
        String::new()
    };

    let updated = if spec.is_toml {
        merge_toml(&existing, &bin, connect)
    } else {
        merge_json(&existing, &bin, connect)?
    };
    fs::write(&spec.path, updated)
        .map_err(|e| format!("Cannot write '{}': {}", spec.path.display(), e))?;

    Ok(HarnessStatus {
        id: spec.id.to_string(),
        display_name: spec.display_name.to_string(),
        config_path: spec.path.to_string_lossy().into_owned(),
        display_path: spec.display_path.to_string(),
        is_toml: spec.is_toml,
        connected: connect,
        detected: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_json_non_destructively() {
        let raw = r#"{"theme":"dark","mcpServers":{"other":{"command":"x","args":[]}}}"#;
        let added = merge_json(raw, r"C:\Apps\linkharbor-mcp.exe", true).unwrap();
        assert!(added.contains("\"other\""));
        assert!(added.contains("\"linkharbor\""));
        let removed = merge_json(&added, r"C:\Apps\linkharbor-mcp.exe", false).unwrap();
        assert!(removed.contains("\"other\""));
        assert!(!removed.contains("\"linkharbor\""));
        assert!(merge_json("{bad", "x", true).is_err());
    }

    #[test]
    fn merges_toml_preserving_other_sections() {
        let raw = "model = \"o3\"\n\n[mcp_servers.other]\ncommand = \"a\"\n\n[mcp_servers.linkharbor]\ncommand = \"old\"\nargs = []\n\n[desktop]\nlang = \"en\"\n";
        let added = merge_toml(raw, r"C:\Apps\linkharbor-mcp.exe", true);
        assert!(added.contains("[mcp_servers.other]"));
        assert!(added.contains("[desktop]"));
        assert!(!added.contains("old"));
        assert!(added.contains("C:\\\\Apps\\\\linkharbor-mcp.exe"));
        let removed = merge_toml(&added, r"C:\Apps\linkharbor-mcp.exe", false);
        assert!(removed.contains("[mcp_servers.other]"));
        assert!(removed.contains("[desktop]"));
        assert!(!removed.contains("linkharbor"));
    }
}
