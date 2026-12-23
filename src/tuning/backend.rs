//! Asynchronous D-Bus and sysfs/pkexec hardware tuning backends.

use crate::tuning::state::{GpuMode, PowerProfile};
use crate::tuning::sysfs::pct_to_backlight_raw;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;

const HELPER_PATH: &str = "/usr/local/libexec/sensor-hud-tune";

fn run_quiet(bin: &str, args: Vec<String>) {
    let bin_owned = bin.to_string();
    thread::spawn(move || {
        let _ = Command::new(&bin_owned)
            .args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    });
}

pub fn apply_power_profile(profile: PowerProfile) {
    let val = format!("<'{}'>", profile.as_dbus_str());
    run_quiet("gdbus", vec![
        "call".into(), "--system".into(), "--dest".into(), "org.freedesktop.UPower.PowerProfiles".into(),
        "--object-path".into(), "/org/freedesktop/UPower/PowerProfiles".into(),
        "--method".into(), "org.freedesktop.DBus.Properties.Set".into(),
        "org.freedesktop.UPower.PowerProfiles".into(), "ActiveProfile".into(), val,
    ]);
}

pub fn apply_battery_care(enabled: bool) {
    let flag = if enabled { "true" } else { "false" };
    run_quiet("gdbus", vec![
        "call".into(), "--system".into(), "--dest".into(), "org.freedesktop.UPower".into(),
        "--object-path".into(), "/org/freedesktop/UPower/devices/battery_BAT0".into(),
        "--method".into(), "org.freedesktop.UPower.Device.EnableChargeThreshold".into(), flag.into(),
    ]);
}

pub fn apply_brightness(dev: String, max_raw: u32, pct: f64) {
    if dev.is_empty() || !dev.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return;
    }
    let raw = pct_to_backlight_raw(pct, max_raw);
    run_quiet("gdbus", vec![
        "call".into(), "--system".into(), "--dest".into(), "org.freedesktop.login1".into(),
        "--object-path".into(), "/org/freedesktop/login1/session/auto".into(),
        "--method".into(), "org.freedesktop.login1.Session.SetBrightness".into(),
        "backlight".into(), dev, raw.to_string(),
    ]);
}

pub fn apply_cpu_cap_khz(khz: u64) {
    if Path::new(HELPER_PATH).is_file() {
        run_quiet("pkexec", vec![HELPER_PATH.into(), "cpu-max-khz".into(), khz.to_string()]);
    } else {
        let script = format!(
            "for f in /sys/devices/system/cpu/cpufreq/policy*/scaling_max_freq; do echo {khz} > \"$f\"; done"
        );
        run_quiet("pkexec", vec!["/bin/sh".into(), "-c".into(), script]);
    }
}

pub fn apply_cpu_boost(enabled: bool) {
    let val = if enabled { "1" } else { "0" };
    if Path::new(HELPER_PATH).is_file() {
        run_quiet("pkexec", vec![HELPER_PATH.into(), "cpu-boost".into(), val.into()]);
    } else {
        let script = format!("echo {val} > /sys/devices/system/cpu/cpufreq/boost");
        run_quiet("pkexec", vec!["/bin/sh".into(), "-c".into(), script]);
    }
}

pub fn apply_gpu_mode(path: String, mode: GpuMode) {
    let valid = path.starts_with("/sys/class/drm/card")
        && path.ends_with("/device/power_dpm_force_performance_level")
        && path.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '_' | '-'));
    if !valid {
        return;
    }
    let m = mode.as_sysfs_str();
    if Path::new(HELPER_PATH).is_file() {
        run_quiet("pkexec", vec![HELPER_PATH.into(), "gpu-mode".into(), m.into()]);
    } else {
        let script = format!("echo {m} > \"$1\"");
        run_quiet("pkexec", vec!["/bin/sh".into(), "-c".into(), script, "_".into(), path]);
    }
}

pub fn apply_wifi_powersave(iface: String, enabled: bool) {
    let state = if enabled { "on" } else { "off" };
    if Path::new(HELPER_PATH).is_file() {
        run_quiet("pkexec", vec![HELPER_PATH.into(), "wifi-powersave".into(), iface, state.into()]);
    } else {
        run_quiet("pkexec", vec!["/usr/sbin/iw".into(), "dev".into(), iface, "set".into(), "power_save".into(), state.into()]);
    }
}

pub fn apply_luna_mode_helper(enabled: bool, iface: Option<String>) {
    let state = if enabled { "on" } else { "off" };
    if Path::new(HELPER_PATH).is_file() {
        let mut args = vec![HELPER_PATH.into(), "luna-mode".into(), state.into()];
        if let Some(i) = iface {
            args.push(i);
        }
        run_quiet("pkexec", args);
        return;
    }
    let gpu = if enabled { "high" } else { "auto" };
    let wifi_cmd = iface
        .map(|i| format!("; iw dev {i} set power_save {w}", w = if enabled { "off" } else { "on" }))
        .unwrap_or_default();
    let boost_cmd = if enabled { "echo 1 > /sys/devices/system/cpu/cpufreq/boost 2>/dev/null || true; " } else { "" };
    let script = format!(
        "{boost_cmd}for f in /sys/class/drm/card*/device/power_dpm_force_performance_level; do [ -w \"$f\" ] && echo {gpu} > \"$f\"; done{wifi_cmd}"
    );
    run_quiet("pkexec", vec!["/bin/sh".into(), "-c".into(), script]);
}

#[derive(Clone, Copy, Debug)]
pub struct PowerSaverRestore {
    pub cpu_boost: bool,
    pub gpu_mode: GpuMode,
    pub usb_charging: bool,
    pub camera_power: bool,
}

impl Default for PowerSaverRestore {
    fn default() -> Self {
        Self { cpu_boost: true, gpu_mode: GpuMode::Auto, usb_charging: true, camera_power: true }
    }
}

fn helper_supports_powersave() -> bool {
    std::fs::read_to_string(HELPER_PATH).map(|s| s.contains("powersave-mode")).unwrap_or(false)
}

fn run_helper_seq(steps: Vec<Vec<String>>) {
    thread::spawn(move || {
        for args in steps {
            let _ = Command::new("pkexec").arg(HELPER_PATH).args(&args)
                .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
        }
    });
}

pub fn apply_powersave_mode_helper(enabled: bool, iface: Option<String>, r: PowerSaverRestore) {
    let iface_arg = iface.clone().unwrap_or_else(|| "none".into());
    let (b, g, u, c) = if enabled { ("0", "low", "0", "0") } else {
        (if r.cpu_boost { "1" } else { "0" }, r.gpu_mode.as_sysfs_str(),
         if r.usb_charging { "1" } else { "0" }, if r.camera_power { "1" } else { "0" })
    };
    if helper_supports_powersave() {
        let args = if enabled {
            vec![HELPER_PATH.into(), "powersave-mode".into(), "on".into(), iface_arg]
        } else {
            vec![HELPER_PATH.into(), "powersave-mode".into(), "off".into(), iface_arg, b.into(), g.into(), u.into(), c.into()]
        };
        run_quiet("pkexec", args);
        return;
    }
    if Path::new(HELPER_PATH).is_file() {
        let mut seq = vec![
            vec!["cpu-boost".into(), b.into()], vec!["gpu-mode".into(), g.into()],
            vec!["usb-charging".into(), u.into()], vec!["camera-power".into(), c.into()],
        ];
        if enabled { if let Some(i) = iface { seq.push(vec!["wifi-powersave".into(), i, "on".into()]); } }
        run_helper_seq(seq);
        return;
    }
    let aspm = if enabled { "powersupersave" } else { "default" };
    let wifi = if enabled { iface.map(|i| format!("; iw dev {i} set power_save on")).unwrap_or_default() } else { String::new() };
    let script = format!(
        "echo {b} > /sys/devices/system/cpu/cpufreq/boost 2>/dev/null || true; \
         for f in /sys/class/drm/card*/device/power_dpm_force_performance_level; do [ -w \"$f\" ] && echo {g} > \"$f\"; done; \
         [ -w /sys/module/pcie_aspm/parameters/policy ] && echo {aspm} > /sys/module/pcie_aspm/parameters/policy 2>/dev/null || true; \
         for f in /sys/bus/platform/drivers/ideapad_acpi/*/usb_charging; do [ -w \"$f\" ] && echo {u} > \"$f\"; done; \
         for f in /sys/bus/platform/drivers/ideapad_acpi/*/camera_power; do [ -w \"$f\" ] && echo {c} > \"$f\"; done{wifi}"
    );
    run_quiet("pkexec", vec!["/bin/sh".into(), "-c".into(), script]);
}
