use fontdue::{Font, FontSettings, Metrics};
use std::collections::HashMap;
use std::io::{self, Write};
use tiny_skia::{Color, Paint, PathBuilder, Pixmap, PremultipliedColorU8, Transform};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub fn from_hex(hex: &str) -> Self {
        let hex = hex.trim_start_matches('#');
        if hex.len() == 6 {
            let r = u8::from_str_radix(&hex[0..2], 16).unwrap_or(0);
            let g = u8::from_str_radix(&hex[2..4], 16).unwrap_or(0);
            let b = u8::from_str_radix(&hex[4..6], 16).unwrap_or(0);
            Self::new(r, g, b, 255)
        } else if hex.len() == 8 {
            let r = u8::from_str_radix(&hex[0..2], 16).unwrap_or(0);
            let g = u8::from_str_radix(&hex[2..4], 16).unwrap_or(0);
            let b = u8::from_str_radix(&hex[4..6], 16).unwrap_or(0);
            let a = u8::from_str_radix(&hex[6..8], 16).unwrap_or(255);
            Self::new(r, g, b, a)
        } else {
            Self::new(136, 204, 255, 255)
        }
    }

    pub fn to_color(&self) -> Color {
        Color::from_rgba8(self.r, self.g, self.b, self.a)
    }

    pub fn with_alpha(&self, alpha: u8) -> Self {
        Self::new(self.r, self.g, self.b, alpha)
    }

    pub fn lerp(&self, other: &Rgba, amount: f32) -> Self {
        let t = amount.clamp(0.0, 1.0);
        let blend = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        Self::new(
            blend(self.r, other.r),
            blend(self.g, other.g),
            blend(self.b, other.b),
            blend(self.a, other.a),
        )
    }
}

pub struct Renderer {
    pixmap: Pixmap,
    width: u32,
    height: u32,
    font: Font,
    glyph_cache: HashMap<(char, u32), (Metrics, Vec<u8>)>,
}

impl Renderer {
    pub fn new(width: u32, height: u32) -> Self {
        let width = width.max(1);
        let height = height.max(1);
        let pixmap = Pixmap::new(width, height).expect("failed to allocate shell surface");
        let font = Font::from_bytes(
            include_bytes!("../assets/fonts/IBMPlexMono-Regular.ttf") as &[u8],
            FontSettings::default(),
        )
        .expect("failed to load embedded IBM Plex Mono font");
        Self {
            pixmap,
            width,
            height,
            font,
            glyph_cache: HashMap::new(),
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        let width = width.max(1);
        let height = height.max(1);
        if width != self.width || height != self.height {
            self.width = width;
            self.height = height;
            if let Some(pixmap) = Pixmap::new(width, height) {
                self.pixmap = pixmap;
            }
        }
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn clear(&mut self, color: Rgba) {
        self.pixmap.fill(color.to_color());
    }

    pub fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Rgba) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        if let Some(rect) = tiny_skia::Rect::from_xywh(x, y, w, h) {
            let mut paint = Paint::default();
            paint.set_color(color.to_color());
            self.pixmap
                .fill_rect(rect, &paint, Transform::identity(), None);
        }
    }

    pub fn fill_vertical_gradient(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        top: Rgba,
        bottom: Rgba,
    ) {
        let rows = h.max(1.0) as i32;
        for row in 0..rows {
            let amount = if rows == 1 {
                0.0
            } else {
                row as f32 / (rows - 1) as f32
            };
            self.fill_rect(x, y + row as f32, w, 1.0, top.lerp(&bottom, amount));
        }
    }

    pub fn draw_stars(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        seed: u32,
        count: usize,
        color: Rgba,
    ) {
        let mut state = seed;
        for _ in 0..count {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let px = x + (state as f32 / u32::MAX as f32) * w;
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let py = y + (state as f32 / u32::MAX as f32) * h;
            let alpha = 35 + (state % 120) as u8;
            let size = if state % 19 == 0 { 2.0 } else { 1.0 };
            self.fill_rect(px, py, size, size, color.with_alpha(alpha));
        }
    }

    pub fn fill_rounded_rect(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, color: Rgba) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let radius = radius.min(w / 2.0).min(h / 2.0);
        let mut builder = PathBuilder::new();
        builder.move_to(x + radius, y);
        builder.line_to(x + w - radius, y);
        builder.quad_to(x + w, y, x + w, y + radius);
        builder.line_to(x + w, y + h - radius);
        builder.quad_to(x + w, y + h, x + w - radius, y + h);
        builder.line_to(x + radius, y + h);
        builder.quad_to(x, y + h, x, y + h - radius);
        builder.line_to(x, y + radius);
        builder.quad_to(x, y, x + radius, y);
        builder.close();
        if let Some(path) = builder.finish() {
            let mut paint = Paint::default();
            paint.set_color(color.to_color());
            self.pixmap.fill_path(
                &path,
                &paint,
                tiny_skia::FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }

    pub fn fill_circle(&mut self, cx: f32, cy: f32, radius: f32, color: Rgba) {
        let mut builder = PathBuilder::new();
        builder.push_circle(cx, cy, radius);
        if let Some(path) = builder.finish() {
            let mut paint = Paint::default();
            paint.set_color(color.to_color());
            self.pixmap.fill_path(
                &path,
                &paint,
                tiny_skia::FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }

    pub fn text_width(&self, text: &str, scale: u32) -> f32 {
        let px = scale.max(1) as f32 * 8.0;
        text.chars()
            .map(|ch| self.font.metrics(ch, px).advance_width)
            .sum()
    }

    pub fn draw_text(&mut self, text: &str, x: f32, y: f32, scale: u32, color: Rgba) {
        let px = scale.max(1) as f32 * 8.0;
        let Some(line) = self.font.horizontal_line_metrics(px) else {
            return;
        };
        let baseline = y + line.ascent;
        let mut pen_x = x;
        let pixmap = &mut self.pixmap;
        let cache = &mut self.glyph_cache;
        for ch in text.chars() {
            let key = (ch, px as u32);
            let (metrics, bitmap) = cache
                .entry(key)
                .or_insert_with(|| self.font.rasterize(ch, px));
            let glyph_x = pen_x + metrics.xmin as f32;
            let glyph_y = baseline - metrics.ymin as f32 - metrics.height as f32;
            blend_glyph(
                pixmap,
                self.width,
                self.height,
                glyph_x,
                glyph_y,
                metrics,
                bitmap,
                color,
            );
            pen_x += metrics.advance_width;
        }
    }

    pub fn draw_text_centered(
        &mut self,
        text: &str,
        center_x: f32,
        y: f32,
        scale: u32,
        color: Rgba,
    ) {
        let x = center_x - self.text_width(text, scale) / 2.0;
        self.draw_text(text, x, y, scale, color);
    }

    pub fn save_png<P: AsRef<std::path::Path>>(&self, path: P) -> Result<(), String> {
        self.pixmap
            .save_png(path)
            .map_err(|error| error.to_string())
    }

    pub fn write_shm_rgba<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        #[cfg(target_endian = "little")]
        for pixel in self.pixmap.data().chunks_exact(4) {
            writer.write_all(&[pixel[2], pixel[1], pixel[0], pixel[3]])?;
        }
        #[cfg(target_endian = "big")]
        for pixel in self.pixmap.data().chunks_exact(4) {
            writer.write_all(&[pixel[3], pixel[0], pixel[1], pixel[2]])?;
        }
        Ok(())
    }
}

fn blend_glyph(
    pixmap: &mut Pixmap,
    surface_width: u32,
    surface_height: u32,
    x: f32,
    y: f32,
    metrics: &Metrics,
    bitmap: &[u8],
    color: Rgba,
) {
    let start_x = x as i32;
    let start_y = y as i32;
    for row in 0..metrics.height {
        for col in 0..metrics.width {
            let coverage = bitmap[row * metrics.width + col] as u32;
            if coverage == 0 {
                continue;
            }
            let px = start_x + col as i32;
            let py = start_y + row as i32;
            if px < 0 || py < 0 || px as u32 >= surface_width || py as u32 >= surface_height {
                continue;
            }
            let source_alpha = color.a as u32 * coverage / 255;
            let source_r = color.r as u32 * source_alpha / 255;
            let source_g = color.g as u32 * source_alpha / 255;
            let source_b = color.b as u32 * source_alpha / 255;
            let index = py as u32 * surface_width + px as u32;
            let destination = pixmap.pixels()[index as usize];
            let inverse = 255 - source_alpha;
            let out_a = source_alpha + destination.alpha() as u32 * inverse / 255;
            let out_r = source_r + destination.red() as u32 * inverse / 255;
            let out_g = source_g + destination.green() as u32 * inverse / 255;
            let out_b = source_b + destination.blue() as u32 * inverse / 255;
            if let Some(pixel) = PremultipliedColorU8::from_rgba(
                out_r.min(255) as u8,
                out_g.min(255) as u8,
                out_b.min(255) as u8,
                out_a.min(255) as u8,
            ) {
                pixmap.pixels_mut()[index as usize] = pixel;
            }
        }
    }
}
