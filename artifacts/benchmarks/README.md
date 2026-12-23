# Sensor HUD Profile Benchmarks

Non-destructive hardware benchmark suite comparing the four `sensor-hud` power profiles (`Ahorro`, `Balance`, `Máx`, `Luna`) and restoring the initial system state on exit.

## Usage

```bash
./scripts/benchmark-profiles.py
```

Optional flags:
- `--output <path>`: JSON output path (default: `artifacts/benchmarks/latest.json`).
- `--iface <name>` / `--gateway <ip>`: override auto-detected Wi-Fi interface and default gateway.
- `--ext-host <ip>`: external target for ping jitter (default: `1.1.1.1`).
- `--profiles Ahorro Balance Máx Luna`: run a subset of profiles.

## Requirements

- `pkexec /usr/local/libexec/sensor-hud-tune` + UPower `power-profiles-daemon` (`gdbus`)
- `ffmpeg` (VA-API + `h264_vaapi` or `libopenh264`), `glxgears`, `google-chrome-stable`, `iw`, `ping`

## What It Measures

1. **Wi-Fi Latency & Jitter**: 50 pings to gateway (200 ms interval) and 40 pings to `1.1.1.1` (150 ms interval) to expose 802.11 `power_save` wakeup spikes.
2. **VA-API 1080p60 H.264 Decode**: 900-frame `ffmpeg -hwaccel vaapi` decode while sampling AMD GPU `SCLK`/`MCLK`.
3. **OpenGL Throughput**: unthrottled `vblank_mode=0 glxgears` (~5.6 s).
4. **CPU SW Decode & Thermals**: multi-threaded `ffmpeg` CPU decode + `k10temp` peak temperature and average CPU MHz.
5. **Chrome AMD Radeon GPU**: headless Chrome (`--use-gl=angle --use-angle=gl-egl`) running a 1280x720 WebGL2 fragment shader with `gl.readPixels` sync, WebCodecs HW capability checks, and a V8 JS compute loop.

## Baseline (2026-12-10, IdeaPad Slim 3 15ABR8 / Ryzen 5 5625U)

Saved in [2026-12-10-profiles-bench.json](./2026-12-10-profiles-bench.json):

| Profile | Wi-Fi PS | `1.1.1.1` avg / jitter | VA-API 1080p60 | CPU SW decode | Chrome WebGL2 (avg / jit) |
|---|---|---:|---:|---:|---:|
| `Ahorro` | `on` | 90.84 / 28.00 ms | 95.6 fps | 95.6 fps | 126.8 fps (7.89 / 0.43 ms) |
| `Balance` | `on` | 67.44 / 2.84 ms | 169.5 fps | 124.6 fps | 125.4 fps (7.98 / 0.52 ms) |
| `Máx` | `on` | 67.10 / 2.05 ms | 105.4 fps | 120.0 fps | 126.0 fps (7.94 / 0.47 ms) |
| `Luna` | `off` | 67.39 / 2.01 ms | 151.4 fps | 133.0 fps | 129.0 fps (7.75 / 0.46 ms) |
