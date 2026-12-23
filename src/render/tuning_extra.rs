//! Additional desktop and safe Lenovo ACPI toggle controls for Fine Tuning.

use crate::config::AppConfig;
use crate::render::primitives::rounded_rect;
use crate::render::tuning_widgets::{draw_toggle_row, ControlId, HitZone};
use crate::theme::ThemePalette;
use crate::tuning::state::TuningState;
use cairo::{Context, FontSlant, FontWeight};

pub const TOGGLE_H: f64 = 30.0;
pub const ACTION_H: f64 = 30.0;
pub const ROW_GAP: f64 = 6.0;

pub fn gaming_controls_height(cfg: &AppConfig) -> f64 {
    let cnt = [cfg.tune_show_launch_luna, cfg.tune_show_wifi_powersave]
        .into_iter()
        .filter(|&v| v)
        .count();
    (cnt + 1) as f64 * (ACTION_H + ROW_GAP)
}

#[allow(clippy::too_many_arguments)]
fn draw_action_button_row(
    cr: &Context,
    x: f64,
    y: f64,
    w: f64,
    id: ControlId,
    title: &str,
    badge: &str,
    badge_ready: bool,
    hover: bool,
    t: &ThemePalette,
    opacity: f64,
    hits: &mut Vec<HitZone>,
) {
    let bh = 26.0;
    rounded_rect(cr, x, y, w, bh, 7.0);
    let bg_alpha = if hover { 0.92 } else { 0.72 };
    cr.set_source_rgba(t.card_bg.0, t.card_bg.1, t.card_bg.2, bg_alpha * opacity);
    let _ = cr.fill_preserve();
    cr.set_source_rgba(t.border.0, t.border.1, t.border.2, t.border.3 * opacity);
    cr.set_line_width(1.0);
    let _ = cr.stroke();

    cr.select_font_face("Adwaita Sans", FontSlant::Normal, FontWeight::Bold);
    cr.set_font_size(10.6);
    cr.set_source_rgba(t.text_hi.0, t.text_hi.1, t.text_hi.2, 0.98 * opacity);
    cr.move_to(x + 10.0, y + 17.0);
    let _ = cr.show_text(title);

    cr.select_font_face("Adwaita Mono", FontSlant::Normal, FontWeight::Bold);
    cr.set_font_size(9.6);
    if let Ok(ext) = cr.text_extents(badge) {
        let bw = ext.width() + 12.0;
        let bx = x + w - bw - 6.0;
        let bcol = if badge_ready { t.secondary } else { t.text_lo };
        rounded_rect(cr, bx, y + 5.0, bw, 16.0, 5.0);
        cr.set_source_rgba(bcol.0, bcol.1, bcol.2, 0.16 * opacity);
        let _ = cr.fill();
        cr.set_source_rgba(bcol.0, bcol.1, bcol.2, 0.96 * opacity);
        cr.move_to(bx + 6.0, y + 16.2);
        let _ = cr.show_text(badge);
    }

    hits.push(HitZone { id, rect: (x, y, w, bh), track_x: x, track_w: w });
}

#[allow(clippy::too_many_arguments)]
pub fn draw_gaming_controls(
    cr: &Context,
    x: f64,
    mut cy: f64,
    w: f64,
    cfg: &AppConfig,
    tuning: &TuningState,
    hover: Option<ControlId>,
    t: &ThemePalette,
    hits: &mut Vec<HitZone>,
) -> f64 {
    let op = cfg.opacity;
    if cfg.tune_show_launch_luna {
        let (badge, ready) = if tuning.gaming.vaapi_h264_ready {
            ("VA-API", true)
        } else {
            ("Chrome", false)
        };
        draw_action_button_row(
            cr, x, cy, w, ControlId::LaunchLunaAction, "Abrir Amazon Luna", badge,
            ready, hover == Some(ControlId::LaunchLunaAction), t, op, hits,
        );
        cy += ACTION_H + ROW_GAP;
    }
    if cfg.tune_show_wifi_powersave {
        let sub = if tuning.gaming.wifi_iface.is_none() {
            "N/D"
        } else if tuning.gaming.wifi_powersave {
            "On · Ahorro"
        } else {
            "Off · Baja lat."
        };
        draw_toggle_row(
            cr, x, cy, w, ControlId::WifiPowerSaveToggle, "Wi-Fi Powersave", sub,
            tuning.gaming.wifi_powersave, hover == Some(ControlId::WifiPowerSaveToggle), t, op, hits,
        );
        cy += TOGGLE_H + ROW_GAP;
    }
    let sub = if tuning.gaming.color_luna { "Luna · TN" } else { "Normal" };
    draw_toggle_row(
        cr, x, cy, w, ControlId::ColorProfileToggle, "Perfil de Color", sub,
        tuning.gaming.color_luna, hover == Some(ControlId::ColorProfileToggle), t, op, hits,
    );
    cy += TOGGLE_H + ROW_GAP;
    cy
}

pub fn extra_toggle_count(cfg: &AppConfig) -> usize {
    [
        cfg.tune_show_caffeinate,
        cfg.tune_show_night_light,
        cfg.tune_show_mic_mute,
        cfg.tune_show_bluetooth,
        cfg.tune_show_fn_lock,
        cfg.tune_show_usb_charging,
        cfg.tune_show_camera_power,
    ]
    .into_iter()
    .filter(|&v| v)
    .count()
}

#[allow(clippy::too_many_arguments)]
pub fn draw_extra_toggles(
    cr: &Context,
    x: f64,
    mut cy: f64,
    w: f64,
    cfg: &AppConfig,
    tuning: &TuningState,
    hover: Option<ControlId>,
    t: &ThemePalette,
    hits: &mut Vec<HitZone>,
) {
    let op = cfg.opacity;
    let ex = &tuning.extra;
    let rows = [
        (cfg.tune_show_caffeinate, ControlId::CaffeinateToggle, "Modo Café", "No suspender", ex.caffeinate),
        (cfg.tune_show_night_light, ControlId::NightLightToggle, "Luz Nocturna", "GNOME", ex.night_light),
        (cfg.tune_show_mic_mute, ControlId::MicMuteToggle, "Silenciar Mic", "Audio", ex.mic_muted),
        (cfg.tune_show_bluetooth, ControlId::BluetoothToggle, "Bluetooth", "Radio", ex.bluetooth_on),
        (cfg.tune_show_fn_lock, ControlId::FnLockToggle, "Bloqueo Fn", if ex.ideapad_supported { "Lenovo" } else { "N/D" }, ex.fn_lock),
        (cfg.tune_show_usb_charging, ControlId::UsbChargingToggle, "Carga USB", if ex.ideapad_supported { "Reposo" } else { "N/D" }, ex.usb_charging),
        (cfg.tune_show_camera_power, ControlId::CameraPowerToggle, "Cámara", if ex.ideapad_supported { "ACPI" } else { "N/D" }, ex.camera_power),
    ];

    for (enabled, id, title, sub, val) in rows {
        if enabled {
            draw_toggle_row(cr, x, cy, w, id, title, sub, val, hover == Some(id), t, op, hits);
            cy += TOGGLE_H + ROW_GAP;
        }
    }
}
