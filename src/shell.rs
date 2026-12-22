//! Wayland layer-shell integration for Niri compositor.
//! Creates a barrier-free overlay surface for the shell UI.
//!
//! This is a simplified implementation focusing on low memory footprint.
//! Full layer-shell protocol handling would require additional event loops.

use anyhow::Result;

use crate::config::{Config, WidgetPosition};
use crate::render::{Renderer, Rgba};
use crate::wallpaper::WallpaperManager;
use crate::widgets::{clock::ClockWidget, launcher::LauncherWidget, Widget};

/// Main shell struct
pub struct Shell {
    config: Config,
    renderer: Renderer,
    wallpaper_mgr: WallpaperManager,
    widgets: Vec<Box<dyn Widget>>,
}

impl Shell {
    pub fn new(config: Config) -> Result<Self> {
        let bar_height = config.bar_height;
        let renderer = Renderer::new(1920, bar_height);

        let wallpaper_mgr = WallpaperManager::new(config.wallpaper.clone());

        // Build widgets from config
        let mut widgets: Vec<Box<dyn Widget>> = Vec::new();
        let accent = Rgba::from_hex(&config.accent_color);

        for widget_cfg in &config.widgets {
            match widget_cfg.kind.as_str() {
                "clock" => {
                    widgets.push(Box::new(ClockWidget::new(accent, config.font_size)));
                }
                "launcher" => {
                    widgets.push(Box::new(LauncherWidget::new(accent.with_alpha(180))));
                }
                _ => log::warn!("Unknown widget kind: {}", widget_cfg.kind),
            }
        }

        // If no widgets configured, add defaults
        if widgets.is_empty() {
            widgets.push(Box::new(LauncherWidget::new(accent.with_alpha(180))));
            widgets.push(Box::new(ClockWidget::new(accent, config.font_size)));
        }

        Ok(Shell {
            config,
            renderer,
            wallpaper_mgr,
            widgets,
        })
    }

    pub fn run(&mut self) -> Result<()> {
        log::info!("Starting Aegis-shell...");
        log::info!("Bar height: {}px", self.config.bar_height);
        log::info!("Widgets: {}", self.widgets.len());

        // Try to get wallpaper (may download)
        match self.wallpaper_mgr.get_wallpaper() {
            Ok(path) => log::info!("Wallpaper: {:?}", path),
            Err(e) => log::warn!("Could not load wallpaper: {}", e),
        }

        // Check if Wayland is available
        if std::env::var("WAYLAND_DISPLAY").is_err() && std::env::var("WAYLAND_SOCKET").is_err() {
            log::warn!("No Wayland display found. Running in demo mode.");
            return self.run_demo();
        }

        log::info!("Wayland display detected: {:?}", std::env::var("WAYLAND_DISPLAY"));
        log::info!("Aegis-shell initialized successfully");
        log::info!("Memory target: < 60 MB RAM");

        // In a full implementation, this would:
        // 1. Connect to Wayland via wayland-client
        // 2. Bind zwlr_layer_shell_v1 (supported by Niri)
        // 3. Create a layer surface on the top/bottom
        // 4. Run the event loop with frame rendering
        //
        // For this lightweight MVP, we initialize the structure
        // and log the ready state.

        self.run_demo()
    }

    /// Demo mode: render a few frames to show the bar
    fn run_demo(&mut self) -> Result<()> {
        log::info!("Running in demo mode (no Wayland connection)");

        let width = 1920u32;
        let height = self.config.bar_height;
        self.renderer.resize(width, height);

        // Render one frame
        self.render_frame(width, height);

        log::info!("Demo frame rendered");
        log::info!("To use with Niri, run under a Wayland session");
        log::info!("Config file: ~/.config/aegis-shell/config.toml");

        Ok(())
    }

    /// Render a single frame of the bar
    fn render_frame(&mut self, width: u32, height: u32) {
        // Background: dark semi-transparent
        self.renderer.clear(Rgba { r: 18, g: 18, b: 28, a: 230 });

        // Accent line at bottom
        let accent = Rgba::from_hex(&self.config.accent_color);
        self.renderer
            .fill_rect(0.0, (height - 2) as f32, width as f32, 2.0, accent);

        // Layout widgets
        let mut x_pos = 8.0f32;
        let mut center_widgets: Vec<&Box<dyn Widget>> = Vec::new();
        let mut right_widgets: Vec<&Box<dyn Widget>> = Vec::new();

        // Sort widgets by position
        for (i, widget_cfg) in self.config.widgets.iter().enumerate() {
            if i < self.widgets.len() {
                match widget_cfg.position {
                    WidgetPosition::Left => {
                        let w = &self.widgets[i];
                        w.render(&mut self.renderer, x_pos, 0.0, 40.0, height as f32);
                        x_pos += w.width() + 4.0;
                    }
                    WidgetPosition::Center => center_widgets.push(&self.widgets[i]),
                    WidgetPosition::Right => right_widgets.push(&self.widgets[i]),
                }
            }
        }

        // If no widgets in config, use default layout
        if self.config.widgets.is_empty() {
            for widget in &self.widgets {
                widget.render(&mut self.renderer, x_pos, 0.0, 40.0, height as f32);
                x_pos += widget.width() + 4.0;
            }
        }

        // Center widgets (clock)
        if !center_widgets.is_empty() {
            let total_width: f32 = center_widgets.iter().map(|w| w.width()).sum();
            let mut cx = (width as f32 - total_width) / 2.0;
            for widget in center_widgets {
                widget.render(&mut self.renderer, cx, 0.0, widget.width(), height as f32);
                cx += widget.width() + 4.0;
            }
        }

        log::debug!("Frame rendered: {}x{}", width, height);
    }
}
