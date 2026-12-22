# Aegis-shell

A lightweight, Rust-only Wayland shell for the **Niri** compositor.
Designed for old or weak hardware with a target of **under 60 MB RAM**.

## Features

- Top or bottom bar with a live clock and date
- Space-inspired gradients, stars, glows and rounded dropdown panels
- Application launcher dropdown with terminal, browser, files and editor entries
- Settings dropdown for accent color, bar position and wallpapers
- Mouse and keyboard navigation
- Wallpaper download and local cache; display through `swww` when installed
- TOML configuration at `~/.config/aegis-shell/config.toml`
- Pure CPU rendering with tiny-skia; no GPU, HTML or JavaScript required
- Embedded IBM Plex Mono font for readable text
- Release binary optimized for size

## Technology

- Rust 2021
- wayland-client and wlr-layer-shell for Niri
- tiny-skia software rendering
- fontdue with the embedded IBM Plex Mono font
- Wallpaper downloads through `curl` or `wget`, with a small local cache
- serde and toml for configuration

## Building

```bash
cargo build --release
```

The release profile uses `opt-level = "z"`, LTO, one codegen unit and stripped symbols.

## Running

Inside a Niri/Wayland session:

```bash
./target/release/aegis-shell
```

Render demo images without a Wayland session:

```bash
./target/release/aegis-shell --demo
```

The demo writes `/tmp/aegis-shell-bar.png`, `/tmp/aegis-shell-launcher.png` and
`/tmp/aegis-shell-settings.png`.

Keep the process alive for memory measurement:

```bash
./target/release/aegis-shell --demo-loop
```

Set `AEGIS_LOG=debug` for verbose logging, or `AEGIS_LOG=error` for quiet operation.

## Controls

- Click the grid button to open the application launcher.
- Click the gear button to open settings.
- **Up/Down**: move through menu entries.
- **Enter**: activate the selected entry.
- **Tab**: switch between launcher and settings while a menu is open.
- **Esc**: close the current menu; when no menu is open, quit the shell.

## Configuration

The default configuration is created at `~/.config/aegis-shell/config.toml`:

```toml
bar_height = 48
bar_position = "top"
launcher_enabled = true
font_size = 14.0
accent_color = "#88ccff"

[[widgets]]
kind = "launcher"
position = "left"

[[widgets]]
kind = "clock"
position = "center"

[[widgets]]
kind = "settings"
position = "right"

[wallpaper]
download_enabled = true
download_url = "https://picsum.photos/1920/1080"
```

## AMD A6-7310 / R4 (2015)

Aegis-shell automatically selects an **Eco** profile for Kaveri/A6-7310 systems,
systems with at most two CPUs, or systems with less than 4 GB RAM.

The Eco profile:

- Caps the bar at 40 px and dropdowns at 360 px wide
- Reduces the number of stars and retired Wayland buffers
- Sleeps for one second between clock updates instead of waking continuously
- Uses CPU rendering only; no GPU acceleration is required

Override detection with `AEGIS_PROFILE=eco` or `AEGIS_PROFILE=balanced`.
Wallpaper downloads use `curl` or `wget`; displaying them uses `swww` when installed.

## Verification

- `cargo test`: 5 tests pass (navigation, layouts, rendering and Eco profile).
- `cargo build --release`: clean build.
- Release demo memory measurement: approximately **7.7 MB RSS**, **9.4 MB peak**
- Release binary: approximately **1.5 MB**
- Demo images were inspected for the bar, launcher and settings menu.

A live Niri session is still required to validate compositor-specific behavior.

## License

Code: MIT — see [LICENSE](LICENSE).

Font: IBM Plex Mono, SIL Open Font License 1.1 — see [assets/fonts/OFL.txt](assets/fonts/OFL.txt).
