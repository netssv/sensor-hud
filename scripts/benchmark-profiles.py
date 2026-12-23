#!/usr/bin/env python3
"""Run non-destructive hardware benchmarks across sensor-hud power profiles."""

import argparse
import json
from pathlib import Path
import sys
import tempfile

from bench.chrome import test_chrome_gpu_bench
from bench.hw import (
    capture_state,
    detect_gpu_dir,
    detect_wifi_and_gateway,
    restore_state,
    switch_profile,
)
from bench.workloads import (
    generate_sample_video,
    test_ffmpeg_decode,
    test_glxgears,
    test_ping,
)

REPO_ROOT = Path(__file__).resolve().parents[1]
DEFAULT_OUTPUT = REPO_ROOT / "artifacts" / "benchmarks" / "latest.json"

ALL_PROFILES = [
    ("Ahorro", "power-saver", "off"),
    ("Balance", "balanced", "off"),
    ("Máx", "performance", "off"),
    ("Luna", "performance", "on"),
]


def parse_args() -> argparse.Namespace:
    p = argparse.ArgumentParser(description="Benchmark sensor-hud profiles (network, GPU, CPU, Chrome).")
    p.add_argument("--output", type=Path, default=DEFAULT_OUTPUT, help="Output JSON path.")
    p.add_argument("--iface", default=None, help="Wi-Fi interface (auto-detected if omitted).")
    p.add_argument("--gateway", default=None, help="Gateway IP to ping (auto-detected if omitted).")
    p.add_argument("--ext-host", default="1.1.1.1", help="External IP to ping (default: 1.1.1.1).")
    p.add_argument(
        "--profiles",
        nargs="+",
        choices=[name for name, _, _ in ALL_PROFILES],
        default=[name for name, _, _ in ALL_PROFILES],
        help="Subset of profiles to run.",
    )
    return p.parse_args()


def print_summary(results: dict) -> None:
    print("\n=== Summary ===")
    hdr = f"{'Profile':<8} | {'GW avg/jit':<13} | {'Ext avg/jit':<14} | {'VA-API':<9} | {'CPU SW':<9} | {'Chrome WebGL2'}"
    print(hdr)
    print("-" * len(hdr))
    for name, data in results["profiles"].items():
        gw = data["ping_gateway"]
        ex = data["ping_1_1_1_1"]
        va = data["ffmpeg_vaapi"]["fps"]
        sw = data["ffmpeg_cpu"]["fps"]
        ch = data["chrome"]
        print(
            f"{name:<8} | "
            f"{gw.get('avg_ms', 0):>4.1f}/{gw.get('jitter_ms', 0):<4.2f}ms | "
            f"{ex.get('avg_ms', 0):>5.1f}/{ex.get('jitter_ms', 0):<4.2f}ms | "
            f"{va:>5.1f} fps | {sw:>5.1f} fps | "
            f"{ch['fps']:>5.1f} fps ({ch['avg_ms']:.2f}ms avg, {ch['jitter_ms']:.2f}ms jit)"
        )


def main() -> int:
    args = parse_args()
    gpu_dir = detect_gpu_dir()
    auto_iface, auto_gw = detect_wifi_and_gateway()
    wifi_iface = args.iface or auto_iface
    gateway = args.gateway or auto_gw
    selected = [p for p in ALL_PROFILES if p[0] in args.profiles]

    orig = capture_state(gpu_dir, wifi_iface)
    print(f"[init] iface={wifi_iface} gw={gateway} gpu={gpu_dir}")
    print(f"[init] Saved initial state: {orig}")

    results: dict = {
        "initial_state": orig,
        "iface": wifi_iface,
        "gateway": gateway,
        "ext_host": args.ext_host,
        "profiles": {},
        "restored_state": {},
    }

    try:
        with tempfile.TemporaryDirectory(prefix="sensor_hud_bench_") as tmp_dir:
            sample_mp4 = str(Path(tmp_dir) / "sample_1080p60.mp4")
            print("[setup] Generating 1080p60 H.264 sample video...")
            generate_sample_video(sample_mp4)

            for name, dbus_prof, luna_state in selected:
                print(f"\n=== Benchmarking profile: {name} ===")
                snap = switch_profile(dbus_prof, luna_state, gpu_dir, wifi_iface)
                print(f"  state: {snap}")
                ping_gw = test_ping(wifi_iface, gateway, 50, 0.2, 15.0)
                ping_ext = test_ping(wifi_iface, args.ext_host, 40, 0.15, 40.0)
                vaapi = test_ffmpeg_decode(sample_mp4, gpu_dir, hw=True)
                glx = test_glxgears(gpu_dir)
                cpu_dec = test_ffmpeg_decode(sample_mp4, gpu_dir, hw=False)
                chrome = test_chrome_gpu_bench(gpu_dir)
                results["profiles"][name] = {
                    "sysfs_state": snap,
                    "ping_gateway": ping_gw,
                    "ping_1_1_1_1": ping_ext,
                    "ffmpeg_vaapi": vaapi,
                    "glxgears": glx,
                    "ffmpeg_cpu": cpu_dec,
                    "chrome": chrome,
                }
                print(
                    f"  vaapi={vaapi['fps']}fps | glx={glx['fps']}fps | "
                    f"cpu={cpu_dec['fps']}fps | chrome={chrome['fps']}fps ({chrome['avg_ms']}ms)"
                )
    finally:
        print("\n[cleanup] Restoring initial hardware state...")
        restored = restore_state(orig, gpu_dir, wifi_iface)
        results["restored_state"] = restored
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(json.dumps(results, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        print(f"[done] Results written to {args.output}")

    print_summary(results)
    return 0


if __name__ == "__main__":
    sys.exit(main())
