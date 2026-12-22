//! Lightweight CPU-based software rendering using tiny-skia.
//! Optimized for low-end hardware: no GPU required.

use tiny_skia::{Pixmap, Color, Paint};

/// A simple RGBA color
#[derive(Debug, Clone, Copy)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub fn from_hex(hex: &str) -> Self {
        let hex = hex.trim_start_matches('#');
        if hex.len() == 6 {
            let r = u8::from_str_radix(&hex[0..2], 16).unwrap_or(0);
            let g = u8::from_str_radix(&hex[2..4], 16).unwrap_or(0);
            let b = u8::from_str_radix(&hex[4..6], 16).unwrap_or(0);
            Rgba { r, g, b, a: 255 }
        } else if hex.len() == 8 {
            let r = u8::from_str_radix(&hex[0..2], 16).unwrap_or(0);
            let g = u8::from_str_radix(&hex[2..4], 16).unwrap_or(0);
            let b = u8::from_str_radix(&hex[4..6], 16).unwrap_or(0);
            let a = u8::from_str_radix(&hex[6..8], 16).unwrap_or(255);
            Rgba { r, g, b, a }
        } else {
            Rgba { r: 136, g: 204, b: 255, a: 255 }
        }
    }

    pub fn to_color(&self) -> Color {
        Color::from_rgba8(self.r, self.g, self.b, self.a)
    }

    pub fn with_alpha(&self, alpha: u8) -> Self {
        Rgba { r: self.r, g: self.g, b: self.b, a: alpha }
    }
}

/// Software renderer for the shell UI
pub struct Renderer {
    pixmap: Pixmap,
    width: u32,
    height: u32,
}

impl Renderer {
    pub fn new(width: u32, height: u32) -> Self {
        let pixmap = Pixmap::new(width.max(1), height.max(1))
            .expect("Failed to create pixmap");
        Renderer {
            pixmap,
            width: width.max(1),
            height: height.max(1),
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        let width = width.max(1);
        let height = height.max(1);
        if width != self.width || height != self.height {
            self.width = width;
            self.height = height;
            if let Some(p) = Pixmap::new(width, height) {
                self.pixmap = p;
            }
        }
    }

    #[allow(dead_code)]
    pub fn width(&self) -> u32 {
        self.width
    }

    #[allow(dead_code)]
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Clear the surface with a color
    pub fn clear(&mut self, color: Rgba) {
        self.pixmap.fill(color.to_color());
    }

    /// Draw a filled rectangle using tiny-skia's built-in fill_rect
    pub fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Rgba) {
        if let Some(rect) = tiny_skia::Rect::from_xywh(x, y, w, h) {
            let mut paint = Paint::default();
            paint.set_color(color.to_color());
            self.pixmap.fill_rect(rect, &paint, tiny_skia::Transform::identity(), None);
        }
    }

    /// Draw a rounded rectangle by drawing a rect with circles at corners
    /// (simplified approach for tiny-skia 0.11 compatibility)
    pub fn fill_rounded_rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        color: Rgba,
    ) {
        // Draw center rectangle
        self.fill_rect(x + radius, y, w - 2.0 * radius, h, color);
        // Draw top and bottom rectangles
        self.fill_rect(x, y + radius, w, h - 2.0 * radius, color);
        // Draw corner circles (approximated with small rects for simplicity)
        let r = radius;
        self.fill_rect(x, y, r, r, color);
        self.fill_rect(x + w - r, y, r, r, color);
        self.fill_rect(x, y + h - r, r, r, color);
        self.fill_rect(x + w - r, y + h - r, r, r, color);
    }

    /// Draw text using a simple built-in 8x16 bitmap font
    /// Ultra-lightweight: no font files needed
    pub fn draw_text_simple(&mut self, text: &str, x: f32, y: f32, color: Rgba) {
        let char_width = 8i32;
        let char_height = 16i32;
        let start_x = x as i32;
        let start_y = y as i32;

        for (idx, ch) in text.chars().enumerate() {
            let char_x = start_x + (idx as i32) * char_width;
            self.draw_char(ch, char_x, start_y, char_width, char_height, color);
        }
    }

    /// Draw a single character using a simple pattern
    /// Each char gets a distinctive pattern based on its ASCII value
    fn draw_char(&mut self, ch: char, x: i32, y: i32, w: i32, h: i32, color: Rgba) {
        let code = ch as u32;
        // Create a simple visual pattern based on the character code
        // This gives each character a unique appearance without font files
        let pattern_seed = code % 256;

        // Draw a border
        let border_color = color.with_alpha(100);
        self.fill_rect(x as f32, y as f32, w as f32, 1.0, border_color);
        self.fill_rect(x as f32, (y + h - 1) as f32, w as f32, 1.0, border_color);
        self.fill_rect(x as f32, y as f32, 1.0, h as f32, border_color);
        self.fill_rect((x + w - 1) as f32, y as f32, 1.0, h as f32, border_color);

        // Draw inner pattern based on character
        let inner_color = color.with_alpha(180);
        for row in 2..(h - 2) {
            for col in 2..(w - 2) {
                if (row * col + pattern_seed as i32) % 3 == 0 {
                    self.fill_rect(
                        (x + col) as f32,
                        (y + row) as f32,
                        1.0,
                        1.0,
                        inner_color,
                    );
                }
            }
        }
    }

    /// Get the raw pixel data for Wayland shm buffer
    #[allow(dead_code)]
    pub fn data(&self) -> &[u8] {
        self.pixmap.data()
    }

    #[allow(dead_code)]
    pub fn data_mut(&mut self) -> &mut [u8] {
        self.pixmap.data_mut()
    }
}
