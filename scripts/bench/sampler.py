"""Background sysfs sampler for GPU clocks, busy %, CPU frequencies, and temps."""

import glob
import statistics
import threading

from bench.hw import find_hwmon_temp_path, parse_active_dpm_mhz, read_text


class HardwareSampler:
    """Polls GPU clocks, busy %, CPU frequencies, and temperatures while a workload runs."""

    def __init__(self, gpu_dir: str, interval_s: float = 0.15):
        self.gpu_dir = gpu_dir
        self.interval_s = interval_s
        self._gpu_temp_path = find_hwmon_temp_path("amdgpu", gpu_dir)
        self._cpu_temp_path = find_hwmon_temp_path("k10temp", gpu_dir)
        self._cpu_paths = sorted(glob.glob("/sys/devices/system/cpu/cpufreq/policy*/scaling_cur_freq"))
        self._stop = threading.Event()
        self._thread: threading.Thread | None = None
        self.sclk: list[int] = []
        self.mclk: list[int] = []
        self.gpu_busy: list[int] = []
        self.gpu_temp_c: list[float] = []
        self.cpu_mhz: list[float] = []
        self.cpu_temp_c: list[float] = []

    def _sample_once(self) -> None:
        s = parse_active_dpm_mhz(f"{self.gpu_dir}/pp_dpm_sclk")
        if s is not None:
            self.sclk.append(s)
        m = parse_active_dpm_mhz(f"{self.gpu_dir}/pp_dpm_mclk")
        if m is not None:
            self.mclk.append(m)
        b = read_text(f"{self.gpu_dir}/gpu_busy_percent")
        if b.isdigit():
            self.gpu_busy.append(int(b))
        if self._gpu_temp_path:
            gt = read_text(self._gpu_temp_path)
            if gt.isdigit():
                self.gpu_temp_c.append(int(gt) / 1000.0)
        if self._cpu_temp_path:
            ct = read_text(self._cpu_temp_path)
            if ct.isdigit():
                self.cpu_temp_c.append(int(ct) / 1000.0)
        freqs = [int(v) / 1000.0 for p in self._cpu_paths if (v := read_text(p)).isdigit()]
        if freqs:
            self.cpu_mhz.append(sum(freqs) / len(freqs))

    def _loop(self) -> None:
        while not self._stop.is_set():
            self._sample_once()
            self._stop.wait(self.interval_s)

    def __enter__(self):
        self._thread = threading.Thread(target=self._loop, daemon=True)
        self._thread.start()
        return self

    def __exit__(self, *_args):
        self._stop.set()
        if self._thread:
            self._thread.join(timeout=2.0)

    def summary(self) -> dict:
        nonzero_sclk = [x for x in self.sclk if x > 0]
        return {
            "sclk_avg_mhz": round(statistics.mean(nonzero_sclk), 1) if nonzero_sclk else 0.0,
            "sclk_peak_mhz": max(self.sclk) if self.sclk else 0,
            "mclk_avg_mhz": round(statistics.mean(self.mclk), 1) if self.mclk else 0.0,
            "mclk_peak_mhz": max(self.mclk) if self.mclk else 0,
            "gpu_busy_avg_pct": round(statistics.mean(self.gpu_busy), 1) if self.gpu_busy else 0.0,
            "gpu_temp_peak_c": round(max(self.gpu_temp_c), 1) if self.gpu_temp_c else 0.0,
            "cpu_avg_mhz": round(statistics.mean(self.cpu_mhz), 1) if self.cpu_mhz else 0.0,
            "cpu_peak_mhz": round(max(self.cpu_mhz), 1) if self.cpu_mhz else 0.0,
            "cpu_temp_peak_c": round(max(self.cpu_temp_c), 1) if self.cpu_temp_c else 0.0,
        }
