use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Java executable. Empty = pick the newest Java that was found.
    pub java_path: String,
    pub min_mem_mb: u32,
    pub max_mem_mb: u32,
    pub jvm_args: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            java_path: String::new(),
            min_mem_mb: 512,
            max_mem_mb: 2048,
            jvm_args: String::new(),
        }
    }
}

impl Settings {
    pub fn load(data_dir: &Path) -> Self {
        fs::read_to_string(data_dir.join("singlemc.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, data_dir: &Path) {
        if let Ok(t) = serde_json::to_string_pretty(self) {
            let _ = fs::write(data_dir.join("singlemc.json"), t);
        }
    }
}
