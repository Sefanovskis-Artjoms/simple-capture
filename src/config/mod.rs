//! Persisted settings (hotkeys + capture mode options + drawing pen).

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub const DEFAULT_ACTIVE: &str = "Ctrl+Shift+F2";
pub const DEFAULT_ALL_SCREENS: &str = "Ctrl+Shift+F3";
pub const DEFAULT_REGION: &str = "Ctrl+Shift+F5";
pub const DEFAULT_OPEN_SETTINGS: &str = "Ctrl+Shift+F4";
pub const DEFAULT_STROKE_COLOR_HEX: &str = "#E02020";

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

/// Pen prefs remembered across region sessions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DrawingConfig {
    /// Active stroke colour as `#RRGGBB`.
    #[serde(default = "default_stroke_color_hex")]
    pub stroke_color: String,
}

fn default_stroke_color_hex() -> String {
    DEFAULT_STROKE_COLOR_HEX.to_owned()
}

impl Default for DrawingConfig {
    fn default() -> Self {
        Self {
            stroke_color: default_stroke_color_hex(),
        }
    }
}

impl DrawingConfig {
    pub fn stroke_color_xrgb(&self) -> u32 {
        parse_hex_color(&self.stroke_color).unwrap_or(0x00E0_2020)
    }

    pub fn set_stroke_color_xrgb(&mut self, color: u32) {
        let r = ((color >> 16) & 0xFF) as u8;
        let g = ((color >> 8) & 0xFF) as u8;
        let b = (color & 0xFF) as u8;
        self.stroke_color = format!("#{r:02X}{g:02X}{b:02X}");
    }
}

fn parse_hex_color(text: &str) -> Option<u32> {
    let t = text.trim().strip_prefix('#').unwrap_or(text.trim());
    if t.len() != 6 || !t.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let r = u8::from_str_radix(&t[0..2], 16).ok()?;
    let g = u8::from_str_radix(&t[2..4], 16).ok()?;
    let b = u8::from_str_radix(&t[4..6], 16).ok()?;
    Some((u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b))
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AppConfig {
    #[serde(default)]
    pub hotkeys: HotkeyConfig,
    #[serde(default)]
    pub modes: ModeConfig,
    #[serde(default)]
    pub drawing: DrawingConfig,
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
                    drawing: DrawingConfig::default(),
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
