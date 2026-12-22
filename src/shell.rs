//! Wayland layer-shell integration for Niri.
//!
//! The shell uses one layer surface whose height grows when a dropdown is
//! open. The rest of the surface remains transparent and click-through via
//! an input region, keeping Niri window management intact.

use anyhow::{Context, Result};
use std::io::{BufWriter, Write};
use std::os::unix::io::AsFd;

use wayland_client::{
    delegate_noop,
    protocol::{
        wl_buffer, wl_callback, wl_compositor, wl_keyboard, wl_pointer, wl_region, wl_registry,
        wl_seat, wl_shm, wl_shm_pool, wl_surface,
    },
    Connection, Dispatch, QueueHandle, WEnum,
};
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1::{self, ZwlrLayerShellV1},
    zwlr_layer_surface_v1::{self, Anchor, KeyboardInteractivity, ZwlrLayerSurfaceV1},
};

use crate::config::{BarPosition, Config};
use crate::ui::{Menu, Ui};
use crate::wallpaper::WallpaperManager;

pub struct Shell {
    pub ui: Ui,
    running: bool,
    compositor: Option<wl_compositor::WlCompositor>,
    layer_shell: Option<ZwlrLayerShellV1>,
    shm: Option<wl_shm::WlShm>,
    seat: Option<wl_seat::WlSeat>,
    surface: Option<wl_surface::WlSurface>,
    layer_surface: Option<ZwlrLayerSurfaceV1>,
    pointer: Option<wl_pointer::WlPointer>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    buffer: Option<wl_buffer::WlBuffer>,
    previous_buffer: Option<wl_buffer::WlBuffer>,
    frame_callback: Option<wl_callback::WlCallback>,
    configured: bool,
    configured_width: u32,
    configured_height: u32,
    pointer_x: f64,
    pointer_y: f64,
}

impl Shell {
    pub fn new(config: Config) -> Result<Self> {
        Ok(Self {
            ui: Ui::new(config),
            running: true,
            compositor: None,
            layer_shell: None,
            shm: None,
            seat: None,
            surface: None,
            layer_surface: None,
            pointer: None,
            keyboard: None,
            buffer: None,
            previous_buffer: None,
            frame_callback: None,
            configured: false,
            configured_width: 1920,
            configured_height: 40,
            pointer_x: -1.0,
            pointer_y: -1.0,
        })
    }

    pub fn run(&mut self) -> Result<()> {
        log::info!("starting Aegis-shell");
        if std::env::var_os("WAYLAND_DISPLAY").is_none()
            && std::env::var_os("WAYLAND_SOCKET").is_none()
        {
            log::warn!("no Wayland display found; rendering demo images instead");
            return self.run_demo();
        }

        let connection = Connection::connect_to_env().context("failed to connect to Wayland")?;
        let wallpaper_config = self.ui.config.wallpaper.clone();
        std::thread::spawn(move || {
            let manager = WallpaperManager::new(wallpaper_config);
            if let Ok(path) = manager.get_wallpaper() {
                log::info!("wallpaper ready: {:?}", path);
            }
        });
        let mut event_queue = connection.new_event_queue();
        let qh = event_queue.handle();
        connection.display().get_registry(&qh, ());

        while self.running && !self.ui.quit {
            event_queue.blocking_dispatch(self)?;
        }
        Ok(())
    }

    pub fn run_demo(&mut self) -> Result<()> {
        self.ui.sync_surface_size(1200);
        self.ui.render();
        self.ui
            .renderer()
            .save_png("/tmp/aegis-shell-bar.png")
            .map_err(anyhow::Error::msg)?;

        self.ui.open_menu(Menu::Launcher);
        self.ui.sync_surface_size(1200);
        self.ui.render();
        self.ui
            .renderer()
            .save_png("/tmp/aegis-shell-launcher.png")
            .map_err(anyhow::Error::msg)?;

        self.ui.open_menu(Menu::Settings);
        self.ui.sync_surface_size(1200);
        self.ui.render();
        self.ui
            .renderer()
            .save_png("/tmp/aegis-shell-settings.png")
            .map_err(anyhow::Error::msg)?;

        log::info!("demo images written to /tmp/aegis-shell-*.png");
        Ok(())
    }

    fn maybe_create_layer_surface(&mut self, qh: &QueueHandle<Self>) {
        if self.surface.is_none() {
            if let Some(compositor) = self.compositor.clone() {
                let surface = compositor.create_surface(qh, ());
                self.surface = Some(surface);
            }
        }
        if self.layer_surface.is_none() {
            if let (Some(layer_shell), Some(surface)) =
                (self.layer_shell.clone(), self.surface.clone())
            {
                let layer_surface = layer_shell.get_layer_surface(
                    &surface,
                    None,
                    zwlr_layer_shell_v1::Layer::Top,
                    "aegis-shell".to_string(),
                    qh,
                    (),
                );
                self.layer_surface = Some(layer_surface);
                surface.commit();
            }
        }
    }

    fn apply_layout(&mut self, qh: &QueueHandle<Self>) {
        let Some(layer_surface) = self.layer_surface.clone() else {
            return;
        };
        let height = self.ui.surface_height();
        layer_surface.set_size(0, height);
        let anchor = match self.ui.config.bar_position {
            BarPosition::Top => Anchor::Top | Anchor::Left | Anchor::Right,
            BarPosition::Bottom => Anchor::Bottom | Anchor::Left | Anchor::Right,
        };
        layer_surface.set_anchor(anchor);
        layer_surface.set_exclusive_zone(self.ui.bar_height() as i32);
        let interactivity = if self.ui.menu_is_open() {
            KeyboardInteractivity::Exclusive
        } else {
            KeyboardInteractivity::None
        };
        layer_surface.set_keyboard_interactivity(interactivity);

        if let (Some(compositor), Some(surface)) = (self.compositor.clone(), self.surface.clone()) {
            let region = compositor.create_region(qh, ());
            for rect in self.ui.input_rects() {
                region.add(
                    rect.x.max(0.0) as i32,
                    rect.y.max(0.0) as i32,
                    rect.w.max(1.0) as i32,
                    rect.h.max(1.0) as i32,
                );
            }
            surface.set_input_region(Some(&region));
            region.destroy();
        }
    }

    fn create_buffer(&mut self, qh: &QueueHandle<Self>) -> Result<wl_buffer::WlBuffer> {
        let renderer = self.ui.renderer();
        let width = renderer.width();
        let height = renderer.height();
        let size = (width as usize)
            .checked_mul(height as usize)
            .and_then(|pixels| pixels.checked_mul(4))
            .context("shell surface is too large")?;
        let mut file = tempfile::tempfile().context("failed to create shared memory file")?;
        file.set_len(size as u64)?;
        {
            let mut writer = BufWriter::new(&mut file);
            renderer.write_shm_rgba(&mut writer)?;
            writer.flush()?;
        }
        let shm = self.shm.clone().context("wl_shm is not available")?;
        let pool = shm.create_pool(file.as_fd(), size as i32, qh, ());
        let buffer = pool.create_buffer(
            0,
            width as i32,
            height as i32,
            (width * 4) as i32,
            wl_shm::Format::Argb8888,
            qh,
            (),
        );
        pool.destroy();
        Ok(buffer)
    }

    fn request_frame_callback(&mut self, qh: &QueueHandle<Self>) {
        if self.frame_callback.is_none() {
            if let Some(surface) = self.surface.clone() {
                self.frame_callback = Some(surface.frame(qh, ()));
            }
        }
    }

    fn render_frame(&mut self, qh: &QueueHandle<Self>) {
        if !self.configured {
            return;
        }
        let result = (|| -> Result<()> {
            let width = self.configured_width.max(1);
            self.ui.sync_surface_size(width);
            self.apply_layout(qh);
            self.ui.render();
            let buffer = self.create_buffer(qh)?;
            let surface = self.surface.clone().context("wl_surface is missing")?;
            let height = self.ui.renderer().height();
            surface.attach(Some(&buffer), 0, 0);
            surface.damage(0, 0, width as i32, height as i32);
            surface.commit();
            if let Some(previous) = self.previous_buffer.take() {
                previous.destroy();
            }
            self.previous_buffer = self.buffer.replace(buffer);
            self.request_frame_callback(qh);
            Ok(())
        })();
        if let Err(error) = result {
            log::error!("failed to render shell frame: {error:#}");
            self.running = false;
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for Shell {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            match interface.as_str() {
                "wl_compositor" => {
                    state.compositor = Some(registry.bind(name, version.min(4), qh, ()));
                }
                "wl_shm" => {
                    state.shm = Some(registry.bind(name, 1, qh, ()));
                }
                "zwlr_layer_shell_v1" => {
                    state.layer_shell = Some(registry.bind(name, version.min(4), qh, ()));
                }
                "wl_seat" => {
                    if state.seat.is_none() {
                        state.seat = Some(registry.bind(name, 1, qh, ()));
                    }
                }
                _ => {}
            }
            state.maybe_create_layer_surface(qh);
        }
    }
}

impl Dispatch<ZwlrLayerSurfaceV1, ()> for Shell {
    fn event(
        state: &mut Self,
        layer_surface: &ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_layer_surface_v1::Event::Configure {
                serial,
                width,
                height,
                ..
            } => {
                layer_surface.ack_configure(serial);
                state.configured_width = if width == 0 { 1920 } else { width };
                state.configured_height = height;
                state.configured = true;
                log::info!(
                    "layer surface configured: {}x{} (requested height {})",
                    state.configured_width,
                    state.configured_height,
                    state.ui.surface_height()
                );
                state.render_frame(qh);
            }
            zwlr_layer_surface_v1::Event::Closed => {
                state.running = false;
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for Shell {
    fn event(
        state: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(capabilities),
        } = event
        {
            if capabilities.contains(wl_seat::Capability::Pointer) && state.pointer.is_none() {
                state.pointer = Some(seat.get_pointer(qh, ()));
            }
            if capabilities.contains(wl_seat::Capability::Keyboard) && state.keyboard.is_none() {
                state.keyboard = Some(seat.get_keyboard(qh, ()));
            }
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, ()> for Shell {
    fn event(
        state: &mut Self,
        _: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            wl_pointer::Event::Enter {
                surface_x,
                surface_y,
                ..
            } => {
                state.pointer_x = surface_x;
                state.pointer_y = surface_y;
                state.ui.set_pointer(surface_x, surface_y);
            }
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => {
                state.pointer_x = surface_x;
                state.pointer_y = surface_y;
                if state.ui.set_pointer(surface_x, surface_y) {
                    state.render_frame(qh);
                }
            }
            wl_pointer::Event::Button {
                button,
                state: WEnum::Value(wl_pointer::ButtonState::Pressed),
                ..
            } if button == 0x110 => {
                state.ui.handle_click(state.pointer_x, state.pointer_y);
                if !state.ui.quit {
                    state.render_frame(qh);
                }
            }
            wl_pointer::Event::Leave { .. } => {}
            _ => {}
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for Shell {
    fn event(
        state: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_keyboard::Event::Key {
            key,
            state: WEnum::Value(wl_keyboard::KeyState::Pressed),
            ..
        } = event
        {
            state.ui.handle_key(key);
            if !state.ui.quit {
                state.render_frame(qh);
            }
        }
    }
}

impl Dispatch<wl_callback::WlCallback, ()> for Shell {
    fn event(
        state: &mut Self,
        _: &wl_callback::WlCallback,
        event: wl_callback::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_callback::Event::Done { .. } = event {
            state.frame_callback = None;
            if state.ui.tick() {
                state.render_frame(qh);
            } else {
                state.request_frame_callback(qh);
            }
        }
    }
}

delegate_noop!(Shell: ignore wl_compositor::WlCompositor);
delegate_noop!(Shell: ignore wl_surface::WlSurface);
delegate_noop!(Shell: ignore wl_shm::WlShm);
delegate_noop!(Shell: ignore wl_shm_pool::WlShmPool);
delegate_noop!(Shell: ignore wl_buffer::WlBuffer);
delegate_noop!(Shell: ignore wl_region::WlRegion);
delegate_noop!(Shell: ignore ZwlrLayerShellV1);
