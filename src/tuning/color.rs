//! Display color profile switching through colord (`colormgr`); software gamma ramp only.

use crate::tuning::color_icc::build_luna_icc;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;

const LUNA_FILE: &str = "sensor-hud-luna.icc";

#[derive(Debug, Default, PartialEq, Eq)]
pub struct DisplayInfo {
    pub device: String,
    /// `(profile id, filename)` in colord order; the first entry is the active default.
    pub profiles: Vec<(String, String)>,
}

pub fn parse_display(out: &str) -> Option<DisplayInfo> {
    let mut devs: Vec<DisplayInfo> = Vec::new();
    let mut pending_id: Option<String> = None;
    for line in out.lines().map(str::trim) {
        if let Some(p) = line.strip_prefix("Object Path:") {
            devs.push(DisplayInfo { device: p.trim().into(), profiles: vec![] });
            pending_id = None;
        } else if let Some(rest) = line.strip_prefix("Profile ").and_then(|r| r.split_once(':')) {
            pending_id = Some(rest.1.trim().into());
        } else if let (Some(id), Some(Some(f))) = (pending_id.as_ref(), Some(line.strip_prefix("/"))) {
            if let Some(d) = devs.last_mut() {
                d.profiles.push((id.clone(), format!("/{f}")));
            }
            pending_id = None;
        }
    }
    devs.into_iter().find(|d| d.device.contains("xrandr") || d.device.contains("display")).or(None)
}

fn run(args: &[&str]) -> Option<String> {
    let o = Command::new("colormgr").args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    Some(String::from_utf8_lossy(&o.stdout).into_owned())
}

fn display_info() -> Option<DisplayInfo> {
    parse_display(&run(&["get-devices-by-kind", "display"])?)
}

fn luna_path() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var("HOME").ok()?).join(".local/share/icc");
    std::fs::create_dir_all(&dir).ok()?;
    let p = dir.join(LUNA_FILE);
    std::fs::write(&p, build_luna_icc()).ok()?;
    Some(p)
}

pub fn detect_luna_active() -> bool {
    display_info()
        .and_then(|d| d.profiles.first().map(|(_, f)| f.ends_with(LUNA_FILE)))
        .unwrap_or(false)
}

fn switch(luna: bool) {
    let Some(info) = display_info() else { return };
    let dev = info.device.as_str();
    if luna {
        let Some(path) = luna_path() else { return };
        let p = path.to_string_lossy().into_owned();
        let _ = run(&["import-profile", &p]);
        let Some(out) = run(&["find-profile-by-filename", &p]) else { return };
        let Some(obj) = out.lines().find_map(|l| l.strip_prefix("Object Path:")).map(str::trim) else { return };
        let _ = run(&["device-add-profile", dev, obj]);
        let _ = run(&["device-make-profile-default", dev, obj]);
    } else if let Some((id, _)) = info.profiles.iter().find(|(_, f)| !f.ends_with(LUNA_FILE)) {
        let _ = run(&["device-make-profile-default", dev, id]);
    }
}

/// Switches the display profile off the GTK thread (`true` = Luna, `false` = original default).
pub fn apply_color_profile(luna: bool) {
    thread::spawn(move || switch(luna));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_device_and_profiles() {
        let s = "Object Path:   /org/freedesktop/ColorManager/devices/xrandr_A\nProfile 1:     icc-1\n               /home/u/.local/share/icc/sensor-hud-luna.icc\nProfile 2:     icc-2\n               /home/u/.local/share/icc/edid-x.icc\n";
        let d = parse_display(s).unwrap();
        assert_eq!(d.profiles.len(), 2);
        assert!(d.profiles[0].1.ends_with(LUNA_FILE));
        assert_eq!(d.profiles[1].0, "icc-2");
    }
}

#[cfg(test)]
mod live {
    #[test]
    #[ignore]
    fn live_switch_roundtrip() {
        super::switch(true);
        assert!(super::detect_luna_active());
        super::switch(false);
        assert!(!super::detect_luna_active());
    }
}
