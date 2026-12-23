//! Extended power supply, USB-C PD protocol, battery health, and peripheral readers.

use std::fs;
use std::path::Path;

#[derive(Clone, Debug, Default)]
pub struct PeripheralBattery {
    pub name: String,
    pub capacity: u32,
}

#[derive(Clone, Debug, Default)]
pub struct PowerExtra {
    pub ac_online: bool,
    pub pd_protocol: Option<String>,
    pub pd_max_v: f64,
    pub pd_max_a: f64,
    pub pd_max_w: f64,
    pub bat_cycles: Option<u32>,
    pub bat_health_pct: Option<f64>,
    pub bat_eta_mins: Option<u32>,
    pub peripherals: Vec<PeripheralBattery>,
}

fn read_str(p: &Path) -> Option<String> {
    fs::read_to_string(p).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn read_f64(p: &Path) -> Option<f64> {
    read_str(p)?.parse::<f64>().ok()
}

pub fn parse_usb_type_bracket(raw: &str) -> Option<String> {
    let start = raw.find('[')?;
    let end = raw[start + 1..].find(']')?;
    let tag = raw[start + 1..start + 1 + end].trim();
    if tag.is_empty() { None } else { Some(tag.to_string()) }
}

pub fn compute_health_pct(full: f64, design: f64) -> Option<f64> {
    if design > 0.0 && full > 0.0 {
        Some((full / design * 100.0).clamp(1.0, 115.0))
    } else {
        None
    }
}

fn shorten_device_name(raw: &str) -> String {
    let first = raw.split_whitespace().next().unwrap_or(raw);
    if first.len() > 14 {
        first[..14].to_string()
    } else {
        first.to_string()
    }
}

pub fn collect_power_extra() -> PowerExtra {
    let mut out = PowerExtra::default();
    let root = Path::new("/sys/class/power_supply");
    let Ok(entries) = fs::read_dir(root) else { return out; };

    for ent in entries.flatten() {
        let fname = ent.file_name().to_string_lossy().into_owned();
        let p = ent.path();
        let ptype = read_str(&p.join("type")).unwrap_or_default();
        let scope = read_str(&p.join("scope")).unwrap_or_default();

        if ptype == "Mains" && read_str(&p.join("online")).as_deref() == Some("1") {
            out.ac_online = true;
        } else if fname.starts_with("ucsi-source-psy-") {
            if let Some(ut) = read_str(&p.join("usb_type")) {
                out.pd_protocol = parse_usb_type_bracket(&ut);
            }
            let mv = read_f64(&p.join("voltage_max")).unwrap_or(0.0) / 1e6;
            let ma = read_f64(&p.join("current_max")).unwrap_or(0.0) / 1e6;
            if mv > 0.0 && ma > 0.0 {
                out.pd_max_v = mv;
                out.pd_max_a = ma;
                out.pd_max_w = mv * ma;
            }
        } else if scope == "Device" || fname.starts_with("hidpp_battery_") {
            if let Some(cap) = read_f64(&p.join("capacity")).map(|v| v.round() as u32) {
                let model = read_str(&p.join("model_name")).unwrap_or_else(|| fname.clone());
                out.peripherals.push(PeripheralBattery { name: shorten_device_name(&model), capacity: cap });
            }
        }
    }

    let bat = root.join("BAT0");
    out.bat_cycles = read_str(&bat.join("cycle_count")).and_then(|s| s.parse().ok());
    if let (Some(full), Some(design)) = (read_f64(&bat.join("energy_full")), read_f64(&bat.join("energy_full_design"))) {
        out.bat_health_pct = compute_health_pct(full, design);
        let status = read_str(&bat.join("status")).unwrap_or_default();
        let now = read_f64(&bat.join("energy_now")).unwrap_or(0.0);
        let pw = read_f64(&bat.join("power_now")).unwrap_or(0.0);
        if pw > 100_000.0 {
            let hours = if status == "Charging" && full > now {
                (full - now) / pw
            } else if status == "Discharging" && now > 0.0 {
                now / pw
            } else {
                0.0
            };
            if hours > 0.0 && hours < 48.0 {
                out.bat_eta_mins = Some((hours * 60.0).round() as u32);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_usb_type_bracket_tag() {
        assert_eq!(parse_usb_type_bracket("C [PD] PD_PPS").as_deref(), Some("PD"));
        assert_eq!(parse_usb_type_bracket("[C] PD PD_PPS").as_deref(), Some("C"));
        assert_eq!(parse_usb_type_bracket("PD"), None);
    }

    #[test]
    fn computes_battery_health() {
        let h = compute_health_pct(48_810_000.0, 47_000_000.0).unwrap();
        assert!((h - 103.851).abs() < 0.01);
        assert_eq!(compute_health_pct(0.0, 47_000_000.0), None);
    }
}
