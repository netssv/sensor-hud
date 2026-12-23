"""Network latency/jitter, VA-API/SW video decode, and OpenGL workloads."""

import math
import os
import re
import statistics
import subprocess
import time

from bench.hw import run_cmd
from bench.sampler import HardwareSampler


def percentile(sorted_vals: list[float], pct: float) -> float:
    if not sorted_vals:
        return 0.0
    idx = (len(sorted_vals) - 1) * (pct / 100.0)
    lo = int(math.floor(idx))
    hi = int(math.ceil(idx))
    if lo == hi:
        return sorted_vals[lo]
    return sorted_vals[lo] + (sorted_vals[hi] - sorted_vals[lo]) * (idx - lo)


def generate_sample_video(sample_mp4: str, render_node: str = "/dev/dri/renderD128") -> None:
    """Generate a 1080p60 H.264 clip via VA-API (with libopenh264 fallback)."""
    vaapi_cmd = [
        "ffmpeg", "-y", "-vaapi_device", render_node,
        "-f", "lavfi", "-i", "testsrc2=size=1920x1080:rate=60:duration=5",
        "-vf", "format=nv12,hwupload",
        "-c:v", "h264_vaapi", "-b:v", "15M", sample_mp4,
    ]
    res = run_cmd(vaapi_cmd, timeout=60.0)
    if res.returncode == 0 and os.path.exists(sample_mp4):
        return

    sw_cmd = [
        "ffmpeg", "-y", "-f", "lavfi",
        "-i", "testsrc2=size=1920x1080:rate=60:duration=5",
        "-c:v", "libopenh264", "-b:v", "15M", "-pix_fmt", "yuv420p", sample_mp4,
    ]
    res2 = run_cmd(sw_cmd, timeout=60.0)
    if res2.returncode != 0 or not os.path.exists(sample_mp4):
        raise RuntimeError(f"ffmpeg sample generation failed: {res2.stderr[-400:]}")


def test_ping(wifi_iface: str, target: str, count: int, interval: float, spike_thresh_ms: float) -> dict:
    res = run_cmd(
        ["ping", "-I", wifi_iface, "-c", str(count), "-i", str(interval), "-W", "1", target],
        timeout=count * interval + 10.0,
    )
    rtts = [float(m.group(1)) for m in re.finditer(r"time=([0-9.]+)\s*ms", res.stdout)]
    loss_m = re.search(r"([0-9.]+)%\s*packet loss", res.stdout)
    loss_pct = float(loss_m.group(1)) if loss_m else (100.0 * (count - len(rtts)) / count)
    if not rtts:
        return {"target": target, "count": count, "received": 0, "loss_pct": loss_pct}

    diffs = [abs(rtts[i] - rtts[i - 1]) for i in range(1, len(rtts))]
    s_rtts = sorted(rtts)
    return {
        "target": target,
        "count": count,
        "received": len(rtts),
        "loss_pct": round(loss_pct, 1),
        "min_ms": round(s_rtts[0], 2),
        "avg_ms": round(statistics.mean(rtts), 2),
        "p50_ms": round(percentile(s_rtts, 50), 2),
        "p95_ms": round(percentile(s_rtts, 95), 2),
        "p99_ms": round(percentile(s_rtts, 99), 2),
        "max_ms": round(s_rtts[-1], 2),
        "jitter_ms": round(statistics.mean(diffs), 2) if diffs else 0.0,
        "spikes": sum(1 for r in rtts if r > spike_thresh_ms),
        "spike_thresh_ms": spike_thresh_ms,
    }


def test_ffmpeg_decode(sample_mp4: str, gpu_dir: str, hw: bool, render_node: str = "/dev/dri/renderD128") -> dict:
    cmd = ["ffmpeg", "-hide_banner", "-benchmark"]
    if hw:
        cmd += ["-hwaccel", "vaapi", "-hwaccel_device", render_node]
    else:
        cmd += ["-threads", "0"]
    cmd += ["-stream_loop", "2", "-i", sample_mp4, "-f", "null", "-"]

    with HardwareSampler(gpu_dir, 0.15) as sampler:
        t0 = time.monotonic()
        res = run_cmd(cmd, timeout=60.0)
        wall_s = time.monotonic() - t0

    if res.returncode != 0:
        raise RuntimeError(f"ffmpeg decode (hw={hw}) failed: {res.stderr[-400:]}")

    frames_m = re.findall(r"frame=\s*(\d+)", res.stderr)
    frames = int(frames_m[-1]) if frames_m else 900
    rtime_m = re.search(r"rtime=([0-9.]+)s", res.stderr)
    rtime_s = float(rtime_m.group(1)) if rtime_m else wall_s
    fps = frames / rtime_s if rtime_s > 0 else 0.0
    return {
        "frames": frames,
        "wall_s": round(wall_s, 3),
        "rtime_s": round(rtime_s, 3),
        "fps": round(fps, 1),
        "hw": sampler.summary(),
    }


def test_glxgears(gpu_dir: str) -> dict:
    env = os.environ.copy()
    env["vblank_mode"] = "0"
    proc = subprocess.Popen(
        ["glxgears"],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        env=env,
    )
    with HardwareSampler(gpu_dir, 0.15) as sampler:
        time.sleep(5.6)
        proc.terminate()
        try:
            out, err = proc.communicate(timeout=3.0)
        except subprocess.TimeoutExpired:
            proc.kill()
            out, err = proc.communicate()

    fps_vals = [float(m.group(1)) for m in re.finditer(r"=\s*([0-9.]+)\s*FPS", out)]
    if not fps_vals:
        raise RuntimeError(f"glxgears produced no FPS lines. stderr={err.strip()}")
    return {
        "fps_samples": [round(x, 1) for x in fps_vals],
        "fps": round(fps_vals[-1], 1),
        "hw": sampler.summary(),
    }
