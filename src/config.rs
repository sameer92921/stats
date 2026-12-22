//! Persistent configuration stored in ~/Library/Application Support/Stats/config.json.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleToggle {
    pub cpu: bool,
    pub gpu: bool,
    pub ram: bool,
    pub disk: bool,
    pub net: bool,
    pub sensors: bool,
    pub battery: bool,
    pub bluetooth: bool,
    pub clock: bool,
    pub remote: bool,
}

impl Default for ModuleToggle {
    fn default() -> Self {
        Self {
            cpu: true,
            gpu: false,
            ram: true,
            disk: false,
            net: true,
            sensors: false,
            battery: false,
            bluetooth: false,
            clock: false,
            remote: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldClockEntry {
    pub label: String,
    /// UTC offset in minutes (e.g. +330 for IST, -300 for EST, 0 for UTC)
    pub offset_minutes: i32,
}

impl Default for WorldClockEntry {
    fn default() -> Self {
        Self {
            label: "UTC".to_string(),
            offset_minutes: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub menu_bar: ModuleToggle,
    /// Refresh interval in seconds for fast telemetry (CPU/RAM/Net)
    pub refresh_secs: u64,
    /// Group helper sub-processes (e.g. "Chrome Helper (Renderer)" -> "Chrome")
    pub net_group_helpers: bool,
    /// Number of top apps to show in menus/popups
    pub top_processes: usize,
    /// Enable the local Remote HTTP JSON telemetry server
    pub remote_enabled: bool,
    /// Local port for Remote HTTP JSON telemetry server
    pub remote_port: u16,
    /// World clocks displayed inside the Clock module
    pub world_clocks: Vec<WorldClockEntry>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            menu_bar: ModuleToggle::default(),
            refresh_secs: 2,
            net_group_helpers: true,
            top_processes: 8,
            remote_enabled: false,
            remote_port: 42069,
            world_clocks: vec![
                WorldClockEntry {
                    label: "UTC".to_string(),
                    offset_minutes: 0,
                },
                WorldClockEntry {
                    label: "New York".to_string(),
                    offset_minutes: -5 * 60,
                },
                WorldClockEntry {
                    label: "London".to_string(),
                    offset_minutes: 0,
                },
                WorldClockEntry {
                    label: "Tokyo".to_string(),
                    offset_minutes: 9 * 60,
                },
            ],
        }
    }
}

pub fn app_support_dir() -> PathBuf {
    let base = dirs::data_local_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."));
    // On macOS, dirs::data_local_dir() returns ~/Library/Application Support
    let dir = base.join("Stats");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn config_path() -> PathBuf {
    app_support_dir().join("config.json")
}

impl AppConfig {
    pub fn load() -> Self {
        let path = config_path();
        if let Ok(data) = fs::read_to_string(&path) {
            if let Ok(cfg) = serde_json::from_str::<AppConfig>(&data) {
                return cfg;
            }
        }
        Self::default()
    }

    pub fn save(&self) {
        let path = config_path();
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let tmp = path.with_extension("json.tmp");
            if fs::write(&tmp, json).is_ok() {
                let _ = fs::rename(&tmp, &path);
            }
        }
    }
}
