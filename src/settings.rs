use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub filter_arm64_only: bool,
    pub language: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        let is_arm = std::env::consts::ARCH == "aarch64";
        Self {
            filter_arm64_only: is_arm,
            language: "Polski".to_string(),
        }
    }
}

impl AppSettings {
    pub fn load() -> Self {
        let config_path = get_settings_file_path();
        if let Ok(content) = fs::read_to_string(&config_path) {
            if let Ok(settings) = serde_json::from_str(&content) {
                return settings;
            }
        }
        let default = Self::default();
        default.save();
        default
    }

    pub fn save(&self) {
        let config_path = get_settings_file_path();
        if let Some(parent) = config_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(&config_path, json);
        }
    }
}

fn get_settings_file_path() -> PathBuf {
    let mut path = glib::user_config_dir();
    path.push("lstore");
    path.push("settings.json");
    path
}
