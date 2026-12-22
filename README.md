# Aegis-shell

A lightweight, beautiful Wayland shell for the **Niri** compositor.
Designed to run on very weak hardware (old CPU/GPU) with **under 60 MB RAM**.

## Features

- **Top/bottom bar** with accent color line
- **Clock widget** with live time display
- **Application launcher** button
- **Wallpaper manager** — download wallpapers from the internet, cached locally
- **TOML configuration** at `~/.config/aegis-shell/config.toml`
- **Pure CPU rendering** via tiny-skia — no GPU required
- **Minimal memory footprint**: ~3.5 MB RAM (measured), target < 60 MB

## Technology

- Rust (release mode, LTO, opt-level=z)
- tiny-skia for lightweight CPU rendering
- reqwest (rustls) for wallpaper downloads
- serde + toml for configuration

## Building

```bash
cargo build --release
```

The binary is optimized for size: `opt-level = "z"`, LTO, stripped symbols.

## Running

```bash
# Demo mode (no Wayland needed)
./target/release/aegis-shell

# Memory test mode (keeps process alive)
./target/release/aegis-shell --demo-loop
```

To use with Niri, run inside a Wayland session. The shell integrates with
Niri's layer-shell protocol (wlr-layer-shell) for barrier-free overlay surfaces.

## Configuration

Default config is created at `~/.config/aegis-shell/config.toml`:

```toml
bar_height = 32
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

[wallpaper]
download_enabled = true
download_url = "https://picsum.photos/1920/1080"
```

## Memory Usage

Measured on Linux (release build):

| Metric | Value |
|--------|-------|
| RSS (real memory) | ~3.5 MB |
| Peak (HWM) | ~5 MB |
| Target | < 60 MB |

## License

MIT — see [LICENSE](LICENSE)
