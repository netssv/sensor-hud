//! Pointer click and slider drag interactions for HUD fine-tuning controls and log viewer.

use crate::config::{save_config, AppConfig};
use crate::render::section_header::SectionId;
use crate::render::tuning_widgets::{ControlId, HitZone};
use crate::tuning::backend::{
    apply_battery_care, apply_brightness, apply_cpu_boost, apply_cpu_cap_khz, apply_gpu_mode,
};
use crate::tuning::desktop_backend::{
    apply_bluetooth, apply_ideapad_flag, apply_mic_mute, apply_night_light,
};
use crate::tuning::gaming::GamingAction;
use crate::tuning::state::{PowerProfile, TuningState};
use crate::tuning::sysfs::frac_to_cpu_khz;
use crate::ui::window_geometry::hit_test;
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct DragState {
    pub id: ControlId,
    pub track_x: f64,
    pub track_w: f64,
    pub last_live_apply: Instant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PressAction {
    Ignored,
    Handled,
    OpenLogViewer,
    ToggleCaffeinate,
    SelectPowerProfile(PowerProfile),
    Gaming(GamingAction),
    ToggleSection(SectionId),
    ResetVoltagePeaks,
    NetworkRescan,
    NetworkToggleExpand,
    NetworkConnect(usize),
}

fn update_slider_from_x(id: ControlId, lx: f64, track_x: f64, track_w: f64, cfg: &mut AppConfig, tuning: &mut TuningState) {
    let frac = ((lx - track_x) / track_w.max(1.0)).clamp(0.0, 1.0);
    match id {
        ControlId::ThermalLimitSlider => cfg.max_temp_c = (55.0 + frac * 40.0).round().clamp(55.0, 95.0) as u32,
        ControlId::BrightnessSlider => tuning.brightness_pct = (5.0 + frac * 95.0).round().clamp(5.0, 100.0),
        ControlId::CpuCapSlider => tuning.cpu_cap_khz = frac_to_cpu_khz(frac, tuning.cpu_min_khz, tuning.cpu_max_hw_khz),
        _ => {}
    }
}

pub fn handle_button_press(
    lx: f64, ly: f64, zones: &[HitZone], cfg: &mut AppConfig, tuning: &mut TuningState, drag: &mut Option<DragState>,
) -> PressAction {
    let Some(zone) = hit_test(zones, lx, ly) else { return PressAction::Ignored; };
    match zone.id {
        ControlId::OpenLogViewer => return PressAction::OpenLogViewer,
        ControlId::CaffeinateToggle => return PressAction::ToggleCaffeinate,
        ControlId::LunaProfileSeg => return PressAction::Gaming(GamingAction::ActivateLuna),
        ControlId::WifiPowerSaveToggle => return PressAction::Gaming(GamingAction::ToggleWifiPs),
        ControlId::ColorProfileToggle => return PressAction::Gaming(GamingAction::ToggleColor),
        ControlId::LaunchLunaAction => return PressAction::Gaming(GamingAction::LaunchLuna),
        ControlId::ToggleSection(sec) => return PressAction::ToggleSection(sec),
        ControlId::ResetVoltagePeaks => return PressAction::ResetVoltagePeaks,
        ControlId::NetworkRescan => return PressAction::NetworkRescan,
        ControlId::NetworkToggleExpand => return PressAction::NetworkToggleExpand,
        ControlId::NetworkConnect(idx) => return PressAction::NetworkConnect(idx),
        ControlId::PowerProfileSeg(p) => return PressAction::SelectPowerProfile(p),
        ControlId::GpuModeSeg(m) => {
            if let Some(path) = tuning.gpu_dpm_path.clone() {
                tuning.gpu_mode = m;
                apply_gpu_mode(path, m);
            }
        }
        ControlId::BatteryCareToggle => {
            if tuning.battery_care_supported {
                tuning.battery_care = !tuning.battery_care;
                apply_battery_care(tuning.battery_care);
            }
        }
        ControlId::CpuBoostToggle => {
            if tuning.cpu_boost_supported {
                tuning.cpu_boost = !tuning.cpu_boost;
                apply_cpu_boost(tuning.cpu_boost);
            }
        }
        ControlId::NightLightToggle => {
            tuning.extra.night_light = !tuning.extra.night_light;
            apply_night_light(tuning.extra.night_light);
        }
        ControlId::MicMuteToggle => {
            tuning.extra.mic_muted = !tuning.extra.mic_muted;
            apply_mic_mute(tuning.extra.mic_muted);
        }
        ControlId::BluetoothToggle => {
            tuning.extra.bluetooth_on = !tuning.extra.bluetooth_on;
            apply_bluetooth(tuning.extra.bluetooth_on);
        }
        ControlId::FnLockToggle => {
            if tuning.extra.ideapad_supported {
                tuning.extra.fn_lock = !tuning.extra.fn_lock;
                apply_ideapad_flag("fn_lock", tuning.extra.fn_lock);
            }
        }
        ControlId::UsbChargingToggle => {
            if tuning.extra.ideapad_supported {
                tuning.extra.usb_charging = !tuning.extra.usb_charging;
                apply_ideapad_flag("usb_charging", tuning.extra.usb_charging);
            }
        }
        ControlId::CameraPowerToggle => {
            if tuning.extra.ideapad_supported {
                tuning.extra.camera_power = !tuning.extra.camera_power;
                apply_ideapad_flag("camera_power", tuning.extra.camera_power);
            }
        }
        ControlId::ThermalLimitSlider | ControlId::BrightnessSlider | ControlId::CpuCapSlider => {
            update_slider_from_x(zone.id, lx, zone.track_x, zone.track_w, cfg, tuning);
            *drag = Some(DragState { id: zone.id, track_x: zone.track_x, track_w: zone.track_w, last_live_apply: Instant::now() - Duration::from_millis(120) });
        }
    }
    PressAction::Handled
}

pub fn handle_drag_motion(lx: f64, cfg: &mut AppConfig, tuning: &mut TuningState, drag: &mut Option<DragState>) -> bool {
    let Some(d) = drag.as_mut() else { return false; };
    update_slider_from_x(d.id, lx, d.track_x, d.track_w, cfg, tuning);
    if d.id == ControlId::BrightnessSlider && d.last_live_apply.elapsed() >= Duration::from_millis(90) {
        if let Some(dev) = tuning.backlight_dev.clone() {
            apply_brightness(dev, tuning.backlight_max, tuning.brightness_pct);
            d.last_live_apply = Instant::now();
        }
    }
    true
}

pub fn handle_button_release(cfg: &AppConfig, tuning: &TuningState, drag: &mut Option<DragState>) -> bool {
    let Some(d) = drag.take() else { return false; };
    match d.id {
        ControlId::ThermalLimitSlider => save_config(cfg),
        ControlId::BrightnessSlider => if let Some(dev) = tuning.backlight_dev.clone() { apply_brightness(dev, tuning.backlight_max, tuning.brightness_pct); },
        ControlId::CpuCapSlider => if tuning.cpu_cap_supported { apply_cpu_cap_khz(tuning.cpu_cap_khz); },
        _ => {}
    }
    true
}

pub fn handle_network_press(
    act: PressAction,
    cfg: &mut AppConfig,
    snap: &mut crate::sysmon::hub::TelemetrySnapshot,
    worker: &crate::sysmon::worker::TelemetryWorker,
    req: crate::sysmon::worker::PollRequest,
    layout_dirty: &mut bool,
) {
    match act {
        PressAction::NetworkRescan => {
            snap.network.status_msg = Some("Escaneando redes...".into());
            worker.request_rescan_network(req);
        }
        PressAction::NetworkToggleExpand => {
            cfg.network_list_expanded = !cfg.network_list_expanded;
            save_config(cfg);
            *layout_dirty = true;
            worker.request_poll(req);
        }
        PressAction::NetworkConnect(idx) => {
            if let Some(net) = snap.network.networks.get(idx).cloned() {
                snap.network.status_msg = Some(format!("Conectando a {}...", net.ssid));
                worker.request_connect_network(req, net.ssid, net.bssid);
            }
        }
        _ => {}
    }
}
