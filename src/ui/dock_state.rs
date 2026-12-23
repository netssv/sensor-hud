//! Dock state machine and frame-stepping logic for reveal, hold, and auto-hide.

use crate::config::AppConfig;
use crate::ui::dock_math::{step_toward, DockPhase, EdgePressure};
use std::time::{Duration, Instant};

pub struct DockInner {
    pub phase: DockPhase,
    pub progress: f64,
    pub pressure: EdgePressure,
    pub edge_hovered: bool,
    pub at_outer_edge: bool,
    pub dock_hovered: bool,
    pub leave_since: Option<Instant>,
    pub keep_open_until: Option<Instant>,
    pub preview_until: Option<Instant>,
    pub last_ratio: f64,
    pub opened_by_toggle: bool,
    pub entered_since_open: bool,
    pub edge_suppressed: bool,
    pub handoff_fading: bool,
    pub edge_alpha: f64,
}

impl Default for DockInner {
    fn default() -> Self {
        Self {
            phase: DockPhase::Hidden, progress: 0.0, pressure: EdgePressure::default(),
            edge_hovered: false, at_outer_edge: false, dock_hovered: false,
            leave_since: None, keep_open_until: None, preview_until: None,
            last_ratio: 0.0, opened_by_toggle: false, entered_since_open: false,
            edge_suppressed: false, handoff_fading: false, edge_alpha: 0.0,
        }
    }
}

pub fn should_suppress_edge(cfg: &AppConfig, hud_covered: bool) -> bool {
    cfg.dock_enabled && cfg.dock_keep_desktop_widget && !hud_covered
}

#[derive(Default)]
pub struct StepOutcome {
    pub show_dock: bool,
    pub hide_edge: bool,
    pub redraw_dock: bool,
    pub hide_dock_show_edge: bool,
    pub show_edge_strip: bool,
    pub hide_edge_only: bool,
    pub redraw_edge: bool,
    pub sync_topbar: Option<bool>,
}

pub fn step_dock_inner(d: &mut DockInner, cfg: &AppConfig, locked: bool, dt_ms: f64) -> StepOutcome {
    let mut out = StepOutcome::default();
    let now = Instant::now();
    if let Some(until) = d.preview_until {
        if now >= until {
            d.preview_until = None;
            out.redraw_edge = true;
            if d.edge_suppressed {
                out.hide_edge_only = true;
            }
        }
    }
    match d.phase {
        DockPhase::Hidden => {
            if d.edge_suppressed {
                d.pressure.reset();
                d.last_ratio = 0.0;
                d.edge_hovered = false;
                d.at_outer_edge = false;
            } else {
                let (hov, outer) = (d.edge_hovered, d.at_outer_edge);
                let ratio = d.pressure.tick(dt_ms, hov, outer, cfg.dock_force);
                if (ratio - d.last_ratio).abs() > 0.015 {
                    d.last_ratio = ratio;
                    out.redraw_edge = true;
                }
                if ratio >= 1.0 {
                    d.phase = DockPhase::Revealing;
                    d.opened_by_toggle = false;
                    d.entered_since_open = false;
                    d.keep_open_until = Some(now + Duration::from_millis(900));
                    d.leave_since = None;
                    out.show_dock = true;
                    out.hide_edge = d.preview_until.is_none();
                    if out.hide_edge { d.edge_alpha = 0.0; }
                    out.sync_topbar = Some(true);
                }
            }
        }
        DockPhase::Revealing => {
            d.progress = (d.progress + dt_ms / 165.0).min(1.0);
            if d.progress >= 1.0 {
                d.phase = DockPhase::Visible;
            }
            out.redraw_dock = true;
        }
        DockPhase::Visible => {
            let can_auto = !d.opened_by_toggle || d.entered_since_open;
            let keep_done = d.keep_open_until.map(|t| now >= t).unwrap_or(true);
            let delay = Duration::from_millis(cfg.dock_hide_delay_ms as u64);
            let leave_done = d.leave_since.map(|t| now.duration_since(t) >= delay).unwrap_or(false);
            if can_auto && !locked && !d.dock_hovered && keep_done && leave_done {
                d.phase = DockPhase::Hiding;
            }
        }
        DockPhase::Hiding => {
            if (d.dock_hovered || locked) && !d.handoff_fading && !d.edge_suppressed {
                d.phase = DockPhase::Revealing;
            } else {
                d.progress = (d.progress - dt_ms / 150.0).max(0.0);
                out.redraw_dock = true;
                if d.progress <= 0.0 {
                    d.phase = DockPhase::Hidden;
                    d.opened_by_toggle = false;
                    d.handoff_fading = false;
                    d.pressure.reset();
                    d.last_ratio = 0.0;
                    out.hide_dock_show_edge = true;
                    out.redraw_edge = true;
                    out.sync_topbar = Some(false);
                }
            }
        }
    }
    let edge_target = if (!d.edge_suppressed && d.phase == DockPhase::Hidden) || d.preview_until.is_some() {
        1.0
    } else {
        0.0
    };
    let prev_edge = d.edge_alpha;
    let next_edge = step_toward(prev_edge, edge_target, dt_ms / 220.0);
    d.edge_alpha = next_edge;
    if prev_edge <= 0.001 && next_edge > 0.001 {
        out.show_edge_strip = true;
    }
    if (next_edge - prev_edge).abs() > 1e-4 {
        out.redraw_edge = true;
    }
    if next_edge <= 0.001 && edge_target == 0.0 && prev_edge > 0.001 {
        out.hide_edge_only = true;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suppressed_edge_blocks_dock_reveal() {
        let cfg = AppConfig::default();
        let mut inner = DockInner {
            edge_suppressed: true,
            edge_hovered: true,
            at_outer_edge: true,
            ..DockInner::default()
        };
        let out = step_dock_inner(&mut inner, &cfg, false, 500.0);
        assert_eq!(inner.phase, DockPhase::Hidden);
        assert!(!out.show_dock);
        assert!(!inner.edge_hovered);
    }

    #[test]
    fn suppressed_edge_hides_expired_preview() {
        let cfg = AppConfig::default();
        let mut inner = DockInner {
            edge_suppressed: true,
            preview_until: Some(Instant::now() - Duration::from_millis(10)),
            ..DockInner::default()
        };
        let out = step_dock_inner(&mut inner, &cfg, false, 20.0);
        assert!(out.hide_edge_only || !inner.edge_suppressed || inner.edge_alpha == 0.0);
        assert!(out.redraw_edge);
    }

    #[test]
    fn edge_alpha_fades_smoothly_on_suppression_change() {
        let cfg = AppConfig::default();
        let mut inner = DockInner { edge_suppressed: false, ..DockInner::default() };
        let out1 = step_dock_inner(&mut inner, &cfg, false, 55.0);
        assert!(out1.show_edge_strip);
        assert!(inner.edge_alpha > 0.2 && inner.edge_alpha < 0.3);

        inner.edge_suppressed = true;
        let out2 = step_dock_inner(&mut inner, &cfg, false, 110.0);
        assert!(out2.redraw_edge);
        assert!(inner.edge_alpha < 0.01);
        assert!(out2.hide_edge_only);
    }

    #[test]
    fn suppresses_edge_unless_hud_is_covered() {
        let cfg = AppConfig::default();
        assert!(should_suppress_edge(&cfg, false));
        assert!(!should_suppress_edge(&cfg, true));
    }
}
