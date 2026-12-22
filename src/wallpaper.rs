//! Wallpaper management - download and cache wallpapers from the internet.
//! Designed for minimal memory footprint.

use anyhow::{Context, Result};
use std::path::PathBuf;

use crate::config::WallpaperConfig;

pub struct WallpaperManager {
    config: WallpaperConfig,
}

impl WallpaperManager {
    pub fn new(config: WallpaperConfig) -> Self {
        WallpaperManager { config }
    }

    /// Get the current wallpaper path, downloading if needed
    pub fn get_wallpaper(&self) -> Result<PathBuf> {
        // If a local path is configured, use it
        if let Some(ref path) = self.config.path {
            if path.exists() {
                return Ok(path.clone());
            }
        }

        // Ensure cache directory exists
        std::fs::create_dir_all(&self.config.cache_dir)
            .context("Failed to create wallpaper cache directory")?;

        let cache_file = self.config.cache_dir.join("wallpaper.jpg");

        // If cached wallpaper exists and is recent (< 24h), use it
        if cache_file.exists() {
            if let Ok(metadata) = std::fs::metadata(&cache_file) {
                if let Ok(modified) = metadata.modified() {
                    if let Ok(age) = modified.elapsed() {
                        if age.as_secs() < 86400 {
                            log::info!("Using cached wallpaper: {:?}", cache_file);
                            return Ok(cache_file);
                        }
                    }
                }
            }
        }

        // Download new wallpaper if enabled
        if self.config.download_enabled {
            log::info!("Downloading wallpaper from: {}", self.config.download_url);
            self.download_wallpaper(&cache_file)?;
            Ok(cache_file)
        } else {
            // Return cached one even if old, or default
            if cache_file.exists() {
                Ok(cache_file)
            } else {
                anyhow::bail!("No wallpaper available and downloads are disabled")
            }
        }
    }

    fn download_wallpaper(&self, dest: &PathBuf) -> Result<()> {
        let client = reqwest::blocking::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .context("Failed to build HTTP client")?;

        let response = client
            .get(&self.config.download_url)
            .send()
            .context("Failed to download wallpaper")?;

        let bytes = response.bytes().context("Failed to read wallpaper data")?;
        std::fs::write(dest, &bytes).context("Failed to save wallpaper")?;

        log::info!("Wallpaper saved: {:?} ({} bytes)", dest, bytes.len());
        Ok(())
    }

    /// List available wallpapers in the cache
    #[allow(dead_code)]
    pub fn list_cached(&self) -> Vec<PathBuf> {
        let mut wallpapers = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&self.config.cache_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().map(|e| e == "jpg" || e == "png").unwrap_or(false) {
                    wallpapers.push(path);
                }
            }
        }
        wallpapers
    }
}
