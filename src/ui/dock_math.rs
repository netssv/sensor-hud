//! Pure geometry, slide easing, and push-force physics for the edge Slider Dock.

use crate::config::AppConfig;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockEdge {
    Right,
    Left,
    Top,
    Bottom,
}

impl DockEdge {
    pub fn from_str(s: &str) -> Self {
        match s {
            "left" => Self::Left,
            "top" => Self::Top,
            "bottom" => Self::Bottom,
            _ => Self::Right,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockPhase {
    Hidden,
    Revealing,
    Visible,
    Hiding,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RectI32 {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

pub fn compute_edge_rect(mon: RectI32, workarea: RectI32, cfg: &AppConfig) -> RectI32 {
    let thick = cfg.dock_trigger_px.clamp(3, 24) as i32;
    let size_pct = cfg.dock_area_size_pct.clamp(15, 100) as i32;
    let pos_pct = cfg.dock_area_pos_pct.clamp(0, 100) as i32;

    let vh = (workarea.h * size_pct / 100).clamp(40, workarea.h.max(40));
    let vy = workarea.y + (workarea.h - vh).max(0) * pos_pct / 100;
    let hw = (workarea.w * size_pct / 100).clamp(60, workarea.w.max(60));
    let hx = workarea.x + (workarea.w - hw).max(0) * pos_pct / 100;

    match DockEdge::from_str(&cfg.dock_edge) {
        DockEdge::Right => RectI32 { x: mon.x + mon.w - thick, y: vy, w: thick, h: vh },
        DockEdge::Left => RectI32 { x: mon.x, y: vy, w: thick, h: vh },
        DockEdge::Bottom => RectI32 { x: hx, y: mon.y + mon.h - thick, w: hw, h: thick },
        DockEdge::Top => RectI32 { x: hx, y: workarea.y, w: hw, h: thick },
    }
}

pub fn compute_dock_pos(mon: RectI32, workarea: RectI32, canvas: (i32, i32), cfg: &AppConfig) -> (i32, i32) {
    let (cw, ch) = canvas;
    let pos_pct = cfg.dock_area_pos_pct.clamp(0, 100) as i32;
    let max_x = workarea.x + (workarea.w - cw).max(0);
    let max_y = workarea.y + (workarea.h - ch).max(0);
    let cy = (workarea.y + workarea.h * pos_pct / 100 - ch / 2).clamp(workarea.y, max_y);
    let cx = (workarea.x + workarea.w * pos_pct / 100 - cw / 2).clamp(workarea.x, max_x);

    match DockEdge::from_str(&cfg.dock_edge) {
        DockEdge::Right => (mon.x + mon.w - cw, cy),
        DockEdge::Left => (mon.x, cy),
        DockEdge::Top => (cx, workarea.y),
        DockEdge::Bottom => (cx, mon.y + mon.h - ch),
    }
}

pub fn smoothstep(t: f64) -> f64 {
    let x = t.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

pub fn step_toward(cur: f64, target: f64, max_delta: f64) -> f64 {
    let d = target - cur;
    if d.abs() <= max_delta { target } else { cur + d.signum() * max_delta }
}

pub fn slide_translation(edge: DockEdge, progress: f64, cw: f64, ch: f64) -> (f64, f64) {
    let p = progress.clamp(0.0, 1.0);
    let eased = 1.0 - (1.0 - p).powi(3);
    let rem = 1.0 - eased;
    match edge {
        DockEdge::Right => (rem * cw, 0.0),
        DockEdge::Left => (-rem * cw, 0.0),
        DockEdge::Top => (0.0, -rem * ch),
        DockEdge::Bottom => (0.0, rem * ch),
    }
}

#[derive(Clone, Debug, Default)]
pub struct EdgePressure {
    pressure: f64,
    last_dist: Option<f64>,
    last_tan: Option<f64>,
}

impl EdgePressure {
    pub fn required_energy(force: u32) -> f64 {
        45.0 + (force.clamp(10, 100) as f64) * 2.2
    }

    pub fn reset(&mut self) {
        self.pressure = 0.0;
        self.last_dist = None;
        self.last_tan = None;
    }

    pub fn ratio(&self, force: u32) -> f64 {
        (self.pressure / Self::required_energy(force)).clamp(0.0, 1.0)
    }

    pub fn on_motion(&mut self, x: f64, y: f64, w: f64, h: f64, edge: DockEdge, force: u32) -> (f64, bool) {
        let (dist_outer, tan) = match edge {
            DockEdge::Right => ((w - 1.0 - x).max(0.0), y),
            DockEdge::Left => (x.max(0.0), y),
            DockEdge::Top => (y.max(0.0), x),
            DockEdge::Bottom => ((h - 1.0 - y).max(0.0), x),
        };
        let at_outer = dist_outer <= 2.5;
        let boost = if self.last_dist.is_none() && at_outer {
            28.0
        } else {
            let inward = self.last_dist.map(|p| (p - dist_outer).max(0.0)).unwrap_or(0.0);
            let tan_d = self.last_tan.map(|p| (tan - p).abs()).unwrap_or(0.0);
            (inward * 14.0 + if at_outer { tan_d * 2.5 } else { 0.0 }).min(65.0)
        };
        self.pressure = (self.pressure + boost).min(Self::required_energy(force));
        self.last_dist = Some(dist_outer);
        self.last_tan = Some(tan);
        (self.ratio(force), at_outer)
    }

    pub fn tick(&mut self, dt_ms: f64, hovered: bool, at_outer: bool, force: u32) -> f64 {
        let req = Self::required_energy(force);
        if hovered {
            let rate = if at_outer { 1.35 } else { 0.55 };
            self.pressure = (self.pressure + rate * dt_ms).min(req);
        } else {
            self.pressure = (self.pressure - 3.2 * dt_ms).max(0.0);
            self.last_dist = None;
            self.last_tan = None;
        }
        self.ratio(force)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edge_rect_and_dock_pos_stay_inside_workarea() {
        let mon = RectI32 { x: 0, y: 0, w: 1920, h: 1080 };
        let wa = RectI32 { x: 0, y: 32, w: 1920, h: 1048 };
        let mut cfg = AppConfig::default();
        cfg.dock_edge = "right".into();
        cfg.dock_trigger_px = 8;
        cfg.dock_area_size_pct = 50;
        cfg.dock_area_pos_pct = 50;
        let er = compute_edge_rect(mon, wa, &cfg);
        assert_eq!((er.x, er.w, er.h), (1912, 8, 524));
        assert_eq!(er.y, 32 + (1048 - 524) / 2);

        let (dx, dy) = compute_dock_pos(mon, wa, (404, 1200), &cfg);
        assert_eq!(dx, 1920 - 404);
        assert_eq!(dy, 32);
    }

    #[test]
    fn slide_translation_reaches_zero_at_one() {
        assert_eq!(slide_translation(DockEdge::Right, 0.0, 400.0, 600.0), (400.0, 0.0));
        assert_eq!(slide_translation(DockEdge::Left, 0.0, 400.0, 600.0), (-400.0, 0.0));
        assert_eq!(slide_translation(DockEdge::Top, 1.0, 400.0, 600.0), (0.0, 0.0));
        assert_eq!(slide_translation(DockEdge::Bottom, 0.0, 400.0, 600.0), (0.0, 600.0));
    }

    #[test]
    fn pressure_scales_with_force_and_decays_on_leave() {
        let mut p_low = EdgePressure::default();
        let mut p_high = EdgePressure::default();
        let r_low = p_low.tick(100.0, true, true, 15);
        let r_high = p_high.tick(100.0, true, true, 90);
        assert!(r_low > r_high);
        for _ in 0..20 {
            p_low.tick(40.0, false, false, 15);
        }
        assert_eq!(p_low.ratio(15), 0.0);
        let mut p_enter = EdgePressure::default();
        let (r_init, at_outer) = p_enter.on_motion(7.0, 200.0, 8.0, 400.0, DockEdge::Right, 40);
        assert!(at_outer && r_init > 0.1);
    }
}
