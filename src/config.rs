//! Persistent JSON configuration schema, defaults, and sanitization.

pub use crate::config_ops::{
    cleanup_pid_file, is_autostart_enabled, load_config, pid_path, save_config,
    set_autostart_enabled, write_pid_file,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub theme: String,
    pub corner: String,
    pub opacity: f64,
    pub scale: f64,
    pub refresh_seconds: u32,
    pub show_clock: bool,
    pub show_usbc: bool,
    pub show_peripherals: bool,
    pub show_voltage_health: bool,
    pub show_power: bool,
    pub show_thermals: bool,
    pub show_sysmon: bool,
    pub show_procs: bool,
    pub show_health: bool,
    pub show_network: bool,
    pub network_list_expanded: bool,
    pub show_tuning: bool,
    pub collapsed_sections: Vec<String>,
    pub tune_show_power_profile: bool,
    pub tune_show_wifi_powersave: bool,
    pub tune_show_launch_luna: bool,
    pub tune_show_thermal_limit: bool,
    pub thermal_guard_enabled: bool,
    pub max_temp_c: u32,
    pub tune_show_battery_care: bool,
    pub tune_show_brightness: bool,
    pub tune_show_cpu_cap: bool,
    pub tune_show_cpu_boost: bool,
    pub tune_show_gpu_mode: bool,
    pub tune_show_caffeinate: bool,
    pub tune_show_night_light: bool,
    pub tune_show_mic_mute: bool,
    pub tune_show_bluetooth: bool,
    pub tune_show_fn_lock: bool,
    pub tune_show_usb_charging: bool,
    pub tune_show_camera_power: bool,
    pub powersave_deep_mode: bool,
    pub powersave_cap_brightness: bool,
    pub powersave_disable_bluetooth: bool,
    pub dock_enabled: bool,
    pub dock_keep_desktop_widget: bool,
    pub dock_edge: String,
    pub dock_force: u32,
    pub dock_area_size_pct: u32,
    pub dock_area_pos_pct: u32,
    pub dock_trigger_px: u32,
    pub dock_hide_delay_ms: u32,
    pub dock_show_handle: bool,
    pub dock_show_topbar_icon: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: "graphite".to_string(),
            corner: "top-right".to_string(),
            opacity: 1.0,
            scale: 1.0,
            refresh_seconds: 2,
            show_clock: true,
            show_usbc: true,
            show_peripherals: true,
            show_voltage_health: true,
            show_power: true,
            show_thermals: true,
            show_sysmon: true,
            show_procs: false,
            show_health: true,
            show_network: true,
            network_list_expanded: false,
            show_tuning: true,
            collapsed_sections: Vec::new(),
            tune_show_power_profile: true,
            tune_show_wifi_powersave: false,
            tune_show_launch_luna: true,
            tune_show_thermal_limit: true,
            thermal_guard_enabled: true,
            max_temp_c: 80,
            tune_show_battery_care: true,
            tune_show_brightness: true,
            tune_show_cpu_cap: false,
            tune_show_cpu_boost: false,
            tune_show_gpu_mode: false,
            tune_show_caffeinate: false,
            tune_show_night_light: false,
            tune_show_mic_mute: false,
            tune_show_bluetooth: false,
            tune_show_fn_lock: false,
            tune_show_usb_charging: false,
            tune_show_camera_power: false,
            powersave_deep_mode: true,
            powersave_cap_brightness: true,
            powersave_disable_bluetooth: false,
            dock_enabled: true,
            dock_keep_desktop_widget: true,
            dock_edge: "right".to_string(),
            dock_force: 40,
            dock_area_size_pct: 55,
            dock_area_pos_pct: 50,
            dock_trigger_px: 8,
            dock_hide_delay_ms: 450,
            dock_show_handle: true,
            dock_show_topbar_icon: true,
        }
    }
}

impl AppConfig {
    pub fn is_collapsed(&self, key: &str) -> bool {
        self.collapsed_sections.iter().any(|s| s == key)
    }

    pub fn toggle_collapsed(&mut self, key: &str) {
        if let Some(pos) = self.collapsed_sections.iter().position(|s| s == key) {
            self.collapsed_sections.remove(pos);
        } else if self.collapsed_sections.len() < 16 {
            self.collapsed_sections.push(key.to_string());
        }
    }

    pub fn has_any_tuning_control(&self) -> bool {
        self.show_tuning
            && (self.tune_show_power_profile
                || self.tune_show_wifi_powersave
                || self.tune_show_launch_luna
                || self.tune_show_thermal_limit
                || self.tune_show_battery_care
                || self.tune_show_brightness
                || self.tune_show_cpu_cap
                || self.tune_show_cpu_boost
                || self.tune_show_gpu_mode
                || self.tune_show_caffeinate
                || self.tune_show_night_light
                || self.tune_show_mic_mute
                || self.tune_show_bluetooth
                || self.tune_show_fn_lock
                || self.tune_show_usb_charging
                || self.tune_show_camera_power)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config_ops::sanitize_config;

    #[test]
    fn migrates_and_sanitizes_config_and_sections() {
        let mut clean = sanitize_config(serde_json::from_str::<AppConfig>(r#"{"theme":"obsidian","opacity":2.0,"scale":0.2}"#).unwrap());
        assert_eq!(clean.theme, "graphite");
        assert!((clean.opacity - 1.0).abs() < f64::EPSILON);
        assert!((clean.scale - 0.75).abs() < f64::EPSILON);
        assert!(clean.show_voltage_health && clean.show_power && !clean.show_procs);
        clean.toggle_collapsed("power");
        assert!(clean.is_collapsed("power"));
        clean.toggle_collapsed("power");
        assert!(!clean.is_collapsed("power"));
    }

    #[test]
    fn sanitizes_tuning_and_dock_fields() {
        let raw = r#"{"max_temp_c":120,"dock_edge":"center","dock_force":999,"dock_area_size_pct":5,"dock_area_pos_pct":150,"dock_trigger_px":1,"dock_hide_delay_ms":4000,"opacity":0.1}"#;
        let clean = sanitize_config(serde_json::from_str::<AppConfig>(raw).unwrap());
        assert_eq!(clean.max_temp_c, 95);
        assert!(clean.has_any_tuning_control());
        assert_eq!(clean.dock_edge, "right");
        assert_eq!(clean.dock_force, 100);
        assert_eq!(clean.dock_area_size_pct, 15);
        assert_eq!(clean.dock_area_pos_pct, 100);
        assert_eq!(clean.dock_trigger_px, 3);
        assert_eq!(clean.dock_hide_delay_ms, 1500);
        assert!((clean.opacity - 0.25).abs() < f64::EPSILON);
    }
}
