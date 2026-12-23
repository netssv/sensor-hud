//! Safe password-free desktop toggles and allowlisted Lenovo ACPI helpers.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;

const HELPER_PATH: &str = "/usr/local/libexec/sensor-hud-tune";

#[derive(Clone, Debug, Default)]
pub struct ExtraTuningState {
    pub caffeinate: bool,
    pub night_light: bool,
    pub mic_muted: bool,
    pub bluetooth_on: bool,
    pub ideapad_supported: bool,
    pub fn_lock: bool,
    pub usb_charging: bool,
    pub camera_power: bool,
}

impl ExtraTuningState {
    pub fn detect_and_refresh(&mut self, caffeinate_active: bool) {
        self.detect_and_refresh_selective(caffeinate_active, true, true);
    }

    pub fn detect_and_refresh_selective(
        &mut self,
        caffeinate_active: bool,
        check_night_light: bool,
        check_mic: bool,
    ) {
        self.caffeinate = caffeinate_active;
        if check_night_light {
            self.night_light = read_night_light();
        }
        if check_mic {
            self.mic_muted = read_mic_muted();
        }
        self.bluetooth_on = read_bluetooth_enabled();
        if let Some(dir) = find_ideapad_dir() {
            self.ideapad_supported = true;
            self.fn_lock = read_ideapad_flag(&dir, "fn_lock");
            self.usb_charging = read_ideapad_flag(&dir, "usb_charging");
            self.camera_power = read_ideapad_flag(&dir, "camera_power");
        } else {
            self.ideapad_supported = false;
        }
    }
}

pub struct CaffeinateGuard {
    child: Option<Child>,
}

impl CaffeinateGuard {
    pub fn new() -> Self {
        Self { child: None }
    }

    pub fn is_active(&self) -> bool {
        self.child.is_some()
    }

    pub fn set(&mut self, enabled: bool) -> bool {
        if enabled {
            if self.child.is_none() {
                if let Ok(ch) = Command::new("systemd-inhibit")
                    .args([
                        "--what=idle:sleep",
                        "--who=Sensor HUD",
                        "--why=Modo Cafe activo",
                        "sleep",
                        "infinity",
                    ])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                {
                    self.child = Some(ch);
                }
            }
        } else if let Some(mut ch) = self.child.take() {
            let _ = ch.kill();
            let _ = ch.wait();
        }
        self.child.is_some()
    }
}

impl Drop for CaffeinateGuard {
    fn drop(&mut self) {
        if let Some(mut ch) = self.child.take() {
            let _ = ch.kill();
            let _ = ch.wait();
        }
    }
}

fn spawn_quiet(bin: &'static str, args: Vec<String>) {
    thread::spawn(move || {
        let _ = Command::new(bin)
            .args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    });
}

pub fn read_night_light() -> bool {
    Command::new("gsettings")
        .args(["get", "org.gnome.settings-daemon.plugins.color", "night-light-enabled"])
        .stderr(Stdio::null())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "true")
        .unwrap_or(false)
}

pub fn apply_night_light(enabled: bool) {
    let val = if enabled { "true" } else { "false" };
    spawn_quiet(
        "gsettings",
        vec![
            "set".into(),
            "org.gnome.settings-daemon.plugins.color".into(),
            "night-light-enabled".into(),
            val.into(),
        ],
    );
}

pub fn read_mic_muted() -> bool {
    Command::new("wpctl")
        .args(["get-volume", "@DEFAULT_AUDIO_SOURCE@"])
        .stderr(Stdio::null())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains("[MUTED]"))
        .unwrap_or(false)
}

pub fn apply_mic_mute(muted: bool) {
    let flag = if muted { "1" } else { "0" };
    spawn_quiet("wpctl", vec!["set-mute".into(), "@DEFAULT_AUDIO_SOURCE@".into(), flag.into()]);
}

pub fn read_bluetooth_enabled() -> bool {
    let Ok(dir) = fs::read_dir("/sys/class/rfkill") else { return false; };
    for ent in dir.flatten() {
        let p = ent.path();
        if fs::read_to_string(p.join("type")).map(|s| s.trim() == "bluetooth").unwrap_or(false) {
            if fs::read_to_string(p.join("soft")).map(|s| s.trim() == "0").unwrap_or(false) {
                return true;
            }
        }
    }
    false
}

pub fn apply_bluetooth(enabled: bool) {
    let act = if enabled { "unblock" } else { "block" };
    spawn_quiet("rfkill", vec![act.into(), "bluetooth".into()]);
}

pub fn find_ideapad_dir() -> Option<PathBuf> {
    let entries = fs::read_dir("/sys/bus/platform/drivers/ideapad_acpi").ok()?;
    for ent in entries.flatten() {
        let p = ent.path();
        if p.join("fn_lock").is_file() {
            return Some(p);
        }
    }
    None
}

fn read_ideapad_flag(dir: &Path, attr: &str) -> bool {
    fs::read_to_string(dir.join(attr)).map(|s| s.trim() == "1").unwrap_or(false)
}

pub fn apply_ideapad_flag(attr: &'static str, enabled: bool) {
    let (helper_cmd, sysfs_attr) = match attr {
        "fn_lock" => ("fn-lock", "fn_lock"),
        "usb_charging" => ("usb-charging", "usb_charging"),
        "camera_power" => ("camera-power", "camera_power"),
        _ => return,
    };
    let val = if enabled { "1" } else { "0" };
    if Path::new(HELPER_PATH).is_file() {
        spawn_quiet("pkexec", vec![HELPER_PATH.into(), helper_cmd.into(), val.into()]);
    } else {
        let script = format!(
            "for f in /sys/bus/platform/drivers/ideapad_acpi/*/{sysfs_attr}; do [ -w \"$f\" ] && echo {val} > \"$f\"; done"
        );
        spawn_quiet("pkexec", vec!["/bin/sh".into(), "-c".into(), script]);
    }
}
