//! Real-time hardware power and voltage consumer breakdown.

use std::fs;
use std::path::Path;

#[derive(Clone, Debug)]
pub struct PowerConsumer {
    pub name: String,
    pub detail: String,
    pub watts: f64,
    pub high_draw: bool,
    pub active: bool,
}

fn read_str(p: &Path) -> Option<String> {
    fs::read_to_string(p).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

pub fn parse_usb_ma(raw: &str) -> Option<u32> {
    let digits: String = raw.trim().chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() { None } else { digits.parse::<u32>().ok() }
}

fn trim_name(raw: &str, max_chars: usize) -> String {
    if raw.chars().count() <= max_chars {
        return raw.to_string();
    }
    let mut s: String = raw.chars().take(max_chars.saturating_sub(1)).collect();
    s.push('…');
    s
}

fn read_backlight_pct() -> Option<f64> {
    let entries = fs::read_dir("/sys/class/backlight").ok()?;
    for ent in entries.flatten() {
        let p = ent.path();
        let cur = read_str(&p.join("brightness")).and_then(|s| s.parse::<f64>().ok());
        let max = read_str(&p.join("max_brightness")).and_then(|s| s.parse::<f64>().ok());
        if let (Some(c), Some(m)) = (cur, max) {
            if m > 0.0 {
                return Some((c / m).clamp(0.0, 1.0));
            }
        }
    }
    None
}

fn collect_usb_consumers(out: &mut Vec<PowerConsumer>) {
    let Ok(entries) = fs::read_dir("/sys/bus/usb/devices") else { return };
    for ent in entries.flatten() {
        let fname = ent.file_name().to_string_lossy().into_owned();
        if fname.starts_with("usb") || fname.contains(':') {
            continue;
        }
        let p = ent.path();
        let Some(ma) = read_str(&p.join("bMaxPower")).and_then(|s| parse_usb_ma(&s)) else { continue };
        if ma == 0 {
            continue;
        }
        let product = read_str(&p.join("product")).unwrap_or_else(|| format!("USB {fname}"));
        let active = read_str(&p.join("power/runtime_status")).as_deref() == Some("active");
        let rated_w = ma as f64 * 0.005;
        let detail = if active {
            format!("5V · {ma}mA")
        } else {
            format!("5V · {ma}mA (susp)")
        };
        out.push(PowerConsumer {
            name: trim_name(&product, 16),
            detail,
            watts: if active { rated_w } else { 0.0 },
            high_draw: active && ma >= 500,
            active,
        });
    }
}

pub fn sort_and_limit_consumers(mut list: Vec<PowerConsumer>, limit: usize) -> Vec<PowerConsumer> {
    list.sort_by(|a, b| {
        b.active
            .cmp(&a.active)
            .then_with(|| b.watts.total_cmp(&a.watts))
            .then_with(|| b.high_draw.cmp(&a.high_draw))
    });
    list.truncate(limit);
    list
}

pub fn collect_power_consumers(
    bat_w: Option<f64>,
    gpu_ppt_w: Option<f64>,
    vddgfx_mv: Option<f64>,
    vddnb_mv: Option<f64>,
    ac_online: bool,
) -> Vec<PowerConsumer> {
    let mut list = Vec::new();
    let gpu_w = gpu_ppt_w.unwrap_or(0.0);
    if gpu_ppt_w.is_some() || vddgfx_mv.is_some() {
        let mv = vddgfx_mv.unwrap_or(0.0);
        list.push(PowerConsumer {
            name: "GPU / APU".into(),
            detail: format!("{mv:.0} mV"),
            watts: gpu_w,
            high_draw: gpu_w >= 12.0 || mv >= 1150.0,
            active: true,
        });
    }

    let screen_w = if let Some(pct) = read_backlight_pct() {
        let w = 0.4 + 3.8 * pct;
        list.push(PowerConsumer {
            name: "Pantalla".into(),
            detail: format!("Brillo {:.0}%", pct * 100.0),
            watts: w,
            high_draw: pct >= 0.85,
            active: true,
        });
        w
    } else {
        0.0
    };

    let nb_mv = vddnb_mv.unwrap_or(0.0);
    if !ac_online {
        if let Some(bw) = bat_w {
            let res = (bw - gpu_w - screen_w).max(0.2);
            list.push(PowerConsumer {
                name: "CPU / Sistema".into(),
                detail: format!("SoC {nb_mv:.0} mV"),
                watts: res,
                high_draw: res >= 15.0,
                active: true,
            });
        }
    } else if vddnb_mv.is_some() {
        list.push(PowerConsumer {
            name: "SoC / Placa".into(),
            detail: format!("{nb_mv:.0} mV (AC)"),
            watts: 0.0,
            high_draw: nb_mv >= 1050.0,
            active: true,
        });
    }

    collect_usb_consumers(&mut list);
    sort_and_limit_consumers(list, 5)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_usb_ma_and_sorts_consumers() {
        assert_eq!(parse_usb_ma("500mA"), Some(500));
        assert_eq!(parse_usb_ma("98mA"), Some(98));
        assert_eq!(parse_usb_ma("N/A"), None);

        let items = vec![
            PowerConsumer { name: "Cam".into(), detail: "susp".into(), watts: 0.0, high_draw: false, active: false },
            PowerConsumer { name: "GPU".into(), detail: "900mV".into(), watts: 8.5, high_draw: false, active: true },
            PowerConsumer { name: "USB".into(), detail: "500mA".into(), watts: 2.5, high_draw: true, active: true },
        ];
        let sorted = sort_and_limit_consumers(items, 5);
        assert_eq!(sorted[0].name, "GPU");
        assert_eq!(sorted[1].name, "USB");
        assert!(sorted[1].high_draw);
        assert!(!sorted[2].active);
    }
}
