//! Edge-triggered slide-out HUD dock controller and overlay window lifecycle.

use crate::config::AppConfig;
use crate::sysmon::hub::TelemetrySnapshot;
use crate::ui::desktop_presence::DesktopPresenceTracker;
use crate::ui::dock_events::{create_dock_overlays, position_dock_windows, prewarm_dock_cache};
use crate::ui::dock_math::DockPhase;
use crate::ui::dock_state::{should_suppress_edge, step_dock_inner, DockInner};
use crate::ui::hud_host::HudState;
use crate::ui::topbar_icon::TopbarIcon;
use crate::ui::window_geometry::{
    desktop_canvas_size, reposition_window, show_and_position_dock, show_overlay_above, step_desktop_fade,
};
use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

pub struct DockController {
    desktop_win: gtk::Window,
    dock_win: gtk::Window,
    dock_canvas: gtk::DrawingArea,
    edge_win: gtk::Window,
    edge_canvas: gtk::DrawingArea,
    topbar: TopbarIcon,
    inner: Rc<RefCell<DockInner>>,
    presence: RefCell<DesktopPresenceTracker>,
    hud_covered: Cell<bool>,
}

impl DockController {
    pub fn new<F>(desktop_win: gtk::Window, state: &Rc<RefCell<HudState>>, on_open_settings: F) -> Rc<Self>
    where
        F: Fn(&gtk::Window) + Clone + 'static,
    {
        let inner = Rc::new(RefCell::new(DockInner::default()));
        let (dock_win, dock_canvas, edge_win, edge_canvas) =
            create_dock_overlays(state, &inner, on_open_settings.clone());

        let toggle_cell: Rc<RefCell<Option<Rc<Self>>>> = Rc::new(RefCell::new(None));
        let (st_t, tc) = (state.clone(), toggle_cell.clone());
        let topbar = TopbarIcon::new(
            state,
            move || if let Some(c) = tc.borrow().as_ref() { c.toggle_dock(&st_t); },
            on_open_settings,
        );

        let ctrl = Rc::new(Self {
            desktop_win, dock_win, dock_canvas, edge_win, edge_canvas, topbar,
            inner, presence: RefCell::new(DesktopPresenceTracker::default()),
            hud_covered: Cell::new(false),
        });
        *toggle_cell.borrow_mut() = Some(ctrl.clone());
        ctrl
    }

    fn start_edge_preview(&self, millis: u64) {
        self.inner.borrow_mut().preview_until = Some(Instant::now() + Duration::from_millis(millis));
        show_overlay_above(&self.edge_win);
        self.edge_canvas.queue_draw();
    }

    fn desired_desktop_target(&self, cfg: &AppConfig, suppress: bool, hud_covered: bool) -> f64 {
        if !cfg.dock_enabled || suppress { return 1.0; }
        if !cfg.dock_keep_desktop_widget || hud_covered { return 0.0; }
        let d = self.inner.borrow();
        let dock_owns = matches!(d.phase, DockPhase::Revealing | DockPhase::Visible)
            || (d.phase == DockPhase::Hiding && !d.handoff_fading && d.progress > 0.35);
        if dock_owns { 0.0 } else { 1.0 }
    }

    fn step_desktop_fade(&self, state: &Rc<RefCell<HudState>>, cfg: &AppConfig, snap_t: &TelemetrySnapshot, target: f64, dt_ms: f64, instant_hide: bool) {
        let mut vis = { let mut s = state.borrow_mut(); s.desktop_target = target; s.desktop_vis };
        step_desktop_fade(&self.desktop_win, cfg, snap_t, &mut vis, target, dt_ms, instant_hide);
        state.borrow_mut().desktop_vis = vis;
    }

    fn enter_suppressed_desktop(&self, cfg: &AppConfig, highlight_edge: bool, ext_active: bool) {
        let mut d = self.inner.borrow_mut();
        if d.phase != DockPhase::Hidden {
            d.phase = DockPhase::Hiding;
            d.handoff_fading = true;
            d.opened_by_toggle = false;
            d.dock_hovered = false;
        }
        drop(d);
        if highlight_edge { self.start_edge_preview(1800); }
        self.topbar.sync(cfg, false, ext_active);
    }

    pub fn toggle_dock(&self, state: &Rc<RefCell<HudState>>) {
        let (cfg, tel_snap) = { let s = state.borrow(); let x = (s.cfg.borrow().clone(), s.snap.clone()); x };
        if !cfg.dock_enabled { return; }
        let snap = self.presence.borrow_mut().poll(true);
        let now = Instant::now();
        let mut d = self.inner.borrow_mut();
        match d.phase {
            DockPhase::Hidden | DockPhase::Hiding => {
                d.phase = DockPhase::Revealing;
                d.handoff_fading = false;
                d.opened_by_toggle = true;
                d.entered_since_open = false;
                d.keep_open_until = Some(now + Duration::from_millis(1200));
                d.leave_since = None;
                let (cw, ch) = desktop_canvas_size(&cfg, &tel_snap);
                drop(d);
                prewarm_dock_cache(state, cw, ch);
                show_and_position_dock(&self.dock_win, &self.dock_canvas, &cfg, &tel_snap);
                self.topbar.sync(&cfg, true, snap.ext_active);
            }
            DockPhase::Revealing | DockPhase::Visible => {
                d.phase = DockPhase::Hiding;
                d.opened_by_toggle = false;
                d.dock_hovered = false;
                drop(d);
                self.topbar.sync(&cfg, false, snap.ext_active);
            }
        }
    }

    pub fn sync_mode(&self, desktop_win: &gtk::Window, cfg: &AppConfig, tel_snap: &TelemetrySnapshot, highlight_edge: bool) {
        position_dock_windows(&self.dock_win, &self.dock_canvas, &self.edge_win, &self.edge_canvas, cfg, tel_snap);
        let snap = self.presence.borrow_mut().poll(true);
        self.hud_covered.set(snap.hud_covered);
        let suppress = should_suppress_edge(cfg, snap.hud_covered);
        self.inner.borrow_mut().edge_suppressed = suppress;
        if !cfg.dock_enabled {
            self.dock_win.hide(); self.edge_win.hide();
            *self.inner.borrow_mut() = DockInner::default();
            desktop_win.show_all(); reposition_window(desktop_win, cfg, tel_snap);
            self.topbar.sync(cfg, false, snap.ext_active); return;
        }
        if suppress { self.enter_suppressed_desktop(cfg, highlight_edge, snap.ext_active); return; }
        if highlight_edge { self.start_edge_preview(1800); }
        self.topbar.sync(cfg, self.is_dock_visible(), snap.ext_active);
        self.dock_canvas.queue_draw();
    }

    pub fn peek_edge_on_startup(&self, cfg: &AppConfig) {
        if cfg.dock_enabled && !self.inner.borrow().edge_suppressed { self.start_edge_preview(3000); }
    }

    pub fn step_frame(&self, state: &Rc<RefCell<HudState>>, dt_ms: f64) {
        let (dock_en, locked, vis, cfg_rc) = {
            let s = state.borrow();
            let x = (s.cfg.borrow().dock_enabled, s.drag.is_some() || s.settings_win.is_some() || s.log_win.is_some(), s.desktop_vis, s.cfg.clone()); x
        };
        if !dock_en {
            if (vis - 1.0).abs() > 1e-4 || !self.desktop_win.is_visible() {
                let (cfg, tel_snap) = { let s = state.borrow(); let x = (s.cfg.borrow().clone(), s.snap.clone()); x };
                self.step_desktop_fade(state, &cfg, &tel_snap, 1.0, dt_ms, false);
            }
            return;
        }
        let snap = self.presence.borrow_mut().poll(false);
        self.hud_covered.set(snap.hud_covered);
        let (suppress, target, changed, out) = {
            let cfg_ref = cfg_rc.borrow();
            let suppress = should_suppress_edge(&cfg_ref, snap.hud_covered);
            let mut d = self.inner.borrow_mut();
            let changed = suppress != d.edge_suppressed;
            d.edge_suppressed = suppress;
            let out = step_dock_inner(&mut d, &cfg_ref, locked, dt_ms);
            drop(d);
            (suppress, self.desired_desktop_target(&cfg_ref, suppress, snap.hud_covered), changed, out)
        };
        if changed || out.show_dock || out.sync_topbar.is_some() {
            let (cfg, tel_snap) = { let s = state.borrow(); let x = (s.cfg.borrow().clone(), s.snap.clone()); x };
            if changed {
                if suppress { self.enter_suppressed_desktop(&cfg, false, snap.ext_active); }
                else { self.topbar.sync(&cfg, self.is_dock_visible(), snap.ext_active); }
            }
            if out.show_dock {
                let (cw, ch) = desktop_canvas_size(&cfg, &tel_snap);
                prewarm_dock_cache(state, cw, ch);
                show_and_position_dock(&self.dock_win, &self.dock_canvas, &cfg, &tel_snap);
            }
            if let Some(open) = out.sync_topbar { self.topbar.sync(&cfg, open, snap.ext_active); }
        }
        if out.redraw_dock { self.dock_canvas.queue_draw(); }
        if out.show_edge_strip { show_overlay_above(&self.edge_win); }
        if out.hide_edge || out.hide_edge_only { self.edge_win.hide(); }
        if out.hide_dock_show_edge { self.dock_win.hide(); }
        if out.redraw_edge { self.edge_canvas.queue_draw(); }
        let instant_hide = snap.hud_covered && target <= 0.001;
        let win_vis = self.desktop_win.is_visible();
        if (vis - target).abs() > 1e-4 || (target > 0.001 && !win_vis) || (instant_hide && win_vis) {
            let (cfg, tel_snap) = { let s = state.borrow(); let x = (s.cfg.borrow().clone(), s.snap.clone()); x };
            self.step_desktop_fade(state, &cfg, &tel_snap, target, dt_ms, instant_hide);
        }
    }

    pub fn is_dock_visible(&self) -> bool { self.inner.borrow().phase != DockPhase::Hidden }
    pub fn is_dock_animating(&self) -> bool { matches!(self.inner.borrow().phase, DockPhase::Revealing | DockPhase::Hiding) }
    pub fn is_hud_covered(&self) -> bool { self.hud_covered.get() }
    pub fn queue_dock_draw(&self) { if self.is_dock_visible() { self.dock_canvas.queue_draw(); } }
    pub fn destroy(&self) { self.topbar.destroy(); self.dock_win.close(); self.edge_win.close(); }
}
