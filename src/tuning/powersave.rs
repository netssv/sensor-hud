//! Deep PowerSaver (Ahorro) profile with snapshot, restore, and eco polling.

use crate::config::AppConfig;
use crate::tuning::backend::{
    apply_brightness, apply_power_profile, apply_powersave_mode_helper, apply_wifi_powersave,
    PowerSaverRestore,
};
use crate::tuning::desktop_backend::{apply_bluetooth, apply_ideapad_flag, CaffeinateGuard};
use crate::tuning::gaming::exit_luna_to_profile;
use crate::tuning::state::{GpuMode, PowerProfile, TuningState};
use crate::tuning::sysfs::is_valid_iface_name;
use std::process::{Command, Stdio};
use std::thread;

const POWERSAVE_MAX_BRIGHTNESS_PCT: f64 = 35.0;

#[derive(Clone, Debug, Default)]
pub struct PowerSaverState {
    pub active: bool,
    pub saved_cpu_boost: Option<bool>,
    pub saved_gpu_mode: Option<GpuMode>,
    pub saved_usb_charging: Option<bool>,
    pub saved_camera_power: Option<bool>,
    pub saved_caffeinate: Option<bool>,
    pub saved_animations: Option<bool>,
    pub saved_bluetooth: Option<bool>,
    pub saved_brightness: Option<f64>,
}

impl PowerSaverState {
    pub fn detect_active(&self, profile: PowerProfile, cpu_boost: bool, gpu: GpuMode) -> bool {
        profile == PowerProfile::PowerSaver && !cpu_boost && gpu == GpuMode::Low
    }
}

pub fn effective_poll_seconds(cfg: &AppConfig, profile: PowerProfile) -> u32 {
    let base = cfg.refresh_seconds.max(1);
    if cfg.powersave_deep_mode && profile == PowerProfile::PowerSaver {
        (base * 2).max(5)
    } else {
        base
    }
}

pub fn read_gnome_animations() -> bool {
    Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "enable-animations"])
        .stderr(Stdio::null())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim() != "false")
        .unwrap_or(true)
}

pub fn apply_gnome_animations(enabled: bool) {
    let val = if enabled { "true" } else { "false" };
    thread::spawn(move || {
        let _ = Command::new("gsettings")
            .args(["set", "org.gnome.desktop.interface", "enable-animations", val])
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    });
}

pub fn activate_powersave_mode(cfg: &AppConfig, tuning: &mut TuningState, caffeinate: &mut CaffeinateGuard) {
    tuning.power_profile = PowerProfile::PowerSaver;
    tuning.thermal_throttling = false;
    tuning.saved_profile_before_throttle = None;
    apply_power_profile(PowerProfile::PowerSaver);

    let iface = tuning.gaming.wifi_iface.clone().filter(|s| is_valid_iface_name(s));
    if !cfg.powersave_deep_mode {
        if !tuning.gaming.wifi_powersave {
            if let Some(i) = iface { tuning.gaming.wifi_powersave = true; apply_wifi_powersave(i, true); }
        }
        tuning.powersave.active = false;
        return;
    }

    if !tuning.powersave.active {
        let ps = &mut tuning.powersave;
        ps.saved_cpu_boost = Some(tuning.cpu_boost);
        ps.saved_gpu_mode = Some(if tuning.gpu_mode == GpuMode::High { GpuMode::Auto } else { tuning.gpu_mode });
        ps.saved_usb_charging = Some(tuning.extra.usb_charging);
        ps.saved_camera_power = Some(tuning.extra.camera_power);
        ps.saved_caffeinate = Some(caffeinate.is_active());
        ps.saved_animations = Some(read_gnome_animations());
        ps.saved_bluetooth = if cfg.powersave_disable_bluetooth { Some(tuning.extra.bluetooth_on) } else { None };
        ps.saved_brightness = (cfg.powersave_cap_brightness && tuning.brightness_pct > POWERSAVE_MAX_BRIGHTNESS_PCT)
            .then_some(tuning.brightness_pct);
    }

    tuning.powersave.active = true;
    tuning.cpu_boost = false;
    tuning.gpu_mode = GpuMode::Low;
    tuning.gaming.wifi_powersave = true;
    tuning.extra.caffeinate = caffeinate.set(false);
    if tuning.extra.ideapad_supported {
        tuning.extra.usb_charging = false;
        tuning.extra.camera_power = false;
    }

    apply_powersave_mode_helper(true, iface, PowerSaverRestore::default());
    apply_gnome_animations(false);

    if cfg.powersave_disable_bluetooth && tuning.extra.bluetooth_on {
        tuning.extra.bluetooth_on = false;
        apply_bluetooth(false);
    }
    if cfg.powersave_cap_brightness && tuning.brightness_pct > POWERSAVE_MAX_BRIGHTNESS_PCT {
        tuning.brightness_pct = POWERSAVE_MAX_BRIGHTNESS_PCT;
        if let Some(dev) = tuning.backlight_dev.clone() {
            apply_brightness(dev, tuning.backlight_max, POWERSAVE_MAX_BRIGHTNESS_PCT);
        }
    }
}

pub fn restore_powersave_desktop_and_hw(tuning: &mut TuningState, caffeinate: &mut CaffeinateGuard, for_luna: bool) {
    if !tuning.powersave.active {
        return;
    }
    tuning.powersave.active = false;
    let boost = tuning.powersave.saved_cpu_boost.take().unwrap_or(true);
    let gpu = tuning.powersave.saved_gpu_mode.take().unwrap_or(GpuMode::Auto);
    let usb = tuning.powersave.saved_usb_charging.take().unwrap_or(true);
    let cam = tuning.powersave.saved_camera_power.take().unwrap_or(true);
    let caf = tuning.powersave.saved_caffeinate.take();
    let anim = tuning.powersave.saved_animations.take();
    let bt = tuning.powersave.saved_bluetooth.take();
    let bright = tuning.powersave.saved_brightness.take();

    if anim.unwrap_or(true) { apply_gnome_animations(true); }
    if bt == Some(true) { tuning.extra.bluetooth_on = true; apply_bluetooth(true); }
    if let Some(prev) = bright {
        tuning.brightness_pct = prev;
        if let Some(dev) = tuning.backlight_dev.clone() { apply_brightness(dev, tuning.backlight_max, prev); }
    }

    if for_luna {
        if tuning.extra.ideapad_supported {
            if usb { tuning.extra.usb_charging = true; apply_ideapad_flag("usb_charging", true); }
            if cam { tuning.extra.camera_power = true; apply_ideapad_flag("camera_power", true); }
        }
        return;
    }

    if let Some(prev_caf) = caf {
        tuning.extra.caffeinate = caffeinate.set(prev_caf);
    }
    tuning.cpu_boost = boost;
    tuning.gpu_mode = gpu;
    if tuning.extra.ideapad_supported {
        tuning.extra.usb_charging = usb;
        tuning.extra.camera_power = cam;
    }
    let iface = tuning.gaming.wifi_iface.clone().filter(|s| is_valid_iface_name(s));
    apply_powersave_mode_helper(false, iface, PowerSaverRestore { cpu_boost: boost, gpu_mode: gpu, usb_charging: usb, camera_power: cam });
}

pub fn apply_power_profile_selection(target: PowerProfile, cfg: &AppConfig, tuning: &mut TuningState, caffeinate: &mut CaffeinateGuard) {
    if tuning.gaming.active {
        exit_luna_to_profile(target, tuning, caffeinate);
        if target == PowerProfile::PowerSaver && cfg.powersave_deep_mode {
            activate_powersave_mode(cfg, tuning, caffeinate);
        }
        return;
    }
    if target == PowerProfile::PowerSaver {
        activate_powersave_mode(cfg, tuning, caffeinate);
    } else {
        restore_powersave_desktop_and_hw(tuning, caffeinate, false);
        tuning.power_profile = target;
        tuning.thermal_throttling = false;
        tuning.saved_profile_before_throttle = None;
        apply_power_profile(target);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_eco_poll_and_detects_active() {
        let mut cfg = AppConfig::default();
        cfg.refresh_seconds = 2;
        assert_eq!(effective_poll_seconds(&cfg, PowerProfile::PowerSaver), 5);
        assert_eq!(effective_poll_seconds(&cfg, PowerProfile::Balanced), 2);
        cfg.refresh_seconds = 3;
        assert_eq!(effective_poll_seconds(&cfg, PowerProfile::PowerSaver), 6);
        cfg.powersave_deep_mode = false;
        assert_eq!(effective_poll_seconds(&cfg, PowerProfile::PowerSaver), 3);

        let ps = PowerSaverState::default();
        assert!(ps.detect_active(PowerProfile::PowerSaver, false, GpuMode::Low));
        assert!(!ps.detect_active(PowerProfile::PowerSaver, true, GpuMode::Low));
        assert!(!ps.detect_active(PowerProfile::Balanced, false, GpuMode::Low));
    }
}
