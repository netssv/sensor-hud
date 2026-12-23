//! Configuration file I/O, PID tracking, and systemd user autostart helpers.

use crate::config::AppConfig;
use crate::theme::is_valid_theme;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};

const SERVICE_NAME: &str = "sensor-hud-widget.service";

fn config_dir() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    home.join(".config").join("sensor-hud")
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

pub fn pid_path() -> PathBuf {
    config_dir().join("hud.pid")
}

pub fn write_pid_file() {
    let pid_file = pid_path();
    if let Some(p) = pid_file.parent() {
        let _ = fs::create_dir_all(p);
    }
    let _ = fs::write(&pid_file, std::process::id().to_string());
}

pub fn cleanup_pid_file() {
    let pid_file = pid_path();
    if fs::read_to_string(&pid_file)
        .map(|t| t.trim() == std::process::id().to_string())
        .unwrap_or(false)
    {
        let _ = fs::remove_file(&pid_file);
    }
}

pub fn sanitize_config(mut cfg: AppConfig) -> AppConfig {
    if !is_valid_theme(&cfg.theme) {
        cfg.theme = "graphite".to_string();
    }
    if !matches!(cfg.dock_edge.as_str(), "right" | "left" | "top" | "bottom") {
        cfg.dock_edge = "right".to_string();
    }
    cfg.opacity = cfg.opacity.clamp(0.25, 1.0);
    cfg.scale = cfg.scale.clamp(0.75, 1.35);
    cfg.refresh_seconds = cfg.refresh_seconds.clamp(1, 10);
    cfg.max_temp_c = cfg.max_temp_c.clamp(55, 95);
    cfg.dock_force = cfg.dock_force.clamp(10, 100);
    cfg.dock_area_size_pct = cfg.dock_area_size_pct.clamp(15, 100);
    cfg.dock_area_pos_pct = cfg.dock_area_pos_pct.clamp(0, 100);
    cfg.dock_trigger_px = cfg.dock_trigger_px.clamp(3, 24);
    cfg.dock_hide_delay_ms = cfg.dock_hide_delay_ms.clamp(150, 1500);
    cfg.collapsed_sections.truncate(16);
    cfg
}

pub fn load_config() -> AppConfig {
    let path = config_path();
    if let Ok(raw) = fs::read_to_string(path) {
        if let Ok(parsed) = serde_json::from_str::<AppConfig>(&raw) {
            return sanitize_config(parsed);
        }
    }
    AppConfig::default()
}

pub fn save_config(cfg: &AppConfig) {
    let path = config_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(cfg) {
        let _ = fs::write(path, json);
    }
}

pub fn is_autostart_enabled() -> bool {
    Command::new("systemctl")
        .args(["--user", "is-enabled", SERVICE_NAME])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .map(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).trim() == "enabled")
        .unwrap_or(false)
}

pub fn set_autostart_enabled(enabled: bool) {
    let sub = if enabled { "enable" } else { "disable" };
    let _ = Command::new("systemctl")
        .args(["--user", sub, SERVICE_NAME])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}
