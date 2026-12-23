//! Fixed XWayland DESKTOP-layer window, telemetry hub loop, and popups.

use crate::config::{cleanup_pid_file, load_config, save_config, write_pid_file, AppConfig};
use crate::render::section_header::SectionId;
use crate::sysmon::hub::TelemetryHub;
use crate::sysmon::worker::{PollResponse, TelemetryWorker};
use crate::{take_settings_signal, take_toggle_dock_signal};
use crate::tuning::backend::apply_power_profile;
use crate::tuning::guard::evaluate_thermal_guard;
use crate::tuning::powersave::effective_poll_seconds;
use crate::tuning::state::{PowerProfile, TuningState};
use crate::ui::desktop_presence::cleanup_hud_rect;
use crate::ui::dock_controller::DockController;
use crate::ui::hud_draw::install_canvas_draw;
use crate::ui::hud_host::{HudHost, HudState};
use crate::ui::pointer_events::attach_pointer_events;
use crate::ui::settings_window::open_settings_window;
use crate::ui::window_geometry::{apply_geometry, create_desktop_window, desktop_canvas_size, is_dock_area_key, is_dock_key, is_layout_key};
use chrono::Timelike;
use gtk::{glib, prelude::*};
use std::{cell::{Cell, RefCell}, rc::Rc, time::{Duration, Instant}};

fn restart_poll_timer(state: &Rc<RefCell<HudState>>, dock: &Rc<DockController>) -> u32 {
    if let Some(old) = state.borrow_mut().poll_source.take() { old.remove(); }
    let secs = { let s = state.borrow(); let x = effective_poll_seconds(&s.cfg.borrow(), s.tuning.power_profile); x };
    let (st, dk) = (state.clone(), dock.clone());
    let src = glib::timeout_add_seconds_local(secs, move || {
        let vis = !dk.is_hud_covered() || dk.is_dock_visible();
        let s = st.borrow();
        s.worker.request_poll(s.build_poll_request(vis));
        glib::ControlFlow::Continue
    });
    state.borrow_mut().poll_source = Some(src);
    secs
}

fn apply_poll_response(s: &mut HudState, resp: PollResponse) {
    s.snap = resp.snap;
    let skip_now = s.drag.is_some() || s.ignore_poll_until.map(|t| Instant::now() < t).unwrap_or(false);
    if !skip_now {
        let t = &mut s.tuning;
        t.power_profile = resp.tuning.power_profile;
        t.battery_care = resp.tuning.battery_care;
        t.battery_care_supported = resp.tuning.battery_care_supported;
        if !resp.skipped_sliders {
            t.brightness_pct = resp.tuning.brightness_pct;
            t.cpu_cap_khz = resp.tuning.cpu_cap_khz;
        }
        t.cpu_boost = resp.tuning.cpu_boost;
        t.gpu_mode = resp.tuning.gpu_mode;
        t.extra = resp.tuning.extra;
        t.extra.caffeinate = s.caffeinate.is_active();
        t.gaming.sync_from_poll(&resp.tuning.gaming);
        if t.gaming.active && t.power_profile != PowerProfile::Performance { t.gaming.active = false; }
        if t.powersave.active && t.power_profile != PowerProfile::PowerSaver { t.powersave.active = false; }
    }
    let (max_c, guard_on) = { let c = s.cfg.borrow(); (c.max_temp_c, c.thermal_guard_enabled) };
    let eff_max = if s.tuning.gaming.active { max_c.max(82) } else { max_c };
    let peak = match (s.snap.sensors.cpu_t, s.snap.sensors.gpu_t) { (Some(a), Some(b)) => Some(a.max(b)), (a, b) => a.or(b) };
    if let Some(target) = evaluate_thermal_guard(&mut s.tuning, peak, eff_max, guard_on) { apply_power_profile(target); }
    s.smooth_until = Instant::now() + Duration::from_millis(700);
    s.dock_cache.mark_dirty();
}

fn open_settings_dialog(win: &gtk::Window, canvas: &gtk::DrawingArea, state: &Rc<RefCell<HudState>>, dock: &Rc<DockController>) {
    if let Some(existing) = state.borrow().settings_win.clone() { existing.present(); return; }
    let cfg_rc = state.borrow().cfg.clone();
    let (st_c, win_c, can_c, dock_c) = (state.clone(), win.clone(), canvas.clone(), dock.clone());
    let on_change = move |key: &str| {
        let (cfg_s, snap_s) = { let s = st_c.borrow(); let x = (s.cfg.borrow().clone(), s.snap.clone()); x };
        save_config(&cfg_s);
        if is_layout_key(key) || is_dock_key(key) { apply_geometry(&win_c, &can_c, &cfg_s, &snap_s); }
        if is_layout_key(key) || is_dock_key(key) || key == "theme" || key == "opacity" { dock_c.sync_mode(&win_c, &cfg_s, &snap_s, is_dock_area_key(key)); }
        if key == "refresh_seconds" || key == "powersave_deep_mode" { restart_poll_timer(&st_c, &dock_c); }
        st_c.borrow_mut().dock_cache.mark_dirty(); can_c.queue_draw(); dock_c.queue_dock_draw();
    };
    let (st_r, win_r, can_r, dock_r) = (state.clone(), win.clone(), canvas.clone(), dock.clone());
    let on_reset = move || {
        let def = AppConfig::default();
        let snap_s = { let s = st_r.borrow(); *s.cfg.borrow_mut() = def.clone(); s.snap.clone() };
        save_config(&def); apply_geometry(&win_r, &can_r, &def, &snap_s); dock_r.sync_mode(&win_r, &def, &snap_s, true);
        restart_poll_timer(&st_r, &dock_r); st_r.borrow_mut().dock_cache.mark_dirty(); can_r.queue_draw(); dock_r.queue_dock_draw();
    };
    let win_q = win.clone();
    let sw = open_settings_window(cfg_rc, on_change, on_reset, move || win_q.close());
    let st_d = state.clone();
    sw.connect_destroy(move |_| st_d.borrow_mut().settings_win = None);
    state.borrow_mut().settings_win = Some(sw);
}

pub fn run_desktop_app(open_settings_immediately: bool) {
    let cfg = Rc::new(RefCell::new(load_config()));
    let mut hub = TelemetryHub::new();
    let (p_procs, p_health, p_net) = {
        let c = cfg.borrow();
        (c.show_procs && !c.is_collapsed(SectionId::Procs.key()), c.show_health && !c.is_collapsed(SectionId::Health.key()), c.show_network && !c.is_collapsed(SectionId::Network.key()))
    };
    let snap = hub.poll(p_procs, p_health, p_net);
    let tuning = TuningState::load_initial();
    let worker = TelemetryWorker::spawn(hub, tuning.clone());
    let state = Rc::new(RefCell::new(HudState::new(cfg.clone(), worker, snap, tuning)));

    let win = create_desktop_window(&cfg);
    let canvas = gtk::DrawingArea::new();
    win.add(&canvas);
    install_canvas_draw(&canvas, &state);

    let dock_cell: Rc<RefCell<Option<Rc<DockController>>>> = Rc::new(RefCell::new(None));
    let (st_d, win_d, can_d, dc) = (state.clone(), win.clone(), canvas.clone(), dock_cell.clone());
    let dock = DockController::new(win.clone(), &state, move |_| {
        if let Some(d) = dc.borrow().as_ref() { open_settings_dialog(&win_d, &can_d, &st_d, d); }
    });
    *dock_cell.borrow_mut() = Some(dock.clone());
    if let Some(screen) = gtk::prelude::WidgetExt::screen(&win) {
        let (w_m, c_m, d_m, st_m) = (win.clone(), cfg.clone(), dock.clone(), state.clone());
        screen.connect_monitors_changed(move |_| {
            let snap_s = st_m.borrow().snap.clone();
            d_m.sync_mode(&w_m, &c_m.borrow(), &snap_s, false);
        });
    }
    let host = Rc::new(RefCell::new(HudHost { state: state.clone(), is_dock: false }));
    let (st_s, can_s, dock_s) = (state.clone(), canvas.clone(), dock.clone());
    attach_pointer_events(&win, &canvas, host, move |w| open_settings_dialog(w, &can_s, &st_s, &dock_s));

    let (st_q, dock_q) = (state.clone(), dock.clone());
    win.connect_destroy(move |_| {
        st_q.borrow_mut().caffeinate.set(false); dock_q.destroy();
        cleanup_hud_rect(); cleanup_pid_file(); gtk::main_quit();
    });
    write_pid_file();
    let (c_s, sn_s) = (cfg.borrow().clone(), state.borrow().snap.clone());
    apply_geometry(&win, &canvas, &c_s, &sn_s);
    win.show_all();
    dock.sync_mode(&win, &c_s, &sn_s, false);
    dock.peek_edge_on_startup(&c_s);
    let last_poll_secs = Cell::new(restart_poll_timer(&state, &dock));

    let (st_dk, dock_dk) = (state.clone(), dock.clone());
    let last_frame = Cell::new(Instant::now());
    glib::timeout_add_local(Duration::from_millis(16), move || {
        let now = Instant::now();
        let dt_ms = (now.duration_since(last_frame.get()).as_secs_f64() * 1000.0).clamp(1.0, 50.0);
        last_frame.set(now);
        if take_toggle_dock_signal() { dock_dk.toggle_dock(&st_dk); }
        dock_dk.step_frame(&st_dk, dt_ms);
        glib::ControlFlow::Continue
    });

    let (st_t, win_t, can_t, dock_t) = (state.clone(), win.clone(), canvas.clone(), dock.clone());
    let last_dims = Rc::new(RefCell::new((0, 0)));
    let last_clock_min = Cell::new(chrono::Local::now().minute());
    glib::timeout_add_local(Duration::from_millis(65), move || {
        if take_settings_signal() { open_settings_dialog(&win_t, &can_t, &st_t, &dock_t); }
        let now = Instant::now();
        let cur_min = chrono::Local::now().minute();
        let clock_changed = cur_min != last_clock_min.get();
        if clock_changed { last_clock_min.set(cur_min); }
        let latest = st_t.borrow().worker.try_recv_latest();
        if let Some(resp) = latest { apply_poll_response(&mut st_t.borrow_mut(), resp); }
        let want_secs = { let s = st_t.borrow(); let x = effective_poll_seconds(&s.cfg.borrow(), s.tuning.power_profile); x };
        if want_secs != last_poll_secs.get() { last_poll_secs.set(restart_poll_timer(&st_t, &dock_t)); }
        let (dirty, cur_dims) = {
            let mut s = st_t.borrow_mut();
            let d = desktop_canvas_size(&s.cfg.borrow(), &s.snap);
            let mut ld = s.layout_dirty;
            s.layout_dirty = false;
            if *last_dims.borrow() != d { *last_dims.borrow_mut() = d; ld = true; }
            (ld, d)
        };
        if dirty && cur_dims.0 > 0 {
            let (cfg_s, snap_s) = { let s = st_t.borrow(); let x = (s.cfg.borrow().clone(), s.snap.clone()); x };
            apply_geometry(&win_t, &can_t, &cfg_s, &snap_s);
            dock_t.sync_mode(&win_t, &cfg_s, &snap_s, false);
            let mut s = st_t.borrow_mut();
            let ms = s.renderer.max_scroll.max(s.dock_renderer.max_scroll);
            s.scroll_y = s.scroll_y.clamp(0.0, ms);
            s.dock_cache.mark_dirty(); drop(s);
            if win_t.is_visible() && !dock_t.is_hud_covered() { can_t.queue_draw(); }
            dock_t.queue_dock_draw();
        }
        let mut s = st_t.borrow_mut();
        if dirty || now < s.smooth_until || clock_changed {
            let sens = s.snap.sensors.clone();
            let draw_desk = win_t.is_visible() && !dock_t.is_hud_covered();
            let draw_dock = dock_t.is_dock_visible() && !dock_t.is_dock_animating();
            if draw_desk { s.renderer.step_animation(&sens, 0.065); }
            if draw_dock { s.dock_renderer.step_animation(&sens, 0.065); s.dock_cache.mark_dirty(); }
            s.last_idle_draw = now; drop(s);
            if draw_desk { can_t.queue_draw(); }
            if draw_dock { dock_t.queue_dock_draw(); }
        }
        glib::ControlFlow::Continue
    });

    if open_settings_immediately {
        let (st_i, win_i, can_i, dock_i) = (state.clone(), win.clone(), canvas.clone(), dock.clone());
        glib::idle_add_local_once(move || open_settings_dialog(&win_i, &can_i, &st_i, &dock_i));
    }
    gtk::main();
}
