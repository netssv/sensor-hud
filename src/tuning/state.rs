//! Hardware tuning state model, sysfs refresh, and step math.

use crate::tuning::desktop_backend::ExtraTuningState;
use crate::tuning::gaming::GamingState;
use crate::tuning::powersave::PowerSaverState;
use crate::tuning::sysfs::{
    detect_backlight, detect_cpu_freq_bounds, find_gpu_dpm_path, read_backlight_pct,
    read_battery_care, read_u64,
};
use std::fs;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerProfile {
    PowerSaver,
    Balanced,
    Performance,
}

impl PowerProfile {
    pub fn as_dbus_str(&self) -> &'static str {
        match self {
            Self::PowerSaver => "power-saver",
            Self::Balanced => "balanced",
            Self::Performance => "performance",
        }
    }

    pub fn from_platform_or_dbus(s: &str) -> Option<Self> {
        match s.trim() {
            "low-power" | "power-saver" => Some(Self::PowerSaver),
            "balanced" => Some(Self::Balanced),
            "performance" => Some(Self::Performance),
            _ => None,
        }
    }

    pub fn index(&self) -> usize {
        match self {
            Self::PowerSaver => 0,
            Self::Balanced => 1,
            Self::Performance => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GpuMode {
    Low,
    Auto,
    High,
}

impl GpuMode {
    pub fn as_sysfs_str(&self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Auto => "auto",
            Self::High => "high",
        }
    }

    pub fn from_sysfs(s: &str) -> Option<Self> {
        match s.trim() {
            "low" => Some(Self::Low),
            "auto" => Some(Self::Auto),
            "high" => Some(Self::High),
            _ => None,
        }
    }

    pub fn index(&self) -> usize {
        match self {
            Self::Low => 0,
            Self::Auto => 1,
            Self::High => 2,
        }
    }
}

#[derive(Clone, Debug)]
pub struct TuningState {
    pub power_profile: PowerProfile,
    pub battery_care: bool,
    pub battery_care_supported: bool,
    pub brightness_pct: f64,
    pub backlight_dev: Option<String>,
    pub backlight_max: u32,
    pub cpu_min_khz: u64,
    pub cpu_max_hw_khz: u64,
    pub cpu_cap_khz: u64,
    pub cpu_cap_supported: bool,
    pub cpu_boost: bool,
    pub cpu_boost_supported: bool,
    pub gpu_mode: GpuMode,
    pub gpu_dpm_path: Option<String>,
    pub thermal_throttling: bool,
    pub saved_profile_before_throttle: Option<PowerProfile>,
    pub extra: ExtraTuningState,
    pub gaming: GamingState,
    pub powersave: PowerSaverState,
}

impl Default for TuningState {
    fn default() -> Self {
        Self {
            power_profile: PowerProfile::Balanced,
            battery_care: false,
            battery_care_supported: false,
            brightness_pct: 50.0,
            backlight_dev: None,
            backlight_max: 0,
            cpu_min_khz: 1_200_000,
            cpu_max_hw_khz: 4_400_000,
            cpu_cap_khz: 4_400_000,
            cpu_cap_supported: false,
            cpu_boost: true,
            cpu_boost_supported: false,
            gpu_mode: GpuMode::Auto,
            gpu_dpm_path: None,
            thermal_throttling: false,
            saved_profile_before_throttle: None,
            extra: ExtraTuningState::default(),
            gaming: GamingState::default(),
            powersave: PowerSaverState::default(),
        }
    }
}

impl TuningState {
    pub fn load_initial() -> Self {
        let mut st = Self::default();
        st.detect_hardware();
        st.refresh_from_sysfs(false, false);
        st.extra.detect_and_refresh(false);
        st.gaming.detect();
        st.gaming.active = st.gaming.detect_active(st.power_profile, st.gpu_mode);
        st.powersave.active = st.powersave.detect_active(st.power_profile, st.cpu_boost, st.gpu_mode);
        st
    }

    fn detect_hardware(&mut self) {
        if let Some((name, max_raw)) = detect_backlight() {
            self.backlight_dev = Some(name);
            self.backlight_max = max_raw;
        }
        if let Some((min_k, max_k)) = detect_cpu_freq_bounds() {
            self.cpu_min_khz = min_k;
            self.cpu_max_hw_khz = max_k;
            self.cpu_cap_khz = max_k;
            self.cpu_cap_supported = true;
        }
        self.cpu_boost_supported = Path::new("/sys/devices/system/cpu/cpufreq/boost").is_file();
        let (bat_sup, bat_on) = read_battery_care();
        self.battery_care_supported = bat_sup;
        self.battery_care = bat_on;
        self.gpu_dpm_path = find_gpu_dpm_path();
    }

    pub fn refresh_from_sysfs(&mut self, skip_brightness: bool, skip_cpu_cap: bool) {
        if let Ok(raw) = fs::read_to_string("/sys/firmware/acpi/platform_profile") {
            if let Some(p) = PowerProfile::from_platform_or_dbus(&raw) {
                self.power_profile = p;
            }
        }
        let (bat_sup, bat_on) = read_battery_care();
        if bat_sup {
            self.battery_care_supported = true;
            self.battery_care = bat_on;
        }
        if !skip_brightness {
            if let Some(pct) = self.backlight_dev.as_deref().and_then(|d| read_backlight_pct(d, self.backlight_max)) {
                self.brightness_pct = pct;
            }
        }
        if !skip_cpu_cap && self.cpu_cap_supported {
            if let Some(cur) = read_u64(Path::new("/sys/devices/system/cpu/cpufreq/policy0/scaling_max_freq")) {
                self.cpu_cap_khz = cur.clamp(self.cpu_min_khz, self.cpu_max_hw_khz);
            }
        }
        if self.cpu_boost_supported {
            self.cpu_boost = fs::read_to_string("/sys/devices/system/cpu/cpufreq/boost")
                .map(|r| r.trim() == "1")
                .unwrap_or(self.cpu_boost);
        }
        if let Some(m) = self.gpu_dpm_path.as_deref().and_then(|p| fs::read_to_string(p).ok()).and_then(|r| GpuMode::from_sysfs(&r)) {
            self.gpu_mode = m;
        }
        self.gaming.refresh();
    }
}
