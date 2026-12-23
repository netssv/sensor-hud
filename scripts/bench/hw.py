"""Hardware discovery and UPower/sensor-hud-tune profile switching."""

import glob
import os
import re
import subprocess
import time

TUNE_BIN = "/usr/local/libexec/sensor-hud-tune"


def read_text(path: str, default: str = "") -> str:
    try:
        with open(path, "r", encoding="utf-8") as f:
            return f.read().strip()
    except OSError:
        return default


def run_cmd(cmd: list[str], timeout: float = 30.0, env: dict | None = None) -> subprocess.CompletedProcess:
    return subprocess.run(cmd, capture_output=True, text=True, timeout=timeout, env=env, check=False)


def detect_gpu_dir() -> str:
    for path in sorted(glob.glob("/sys/class/drm/card*/device/power_dpm_force_performance_level")):
        return os.path.dirname(path)
    raise RuntimeError("No AMD DRM device with power_dpm_force_performance_level found")


def detect_wifi_and_gateway() -> tuple[str, str]:
    res = run_cmd(["ip", "route", "show", "default"])
    iface = "wlp2s0"
    gateway = "192.168.68.1"
    for line in res.stdout.splitlines():
        gw_m = re.search(r"\bvia\s+(\S+)", line)
        dev_m = re.search(r"\bdev\s+(\S+)", line)
        if gw_m:
            gateway = gw_m.group(1)
        if dev_m:
            iface = dev_m.group(1)
        if gw_m or dev_m:
            break
    return iface, gateway


def find_hwmon_temp_path(target_name: str, fallback_dir: str) -> str | None:
    for name_file in sorted(glob.glob("/sys/class/hwmon/hwmon*/name")):
        if read_text(name_file) == target_name:
            cand = os.path.join(os.path.dirname(name_file), "temp1_input")
            if os.path.exists(cand):
                return cand
    for cand in sorted(glob.glob(f"{fallback_dir}/hwmon/hwmon*/temp1_input")):
        return cand
    return None


def get_active_profile() -> str:
    res = run_cmd([
        "gdbus", "call", "--system",
        "--dest", "org.freedesktop.UPower.PowerProfiles",
        "--object-path", "/org/freedesktop/UPower/PowerProfiles",
        "--method", "org.freedesktop.DBus.Properties.Get",
        "org.freedesktop.UPower.PowerProfiles", "ActiveProfile",
    ])
    m = re.search(r"<'([^']+)'>", res.stdout)
    return m.group(1) if m else "unknown"


def set_active_profile(profile: str) -> None:
    res = run_cmd([
        "gdbus", "call", "--system",
        "--dest", "org.freedesktop.UPower.PowerProfiles",
        "--object-path", "/org/freedesktop/UPower/PowerProfiles",
        "--method", "org.freedesktop.DBus.Properties.Set",
        "org.freedesktop.UPower.PowerProfiles", "ActiveProfile",
        f"<'{profile}'>",
    ])
    if res.returncode != 0:
        raise RuntimeError(f"gdbus Set ActiveProfile={profile} failed: {res.stderr.strip()}")


def run_tune(*args: str) -> None:
    res = run_cmd(["pkexec", TUNE_BIN, *args], timeout=15.0)
    if res.returncode != 0:
        raise RuntimeError(f"pkexec {TUNE_BIN} {' '.join(args)} failed ({res.returncode}): {res.stderr.strip()}")


def get_wifi_ps(wifi_iface: str) -> str:
    res = run_cmd(["iw", "dev", wifi_iface, "get", "power_save"])
    return "on" if "on" in res.stdout.lower() else "off"


def parse_active_dpm_mhz(path: str) -> int | None:
    for line in read_text(path).splitlines():
        if "*" in line:
            m = re.search(r"(\d+)\s*Mhz", line, re.IGNORECASE)
            if m:
                return int(m.group(1))
    return None


def capture_state(gpu_dir: str, wifi_iface: str) -> dict:
    return {
        "active_profile": get_active_profile(),
        "platform_profile": read_text("/sys/firmware/acpi/platform_profile"),
        "gpu_mode": read_text(f"{gpu_dir}/power_dpm_force_performance_level"),
        "wifi_ps": get_wifi_ps(wifi_iface),
        "cpu_max_khz": read_text("/sys/devices/system/cpu/cpufreq/policy0/scaling_max_freq"),
        "cpu_boost": read_text("/sys/devices/system/cpu/cpufreq/boost"),
        "gpu_sclk_mhz": parse_active_dpm_mhz(f"{gpu_dir}/pp_dpm_sclk"),
        "gpu_mclk_mhz": parse_active_dpm_mhz(f"{gpu_dir}/pp_dpm_mclk"),
    }


def switch_profile(dbus_profile: str, luna_state: str, gpu_dir: str, wifi_iface: str) -> dict:
    if luna_state == "on":
        set_active_profile(dbus_profile)
        run_tune("luna-mode", "on", wifi_iface)
    else:
        run_tune("luna-mode", "off", wifi_iface)
        set_active_profile(dbus_profile)
    time.sleep(2.0)
    return capture_state(gpu_dir, wifi_iface)


def restore_state(orig: dict, gpu_dir: str, wifi_iface: str) -> dict:
    set_active_profile(orig["active_profile"])
    run_tune("gpu-mode", orig["gpu_mode"])
    run_tune("wifi-powersave", wifi_iface, orig["wifi_ps"])
    if orig["cpu_boost"] in ("0", "1"):
        run_tune("cpu-boost", orig["cpu_boost"])
    if orig["cpu_max_khz"].isdigit():
        run_tune("cpu-max-khz", orig["cpu_max_khz"])
    time.sleep(1.0)
    return capture_state(gpu_dir, wifi_iface)
