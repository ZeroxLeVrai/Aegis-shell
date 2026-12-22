//! Wallpaper download and cache management with a small memory footprint.

use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::config::WallpaperConfig;

pub struct WallpaperManager {
    config: WallpaperConfig,
}

impl WallpaperManager {
    pub fn new(config: WallpaperConfig) -> Self {
        Self { config }
    }

    pub fn get_wallpaper(&self) -> Result<PathBuf> {
        if let Some(path) = &self.config.path {
            if path.exists() {
                return Ok(path.clone());
            }
        }

        std::fs::create_dir_all(&self.config.cache_dir)
            .context("failed to create wallpaper cache directory")?;
        let cached = self.config.cache_dir.join("wallpaper.jpg");
        if cached.exists() && self.is_recent(&cached) {
            return Ok(cached);
        }
        if self.config.download_enabled {
            return self.download_now();
        }
        if cached.exists() {
            return Ok(cached);
        }
        anyhow::bail!("no wallpaper available and downloads are disabled")
    }

    pub fn download_now(&self) -> Result<PathBuf> {
        std::fs::create_dir_all(&self.config.cache_dir)
            .context("failed to create wallpaper cache directory")?;
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let destination = self
            .config
            .cache_dir
            .join(format!("wallpaper-{timestamp}.jpg"));
        self.download_to(&destination)?;
        Ok(destination)
    }

    fn download_to(&self, destination: &PathBuf) -> Result<()> {
        let url = &self.config.download_url;
        let mut errors = Vec::new();

        match Command::new("curl")
            .args([
                "--silent",
                "--show-error",
                "--location",
                "--fail",
                "--max-time",
                "15",
            ])
            .arg("--output")
            .arg(destination)
            .arg(url)
            .output()
        {
            Ok(output) if output.status.success() => {
                let size = std::fs::metadata(destination)
                    .map(|metadata| metadata.len())
                    .unwrap_or(0);
                log::info!("wallpaper saved: {:?} ({} bytes)", destination, size);
                return Ok(());
            }
            Ok(output) => errors.push(format!(
                "curl: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            )),
            Err(error) => errors.push(format!("curl: {error}")),
        }

        match Command::new("wget")
            .arg("--quiet")
            .arg("--timeout=15")
            .arg("-O")
            .arg(destination)
            .arg(url)
            .output()
        {
            Ok(output) if output.status.success() => {
                let size = std::fs::metadata(destination)
                    .map(|metadata| metadata.len())
                    .unwrap_or(0);
                log::info!("wallpaper saved: {:?} ({} bytes)", destination, size);
                return Ok(());
            }
            Ok(output) => errors.push(format!(
                "wget: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            )),
            Err(error) => errors.push(format!("wget: {error}")),
        }

        let _ = std::fs::remove_file(destination);
        anyhow::bail!("wallpaper download failed: {}", errors.join("; "))
    }

    fn is_recent(&self, path: &PathBuf) -> bool {
        std::fs::metadata(path)
            .and_then(|metadata| metadata.modified())
            .ok()
            .and_then(|modified| modified.elapsed().ok())
            .map(|age| age.as_secs() < 86_400)
            .unwrap_or(false)
    }

    pub fn apply_with_swww(path: &Path) -> Result<()> {
        let output = Command::new("swww")
            .arg("img")
            .arg(path)
            .output()
            .context("swww is required to display the wallpaper")?;
        if !output.status.success() {
            let error = String::from_utf8_lossy(&output.stderr);
            anyhow::bail!("swww failed: {}", error.trim());
        }
        Ok(())
    }

    pub fn list_cached_public(&self) -> Vec<PathBuf> {
        let mut wallpapers = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&self.config.cache_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                let is_image = path
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .map(|extension| {
                        matches!(
                            extension.to_ascii_lowercase().as_str(),
                            "jpg" | "jpeg" | "png"
                        )
                    })
                    .unwrap_or(false);
                if is_image {
                    wallpapers.push(path);
                }
            }
        }
        wallpapers.sort();
        wallpapers
    }
}
