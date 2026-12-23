"""Headless Chrome hardware GPU benchmark (ANGLE GL-EGL + Luna VA-API flags)."""

from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import shutil
import statistics
import subprocess
import tempfile
import threading

from bench.chrome_html import CHROME_HTML
from bench.sampler import HardwareSampler
from bench.workloads import percentile


def test_chrome_gpu_bench(gpu_dir: str) -> dict:
    """Run WebGL2 shader frame-time/jitter, WebCodecs HW check, and V8 JS compute."""
    result_holder: dict = {}
    done_ev = threading.Event()

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, format, *args):
            return

        def do_GET(self):
            body = CHROME_HTML.encode("utf-8")
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def do_POST(self):
            length = int(self.headers.get("Content-Length", "0"))
            raw = self.rfile.read(length)
            result_holder["data"] = json.loads(raw.decode("utf-8"))
            self.send_response(200)
            self.end_headers()
            done_ev.set()

    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()

    tmp_dir = tempfile.mkdtemp(prefix="chrome_bench_")
    proc = None
    try:
        cmd = [
            "google-chrome-stable",
            "--headless=new",
            "--use-gl=angle",
            "--use-angle=gl-egl",
            "--enable-features=AcceleratedVideoDecodeLinuxGL,AcceleratedVideoDecodeLinuxZeroCopyGL",
            "--ignore-gpu-blocklist",
            "--no-first-run",
            "--no-default-browser-check",
            f"--user-data-dir={tmp_dir}",
            f"http://127.0.0.1:{port}/bench.html",
        ]
        with HardwareSampler(gpu_dir, 0.15) as sampler:
            proc = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            if not done_ev.wait(timeout=35.0):
                raise RuntimeError("Chrome benchmark timed out after 35s")

        data = result_holder["data"]
        renderer = data.get("renderer", "")
        if "AMD" not in renderer or "SwiftShader" in renderer:
            raise RuntimeError(f"Chrome did not use AMD hardware GPU: {renderer}")

        dts = data["dts"]
        s_dts = sorted(dts)
        diffs = [abs(dts[i] - dts[i - 1]) for i in range(1, len(dts))]
        avg_ms = statistics.mean(dts)
        return {
            "vendor": data["vendor"],
            "renderer": renderer,
            "webcodecs_h264_hw": data["h264Hw"],
            "webcodecs_vp9_hw": data["vp9Hw"],
            "frames": len(dts),
            "fps": round(1000.0 / avg_ms, 1) if avg_ms > 0 else 0.0,
            "avg_ms": round(avg_ms, 2),
            "p50_ms": round(percentile(s_dts, 50), 2),
            "p95_ms": round(percentile(s_dts, 95), 2),
            "p99_ms": round(percentile(s_dts, 99), 2),
            "max_ms": round(s_dts[-1], 2),
            "jitter_ms": round(statistics.mean(diffs), 2) if diffs else 0.0,
            "js_ms": round(data["jsMs"], 1),
            "hw": sampler.summary(),
        }
    finally:
        if proc is not None and proc.poll() is None:
            proc.terminate()
            try:
                proc.wait(timeout=4.0)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait()
        server.shutdown()
        server.server_close()
        shutil.rmtree(tmp_dir, ignore_errors=True)
