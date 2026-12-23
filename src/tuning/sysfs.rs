//! Low-level sysfs discovery and file readers for hardware fine-tuning.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub fn read_u32(p: &Path) -> Option<u32> {
    fs::read_to_string(p).ok()?.trim().parse().ok()
}

pub fn read_u64(p: &Path) -> Option<u64> {
    fs::read_to_string(p).ok()?.trim().parse().ok()
}

pub fn detect_backlight() -> Option<(String, u32)> {
    let entries = fs::read_dir("/sys/class/backlight").ok()?;
    for ent in entries.flatten() {
        let name = ent.file_name().to_string_lossy().into_owned();
        if let Some(max_raw) = read_u32(&ent.path().join("max_brightness")) {
            if max_raw > 0 {
                return Some((name, max_raw));
            }
        }
    }
    None
}

pub fn detect_cpu_freq_bounds() -> Option<(u64, u64)> {
    let policy0 = Path::new("/sys/devices/system/cpu/cpufreq/policy0");
    let min_k = read_u64(&policy0.join("cpuinfo_min_freq"))?;
    let mut max_k = read_u64(&policy0.join("cpuinfo_max_freq"))?;
    if let Some(pstate_max) = read_u64(&policy0.join("amd_pstate_max_freq")) {
        max_k = max_k.max(pstate_max);
    }
    let bounded_min = min_k.max(1_200_000);
    Some((bounded_min, max_k.max(bounded_min)))
}

pub fn find_conservation_path() -> Option<PathBuf> {
    let entries = fs::read_dir("/sys/bus/platform/drivers/ideapad_acpi").ok()?;
    for ent in entries.flatten() {
        let cand = ent.path().join("conservation_mode");
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

pub fn read_battery_care() -> (bool, bool) {
    if let Some(path) = find_conservation_path() {
        let on = fs::read_to_string(path).map(|s| s.trim() == "1").unwrap_or(false);
        return (true, on);
    }
    if let Ok(raw) = fs::read_to_string("/sys/class/power_supply/BAT0/charge_types") {
        if raw.contains("Long_Life") {
            return (true, raw.contains("[Long_Life]"));
        }
    }
    (false, false)
}

pub fn read_backlight_pct(dev: &str, max_raw: u32) -> Option<f64> {
    if max_raw == 0 {
        return None;
    }
    let path = Path::new("/sys/class/backlight").join(dev).join("actual_brightness");
    let cur = read_u32(&path)?;
    Some(((cur as f64 / max_raw as f64) * 100.0).clamp(5.0, 100.0))
}

pub fn pct_to_backlight_raw(pct: f64, max_raw: u32) -> u32 {
    let clamped = pct.clamp(5.0, 100.0) / 100.0;
    ((clamped * max_raw as f64).round() as u32).clamp(1, max_raw.max(1))
}

pub fn frac_to_cpu_khz(frac: f64, min_khz: u64, max_khz: u64) -> u64 {
    let f = frac.clamp(0.0, 1.0);
    let raw = min_khz as f64 + f * (max_khz.saturating_sub(min_khz)) as f64;
    let stepped = ((raw / 100_000.0).round() * 100_000.0) as u64;
    stepped.clamp(min_khz, max_khz)
}

pub fn find_gpu_dpm_path() -> Option<String> {
    let entries = fs::read_dir("/sys/class/drm").ok()?;
    for ent in entries.flatten() {
        let name = ent.file_name().to_string_lossy().into_owned();
        if name.starts_with("card") && !name.contains('-') {
            let cand = ent.path().join("device/power_dpm_force_performance_level");
            if cand.is_file() {
                return Some(cand.to_string_lossy().into_owned());
            }
        }
    }
    None
}

pub fn is_valid_iface_name(iface: &str) -> bool {
    !iface.is_empty()
        && iface
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

pub fn detect_wifi_iface() -> Option<String> {
    let entries = fs::read_dir("/sys/class/net").ok()?;
    let mut fallback: Option<String> = None;
    for ent in entries.flatten() {
        let p = ent.path();
        if !p.join("wireless").is_dir() {
            continue;
        }
        let name = ent.file_name().to_string_lossy().into_owned();
        if !is_valid_iface_name(&name) {
            continue;
        }
        let is_up = fs::read_to_string(p.join("operstate"))
            .map(|s| s.trim() == "up")
            .unwrap_or(false);
        if is_up {
            return Some(name);
        }
        if fallback.is_none() {
            fallback = Some(name);
        }
    }
    fallback
}

pub fn read_wifi_powersave(iface: &str) -> bool {
    if !is_valid_iface_name(iface) {
        return false;
    }
    Command::new("iw")
        .args(["dev", iface, "get", "power_save"])
        .stderr(Stdio::null())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains("Power save: on"))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_backlight_and_cpu_steps() {
        assert_eq!(pct_to_backlight_raw(50.0, 65535), 32768);
        assert_eq!(frac_to_cpu_khz(0.0, 1_200_000, 4_400_000), 1_200_000);
        assert_eq!(frac_to_cpu_khz(1.0, 1_200_000, 4_400_000), 4_400_000);
    }
}
