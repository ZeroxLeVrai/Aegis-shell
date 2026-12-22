//! Rust-only user interface for Aegis-shell.
//!
//! The bar, dropdown menus, icons, text and interactions are implemented
//! directly in Rust. No HTML, JavaScript or GUI toolkit is involved.

use crate::config::{BarPosition, Config};
use crate::hardware::HardwareProfile;
use crate::render::{Renderer, Rgba};
use crate::wallpaper::WallpaperManager;
use chrono::{Local, Timelike};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const PANEL_WIDTH: f32 = 420.0;
pub const PANEL_ITEM_HEIGHT: f32 = 40.0;
pub const PANEL_HEADER_HEIGHT: f32 = 52.0;
const PANEL_PADDING: f32 = 8.0;
const PANEL_GAP: f32 = 8.0;
const BUTTON_MARGIN: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    Closed,
    Launcher,
    Settings,
}

#[derive(Debug, Clone, Copy)]
pub enum IconKind {
    Terminal,
    Browser,
    Files,
    Editor,
    Settings,
    Accent,
    Position,
    Wallpaper,
    Download,
    Close,
}

#[derive(Debug, Clone, Copy)]
pub enum LauncherAction {
    Launch(&'static [&'static str]),
    OpenSettings,
}

#[derive(Debug, Clone, Copy)]
pub struct LauncherItem {
    pub label: &'static str,
    pub action: LauncherAction,
    pub icon: IconKind,
    pub color: Rgba,
}

pub const LAUNCHER_ITEMS: &[LauncherItem] = &[
    LauncherItem {
        label: "Terminal",
        action: LauncherAction::Launch(&["foot", "kitty", "alacritty", "xterm"]),
        icon: IconKind::Terminal,
        color: Rgba::new(136, 204, 255, 255),
    },
    LauncherItem {
        label: "Navigateur",
        action: LauncherAction::Launch(&["firefox", "chromium", "google-chrome"]),
        icon: IconKind::Browser,
        color: Rgba::new(196, 167, 255, 255),
    },
    LauncherItem {
        label: "Fichiers",
        action: LauncherAction::Launch(&["nautilus", "thunar", "dolphin"]),
        icon: IconKind::Files,
        color: Rgba::new(126, 226, 184, 255),
    },
    LauncherItem {
        label: "Éditeur",
        action: LauncherAction::Launch(&["gedit", "mousepad", "kate"]),
        icon: IconKind::Editor,
        color: Rgba::new(255, 184, 107, 255),
    },
    LauncherItem {
        label: "Réglages Aegis",
        action: LauncherAction::OpenSettings,
        icon: IconKind::Settings,
        color: Rgba::new(255, 133, 163, 255),
    },
];

#[derive(Debug, Clone, Copy)]
pub enum SettingAction {
    Accent,
    Position,
    NextWallpaper,
    DownloadWallpaper,
    Close,
}

#[derive(Debug, Clone)]
pub struct SettingItem {
    pub label: String,
    pub action: SettingAction,
    pub icon: IconKind,
    pub color: Rgba,
}

#[derive(Debug, Clone, Copy)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x as f64
            && y >= self.y as f64
            && x < (self.x + self.w) as f64
            && y < (self.y + self.h) as f64
    }
}

pub struct Ui {
    pub config: Config,
    renderer: Renderer,
    profile: HardwareProfile,
    pub menu: Menu,
    pub selected: usize,
    pub quit: bool,
    last_second: u32,
    status: String,
    status_until: Option<Instant>,
}

impl Ui {
    pub fn new(config: Config) -> Self {
        Self::with_profile(config, HardwareProfile::detect())
    }

    pub fn with_profile(config: Config, profile: HardwareProfile) -> Self {
        let height = config.bar_height;
        let renderer = Renderer::new(1920, height);
        let last_second = Local::now().second();
        Self {
            config,
            renderer,
            profile,
            menu: Menu::Closed,
            selected: 0,
            quit: false,
            last_second,
            status: String::new(),
            status_until: None,
        }
    }

    pub fn profile(&self) -> HardwareProfile {
        self.profile
    }

    pub fn renderer(&self) -> &Renderer {
        &self.renderer
    }

    pub fn bar_height(&self) -> u32 {
        let configured = self.config.bar_height.max(32);
        if self.profile == HardwareProfile::Eco {
            configured.min(40)
        } else {
            configured
        }
    }

    pub fn panel_width(&self) -> f32 {
        if self.profile == HardwareProfile::Eco {
            360.0
        } else {
            PANEL_WIDTH
        }
    }

    pub fn menu_is_open(&self) -> bool {
        self.menu != Menu::Closed
    }

    pub fn menu_item_count(&self) -> usize {
        match self.menu {
            Menu::Closed => 0,
            Menu::Launcher => LAUNCHER_ITEMS.len(),
            Menu::Settings => self.settings_items().len(),
        }
    }

    pub fn panel_height(&self) -> u32 {
        if !self.menu_is_open() {
            return 0;
        }
        (PANEL_HEADER_HEIGHT
            + self.menu_item_count() as f32 * PANEL_ITEM_HEIGHT
            + PANEL_PADDING * 2.0) as u32
    }

    pub fn surface_height(&self) -> u32 {
        self.bar_height()
            + if self.menu_is_open() {
                self.panel_height() + (PANEL_GAP * 2.0) as u32
            } else {
                0
            }
    }

    pub fn sync_surface_size(&mut self, width: u32) {
        let height = self.surface_height();
        self.renderer.resize(width, height);
    }

    pub fn bar_rect(&self) -> Rect {
        let height = self.bar_height() as f32;
        let surface_height = self.renderer.height() as f32;
        let y = if self.config.bar_position == BarPosition::Top {
            0.0
        } else {
            surface_height - height
        };
        Rect {
            x: 0.0,
            y,
            w: self.renderer.width() as f32,
            h: height,
        }
    }

    pub fn launcher_button_rect(&self) -> Rect {
        let bar = self.bar_rect();
        let size = bar.h - BUTTON_MARGIN * 2.0;
        Rect {
            x: BUTTON_MARGIN,
            y: bar.y + BUTTON_MARGIN,
            w: size,
            h: size,
        }
    }

    pub fn settings_button_rect(&self) -> Rect {
        let bar = self.bar_rect();
        let size = bar.h - BUTTON_MARGIN * 2.0;
        Rect {
            x: bar.w - BUTTON_MARGIN - size,
            y: bar.y + BUTTON_MARGIN,
            w: size,
            h: size,
        }
    }

    pub fn panel_rect(&self) -> Rect {
        if !self.menu_is_open() {
            return Rect {
                x: 0.0,
                y: 0.0,
                w: 0.0,
                h: 0.0,
            };
        }
        let bar = self.bar_rect();
        let height = self.panel_height() as f32;
        let y = if self.config.bar_position == BarPosition::Top {
            bar.y + bar.h + PANEL_GAP
        } else {
            bar.y - PANEL_GAP - height
        };
        Rect {
            x: BUTTON_MARGIN,
            y,
            w: self.panel_width().min(bar.w - BUTTON_MARGIN * 2.0),
            h: height,
        }
    }

    pub fn menu_item_rect(&self, index: usize) -> Rect {
        let panel = self.panel_rect();
        Rect {
            x: panel.x + PANEL_PADDING,
            y: panel.y + PANEL_HEADER_HEIGHT + index as f32 * PANEL_ITEM_HEIGHT,
            w: (panel.w - PANEL_PADDING * 2.0).max(0.0),
            h: PANEL_ITEM_HEIGHT - 4.0,
        }
    }

    pub fn input_rects(&self) -> Vec<Rect> {
        let mut rects = vec![self.bar_rect()];
        if self.menu_is_open() {
            rects.push(self.panel_rect());
        }
        rects
    }

    pub fn settings_items(&self) -> Vec<SettingItem> {
        let accent_name = match self.config.accent_color.as_str() {
            "#c4a7ff" => "Violet",
            "#7ee2b8" => "Menthe",
            "#ffb86b" => "Ambre",
            _ => "Bleu",
        };
        let position = match self.config.bar_position {
            BarPosition::Top => "Haut",
            BarPosition::Bottom => "Bas",
        };
        vec![
            SettingItem {
                label: format!("Accent : {accent_name}"),
                action: SettingAction::Accent,
                icon: IconKind::Accent,
                color: Rgba::from_hex(&self.config.accent_color),
            },
            SettingItem {
                label: format!("Barre : {position}"),
                action: SettingAction::Position,
                icon: IconKind::Position,
                color: Rgba::new(136, 204, 255, 255),
            },
            SettingItem {
                label: "Wallpaper : suivant".to_string(),
                action: SettingAction::NextWallpaper,
                icon: IconKind::Wallpaper,
                color: Rgba::new(196, 167, 255, 255),
            },
            SettingItem {
                label: "Télécharger wallpaper".to_string(),
                action: SettingAction::DownloadWallpaper,
                icon: IconKind::Download,
                color: Rgba::new(126, 226, 184, 255),
            },
            SettingItem {
                label: "Fermer".to_string(),
                action: SettingAction::Close,
                icon: IconKind::Close,
                color: Rgba::new(255, 133, 163, 255),
            },
        ]
    }

    pub fn open_menu(&mut self, menu: Menu) {
        self.menu = menu;
        self.selected = 0;
        self.status.clear();
        self.status_until = None;
    }

    pub fn close_menu(&mut self) {
        self.menu = Menu::Closed;
        self.selected = 0;
    }

    pub fn toggle_menu(&mut self, menu: Menu) {
        if self.menu == menu {
            self.close_menu();
        } else {
            self.open_menu(menu);
        }
    }

    pub fn set_pointer(&mut self, x: f64, y: f64) -> bool {
        if !self.menu_is_open() {
            return false;
        }
        let previous = self.selected;
        for index in 0..self.menu_item_count() {
            if self.menu_item_rect(index).contains(x, y) {
                self.selected = index;
                break;
            }
        }
        previous != self.selected
    }

    pub fn handle_click(&mut self, x: f64, y: f64) {
        if self.launcher_button_rect().contains(x, y) {
            self.toggle_menu(Menu::Launcher);
            return;
        }
        if self.settings_button_rect().contains(x, y) {
            self.toggle_menu(Menu::Settings);
            return;
        }
        if !self.menu_is_open() {
            return;
        }
        for index in 0..self.menu_item_count() {
            if self.menu_item_rect(index).contains(x, y) {
                self.selected = index;
                self.activate_selected();
                return;
            }
        }
        if !self.panel_rect().contains(x, y) && !self.bar_rect().contains(x, y) {
            self.close_menu();
        }
    }

    pub fn handle_key(&mut self, key: u32) {
        // Linux input event codes: Esc, Tab, Enter, Up and Down.
        match key {
            1 => {
                if self.menu_is_open() {
                    self.close_menu();
                } else {
                    self.quit = true;
                }
            }
            15 if self.menu_is_open() => {
                self.menu = match self.menu {
                    Menu::Launcher => Menu::Settings,
                    _ => Menu::Launcher,
                };
                self.selected = 0;
            }
            28 if self.menu_is_open() => self.activate_selected(),
            28 => self.open_menu(Menu::Launcher),
            103 if self.menu_is_open() => {
                let count = self.menu_item_count();
                if count > 0 {
                    self.selected = (self.selected + count - 1) % count;
                }
            }
            108 if self.menu_is_open() => {
                let count = self.menu_item_count();
                if count > 0 {
                    self.selected = (self.selected + 1) % count;
                }
            }
            _ => {}
        }
    }

    pub fn activate_selected(&mut self) {
        match self.menu {
            Menu::Launcher => {
                let Some(item) = LAUNCHER_ITEMS.get(self.selected).copied() else {
                    return;
                };
                match item.action {
                    LauncherAction::Launch(commands) => self.launch(commands),
                    LauncherAction::OpenSettings => self.open_menu(Menu::Settings),
                }
            }
            Menu::Settings => {
                let items = self.settings_items();
                let Some(item) = items.get(self.selected).cloned() else {
                    return;
                };
                match item.action {
                    SettingAction::Accent => self.cycle_accent(),
                    SettingAction::Position => self.toggle_position(),
                    SettingAction::NextWallpaper => self.next_wallpaper(),
                    SettingAction::DownloadWallpaper => self.download_wallpaper(),
                    SettingAction::Close => self.close_menu(),
                }
            }
            Menu::Closed => {}
        }
    }

    fn launch(&mut self, commands: &'static [&'static str]) {
        for command in commands {
            match Command::new(command)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            {
                Ok(_) => {
                    self.set_status(format!("{} lancé", LAUNCHER_ITEMS[self.selected].label));
                    return;
                }
                Err(_) => continue,
            }
        }
        self.set_status("Application indisponible".to_string());
    }

    fn cycle_accent(&mut self) {
        const COLORS: &[(&str, &str)] = &[
            ("#88ccff", "Bleu"),
            ("#c4a7ff", "Violet"),
            ("#7ee2b8", "Menthe"),
            ("#ffb86b", "Ambre"),
        ];
        let current = COLORS
            .iter()
            .position(|(hex, _)| *hex == self.config.accent_color)
            .unwrap_or(0);
        let (hex, name) = COLORS[(current + 1) % COLORS.len()];
        self.config.accent_color = hex.to_string();
        if let Err(error) = self.config.save() {
            self.set_status(format!("Config: {error}"));
            return;
        }
        self.set_status(format!("Accent : {name}"));
    }

    fn toggle_position(&mut self) {
        self.config.bar_position = match self.config.bar_position {
            BarPosition::Top => BarPosition::Bottom,
            BarPosition::Bottom => BarPosition::Top,
        };
        if let Err(error) = self.config.save() {
            self.set_status(format!("Config: {error}"));
            return;
        }
        self.set_status("Position de la barre changée".to_string());
    }

    fn next_wallpaper(&mut self) {
        let manager = WallpaperManager::new(self.config.wallpaper.clone());
        let wallpapers = manager.list_cached_public();
        if wallpapers.is_empty() {
            self.set_status("Aucun wallpaper en cache".to_string());
            return;
        }
        let current = self.config.wallpaper.path.as_ref();
        let next = current
            .and_then(|path| wallpapers.iter().position(|item| item == path))
            .map(|index| (index + 1) % wallpapers.len())
            .unwrap_or(0);
        let path = wallpapers[next].clone();
        self.config.wallpaper.path = Some(path.clone());
        if let Err(error) = self.config.save() {
            self.set_status(format!("Config: {error}"));
            return;
        }
        match WallpaperManager::apply_with_swww(&path) {
            Ok(()) => self.set_status("Wallpaper changé".to_string()),
            Err(error) => {
                log::warn!("wallpaper not applied: {error:#}");
                self.set_status("Wallpaper : installe swww".to_string());
            }
        }
    }

    fn download_wallpaper(&mut self) {
        let manager = WallpaperManager::new(self.config.wallpaper.clone());
        match manager.download_now() {
            Ok(path) => {
                self.config.wallpaper.path = Some(path.clone());
                if let Err(error) = self.config.save() {
                    self.set_status(format!("Config: {error}"));
                    return;
                }
                match WallpaperManager::apply_with_swww(&path) {
                    Ok(()) => self.set_status("Wallpaper téléchargé".to_string()),
                    Err(error) => {
                        log::warn!("wallpaper not applied: {error:#}");
                        self.set_status("Wallpaper : installe swww".to_string());
                    }
                }
            }
            Err(error) => self.set_status(format!("Wallpaper: {error}")),
        }
    }

    fn set_status(&mut self, message: String) {
        self.status = message;
        self.status_until = Some(Instant::now() + Duration::from_secs(3));
    }

    pub fn tick(&mut self) -> bool {
        let second = Local::now().second();
        let clock_changed = second != self.last_second;
        self.last_second = second;
        let status_expired = self
            .status_until
            .map(|until| Instant::now() >= until)
            .unwrap_or(false);
        if status_expired {
            self.status.clear();
            self.status_until = None;
        }
        clock_changed || status_expired
    }

    pub fn render(&mut self) {
        let surface_height = self.renderer.height();
        let bar_height = self.bar_height();
        let accent = Rgba::from_hex(&self.config.accent_color);
        let panel_background = Rgba::new(20, 24, 38, 248);
        let text = Rgba::new(235, 240, 250, 255);
        let dim = Rgba::new(145, 158, 180, 255);

        self.renderer.clear(Rgba::new(0, 0, 0, 0));
        let bar = self.bar_rect();
        self.renderer.fill_vertical_gradient(
            bar.x,
            bar.y,
            bar.w,
            bar.h,
            Rgba::new(25, 30, 52, 245),
            Rgba::new(10, 12, 22, 245),
        );
        self.renderer.draw_stars(
            bar.x,
            bar.y,
            bar.w,
            bar.h,
            0xA641_5E11,
            if self.profile == HardwareProfile::Eco {
                24
            } else {
                55
            },
            Rgba::new(170, 195, 255, 255),
        );
        self.renderer.fill_rect(
            bar.x,
            bar.y,
            bar.w,
            (bar.h * 0.45).max(1.0),
            Rgba::new(255, 255, 255, 10),
        );
        let accent_y = if self.config.bar_position == BarPosition::Top {
            bar.y + bar.h - 2.0
        } else {
            bar.y
        };
        self.renderer.fill_rect(bar.x, accent_y, bar.w, 2.0, accent);

        self.draw_launcher_button(accent, self.menu == Menu::Launcher);
        self.draw_settings_button(accent, self.menu == Menu::Settings);

        if bar.w > 520.0 {
            self.renderer.draw_text(
                "Aegis",
                self.launcher_button_rect().x + self.launcher_button_rect().w + 12.0,
                bar.y + (bar.h - 16.0) / 2.0,
                2,
                text,
            );
        }
        if bar.w > 700.0 {
            let label = "NIRI";
            let x = self.settings_button_rect().x - self.renderer.text_width(label, 2) - 14.0;
            self.renderer
                .draw_text(label, x, bar.y + (bar.h - 16.0) / 2.0, 2, dim);
        }

        let status_active = self.status_until.is_some() && !self.status.is_empty();
        let status = if status_active {
            Some(self.status.clone())
        } else {
            None
        };
        if bar.w > 360.0 {
            if let Some(status) = status {
                self.renderer.draw_text_centered(
                    &status,
                    bar.w / 2.0,
                    bar.y + (bar.h - 16.0) / 2.0,
                    2,
                    accent,
                );
            } else {
                let now = Local::now();
                let time = now.format("%H:%M:%S").to_string();
                if bar.h >= 44.0 && bar.w > 600.0 {
                    self.renderer
                        .draw_text_centered(&time, bar.w / 2.0, bar.y + 5.0, 2, text);
                    let date = now.format("%d/%m/%Y").to_string();
                    self.renderer
                        .draw_text_centered(&date, bar.w / 2.0, bar.y + 29.0, 1, dim);
                } else {
                    self.renderer.draw_text_centered(
                        &time,
                        bar.w / 2.0,
                        bar.y + (bar.h - 16.0) / 2.0,
                        2,
                        text,
                    );
                }
            }
        }

        if self.menu_is_open() {
            self.render_panel(accent, panel_background, text, dim);
        }

        debug_assert!(surface_height >= bar_height);
    }

    fn draw_launcher_button(&mut self, accent: Rgba, active: bool) {
        let rect = self.launcher_button_rect();
        let color = if active {
            accent.with_alpha(220)
        } else {
            accent.with_alpha(75)
        };
        self.renderer.fill_rounded_rect(
            rect.x - 3.0,
            rect.y - 3.0,
            rect.w + 6.0,
            rect.h + 6.0,
            12.0,
            accent.with_alpha(25),
        );
        self.renderer
            .fill_rounded_rect(rect.x, rect.y, rect.w, rect.h, 9.0, color);
        let icon_color = if active {
            Rgba::new(15, 18, 28, 255)
        } else {
            accent
        };
        let size = (rect.w * 0.22).max(4.0);
        let gap = (rect.w * 0.10).max(2.0);
        let start_x = rect.x + (rect.w - size * 2.0 - gap) / 2.0;
        let start_y = rect.y + (rect.h - size * 2.0 - gap) / 2.0;
        for row in 0..2 {
            for col in 0..2 {
                self.renderer.fill_rounded_rect(
                    start_x + col as f32 * (size + gap),
                    start_y + row as f32 * (size + gap),
                    size,
                    size,
                    2.0,
                    icon_color,
                );
            }
        }
    }

    fn draw_settings_button(&mut self, accent: Rgba, active: bool) {
        let rect = self.settings_button_rect();
        let color = if active {
            accent.with_alpha(220)
        } else {
            accent.with_alpha(75)
        };
        self.renderer.fill_rounded_rect(
            rect.x - 3.0,
            rect.y - 3.0,
            rect.w + 6.0,
            rect.h + 6.0,
            12.0,
            accent.with_alpha(25),
        );
        self.renderer
            .fill_rounded_rect(rect.x, rect.y, rect.w, rect.h, 9.0, color);
        let icon_color = if active {
            Rgba::new(15, 18, 28, 255)
        } else {
            accent
        };
        let cx = rect.x + rect.w / 2.0;
        let cy = rect.y + rect.h / 2.0;
        let radius = (rect.w * 0.20).max(4.0);
        self.renderer.fill_circle(cx, cy, radius, icon_color);
        self.renderer.fill_circle(
            cx,
            cy,
            radius * 0.42,
            if active {
                accent
            } else {
                Rgba::new(15, 18, 28, 255)
            },
        );
        for angle in 0..4 {
            let (dx, dy) = match angle {
                0 => (0.0, -1.0),
                1 => (1.0, 0.0),
                2 => (0.0, 1.0),
                _ => (-1.0, 0.0),
            };
            self.renderer.fill_rect(
                cx + dx * radius * 1.25 - 1.5,
                cy + dy * radius * 1.25 - 1.5,
                3.0,
                3.0,
                icon_color,
            );
        }
    }

    fn render_panel(&mut self, accent: Rgba, background: Rgba, text: Rgba, dim: Rgba) {
        let panel = self.panel_rect();
        self.renderer.fill_rounded_rect(
            panel.x + 4.0,
            panel.y + 5.0,
            panel.w,
            panel.h,
            14.0,
            Rgba::new(0, 0, 0, 90),
        );
        self.renderer.fill_rounded_rect(
            panel.x,
            panel.y,
            panel.w,
            panel.h,
            14.0,
            accent.with_alpha(180),
        );
        self.renderer.fill_rounded_rect(
            panel.x + 1.0,
            panel.y + 1.0,
            panel.w - 2.0,
            panel.h - 2.0,
            13.0,
            background,
        );
        self.renderer.draw_stars(
            panel.x + 8.0,
            panel.y + 8.0,
            (panel.w - 16.0).max(0.0),
            (panel.h - 16.0).max(0.0),
            match self.menu {
                Menu::Launcher => 0xA11_1A35,
                _ => 0xB22_2B47,
            },
            if self.profile == HardwareProfile::Eco {
                18
            } else {
                42
            },
            Rgba::new(170, 195, 255, 255),
        );

        let title = match self.menu {
            Menu::Launcher => "Applications",
            Menu::Settings => "Réglages Aegis",
            Menu::Closed => "",
        };
        self.renderer.draw_text(
            title,
            panel.x + PANEL_PADDING + 4.0,
            panel.y + 16.0,
            2,
            text,
        );
        if panel.w > 300.0 {
            let clock = Local::now().format("%H:%M").to_string();
            let cx = panel.x + panel.w - 42.0;
            let cy = panel.y + 26.0;
            self.renderer
                .fill_circle(cx, cy, 18.0, accent.with_alpha(190));
            self.renderer.fill_circle(cx, cy, 15.0, background);
            self.renderer
                .draw_text_centered(&clock, cx, cy - 4.0, 1, text);
        }
        self.renderer.fill_rect(
            panel.x + PANEL_PADDING,
            panel.y + PANEL_HEADER_HEIGHT - 8.0,
            panel.w - PANEL_PADDING * 2.0,
            1.0,
            Rgba::new(255, 255, 255, 24),
        );

        match self.menu {
            Menu::Launcher => {
                for (index, item) in LAUNCHER_ITEMS.iter().enumerate() {
                    self.render_menu_item(
                        index, item.label, item.icon, item.color, accent, text, dim,
                    );
                }
            }
            Menu::Settings => {
                for (index, item) in self.settings_items().iter().enumerate() {
                    self.render_menu_item(
                        index,
                        &item.label,
                        item.icon,
                        item.color,
                        accent,
                        text,
                        dim,
                    );
                }
            }
            Menu::Closed => {}
        }
    }

    fn render_menu_item(
        &mut self,
        index: usize,
        label: &str,
        icon: IconKind,
        color: Rgba,
        accent: Rgba,
        text: Rgba,
        dim: Rgba,
    ) {
        let rect = self.menu_item_rect(index);
        if rect.w <= 0.0 {
            return;
        }
        if index == self.selected {
            self.renderer.fill_rounded_rect(
                rect.x,
                rect.y,
                rect.w,
                rect.h,
                8.0,
                accent.with_alpha(70),
            );
            self.renderer.fill_rounded_rect(
                rect.x + rect.w - 5.0,
                rect.y + rect.h / 2.0 - 3.0,
                3.0,
                6.0,
                1.5,
                accent,
            );
        }
        let icon_rect = Rect {
            x: rect.x + 8.0,
            y: rect.y + (rect.h - 24.0) / 2.0,
            w: 24.0,
            h: 24.0,
        };
        self.renderer.fill_rounded_rect(
            icon_rect.x,
            icon_rect.y,
            icon_rect.w,
            icon_rect.h,
            7.0,
            color.with_alpha(210),
        );
        self.draw_icon(icon, icon_rect, Rgba::new(15, 18, 28, 255));
        self.renderer.draw_text(
            label,
            rect.x + 42.0,
            rect.y + (rect.h - 16.0) / 2.0,
            2,
            if index == self.selected { text } else { dim },
        );
    }

    fn draw_icon(&mut self, icon: IconKind, rect: Rect, color: Rgba) {
        match icon {
            IconKind::Terminal => {
                self.renderer
                    .fill_rect(rect.x + 5.0, rect.y + 6.0, 14.0, 2.0, color);
                self.renderer
                    .fill_rect(rect.x + 5.0, rect.y + 11.0, 10.0, 2.0, color);
                self.renderer
                    .fill_rect(rect.x + 5.0, rect.y + 16.0, 12.0, 2.0, color);
            }
            IconKind::Browser => {
                self.renderer
                    .fill_circle(rect.x + rect.w / 2.0, rect.y + rect.h / 2.0, 7.0, color);
                self.renderer.fill_circle(
                    rect.x + rect.w / 2.0,
                    rect.y + rect.h / 2.0,
                    3.0,
                    Rgba::new(255, 255, 255, 180),
                );
            }
            IconKind::Files => {
                self.renderer
                    .fill_rounded_rect(rect.x + 4.0, rect.y + 7.0, 16.0, 11.0, 2.0, color);
                self.renderer
                    .fill_rect(rect.x + 6.0, rect.y + 5.0, 7.0, 3.0, color);
            }
            IconKind::Editor => {
                for row in 0..3 {
                    self.renderer.fill_rect(
                        rect.x + 5.0,
                        rect.y + 6.0 + row as f32 * 5.0,
                        14.0 - row as f32 * 3.0,
                        2.0,
                        color,
                    );
                }
            }
            IconKind::Settings => {
                self.renderer
                    .fill_circle(rect.x + rect.w / 2.0, rect.y + rect.h / 2.0, 7.0, color);
                self.renderer.fill_circle(
                    rect.x + rect.w / 2.0,
                    rect.y + rect.h / 2.0,
                    3.0,
                    Rgba::new(255, 255, 255, 180),
                );
            }
            IconKind::Accent => {
                self.renderer
                    .fill_circle(rect.x + rect.w / 2.0, rect.y + rect.h / 2.0, 7.0, color);
            }
            IconKind::Position => {
                self.renderer
                    .fill_rect(rect.x + 5.0, rect.y + 5.0, 14.0, 3.0, color);
                self.renderer
                    .fill_rect(rect.x + 5.0, rect.y + 16.0, 14.0, 3.0, color);
            }
            IconKind::Wallpaper => {
                self.renderer
                    .fill_rounded_rect(rect.x + 4.0, rect.y + 5.0, 16.0, 14.0, 2.0, color);
                self.renderer.fill_circle(
                    rect.x + 9.0,
                    rect.y + 10.0,
                    2.0,
                    Rgba::new(255, 255, 255, 180),
                );
            }
            IconKind::Download => {
                self.renderer
                    .fill_rect(rect.x + 11.0, rect.y + 4.0, 2.0, 10.0, color);
                self.renderer
                    .fill_rect(rect.x + 7.0, rect.y + 10.0, 10.0, 2.0, color);
                self.renderer
                    .fill_rect(rect.x + 5.0, rect.y + 16.0, 14.0, 2.0, color);
            }
            IconKind::Close => {
                for offset in 0..7 {
                    self.renderer.fill_rect(
                        rect.x + 6.0 + offset as f32,
                        rect.y + 6.0 + offset as f32,
                        2.0,
                        2.0,
                        color,
                    );
                    self.renderer.fill_rect(
                        rect.x + 18.0 - offset as f32,
                        rect.y + 6.0 + offset as f32,
                        2.0,
                        2.0,
                        color,
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::WallpaperConfig;
    use std::path::PathBuf;

    fn test_config(position: BarPosition) -> Config {
        Config {
            bar_height: 40,
            bar_position: position,
            widgets: Vec::new(),
            launcher_enabled: true,
            wallpaper: WallpaperConfig {
                path: None,
                download_enabled: false,
                download_url: String::new(),
                cache_dir: PathBuf::from("/tmp"),
            },
            font_size: 14.0,
            accent_color: "#88ccff".to_string(),
        }
    }

    fn test_ui(position: BarPosition) -> Ui {
        Ui::with_profile(test_config(position), HardwareProfile::Balanced)
    }

    #[test]
    fn launcher_keyboard_navigation() {
        let mut ui = test_ui(BarPosition::Top);
        ui.sync_surface_size(1200);
        ui.open_menu(Menu::Launcher);
        assert_eq!(ui.menu_item_count(), LAUNCHER_ITEMS.len());
        ui.handle_key(108);
        assert_eq!(ui.selected, 1);
        ui.handle_key(103);
        assert_eq!(ui.selected, 0);
    }

    #[test]
    fn bottom_panel_is_above_bar() {
        let mut ui = test_ui(BarPosition::Bottom);
        ui.open_menu(Menu::Launcher);
        ui.sync_surface_size(1200);
        let panel = ui.panel_rect();
        let bar = ui.bar_rect();
        assert!(panel.y + panel.h <= bar.y);
    }

    #[test]
    fn eco_profile_reduces_surface_dimensions() {
        let mut config = test_config(BarPosition::Top);
        config.bar_height = 48;
        let eco = Ui::with_profile(config.clone(), HardwareProfile::Eco);
        let balanced = Ui::with_profile(config, HardwareProfile::Balanced);
        assert_eq!(eco.bar_height(), 40);
        assert_eq!(balanced.bar_height(), 48);
        assert_eq!(eco.panel_width(), 360.0);
        assert_eq!(balanced.panel_width(), PANEL_WIDTH);
    }

    #[test]
    fn render_smoke_top_and_bottom() {
        for position in [BarPosition::Top, BarPosition::Bottom] {
            let mut ui = test_ui(position);
            ui.sync_surface_size(1200);
            ui.render();
            ui.open_menu(Menu::Launcher);
            ui.sync_surface_size(1200);
            ui.render();
            ui.open_menu(Menu::Settings);
            ui.sync_surface_size(1200);
            ui.render();
        }
    }
}
