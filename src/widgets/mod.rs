//! Widgets for the Aegis-shell bar.

use crate::render::Renderer;

pub mod clock;
pub mod launcher;

/// Trait for all bar widgets
pub trait Widget {
    fn render(&self, renderer: &mut Renderer, x: f32, y: f32, width: f32, height: f32);
    fn width(&self) -> f32;
}
