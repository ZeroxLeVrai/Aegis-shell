//! Configuration handling for Aegis-shell.

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Config {
    #[serde(default = "default_bar_height")]
    pub bar_height: u32,

    #[serde(default = "default_bar_position")]
    pub bar_position: BarPosition,

    #[serde(default)]
    pub widgets: Vec<WidgetConfig>,

    #[serde(default = "default_true")]
    pub launcher_enabled: bool,

    #[serde(default = "default_wallpaper")]
    pub wallpaper: WallpaperConfig,

    #[serde(default = "default_font_size")]
    pub font_size: f32,

    #[serde(default = "default_accent_color")]
    pub accent_color: String,
}

#[derive(Debug, Deserialize, Serialize, Clone, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum BarPosition {
    #[default]
    Top,
    Bottom,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct WidgetConfig {
    pub kind: String,
    #[serde(default)]
    pub position: WidgetPosition,
}

#[derive(Debug, Deserialize, Serialize, Clone, Default)]
#[serde(rename_all = "lowercase")]
pub enum WidgetPosition {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct WallpaperConfig {
    #[serde(default)]
    pub path: Option<PathBuf>,
    #[serde(default = "default_true")]
    pub download_enabled: bool,
    #[serde(default = "default_wallpaper_url")]
    pub download_url: String,
    #[serde(default = "default_cache_dir")]
    pub cache_dir: PathBuf,
}

fn default_bar_height() -> u32 {
    48
}
fn default_bar_position() -> BarPosition {
    BarPosition::Top
}
fn default_true() -> bool {
    true
}
fn default_font_size() -> f32 {
    14.0
}
fn default_accent_color() -> String {
    "#88ccff".to_string()
}
fn default_wallpaper() -> WallpaperConfig {
    WallpaperConfig {
        path: None,
        download_enabled: true,
        download_url: "https://picsum.photos/1920/1080".to_string(),
        cache_dir: default_cache_dir(),
    }
}
fn default_wallpaper_url() -> String {
    "https://picsum.photos/1920/1080".to_string()
}
fn config_dir() -> PathBuf {
    if let Some(path) = std::env::var_os("XDG_CONFIG_HOME").filter(|path| !path.is_empty()) {
        return PathBuf::from(path);
    }
    std::env::var_os("HOME")
        .map(|home| PathBuf::from(home).join(".config"))
        .unwrap_or_else(|| PathBuf::from("/tmp"))
}

fn cache_dir() -> PathBuf {
    if let Some(path) = std::env::var_os("XDG_CACHE_HOME").filter(|path| !path.is_empty()) {
        return PathBuf::from(path);
    }
    std::env::var_os("HOME")
        .map(|home| PathBuf::from(home).join(".cache"))
        .unwrap_or_else(|| PathBuf::from("/tmp"))
}

fn default_cache_dir() -> PathBuf {
    cache_dir().join("aegis-shell")
}

impl Config {
    pub fn path() -> PathBuf {
        config_dir().join("aegis-shell").join("config.toml")
    }

    pub fn load() -> Result<Self> {
        let config_path = Self::path();

        if config_path.exists() {
            let content = std::fs::read_to_string(&config_path)?;
            let config: Config = toml::from_str(&content)?;
            Ok(config)
        } else {
            let config = Config {
                bar_height: default_bar_height(),
                bar_position: BarPosition::Top,
                widgets: vec![
                    WidgetConfig {
                        kind: "launcher".to_string(),
                        position: WidgetPosition::Left,
                    },
                    WidgetConfig {
                        kind: "clock".to_string(),
                        position: WidgetPosition::Center,
                    },
                    WidgetConfig {
                        kind: "settings".to_string(),
                        position: WidgetPosition::Right,
                    },
                ],
                launcher_enabled: true,
                wallpaper: default_wallpaper(),
                font_size: default_font_size(),
                accent_color: default_accent_color(),
            };

            config.save()?;
            Ok(config)
        }
    }

    pub fn save(&self) -> Result<()> {
        let config_path = Self::path();
        if let Some(parent) = config_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let content = toml::to_string_pretty(self)?;
        std::fs::write(config_path, content)?;
        Ok(())
    }
}
