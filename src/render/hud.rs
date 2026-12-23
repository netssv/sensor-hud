//! HUD layout orchestrator, bounded viewport, vertical scroll, and animation smoothing.

use crate::config::AppConfig;
use crate::render::dock_backdrop::{compute_dock_layout, draw_card_backdrop, draw_dock_backdrop};
use crate::render::gauges::{compute_voltages_height, draw_voltages};
use crate::render::health::{draw_health_section, HEALTH_H};
use crate::render::network::{compute_network_height, draw_network_section};
use crate::render::power_chart::{draw_power, POWER_H};
use crate::render::primitives::{draw_divider, draw_header, lerp};
use crate::render::procs::{draw_procs_section, PROCS_H};
use crate::render::section_header::{draw_scrollbar, SectionId, SECTION_HDR_H};
use crate::render::sysmon::{draw_sysmon_section, SYSMON_H};
use crate::render::thermals::{draw_thermals, THERMALS_H};
use crate::render::tuning::{compute_tuning_height, draw_tuning_section};
use crate::render::tuning_widgets::{ControlId, HitZone};
use crate::render::voltage_health::{compute_voltage_health_height, draw_voltage_health_section};
use crate::sensors::SensorData;
use crate::sysmon::hub::TelemetrySnapshot;
use crate::theme::theme_by_id;
use crate::tuning::state::TuningState;
use cairo::Context;
use std::f64::consts::TAU;

pub const BASE_W: f64 = 424.0;
pub const MARGIN_X: f64 = 16.0;
pub const MARGIN_Y: f64 = 12.0;
pub const PANEL_W: f64 = 392.0;

#[derive(Clone, Debug, Default)]
pub struct SmoothValues {
    pub bat_v: Option<f64>,
    pub vddgfx_mv: Option<f64>,
    pub vddnb_mv: Option<f64>,
}

pub struct HudRenderer {
    pub smooth: SmoothValues,
    pub phase: f64,
    pub gear_rect: (f64, f64, f64, f64),
    pub hit_zones: Vec<HitZone>,
    pub content_h: f64,
    pub view_h: f64,
    pub max_scroll: f64,
}

impl HudRenderer {
    pub fn new() -> Self {
        Self { smooth: SmoothValues::default(), phase: 0.0, gear_rect: (0.0, 0.0, 0.0, 0.0), hit_zones: Vec::new(), content_h: 0.0, view_h: 0.0, max_scroll: 0.0 }
    }
    pub fn step_animation(&mut self, data: &SensorData, dt: f64) {
        self.phase = (self.phase + dt * 1.8) % TAU;
        Self::smooth_opt(&mut self.smooth.bat_v, data.bat_v);
        Self::smooth_opt(&mut self.smooth.vddgfx_mv, data.vddgfx_mv);
        Self::smooth_opt(&mut self.smooth.vddnb_mv, data.vddnb_mv);
    }
    fn smooth_opt(slot: &mut Option<f64>, target: Option<f64>) {
        if let Some(t) = target { *slot = Some(slot.map(|cur| lerp(cur, t, 0.24)).unwrap_or(t)); }
    }

    pub fn compute_panel_height(cfg: &AppConfig, snap: &TelemetrySnapshot) -> f64 {
        let mut h = 16.0 + 46.0 + 12.0 + compute_voltages_height(cfg, cfg.is_collapsed(SectionId::Voltages.key())) + 16.0;
        if cfg.show_voltage_health {
            h += 12.0 + compute_voltage_health_height(&snap.sensors, cfg.is_collapsed(SectionId::VoltageHealth.key()));
        }
        for (enabled, key, full_h) in [
            (cfg.show_power, SectionId::Power.key(), POWER_H),
            (cfg.show_thermals, SectionId::Thermals.key(), THERMALS_H),
            (cfg.show_sysmon, SectionId::Sysmon.key(), SYSMON_H),
            (cfg.show_procs, SectionId::Procs.key(), PROCS_H),
            (cfg.show_health, SectionId::Health.key(), HEALTH_H),
        ] {
            if enabled {
                h += 12.0 + if cfg.is_collapsed(key) { SECTION_HDR_H } else { full_h };
            }
        }
        if cfg.show_network {
            h += 12.0 + compute_network_height(&snap.network, cfg.network_list_expanded, cfg.is_collapsed(SectionId::Network.key()));
        }
        if cfg.has_any_tuning_control() {
            h += 12.0 + compute_tuning_height(cfg, cfg.is_collapsed(SectionId::Tuning.key()));
        }
        h
    }

    pub fn compute_canvas_size_bounded(cfg: &AppConfig, snap: &TelemetrySnapshot, max_panel_h: Option<f64>) -> (i32, i32) {
        let content_h = Self::compute_panel_height(cfg, snap);
        let ph = max_panel_h.map(|m| content_h.min(m.max(220.0))).unwrap_or(content_h);
        ((BASE_W * cfg.scale).round() as i32, ((ph + MARGIN_Y * 2.0 + 8.0) * cfg.scale).round() as i32)
    }

    pub fn compute_dock_canvas_size_bounded(cfg: &AppConfig, snap: &TelemetrySnapshot, max_panel_h: Option<f64>) -> (i32, i32) {
        let content_h = Self::compute_panel_height(cfg, snap);
        let ph = max_panel_h.map(|m| content_h.min(m.max(220.0))).unwrap_or(content_h);
        let (bw, bh, _, _) = compute_dock_layout(&cfg.dock_edge, PANEL_W, ph);
        ((bw * cfg.scale).round() as i32, (bh * cfg.scale).round() as i32)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self, cr: &Context, snap: &TelemetrySnapshot, cfg: &AppConfig, tuning: &TuningState,
        gear_hover: bool, hover_ctrl: Option<ControlId>, drag_ctrl: Option<ControlId>,
        scroll_y: f64, max_panel_h: Option<f64>,
    ) {
        self.render_with_mode(cr, snap, cfg, tuning, gear_hover, hover_ctrl, drag_ctrl, false, scroll_y, max_panel_h);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_with_mode(
        &mut self, cr: &Context, snap: &TelemetrySnapshot, cfg: &AppConfig, tuning: &TuningState,
        gear_hover: bool, hover_ctrl: Option<ControlId>, drag_ctrl: Option<ControlId>,
        dock_mode: bool, scroll_y: f64, max_panel_h: Option<f64>,
    ) {
        self.hit_zones.clear();
        let data = &snap.sensors;
        let t = theme_by_id(&cfg.theme);
        let op = cfg.opacity;
        let pw = PANEL_W;
        let content_h = Self::compute_panel_height(cfg, snap);
        let view_h = max_panel_h.map(|m| content_h.min(m.max(220.0))).unwrap_or(content_h);
        self.content_h = content_h;
        self.view_h = view_h;
        self.max_scroll = (content_h - view_h).max(0.0);

        let _ = cr.save();
        cr.scale(cfg.scale, cfg.scale);
        let (px, py) = if dock_mode {
            let (bw, bh, dx, dy) = compute_dock_layout(&cfg.dock_edge, pw, view_h);
            draw_dock_backdrop(cr, bw, bh, &cfg.dock_edge, t, op);
            (dx, dy)
        } else {
            draw_card_backdrop(cr, MARGIN_X, MARGIN_Y, pw, view_h, 18.0, t, op);
            (MARGIN_X, MARGIN_Y)
        };

        let (cx0, cw) = (px + 18.0, pw - 36.0);
        let mut cur_y = py + 16.0;
        self.gear_rect = draw_header(cr, cx0, cur_y, cw, self.phase, data, cfg, t, gear_hover);
        cur_y += 46.0;
        draw_divider(cr, cx0, cur_y, cw, t, op);
        let body_y = cur_y + 10.0;
        let body_h = (view_h - (body_y - py) - 12.0).max(40.0);
        let eff_scroll = scroll_y.clamp(0.0, self.max_scroll);

        let _ = cr.save();
        cr.rectangle(px, body_y, pw, body_h);
        cr.clip();
        cr.translate(0.0, -eff_scroll);

        cur_y = body_y + 2.0;
        cur_y += draw_voltages(cr, cx0, cur_y, cw, data, &self.smooth, cfg, cfg.is_collapsed(SectionId::Voltages.key()), hover_ctrl, t, &mut self.hit_zones);

        if cfg.show_voltage_health {
            draw_divider(cr, cx0, cur_y, cw, t, op);
            cur_y += 12.0 + draw_voltage_health_section(cr, cx0, cur_y + 12.0, cw, data, cfg.is_collapsed(SectionId::VoltageHealth.key()), hover_ctrl, t, op, &mut self.hit_zones);
        }
        if cfg.show_power {
            draw_divider(cr, cx0, cur_y, cw, t, op);
            cur_y += 12.0 + draw_power(cr, cx0, cur_y + 12.0, cw, data, cfg.is_collapsed(SectionId::Power.key()), hover_ctrl, t, op, &mut self.hit_zones);
        }
        if cfg.show_thermals {
            draw_divider(cr, cx0, cur_y, cw, t, op);
            cur_y += 12.0 + draw_thermals(cr, cx0, cur_y + 12.0, cw, data, cfg.max_temp_c as f64, cfg.is_collapsed(SectionId::Thermals.key()), hover_ctrl, t, op, &mut self.hit_zones);
        }
        if cfg.show_sysmon {
            draw_divider(cr, cx0, cur_y, cw, t, op);
            cur_y += 12.0 + draw_sysmon_section(cr, cx0, cur_y + 12.0, cw, &snap.metrics, cfg.is_collapsed(SectionId::Sysmon.key()), hover_ctrl, t, op, &mut self.hit_zones);
        }
        if cfg.show_procs {
            draw_divider(cr, cx0, cur_y, cw, t, op);
            cur_y += 12.0 + draw_procs_section(cr, cx0, cur_y + 12.0, cw, &snap.procs, cfg.is_collapsed(SectionId::Procs.key()), hover_ctrl, t, op, &mut self.hit_zones);
        }
        if cfg.show_health {
            draw_divider(cr, cx0, cur_y, cw, t, op);
            cur_y += 12.0 + draw_health_section(cr, cx0, cur_y + 12.0, cw, &snap.health, cfg.is_collapsed(SectionId::Health.key()), hover_ctrl, t, op, &mut self.hit_zones);
        }
        if cfg.show_network {
            draw_divider(cr, cx0, cur_y, cw, t, op);
            cur_y += 12.0 + draw_network_section(cr, cx0, cur_y + 12.0, cw, &snap.network, cfg.network_list_expanded, cfg.is_collapsed(SectionId::Network.key()), hover_ctrl, t, op, &mut self.hit_zones);
        }
        if cfg.has_any_tuning_control() {
            draw_divider(cr, cx0, cur_y, cw, t, op);
            draw_tuning_section(cr, cx0, cur_y + 12.0, cw, cfg, tuning, cfg.is_collapsed(SectionId::Tuning.key()), hover_ctrl, drag_ctrl, t, &mut self.hit_zones);
        }
        let _ = cr.restore();

        let body_bot = body_y + body_h;
        self.hit_zones.retain_mut(|z| {
            let y1 = (z.rect.1 - eff_scroll).max(body_y);
            let y2 = (z.rect.1 - eff_scroll + z.rect.3).min(body_bot);
            z.rect.1 = y1;
            z.rect.3 = y2 - y1;
            z.rect.3 >= 4.0
        });
        if self.max_scroll > 0.5 {
            draw_scrollbar(cr, px, pw, body_y + 2.0, body_h - 4.0, eff_scroll, content_h - (body_y - py) - 12.0, body_h, t, op);
        }
        let _ = cr.restore();
    }
}
