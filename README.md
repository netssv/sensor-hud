# Sensor HUD

Matte, tactile desktop hardware telemetry widget written in **Rust** (`gtk` + `cairo-rs`) for `lm-sensors` on Linux/GNOME.

## Features
- **Fixed Desktop Layer**: Uses XWayland `_NET_WM_WINDOW_TYPE_DESKTOP` + `stick` + `keep_below` so it stays pinned to the wallpaper and never minimizes on `Super+D`.
- **Matte Non-Neon Themes**: `Grafito Mate`, `Papel Editorial`, `Instrumento Braun`, `Bosque Cálido`, and `Tinta Monocromo`.
- **Visible Settings Menu (`⚙`)**: Live theme switcher with swatches, 2×2 corner placement, scale/opacity sliders, refresh rate, section toggles, and systemd autostart.
- **Modular Architecture (`<= 200` lines/file)**: Verified by [scripts/validate-architecture.py](scripts/validate-architecture.py) and [docs/agent-architecture.json](docs/agent-architecture.json).

## Commands
```bash
cargo test
cargo build --release
python3 scripts/validate-architecture.py
./target/release/sensor-hud --preview artifacts/visual-verification/hud-graphite.png graphite
./target/release/sensor-hud --settings
```
