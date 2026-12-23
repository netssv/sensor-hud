//! Gaming / Amazon Luna mode, Wi-Fi power-save control, and Chrome VA-API launcher.

use crate::tuning::color::{apply_color_profile, detect_luna_active};
use crate::tuning::backend::{apply_luna_mode_helper, apply_power_profile, apply_wifi_powersave};
use crate::tuning::desktop_backend::CaffeinateGuard;
use crate::tuning::state::{GpuMode, PowerProfile, TuningState};
use crate::tuning::sysfs::{detect_wifi_iface, is_valid_iface_name, read_wifi_powersave};
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GamingAction {
    ActivateLuna,
    ExitToProfile(PowerProfile),
    ToggleWifiPs,
    ToggleColor,
    LaunchLuna,
}

#[derive(Clone, Debug, Default)]
pub struct GamingState {
    pub active: bool,
    pub wifi_iface: Option<String>,
    pub wifi_powersave: bool,
    pub vaapi_h264_ready: bool,
    pub saved_caffeinate: bool,
    pub color_luna: bool,
}

impl GamingState {
    pub fn detect(&mut self) {
        self.wifi_iface = detect_wifi_iface();
        self.vaapi_h264_ready = detect_vaapi_h264_ready();
        self.color_luna = detect_luna_active();
        self.refresh();
    }

    pub fn refresh(&mut self) {
        if self.wifi_iface.is_none() {
            self.wifi_iface = detect_wifi_iface();
        }
        if let Some(iface) = self.wifi_iface.as_deref() {
            self.wifi_powersave = read_wifi_powersave(iface);
        }
        self.vaapi_h264_ready = detect_vaapi_h264_ready();
    }

    pub fn sync_from_poll(&mut self, polled: &GamingState) {
        self.wifi_iface = polled.wifi_iface.clone();
        self.wifi_powersave = polled.wifi_powersave;
        self.vaapi_h264_ready = polled.vaapi_h264_ready;
    }

    pub fn detect_active(&self, profile: PowerProfile, gpu: GpuMode) -> bool {
        profile == PowerProfile::Performance
            && gpu == GpuMode::High
            && (self.wifi_iface.is_none() || !self.wifi_powersave)
    }
}

pub fn detect_vaapi_h264_ready() -> bool {
    Path::new("/usr/lib64/dri-freeworld/radeonsi_drv_video.so").is_file()
        || Path::new("/usr/lib64/dri-nonfree/radeonsi_drv_video.so").is_file()
}

pub fn apply_gaming_action(act: GamingAction, tuning: &mut TuningState, caffeinate: &mut CaffeinateGuard) {
    match act {
        GamingAction::ActivateLuna => activate_luna_mode(tuning, caffeinate),
        GamingAction::ExitToProfile(target) => exit_luna_to_profile(target, tuning, caffeinate),
        GamingAction::ToggleWifiPs => toggle_wifi_powersave(tuning),
        GamingAction::ToggleColor => {
            tuning.gaming.color_luna = !tuning.gaming.color_luna;
            apply_color_profile(tuning.gaming.color_luna);
        }
        GamingAction::LaunchLuna => launch_amazon_luna(tuning, caffeinate),
    }
}

pub fn activate_luna_mode(tuning: &mut TuningState, caffeinate: &mut CaffeinateGuard) {
    crate::tuning::powersave::restore_powersave_desktop_and_hw(tuning, caffeinate, true);
    if !tuning.gaming.active {
        tuning.gaming.saved_caffeinate = caffeinate.is_active();
    }
    tuning.gaming.active = true;
    tuning.power_profile = PowerProfile::Performance;
    tuning.thermal_throttling = false;
    tuning.saved_profile_before_throttle = None;
    tuning.gpu_mode = GpuMode::High;
    tuning.cpu_boost = true;
    tuning.cpu_cap_khz = tuning.cpu_max_hw_khz;
    tuning.gaming.wifi_powersave = false;
    tuning.extra.caffeinate = caffeinate.set(true);
    apply_power_profile(PowerProfile::Performance);
    let iface = tuning.gaming.wifi_iface.clone().filter(|s| is_valid_iface_name(s));
    apply_luna_mode_helper(true, iface);
    tuning.gaming.color_luna = true;
    apply_color_profile(true);
}

pub fn exit_luna_to_profile(
    target: PowerProfile,
    tuning: &mut TuningState,
    caffeinate: &mut CaffeinateGuard,
) {
    let target_caf = if target == PowerProfile::PowerSaver {
        false
    } else {
        tuning.gaming.saved_caffeinate
    };
    tuning.gaming.active = false;
    tuning.power_profile = target;
    tuning.thermal_throttling = false;
    tuning.saved_profile_before_throttle = None;
    tuning.gpu_mode = GpuMode::Auto;
    tuning.gaming.wifi_powersave = true;
    tuning.extra.caffeinate = caffeinate.set(target_caf);
    apply_power_profile(target);
    let iface = tuning.gaming.wifi_iface.clone().filter(|s| is_valid_iface_name(s));
    apply_luna_mode_helper(false, iface);
    tuning.gaming.color_luna = false;
    apply_color_profile(false);
}

pub fn toggle_wifi_powersave(tuning: &mut TuningState) {
    if let Some(iface) = tuning.gaming.wifi_iface.clone().filter(|s| is_valid_iface_name(s)) {
        tuning.gaming.wifi_powersave = !tuning.gaming.wifi_powersave;
        apply_wifi_powersave(iface, tuning.gaming.wifi_powersave);
    }
}

pub fn launch_amazon_luna(tuning: &mut TuningState, caffeinate: &mut CaffeinateGuard) {
    if !tuning.gaming.active {
        activate_luna_mode(tuning, caffeinate);
    }
    thread::spawn(|| {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/home/rodrigo".into());
        let launcher = format!("{home}/.local/bin/launch-amazon-luna");
        if Path::new(&launcher).is_file() {
            let _ = Command::new(&launcher).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
            return;
        }
        let _ = Command::new("google-chrome-stable")
            .args(["--app=https://luna.amazon.com"])
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_iface_detects_active_and_syncs_poll() {
        assert!(is_valid_iface_name("wlp2s0"));
        assert!(!is_valid_iface_name(""));
        assert!(!is_valid_iface_name("wlan0; rm -rf /"));
        let mut st = GamingState { active: true, saved_caffeinate: true, wifi_iface: Some("wlp2s0".into()), wifi_powersave: false, ..Default::default() };
        assert!(st.detect_active(PowerProfile::Performance, GpuMode::High));
        assert!(!st.detect_active(PowerProfile::Performance, GpuMode::Auto));
        let polled = GamingState { active: false, wifi_iface: Some("wlp2s0".into()), wifi_powersave: true, vaapi_h264_ready: true, ..Default::default() };
        st.sync_from_poll(&polled);
        assert!(st.active);
        assert!(st.saved_caffeinate);
        assert!(st.wifi_powersave);
        assert!(st.vaapi_h264_ready);
        assert_eq!(PowerProfile::from_platform_or_dbus("low-power"), Some(PowerProfile::PowerSaver));
    }
}
