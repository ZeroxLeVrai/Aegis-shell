//! Application launcher widget

use super::Widget;
use crate::render::{Renderer, Rgba};

pub struct LauncherWidget {
    pub color: Rgba,
    pub size: f32,
}

impl LauncherWidget {
    pub fn new(color: Rgba) -> Self {
        LauncherWidget { color, size: 24.0 }
    }
}

impl Widget for LauncherWidget {
    fn render(&self, renderer: &mut Renderer, x: f32, y: f32, _width: f32, height: f32) {
        let btn_size = (height - 8.0).min(self.size);
        let btn_y = y + (height - btn_size) / 2.0;
        renderer.fill_rounded_rect(x, btn_y, btn_size, btn_size, 6.0, self.color);
    }

    fn width(&self) -> f32 {
        self.size + 8.0
    }
}
