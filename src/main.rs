//! Aegis-shell - A lightweight, beautiful Wayland shell for Niri.
//!
//! Designed to run on very weak hardware with < 60 MB RAM usage.
//! Uses pure Wayland layer-shell protocol with CPU-based software rendering.

mod config;
mod render;
mod shell;
mod wallpaper;
mod widgets;

use anyhow::Result;

fn main() -> Result<()> {
    env_logger::init();

    log::info!("Starting Aegis-shell...");

    // Load configuration
    let config = config::Config::load()?;
    log::info!("Configuration loaded: {:?}", config);

    // Check for demo-loop flag (used for memory testing)
    let demo_loop = std::env::args().any(|arg| arg == "--demo-loop");

    // Initialize the Wayland shell
    let mut shell = shell::Shell::new(config)?;
    shell.run()?;

    if demo_loop {
        log::info!("Demo loop mode: keeping process alive for memory measurement");
        loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }

    Ok(())
}
