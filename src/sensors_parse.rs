//! Pure JSON parser for `lm-sensors -j` output and sensor data types.

use serde_json::Value;

#[derive(Clone, Debug)]
pub struct ThermalReading {
    pub label: String,
    pub temp_c: f64,
    pub max_c: f64,
}

#[derive(Clone, Debug, Default)]
pub struct SensorData {
    pub bat_v: Option<f64>,
    pub bat_min_v: f64,
    pub bat_max_v: f64,
    pub bat_w: Option<f64>,
    pub bat_cap: Option<u32>,
    pub bat_status: String,
    pub vddgfx_mv: Option<f64>,
    pub vddnb_mv: Option<f64>,
    pub gpu_ppt_w: Option<f64>,
    pub usbc_present: bool,
    pub usbc_v: f64,
    pub usbc_a: f64,
    pub usbc_w: f64,
    pub cpu_t: Option<f64>,
    pub gpu_t: Option<f64>,
    pub temps_other: Vec<ThermalReading>,
    pub bat_hist: Vec<f64>,
    pub gpu_hist: Vec<f64>,
    pub power_extra: crate::sensors_power::PowerExtra,
    pub voltage_report: crate::sensors_voltage::VoltageReport,
    pub consumers: Vec<crate::sensors_consumers::PowerConsumer>,
}

fn first_metric(feat: &serde_json::Map<String, Value>, suffix: &str) -> Option<f64> {
    for (k, v) in feat {
        if k.ends_with(suffix) {
            if let Some(num) = v.as_f64().filter(|n| n.is_finite()) {
                return Some(num);
            }
        }
    }
    None
}

pub fn parse_sensors_json(raw: Option<&Value>, min_v: f64, max_v: f64) -> SensorData {
    let mut data = SensorData {
        bat_min_v: min_v,
        bat_max_v: max_v,
        bat_status: "Unknown".to_string(),
        ..Default::default()
    };
    let (mut nvme_t, mut wifi_t, mut acpi_t) = (None, None, None);

    if let Some(Value::Object(chips)) = raw {
        for (chip, cval) in chips {
            let Some(cdata) = cval.as_object() else { continue };
            let cl = chip.to_lowercase();
            if cl.starts_with("bat") {
                parse_bat(cdata, &mut data);
            } else if cl.starts_with("amdgpu") {
                parse_amdgpu(cdata, &mut data);
            } else if cl.contains("ucsi") || cl.contains("usbc") {
                parse_usbc(cdata, &mut data);
            } else if cl.starts_with("k10temp") || cl.starts_with("coretemp") || cl.starts_with("zenpower") {
                parse_cpu_temp(cdata, &mut data);
            } else if cl.starts_with("nvme") {
                nvme_t = cdata.get("Composite").and_then(|v| v.as_object()).and_then(|m| first_metric(m, "_input"));
            } else if cl.starts_with("mt79") || cl.starts_with("iwlwifi") || cl.starts_with("ath") {
                wifi_t = wifi_t.or_else(|| first_chip_temp(cdata));
            } else if cl.starts_with("acpitz") {
                acpi_t = acpi_t.or_else(|| first_chip_temp(cdata));
            }
        }
    }

    if let Some(t) = nvme_t {
        data.temps_other.push(ThermalReading { label: "SSD NVMe".into(), temp_c: t, max_c: 85.0 });
    }
    if let Some(t) = wifi_t {
        data.temps_other.push(ThermalReading { label: "Wi-Fi PHY".into(), temp_c: t, max_c: 85.0 });
    }
    if let Some(t) = acpi_t {
        data.temps_other.push(ThermalReading { label: "Sistema ACPI".into(), temp_c: t, max_c: 90.0 });
    }
    data
}

fn first_chip_temp(cdata: &serde_json::Map<String, Value>) -> Option<f64> {
    cdata.iter().filter(|(k, _)| *k != "Adapter").find_map(|(_, v)| v.as_object().and_then(|m| first_metric(m, "_input")))
}

fn parse_bat(cdata: &serde_json::Map<String, Value>, data: &mut SensorData) {
    for (k, v) in cdata {
        if k == "Adapter" { continue; }
        let Some(feat) = v.as_object() else { continue };
        let Some(val) = first_metric(feat, "_input") else { continue };
        if feat.keys().any(|fk| fk.starts_with("in")) { data.bat_v = Some(val); }
        else if feat.keys().any(|fk| fk.starts_with("power")) { data.bat_w = Some(val); }
    }
}

fn parse_amdgpu(cdata: &serde_json::Map<String, Value>, data: &mut SensorData) {
    for (k, v) in cdata {
        if k == "Adapter" { continue; }
        let Some(feat) = v.as_object() else { continue };
        let Some(val) = first_metric(feat, "_input") else { continue };
        match k.to_lowercase().as_str() {
            "vddgfx" => data.vddgfx_mv = Some(val * 1000.0),
            "vddnb" => data.vddnb_mv = Some(val * 1000.0),
            "ppt" => data.gpu_ppt_w = Some(val),
            fl @ ("edge" | "junction") if data.gpu_t.is_none() || fl == "edge" => data.gpu_t = Some(val),
            _ => {}
        }
    }
}

fn parse_usbc(cdata: &serde_json::Map<String, Value>, data: &mut SensorData) {
    data.usbc_present = true;
    for (k, v) in cdata {
        if k == "Adapter" { continue; }
        let Some(feat) = v.as_object() else { continue };
        let Some(val) = first_metric(feat, "_input") else { continue };
        if feat.keys().any(|fk| fk.starts_with("in")) { data.usbc_v = val; }
        else if feat.keys().any(|fk| fk.starts_with("curr")) { data.usbc_a = val; }
    }
    data.usbc_w = data.usbc_v * data.usbc_a;
}

fn parse_cpu_temp(cdata: &serde_json::Map<String, Value>, data: &mut SensorData) {
    for (k, v) in cdata {
        if k == "Adapter" { continue; }
        if let Some(val) = v.as_object().and_then(|m| first_metric(m, "_input")) {
            if k == "Tctl" || k == "Package id 0" || data.cpu_t.is_none() {
                data.cpu_t = Some(val);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_typical_amd_laptop_sensors_json() {
        let sample = serde_json::json!({
            "BAT0-acpi-0": { "in0": { "in0_input": 11.85 }, "power1": { "power1_input": 5.4 } },
            "amdgpu-pci-0400": {
                "vddgfx": { "in0_input": 0.743 },
                "vddnb": { "in1_input": 0.656 },
                "PPT": { "power1_input": 1.0 },
                "edge": { "temp1_input": 37.0 }
            },
            "k10temp-pci-00c3": { "Tctl": { "temp1_input": 39.2 } },
            "nvme-pci-0300": { "Composite": { "temp1_input": 33.5 } }
        });
        let d = parse_sensors_json(Some(&sample), 10.8, 13.3);
        assert!((d.bat_v.unwrap() - 11.85).abs() < 1e-4);
        assert!((d.vddgfx_mv.unwrap() - 743.0).abs() < 1e-3);
        assert!((d.cpu_t.unwrap() - 39.2).abs() < 1e-3);
        assert_eq!(d.temps_other.len(), 1);
    }
}
