//! Hardware telemetry collector reading `sensors -j` and `/sys/class/power_supply/BAT0`.

pub use crate::sensors_parse::SensorData;
use crate::sensors_consumers::collect_power_consumers;
use crate::sensors_parse::parse_sensors_json;
use crate::sensors_voltage::VoltageTracker;
use serde_json::Value;
use std::collections::VecDeque;
use std::fs;
use std::process::{Command, Stdio};

pub const MAX_HISTORY: usize = 60;

pub struct SensorCollector {
    pub bat_hist: VecDeque<f64>,
    pub gpu_hist: VecDeque<f64>,
    voltage_tracker: VoltageTracker,
}

fn read_sys_str(path: &str) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

impl SensorCollector {
    pub fn new() -> Self {
        Self {
            bat_hist: VecDeque::with_capacity(MAX_HISTORY),
            gpu_hist: VecDeque::with_capacity(MAX_HISTORY),
            voltage_tracker: VoltageTracker::new(),
        }
    }

    pub fn reset_voltage_peaks(&mut self) {
        self.voltage_tracker.reset_peaks();
    }

    pub fn poll(&mut self) -> SensorData {
        let raw = Command::new("sensors")
            .arg("-j")
            .stderr(Stdio::null())
            .output()
            .ok()
            .and_then(|o| serde_json::from_slice::<Value>(&o.stdout).ok());

        let mut design_v = 11.31;
        let (mut min_v, mut max_v) = (10.8, 13.3);
        if let Some(s) = read_sys_str("/sys/class/power_supply/BAT0/voltage_min_design") {
            if let Ok(uv) = s.parse::<f64>() {
                let v = uv / 1e6;
                if v > 3.0 {
                    design_v = v;
                    min_v = (v - 0.5).max(0.0);
                    max_v = v * 1.18;
                }
            }
        }
        let design_wh = read_sys_str("/sys/class/power_supply/BAT0/energy_full_design")
            .and_then(|s| s.parse::<f64>().ok())
            .map(|uw| uw / 1e6)
            .unwrap_or(47.0);

        let mut data = parse_sensors_json(raw.as_ref(), min_v, max_v);
        if let Some(cap) = read_sys_str("/sys/class/power_supply/BAT0/capacity") {
            data.bat_cap = cap.parse::<u32>().ok();
        }
        if let Some(status) = read_sys_str("/sys/class/power_supply/BAT0/status") {
            data.bat_status = status;
        }
        data.power_extra = crate::sensors_power::collect_power_extra();
        data.voltage_report = self.voltage_tracker.evaluate(
            data.bat_v,
            data.bat_w,
            &data.bat_status,
            design_v,
            design_wh,
            data.vddgfx_mv,
            data.vddnb_mv,
            data.usbc_v,
        );
        data.consumers = collect_power_consumers(
            data.bat_w,
            data.gpu_ppt_w,
            data.vddgfx_mv,
            data.vddnb_mv,
            data.power_extra.ac_online,
        );

        if let Some(bw) = data.bat_w {
            if self.bat_hist.len() == MAX_HISTORY {
                self.bat_hist.pop_front();
            }
            self.bat_hist.push_back(bw);
        }
        if let Some(gw) = data.gpu_ppt_w {
            if self.gpu_hist.len() == MAX_HISTORY {
                self.gpu_hist.pop_front();
            }
            self.gpu_hist.push_back(gw);
        }

        data.bat_hist = self.bat_hist.iter().copied().collect();
        data.gpu_hist = self.gpu_hist.iter().copied().collect();
        data
    }
}
