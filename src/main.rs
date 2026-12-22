//! Aegis-shell - A lightweight, beautiful Wayland shell for Niri.
//!
//! Designed to run on very weak hardware with < 60 MB RAM usage.
//! Uses pure Wayland layer-shell protocol with CPU-based software rendering.

mod config;
mod hardware;
mod logging;
mod render;
mod shell;
mod ui;
mod wallpaper;

use anyhow::Result;

fn main() -> Result<()> {
    logging::init();

    log::info!("Starting Aegis-shell...");

    // Load configuration
    let config = config::Config::load()?;
    log::info!("Configuration loaded: {:?}", config);

    // Check for demo flags (used for rendering tests and memory measurement)
    let demo_loop = std::env::args().any(|arg| arg == "--demo-loop");
    let force_demo = demo_loop || std::env::args().any(|arg| arg == "--demo");

    // Initialize the shell
    let mut shell = shell::Shell::new(config)?;
    if force_demo {
        shell.run_demo()?;
    } else {
        shell.run()?;
    }

    if demo_loop {
        log::info!("Demo loop mode: keeping process alive for memory measurement");
        loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }

    Ok(())
}
