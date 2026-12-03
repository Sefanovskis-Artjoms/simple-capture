//! Persisted settings (hotkeys + capture mode options).

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub const DEFAULT_ACTIVE: &str = "Ctrl+Shift+F2";
pub const DEFAULT_ALL_SCREENS: &str = "Ctrl+Shift+F3";
pub const DEFAULT_REGION: &str = "Ctrl+Shift+F5";
pub const DEFAULT_OPEN_SETTINGS: &str = "Ctrl+Shift+F4";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HotkeyConfig {
    #[serde(default = "default_active", alias = "primary")]
    pub active_screen: String,
    #[serde(default = "default_all", alias = "secondary")]
    pub all_screens: String,
    #[serde(default = "default_region", alias = "region_primary")]
    pub region: String,
    pub open_settings: String,
}

fn default_active() -> String {
    DEFAULT_ACTIVE.to_owned()
}
fn default_all() -> String {
    DEFAULT_ALL_SCREENS.to_owned()
}
fn default_region() -> String {
    DEFAULT_REGION.to_owned()
}

impl Default for HotkeyConfig {
    fn default() -> Self {
        Self {
            active_screen: DEFAULT_ACTIVE.to_owned(),
            all_screens: DEFAULT_ALL_SCREENS.to_owned(),
            region: DEFAULT_REGION.to_owned(),
            open_settings: DEFAULT_OPEN_SETTINGS.to_owned(),
        }
    }
}

fn default_true() -> bool {
    true
}

/// Mode switches.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModeConfig {
    /// When true, register HKCU Run so the app starts at logon.
    #[serde(default = "default_true")]
    pub start_on_logon: bool,
}

impl Default for ModeConfig {
    fn default() -> Self {
        Self {
            start_on_logon: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AppConfig {
    #[serde(default)]
    pub hotkeys: HotkeyConfig,
    #[serde(default)]
    pub modes: ModeConfig,
}

fn config_dir() -> Option<PathBuf> {
    directories::ProjectDirs::from("com", "simple-capture", "simple-capture")
        .map(|dirs| dirs.config_dir().to_path_buf())
}

pub fn load() -> AppConfig {
    // Prefer unified settings.json; fall back to legacy hotkeys.json.
    if let Some(path) = config_dir().map(|d| d.join("settings.json")) {
        if let Ok(bytes) = fs::read_to_string(&path) {
            if let Ok(cfg) = serde_json::from_str::<AppConfig>(&bytes) {
                return cfg;
            }
        }
    }
    if let Some(path) = config_dir().map(|d| d.join("hotkeys.json")) {
        if let Ok(bytes) = fs::read_to_string(&path) {
            if let Ok(hotkeys) = serde_json::from_str::<HotkeyConfig>(&bytes) {
                return AppConfig {
                    hotkeys,
                    modes: ModeConfig::default(),
                };
            }
        }
    }
    AppConfig::default()
}

pub fn save(config: &AppConfig) -> Result<(), String> {
    let dir = config_dir().ok_or_else(|| "Could not find config directory".to_owned())?;
    fs::create_dir_all(&dir).map_err(|_| "Could not create config directory".to_owned())?;
    let path = dir.join("settings.json");
    let json = serde_json::to_string_pretty(config)
        .map_err(|_| "Could not serialize settings".to_owned())?;
    fs::write(&path, json).map_err(|_| "Could not write settings file".to_owned())?;
    Ok(())
}
