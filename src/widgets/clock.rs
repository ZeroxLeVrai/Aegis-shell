//! Clock widget - displays current time

use super::Widget;
use crate::render::{Renderer, Rgba};
use std::time::{SystemTime, UNIX_EPOCH};

pub struct ClockWidget {
    pub color: Rgba,
    #[allow(dead_code)]
    pub font_size: f32,
}

impl ClockWidget {
    pub fn new(color: Rgba, font_size: f32) -> Self {
        ClockWidget { color, font_size }
    }

    fn current_time(&self) -> String {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        // Simple UTC time (no timezone dependency for lightweight builds)
        let hours = (secs / 3600) % 24;
        let minutes = (secs / 60) % 60;
        let seconds = secs % 60;
        format!("{:02}:{:02}:{:02}", hours, minutes, seconds)
    }
}

impl Widget for ClockWidget {
    fn render(&self, renderer: &mut Renderer, x: f32, y: f32, _width: f32, height: f32) {
        let text = self.current_time();
        let text_y = y + (height - 16.0) / 2.0;
        renderer.draw_text_simple(&text, x, text_y, self.color);
    }

    fn width(&self) -> f32 {
        // 8 chars * 8px per char
        8.0 * 8.0
    }
}
