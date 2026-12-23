//! XWayland DESKTOP window configuration, geometry, and hit-testing helpers.

use crate::config::AppConfig;
use crate::render::hud::HudRenderer;
use crate::render::tuning_widgets::HitZone;
use crate::sysmon::hub::TelemetrySnapshot;
use crate::ui::desktop_presence::publish_hud_rect;
use crate::ui::dock_math::{compute_dock_pos, step_toward, RectI32};
use crate::ui::hud_draw::max_panel_logical_height;
use gtk::gdk;
use gtk::gdk::{EventMask, WindowTypeHint};
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

pub fn in_gear(rect: (f64, f64, f64, f64), x: f64, y: f64) -> bool {
    let (gx, gy, gw, gh) = rect;
    let pad = 4.0;
    x >= gx - pad && x <= gx + gw + pad && y >= gy - pad && y <= gy + gh + pad
}

pub fn is_layout_key(key: &str) -> bool {
    matches!(
        key,
        "scale" | "corner" | "show_usbc" | "show_peripherals" | "show_voltage_health"
            | "show_power" | "show_thermals" | "show_sysmon" | "show_procs"
            | "show_health" | "show_network" | "show_tuning"
            | "tune_show_power_profile" | "tune_show_wifi_powersave"
            | "tune_show_launch_luna" | "tune_show_thermal_limit" | "tune_show_battery_care"
            | "tune_show_brightness" | "tune_show_cpu_cap" | "tune_show_cpu_boost"
            | "tune_show_gpu_mode" | "tune_show_caffeinate" | "tune_show_night_light"
            | "tune_show_mic_mute" | "tune_show_bluetooth" | "tune_show_fn_lock"
            | "tune_show_usb_charging" | "tune_show_camera_power"
    )
}

pub fn is_dock_key(key: &str) -> bool {
    matches!(
        key,
        "dock_enabled"
            | "dock_keep_desktop_widget"
            | "dock_edge"
            | "dock_force"
            | "dock_area_size_pct"
            | "dock_area_pos_pct"
            | "dock_trigger_px"
            | "dock_hide_delay_ms"
            | "dock_show_handle"
            | "dock_show_topbar_icon"
    )
}

pub fn is_dock_area_key(key: &str) -> bool {
    matches!(
        key,
        "dock_edge" | "dock_area_size_pct" | "dock_area_pos_pct" | "dock_trigger_px" | "dock_show_handle"
    )
}

pub fn primary_monitor_rects() -> Option<(RectI32, RectI32)> {
    let display = gdk::Display::default()?;
    let mon = display.primary_monitor().or_else(|| display.monitor(0))?;
    let g = mon.geometry();
    let wa = mon.workarea();
    Some((
        RectI32 { x: g.x(), y: g.y(), w: g.width(), h: g.height() },
        RectI32 { x: wa.x(), y: wa.y(), w: wa.width(), h: wa.height() },
    ))
}

pub fn hit_test(zones: &[HitZone], lx: f64, ly: f64) -> Option<HitZone> {
    zones.iter().copied().find(|z| {
        let (zx, zy, zw, zh) = z.rect;
        lx >= zx && lx <= zx + zw && ly >= zy && ly <= zy + zh
    })
}

pub fn desktop_canvas_size(cfg: &AppConfig, snap: &TelemetrySnapshot) -> (i32, i32) {
    let max_h = max_panel_logical_height(cfg);
    if cfg.dock_enabled {
        HudRenderer::compute_dock_canvas_size_bounded(cfg, snap, max_h)
    } else {
        HudRenderer::compute_canvas_size_bounded(cfg, snap, max_h)
    }
}

pub fn reposition_window(win: &gtk::Window, cfg: &AppConfig, snap: &TelemetrySnapshot) {
    let Some((g, wa)) = primary_monitor_rects() else { return };
    let (cw, ch) = desktop_canvas_size(cfg, snap);
    let (x, y) = if cfg.dock_enabled {
        compute_dock_pos(g, wa, (cw, ch), cfg)
    } else {
        let margin = 14;
        let top_y = wa.y.max(g.y + 34) + margin;
        let bot_y = (wa.y + wa.h - ch - margin).max(wa.y);
        match cfg.corner.as_str() {
            "top-left" => (g.x + margin, top_y),
            "bottom-right" => (g.x + g.w - cw - margin, bot_y),
            "bottom-left" => (g.x + margin, bot_y),
            _ => (g.x + g.w - cw - margin, top_y),
        }
    };
    win.move_(x, y);
    publish_hud_rect(x, y, cw, ch, wa, cfg);
}

pub fn resize_overlay_pair(win: &gtk::Window, canvas: &gtk::DrawingArea, w: i32, h: i32) {
    canvas.set_size_request(w, h);
    win.set_size_request(w, h);
    win.resize(w, h);
}

pub fn apply_geometry(win: &gtk::Window, canvas: &gtk::DrawingArea, cfg: &AppConfig, snap: &TelemetrySnapshot) {
    let (w, h) = desktop_canvas_size(cfg, snap);
    resize_overlay_pair(win, canvas, w, h);
    reposition_window(win, cfg, snap);
}

pub fn show_and_position_dock(dock_win: &gtk::Window, dock_canvas: &gtk::DrawingArea, cfg: &AppConfig, snap: &TelemetrySnapshot) {
    let (cw, ch) = HudRenderer::compute_dock_canvas_size_bounded(cfg, snap, max_panel_logical_height(cfg));
    if let Some((mon, wa)) = primary_monitor_rects() {
        let (dx, dy) = compute_dock_pos(mon, wa, (cw, ch), cfg);
        dock_win.move_(dx, dy);
    }
    show_overlay_above(dock_win);
    dock_canvas.queue_draw();
}

pub fn step_desktop_fade(win: &gtk::Window, cfg: &AppConfig, snap: &TelemetrySnapshot, vis: &mut f64, target: f64, dt_ms: f64, instant_hide: bool) {
    if instant_hide && target <= 0.001 { *vis = 0.0; if win.is_visible() { win.hide(); } return; }
    let prev = *vis;
    let next = step_toward(prev, target, dt_ms / 210.0);
    *vis = next;
    if next > 0.001 && !win.is_visible() { win.show_all(); reposition_window(win, cfg, snap); }
    if (next - prev).abs() > 1e-4 { win.queue_draw(); }
    if next <= 0.001 && target <= 0.001 && win.is_visible() { win.hide(); }
}

fn base_pointer_events() -> EventMask {
    EventMask::BUTTON_PRESS_MASK
        | EventMask::BUTTON_RELEASE_MASK
        | EventMask::POINTER_MOTION_MASK
        | EventMask::BUTTON1_MOTION_MASK
        | EventMask::SCROLL_MASK
        | EventMask::SMOOTH_SCROLL_MASK
        | EventMask::LEAVE_NOTIFY_MASK
}

pub fn create_desktop_window(cfg: &Rc<RefCell<AppConfig>>) -> gtk::Window {
    let win = gtk::Window::new(gtk::WindowType::Toplevel);
    win.set_title("Sensor HUD");
    if let Some(screen) = gtk::prelude::WidgetExt::screen(&win) {
        if let Some(visual) = screen.rgba_visual() { win.set_visual(Some(&visual)); }
        let (w_m, c_m) = (win.clone(), cfg.clone());
        screen.connect_monitors_changed(move |_| {
            reposition_window(&w_m, &c_m.borrow(), &TelemetrySnapshot::default());
        });
    }
    win.set_app_paintable(true);
    win.set_type_hint(WindowTypeHint::Desktop);
    win.set_decorated(false);
    win.set_resizable(false);
    win.set_accept_focus(false);
    win.set_skip_taskbar_hint(true);
    win.set_skip_pager_hint(true);
    win.set_keep_below(true);
    win.stick();
    win.add_events(base_pointer_events());
    win
}

pub fn create_overlay_dock_window(title: &str) -> gtk::Window {
    let win = gtk::Window::new(gtk::WindowType::Toplevel);
    win.set_title(title);
    if let Some(screen) = gtk::prelude::WidgetExt::screen(&win) {
        if let Some(visual) = screen.rgba_visual() { win.set_visual(Some(&visual)); }
    }
    win.set_app_paintable(true);
    win.set_type_hint(WindowTypeHint::Dock);
    win.set_decorated(false);
    win.set_resizable(false);
    win.set_accept_focus(false);
    win.set_skip_taskbar_hint(true);
    win.set_skip_pager_hint(true);
    win.set_keep_above(true);
    win.stick();
    win.add_events(base_pointer_events() | EventMask::ENTER_NOTIFY_MASK);
    win
}

pub fn show_overlay_above(win: &gtk::Window) {
    win.show_all();
    win.set_keep_above(true);
    win.stick();
}
