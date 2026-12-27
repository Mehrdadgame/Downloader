use crate::models::{DownloadItem, EngineConfig, PersistedState};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

const STATE_FILE_NAME: &str = "linkharbor_state.json";
const STATE_VERSION: u32 = 1;

pub struct StateStore {
    state_path: PathBuf,
}

impl StateStore {
    pub fn new(state_dir: &Path) -> Result<Self, String> {
        fs::create_dir_all(state_dir)
            .map_err(|e| format!("failed to create state dir '{}': {}", state_dir.display(), e))?;
        Ok(Self {
            state_path: state_dir.join(STATE_FILE_NAME),
        })
    }

    pub fn load(&self, fallback_config: EngineConfig) -> PersistedState {
        let Ok(bytes) = fs::read(&self.state_path) else {
            return PersistedState {
                version: STATE_VERSION,
                items: Vec::new(),
                config: fallback_config,
            };
        };
        match serde_json::from_slice::<PersistedState>(&bytes) {
            Ok(mut state) => {
                state.config.sanitize();
                // Any item that was actively downloading before restart transitions cleanly to Paused
                // so the user can resume without losing downloaded segment offsets.
                for item in &mut state.items {
                    if matches!(
                        item.status,
                        crate::models::DownloadStatus::Downloading
                            | crate::models::DownloadStatus::Connecting
                    ) {
                        item.status = crate::models::DownloadStatus::Paused;
                        item.speed_bps = 0.0;
                        item.eta_seconds = None;
                    }
                }
                state
            }
            Err(_) => {
                // Keep corrupted state backed up rather than silently wiping it
                let backup = self.state_path.with_extension("json.bak");
                let _ = fs::copy(&self.state_path, backup);
                PersistedState {
                    version: STATE_VERSION,
                    items: Vec::new(),
                    config: fallback_config,
                }
            }
        }
    }

    /// Atomic write: write temp file alongside target, flush, then rename over target.
    pub fn save(&self, items: &[DownloadItem], config: &EngineConfig) -> Result<(), String> {
        let payload = PersistedState {
            version: STATE_VERSION,
            items: items.to_vec(),
            config: config.clone(),
        };
        let json = serde_json::to_vec_pretty(&payload)
            .map_err(|e| format!("failed to serialize state: {}", e))?;
        let tmp_path = self.state_path.with_extension("json.tmp");
        fs::write(&tmp_path, &json)
            .map_err(|e| format!("failed to write temp state '{}': {}", tmp_path.display(), e))?;
        fs::rename(&tmp_path, &self.state_path)
            .map_err(|e| format!("failed to commit state '{}': {}", self.state_path.display(), e))?;
        Ok(())
    }

    pub fn existing_canonical_urls(items: &[DownloadItem]) -> HashSet<String> {
        let mut set = HashSet::with_capacity(items.len() * 2);
        for item in items {
            set.insert(crate::utils::canonical_url(&item.url));
            if let Some(ref f) = item.final_url {
                set.insert(crate::utils::canonical_url(f));
            }
        }
        set
    }
}
