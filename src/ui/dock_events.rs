//! GTK event wiring for the slide-out dock and edge trigger windows.

use crate::config::AppConfig;
use crate::render::hud::HudRenderer;
use crate::sysmon::hub::TelemetrySnapshot;
use crate::theme::theme_by_id;
use crate::ui::dock_edge_render::draw_edge_strip;
use crate::ui::dock_math::{compute_dock_pos, compute_edge_rect, smoothstep, DockEdge};
use crate::ui::dock_state::DockInner;
use crate::ui::hud_draw::max_panel_logical_height;
use crate::ui::hud_host::{HudHost, HudState};
use crate::ui::pointer_events::attach_pointer_events;
use crate::ui::window_geometry::{create_overlay_dock_window, primary_monitor_rects, resize_overlay_pair};
use gtk::gdk::NotifyType;
use gtk::glib;
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

pub fn create_dock_overlays<F>(
    state: &Rc<RefCell<HudState>>,
    inner: &Rc<RefCell<DockInner>>,
    on_open_settings: F,
) -> (gtk::Window, gtk::DrawingArea, gtk::Window, gtk::DrawingArea)
where
    F: Fn(&gtk::Window) + Clone + 'static,
{
    let dock_win = create_overlay_dock_window("Sensor HUD Dock");
    let dock_canvas = gtk::DrawingArea::new();
    dock_win.add(&dock_canvas);
    wire_dock_draw(&dock_canvas, state, inner);
    let host = Rc::new(RefCell::new(HudHost { state: state.clone(), is_dock: true }));
    attach_pointer_events(&dock_win, &dock_canvas, host, on_open_settings);
    wire_dock_hover(&dock_win, inner);

    let edge_win = create_overlay_dock_window("Sensor HUD Edge");
    let edge_canvas = gtk::DrawingArea::new();
    edge_win.add(&edge_canvas);
    wire_edge_events(&edge_win, &edge_canvas, state, inner);
    (dock_win, dock_canvas, edge_win, edge_canvas)
}

pub fn position_dock_windows(
    dock_win: &gtk::Window, dock_canvas: &gtk::DrawingArea,
    edge_win: &gtk::Window, edge_canvas: &gtk::DrawingArea, cfg: &AppConfig, snap: &TelemetrySnapshot,
) {
    let (cw, ch) = HudRenderer::compute_dock_canvas_size_bounded(cfg, snap, max_panel_logical_height(cfg));
    resize_overlay_pair(dock_win, dock_canvas, cw, ch);
    if let Some((mon, wa)) = primary_monitor_rects() {
        let er = compute_edge_rect(mon, wa, cfg);
        resize_overlay_pair(edge_win, edge_canvas, er.w, er.h);
        edge_win.move_(er.x, er.y);
        let (dx, dy) = compute_dock_pos(mon, wa, (cw, ch), cfg);
        dock_win.move_(dx, dy);
    }
}

pub fn prewarm_dock_cache(state: &Rc<RefCell<HudState>>, cw: i32, ch: i32) {
    let mut s = state.borrow_mut();
    let (cfg_s, snap_s, tun_s) = (s.cfg.borrow().clone(), s.snap.clone(), s.tuning.clone());
    let (gh, hc, dc) = (s.gear_hover, s.hover_ctrl, s.drag.as_ref().map(|d| d.id));
    let scroll_y = s.scroll_y;
    let max_h = max_panel_logical_height(&cfg_s);
    let HudState { dock_cache, dock_renderer, .. } = &mut *s;
    dock_cache.ensure_rendered(cw, ch, |off_cr| {
        dock_renderer.render_with_mode(off_cr, &snap_s, &cfg_s, &tun_s, gh, hc, dc, true, scroll_y, max_h);
    });
}

pub fn wire_dock_draw(
    dock_canvas: &gtk::DrawingArea,
    state: &Rc<RefCell<HudState>>,
    inner: &Rc<RefCell<DockInner>>,
) {
    let (st_d, in_d) = (state.clone(), inner.clone());
    dock_canvas.connect_draw(move |w, cr| {
        let mut s = st_d.borrow_mut();
        let (cfg_s, snap_s, tun_s) = (s.cfg.borrow().clone(), s.snap.clone(), s.tuning.clone());
        let (gh, hc, dc) = (s.gear_hover, s.hover_ctrl, s.drag.as_ref().map(|d| d.id));
        let scroll_y = s.scroll_y;
        let max_h = max_panel_logical_height(&cfg_s);
        let (prog, handoff) = { let d = in_d.borrow(); (d.progress, d.handoff_fading) };
        let alloc = w.allocation();
        let edge = DockEdge::from_str(&cfg_s.dock_edge);
        let HudState { dock_cache, dock_renderer, .. } = &mut *s;
        dock_cache.blit_dock_frame(cr, alloc.width(), alloc.height(), prog, handoff, edge, |off_cr| {
            dock_renderer.render_with_mode(off_cr, &snap_s, &cfg_s, &tun_s, gh, hc, dc, true, scroll_y, max_h);
        });
        glib::Propagation::Proceed
    });
}

pub fn wire_dock_hover(dock_win: &gtk::Window, inner: &Rc<RefCell<DockInner>>) {
    let in_e = inner.clone();
    dock_win.connect_enter_notify_event(move |_, _| {
        let mut d = in_e.borrow_mut();
        d.dock_hovered = true;
        d.entered_since_open = true;
        d.leave_since = None;
        glib::Propagation::Proceed
    });
    let in_m = inner.clone();
    dock_win.connect_motion_notify_event(move |_, _| {
        let mut d = in_m.borrow_mut();
        d.dock_hovered = true;
        d.entered_since_open = true;
        d.leave_since = None;
        glib::Propagation::Proceed
    });
    let in_l = inner.clone();
    dock_win.connect_leave_notify_event(move |_, ev| {
        if ev.detail() != NotifyType::Inferior {
            let mut d = in_l.borrow_mut();
            d.dock_hovered = false;
            d.leave_since = Some(Instant::now());
        }
        glib::Propagation::Proceed
    });
}

pub fn wire_edge_events(
    edge_win: &gtk::Window,
    edge_canvas: &gtk::DrawingArea,
    state: &Rc<RefCell<HudState>>,
    inner: &Rc<RefCell<DockInner>>,
) {
    let (st_e, in_e, ec_e) = (state.clone(), inner.clone(), edge_canvas.clone());
    edge_win.connect_enter_notify_event(move |w, ev| {
        let (x, y) = ev.position();
        let alloc = w.allocation();
        let cfg = st_e.borrow().cfg.borrow().clone();
        let edge = DockEdge::from_str(&cfg.dock_edge);
        let mut d = in_e.borrow_mut();
        if !d.edge_suppressed {
            d.edge_hovered = true;
            let (ratio, at_outer) = d.pressure.on_motion(x, y, alloc.width() as f64, alloc.height() as f64, edge, cfg.dock_force);
            d.at_outer_edge = at_outer;
            if (ratio - d.last_ratio).abs() > 0.015 {
                d.last_ratio = ratio;
                ec_e.queue_draw();
            }
        }
        glib::Propagation::Proceed
    });
    let (st_m, in_m, ec_m) = (state.clone(), inner.clone(), edge_canvas.clone());
    edge_win.connect_motion_notify_event(move |w, ev| {
        let (x, y) = ev.position();
        let alloc = w.allocation();
        let cfg = st_m.borrow().cfg.borrow().clone();
        let edge = DockEdge::from_str(&cfg.dock_edge);
        let mut d = in_m.borrow_mut();
        if d.edge_suppressed {
            return glib::Propagation::Proceed;
        }
        d.edge_hovered = true;
        let (ratio, at_outer) = d.pressure.on_motion(x, y, alloc.width() as f64, alloc.height() as f64, edge, cfg.dock_force);
        d.at_outer_edge = at_outer;
        if (ratio - d.last_ratio).abs() > 0.015 {
            d.last_ratio = ratio;
            ec_m.queue_draw();
        }
        glib::Propagation::Proceed
    });
    let (in_l, ec_l) = (inner.clone(), edge_canvas.clone());
    edge_win.connect_leave_notify_event(move |_, ev| {
        if ev.detail() != NotifyType::Inferior {
            let mut d = in_l.borrow_mut();
            d.edge_hovered = false;
            d.at_outer_edge = false;
            ec_l.queue_draw();
        }
        glib::Propagation::Proceed
    });
    let (st_d, in_d) = (state.clone(), inner.clone());
    edge_canvas.connect_draw(move |w, cr| {
        let alloc = w.allocation();
        let cfg = st_d.borrow().cfg.borrow().clone();
        let d = in_d.borrow();
        let preview = d.preview_until.map(|t| Instant::now() < t).unwrap_or(false);
        let ratio = d.pressure.ratio(cfg.dock_force);
        draw_edge_strip(
            cr,
            alloc.width() as f64,
            alloc.height() as f64,
            DockEdge::from_str(&cfg.dock_edge),
            ratio,
            preview,
            cfg.dock_show_handle,
            theme_by_id(&cfg.theme),
            smoothstep(d.edge_alpha),
        );
        glib::Propagation::Proceed
    });
}
