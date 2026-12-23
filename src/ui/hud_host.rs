//! Shared HUD state container and PointerHudHost implementation.

use crate::config::{save_config, AppConfig};
use crate::render::hud::HudRenderer;
use crate::render::section_header::SectionId;
use crate::render::tuning_widgets::ControlId;
use crate::sysmon::health::collect_health_now;
use crate::sysmon::hub::TelemetrySnapshot;
use crate::sysmon::worker::{PollRequest, TelemetryWorker};
use crate::tuning::desktop_backend::CaffeinateGuard;
use crate::tuning::gaming::apply_gaming_action;
use crate::tuning::powersave::apply_power_profile_selection;
use crate::tuning::state::TuningState;
use crate::ui::dock_cache::DockSurfaceCache;
use crate::ui::hud_interactions::{handle_button_press, handle_button_release, handle_drag_motion, handle_network_press, DragState, PressAction};
use crate::ui::log_viewer::present_or_open_log_viewer;
use crate::ui::pointer_events::PointerHudHost;
use crate::ui::window_geometry::{hit_test, in_gear};
use std::{cell::RefCell, rc::Rc, time::{Duration, Instant}};

pub struct HudState {
    pub cfg: Rc<RefCell<AppConfig>>,
    pub worker: TelemetryWorker,
    pub caffeinate: CaffeinateGuard,
    pub renderer: HudRenderer,
    pub dock_renderer: HudRenderer,
    pub dock_cache: DockSurfaceCache,
    pub snap: TelemetrySnapshot,
    pub tuning: TuningState,
    pub gear_hover: bool,
    pub hover_ctrl: Option<ControlId>,
    pub drag: Option<DragState>,
    pub ignore_poll_until: Option<Instant>,
    pub smooth_until: Instant,
    pub last_idle_draw: Instant,
    pub desktop_vis: f64,
    pub desktop_target: f64,
    pub scroll_y: f64,
    pub layout_dirty: bool,
    pub settings_win: Option<gtk::Window>,
    pub log_win: Option<gtk::Window>,
    pub poll_source: Option<gtk::glib::SourceId>,
}

impl HudState {
    pub fn new(cfg: Rc<RefCell<AppConfig>>, worker: TelemetryWorker, snap: TelemetrySnapshot, tuning: TuningState) -> Self {
        let (mut renderer, mut dock_renderer) = (HudRenderer::new(), HudRenderer::new());
        renderer.step_animation(&snap.sensors, 0.065);
        dock_renderer.step_animation(&snap.sensors, 0.065);
        let now = Instant::now();
        Self {
            cfg, worker, caffeinate: CaffeinateGuard::new(), renderer, dock_renderer, dock_cache: DockSurfaceCache::new(),
            snap, tuning, gear_hover: false, hover_ctrl: None, drag: None, ignore_poll_until: None,
            smooth_until: now + Duration::from_millis(850), last_idle_draw: now, desktop_vis: 1.0, desktop_target: 1.0,
            scroll_y: 0.0, layout_dirty: false, settings_win: None, log_win: None, poll_source: None,
        }
    }

    pub fn build_poll_request(&self, hud_visible: bool) -> PollRequest {
        let c = self.cfg.borrow();
        let tuning_open = hud_visible && c.has_any_tuning_control() && !c.is_collapsed(SectionId::Tuning.key());
        PollRequest {
            poll_procs: hud_visible && c.show_procs && !c.is_collapsed(SectionId::Procs.key()),
            poll_health: c.show_health && !c.is_collapsed(SectionId::Health.key()),
            poll_network: hud_visible && c.show_network && !c.is_collapsed(SectionId::Network.key()),
            skip_sliders: self.drag.is_some() || self.ignore_poll_until.map(|t| Instant::now() < t).unwrap_or(false),
            check_night_light: tuning_open && c.tune_show_night_light,
            check_mic: tuning_open && c.tune_show_mic_mute,
            caffeinate_active: self.caffeinate.is_active(),
        }
    }
}

pub struct HudHost {
    pub state: Rc<RefCell<HudState>>,
    pub is_dock: bool,
}

impl PointerHudHost for HudHost {
    fn on_motion(&mut self, x: f64, y: f64) -> (bool, bool) {
        let mut s = self.state.borrow_mut();
        let scale = s.cfg.borrow().scale.max(0.5);
        let (lx, ly) = (x / scale, y / scale);
        let cfg_rc = s.cfg.clone();
        let mut cfg_mut = cfg_rc.borrow_mut();
        let HudState { tuning, drag, .. } = &mut *s;
        let mut redraw = handle_drag_motion(lx, &mut cfg_mut, tuning, drag);
        drop(cfg_mut);
        let (over_gear, over_ctrl) = {
            let ren = if self.is_dock { &s.dock_renderer } else { &s.renderer };
            let og = in_gear(ren.gear_rect, x, y);
            let oc = if s.drag.is_none() { hit_test(&ren.hit_zones, lx, ly).map(|z| z.id) } else { s.hover_ctrl };
            (og, oc)
        };
        if over_gear != s.gear_hover || over_ctrl != s.hover_ctrl {
            s.gear_hover = over_gear;
            s.hover_ctrl = over_ctrl;
            redraw = true;
        }
        if redraw && self.is_dock { s.dock_cache.mark_dirty(); }
        (redraw, over_gear || over_ctrl.is_some() || s.drag.is_some())
    }

    fn on_leave(&mut self) -> bool {
        let mut s = self.state.borrow_mut();
        if s.gear_hover || s.hover_ctrl.is_some() {
            s.gear_hover = false;
            s.hover_ctrl = None;
            if self.is_dock { s.dock_cache.mark_dirty(); }
            return true;
        }
        false
    }

    fn on_press_control(&mut self, x: f64, y: f64) -> bool {
        let mut s = self.state.borrow_mut();
        let scale = s.cfg.borrow().scale.max(0.5);
        let cfg_rc = s.cfg.clone();
        let mut cfg_mut = cfg_rc.borrow_mut();
        let is_dock = self.is_dock;
        let HudState { renderer, dock_renderer, tuning, drag, .. } = &mut *s;
        let zones = if is_dock { &dock_renderer.hit_zones } else { &renderer.hit_zones };
        let act = handle_button_press(x / scale, y / scale, zones, &mut cfg_mut, tuning, drag);
        drop(cfg_mut);
        let grace = Some(Instant::now() + Duration::from_millis(1500));
        let hw_grace = Some(Instant::now() + Duration::from_millis(2500));
        let handled = match act {
            PressAction::Ignored => false,
            PressAction::Handled => { s.ignore_poll_until = grace; true }
            PressAction::ToggleCaffeinate => {
                let next = !s.caffeinate.is_active();
                s.tuning.extra.caffeinate = s.caffeinate.set(next);
                s.ignore_poll_until = grace; true
            }
            PressAction::SelectPowerProfile(p) => {
                let cfg_s = s.cfg.borrow().clone();
                let HudState { tuning, caffeinate, .. } = &mut *s;
                apply_power_profile_selection(p, &cfg_s, tuning, caffeinate);
                s.ignore_poll_until = hw_grace; true
            }
            PressAction::Gaming(act) => {
                let HudState { tuning, caffeinate, .. } = &mut *s;
                apply_gaming_action(act, tuning, caffeinate);
                s.ignore_poll_until = hw_grace; true
            }
            PressAction::OpenLogViewer => {
                let (st_ref, st_d) = (self.state.clone(), self.state.clone());
                s.snap.health = collect_health_now();
                present_or_open_log_viewer(&mut s.log_win, move || { let h = collect_health_now(); st_ref.borrow_mut().snap.health = h.clone(); h }, move || st_d.borrow_mut().log_win = None);
                true
            }
            PressAction::ToggleSection(sec) => {
                { let mut c = s.cfg.borrow_mut(); c.toggle_collapsed(sec.key()); save_config(&c); }
                s.layout_dirty = true;
                let req = s.build_poll_request(true); s.worker.request_poll(req); true
            }
            PressAction::ResetVoltagePeaks => { let req = s.build_poll_request(true); s.worker.request_reset_peaks(req); true }
            act @ (PressAction::NetworkRescan | PressAction::NetworkToggleExpand | PressAction::NetworkConnect(_)) => {
                let req = s.build_poll_request(true);
                let cfg_rc = s.cfg.clone(); let mut cfg_mut = cfg_rc.borrow_mut();
                let HudState { snap, worker, layout_dirty, .. } = &mut *s;
                handle_network_press(act, &mut cfg_mut, snap, worker, req, layout_dirty);
                true
            }
        };
        if handled && is_dock { s.dock_cache.mark_dirty(); }
        handled
    }

    fn on_release_control(&mut self) -> bool {
        let mut s = self.state.borrow_mut();
        let cfg_snap = s.cfg.borrow().clone();
        let HudState { tuning, drag, .. } = &mut *s;
        let handled = handle_button_release(&cfg_snap, tuning, drag);
        if handled { s.ignore_poll_until = Some(Instant::now() + Duration::from_millis(1500)); if self.is_dock { s.dock_cache.mark_dirty(); } }
        handled
    }

    fn on_scroll(&mut self, delta_y: f64) -> bool {
        let mut s = self.state.borrow_mut();
        let max_s = if self.is_dock { s.dock_renderer.max_scroll } else { s.renderer.max_scroll };
        if max_s <= 0.5 {
            let reset = s.scroll_y != 0.0;
            if reset { s.scroll_y = 0.0; if self.is_dock { s.dock_cache.mark_dirty(); } }
            return reset;
        }
        let next = (s.scroll_y + delta_y).clamp(0.0, max_s);
        let moved = (next - s.scroll_y).abs() > 0.2;
        if moved { s.scroll_y = next; if self.is_dock { s.dock_cache.mark_dirty(); } }
        moved
    }

    fn hits_gear(&self, x: f64, y: f64) -> bool {
        let s = self.state.borrow();
        let ren = if self.is_dock { &s.dock_renderer } else { &s.renderer };
        in_gear(ren.gear_rect, x, y)
    }
}
