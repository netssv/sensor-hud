//! Fine-Tuning HUD section layout and control orchestration.

use crate::config::AppConfig;
use crate::render::section_header::{draw_section_header, SectionId, SECTION_HDR_H};
use crate::render::tuning_extra::{draw_extra_toggles, draw_gaming_controls, extra_toggle_count, gaming_controls_height};
use crate::render::tuning_segmented::draw_segmented_bar;
use crate::render::tuning_widgets::{draw_tactile_slider, draw_toggle_row, ControlId, HitZone, SliderView};
use crate::theme::ThemePalette;
use crate::tuning::state::{GpuMode, PowerProfile, TuningState};
use cairo::Context;

const HEADER_H: f64 = 28.0;
const SEG_H: f64 = 48.0;
const SLIDER_H: f64 = 44.0;
const TOGGLE_H: f64 = 30.0;
const ROW_GAP: f64 = 6.0;

pub fn compute_tuning_height(cfg: &AppConfig, collapsed: bool) -> f64 {
    if !cfg.has_any_tuning_control() {
        return 0.0;
    }
    if collapsed {
        return SECTION_HDR_H;
    }
    let rows = [
        (cfg.tune_show_power_profile, SEG_H),
        (cfg.tune_show_thermal_limit, SLIDER_H),
        (cfg.tune_show_battery_care, TOGGLE_H),
        (cfg.tune_show_brightness, SLIDER_H),
        (cfg.tune_show_cpu_cap, SLIDER_H),
        (cfg.tune_show_cpu_boost, TOGGLE_H),
        (cfg.tune_show_gpu_mode, SEG_H),
    ];
    let mut h = HEADER_H;
    let mut count = 0;
    for (enabled, rh) in rows {
        if enabled {
            h += rh + ROW_GAP;
            count += 1;
        }
    }
    let extra_cnt = extra_toggle_count(cfg);
    h += extra_cnt as f64 * (TOGGLE_H + ROW_GAP);
    count += extra_cnt;
    let game_h = gaming_controls_height(cfg);
    if game_h > 0.0 {
        h += game_h;
        count += 1;
    }
    if count > 0 { h - ROW_GAP } else { 0.0 }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_tuning_section(
    cr: &Context,
    x: f64,
    y: f64,
    w: f64,
    cfg: &AppConfig,
    tuning: &TuningState,
    collapsed: bool,
    hover: Option<ControlId>,
    drag: Option<ControlId>,
    t: &ThemePalette,
    hits: &mut Vec<HitZone>,
) {
    let op = cfg.opacity;
    let (sum, sum_col) = if tuning.thermal_throttling {
        ("PROTECCIÓN TÉRMICA".to_string(), t.danger)
    } else if tuning.gaming.active {
        (format!("LUNA · {}°C", cfg.max_temp_c.max(82)), t.primary)
    } else if tuning.powersave.active {
        (format!("Ahorro · Eco · {}°C", cfg.max_temp_c), t.secondary)
    } else {
        let p = match tuning.power_profile {
            PowerProfile::PowerSaver => "Ahorro",
            PowerProfile::Balanced => "Balance",
            PowerProfile::Performance => "Máx",
        };
        (format!("{p} · {}°C", cfg.max_temp_c), t.text_mid)
    };
    let hy = draw_section_header(
        cr, x, y, w, SectionId::Tuning, "FINE TUNING",
        &sum, sum_col, collapsed, hover, t, op, hits,
    );
    if collapsed {
        return;
    }

    let mut cy = y + hy.max(HEADER_H - 4.0) + 4.0;

    if cfg.tune_show_power_profile {
        let items = [
            ("Ahorro", ControlId::PowerProfileSeg(PowerProfile::PowerSaver), t.secondary),
            ("Balance", ControlId::PowerProfileSeg(PowerProfile::Balanced), t.tertiary),
            ("Máx", ControlId::PowerProfileSeg(PowerProfile::Performance), t.primary),
            ("Luna", ControlId::LunaProfileSeg, t.primary),
        ];
        let active_idx = if tuning.gaming.active { 3 } else { tuning.power_profile.index() };
        draw_segmented_bar(cr, x, cy, w, "Perfil de Energía", items, active_idx, hover, t, op, hits);
        cy += SEG_H + ROW_GAP;
    }

    cy = draw_gaming_controls(cr, x, cy, w, cfg, tuning, hover, t, hits);

    if cfg.tune_show_thermal_limit {
        let badge = if tuning.thermal_throttling {
            Some(("ACTIVA", t.danger))
        } else if tuning.gaming.active && cfg.max_temp_c < 82 {
            Some(("LUNA 82°C", t.primary))
        } else if cfg.thermal_guard_enabled {
            Some(("GUARDIA", t.secondary))
        } else {
            None
        };
        let accent = if tuning.thermal_throttling { t.danger } else { t.primary };
        let val = format!("{}°C", cfg.max_temp_c);
        let view = SliderView {
            id: ControlId::ThermalLimitSlider,
            title: "Límite de Calor",
            value_text: &val,
            frac: (cfg.max_temp_c as f64 - 55.0) / 40.0,
            accent,
            badge,
            active: hover == Some(ControlId::ThermalLimitSlider) || drag == Some(ControlId::ThermalLimitSlider),
        };
        draw_tactile_slider(cr, x, cy, w, view, t, op, hits);
        cy += SLIDER_H + ROW_GAP;
    }

    if cfg.tune_show_battery_care {
        let sub = if tuning.battery_care_supported { "80%" } else { "N/D" };
        let hov = hover == Some(ControlId::BatteryCareToggle);
        draw_toggle_row(cr, x, cy, w, ControlId::BatteryCareToggle, "Cuidado Batería", sub, tuning.battery_care, hov, t, op, hits);
        cy += TOGGLE_H + ROW_GAP;
    }

    if cfg.tune_show_brightness {
        let val = format!("{:.0}%", tuning.brightness_pct);
        let view = SliderView {
            id: ControlId::BrightnessSlider,
            title: "Brillo Pantalla",
            value_text: &val,
            frac: (tuning.brightness_pct - 5.0) / 95.0,
            accent: t.tertiary,
            badge: None,
            active: hover == Some(ControlId::BrightnessSlider) || drag == Some(ControlId::BrightnessSlider),
        };
        draw_tactile_slider(cr, x, cy, w, view, t, op, hits);
        cy += SLIDER_H + ROW_GAP;
    }

    if cfg.tune_show_cpu_cap {
        let span = (tuning.cpu_max_hw_khz.saturating_sub(tuning.cpu_min_khz)).max(1) as f64;
        let val = format!("{:.1} GHz", tuning.cpu_cap_khz as f64 / 1_000_000.0);
        let view = SliderView {
            id: ControlId::CpuCapSlider,
            title: "Techo CPU",
            value_text: &val,
            frac: (tuning.cpu_cap_khz.saturating_sub(tuning.cpu_min_khz) as f64) / span,
            accent: t.primary,
            badge: None,
            active: hover == Some(ControlId::CpuCapSlider) || drag == Some(ControlId::CpuCapSlider),
        };
        draw_tactile_slider(cr, x, cy, w, view, t, op, hits);
        cy += SLIDER_H + ROW_GAP;
    }

    if cfg.tune_show_cpu_boost {
        let hov = hover == Some(ControlId::CpuBoostToggle);
        draw_toggle_row(cr, x, cy, w, ControlId::CpuBoostToggle, "CPU Turbo Boost", "AMD", tuning.cpu_boost, hov, t, op, hits);
        cy += TOGGLE_H + ROW_GAP;
    }

    if cfg.tune_show_gpu_mode {
        let items = [
            ("Bajo", ControlId::GpuModeSeg(GpuMode::Low), t.secondary),
            ("Auto", ControlId::GpuModeSeg(GpuMode::Auto), t.tertiary),
            ("Alto", ControlId::GpuModeSeg(GpuMode::High), t.primary),
        ];
        draw_segmented_bar(cr, x, cy, w, "Modo GPU", items, tuning.gpu_mode.index(), hover, t, op, hits);
        cy += SEG_H + ROW_GAP;
    }

    draw_extra_toggles(cr, x, cy, w, cfg, tuning, hover, t, hits);
}
