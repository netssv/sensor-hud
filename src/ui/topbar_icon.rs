//! Top-bar Windows-style 4-pane grid icon for instant Dock toggle.

use crate::config::AppConfig;
use crate::render::primitives::rounded_rect;
use crate::theme::{theme_by_id, ThemePalette};
use crate::ui::hud_host::HudState;
use crate::ui::window_geometry::{create_overlay_dock_window, primary_monitor_rects};
use cairo::{Context, Operator};
use gtk::gdk::{Cursor, NotifyType};
use gtk::glib;
use gtk::prelude::*;
use std::cell::RefCell;
use std::process::Command;
use std::rc::Rc;

const TAB_W: i32 = 32;
const TAB_H: i32 = 24;

pub struct TopbarIcon {
    win: gtk::Window,
    canvas: gtk::DrawingArea,
    native_ext_active: bool,
    inner: Rc<RefCell<TopbarInner>>,
}

struct TopbarInner {
    hovered: bool,
    dock_open: bool,
    theme_id: String,
    opacity: f64,
}

fn is_gnome_ext_active() -> bool {
    Command::new("gnome-extensions")
        .args(["info", "sensor-hud-tray@rodrigo"])
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.contains("State: ACTIVE") || s.contains("Estado: ACTIVO"))
        .unwrap_or(false)
}

impl TopbarIcon {
    pub fn new<T, S>(state: &Rc<RefCell<HudState>>, on_toggle: T, on_settings: S) -> Self
    where
        T: Fn() + Clone + 'static,
        S: Fn(&gtk::Window) + Clone + 'static,
    {
        let native_ext_active = is_gnome_ext_active();
        let cfg = state.borrow().cfg.borrow().clone();
        let inner = Rc::new(RefCell::new(TopbarInner {
            hovered: false,
            dock_open: false,
            theme_id: cfg.theme,
            opacity: cfg.opacity,
        }));

        let win = create_overlay_dock_window("Sensor HUD Topbar");
        win.set_size_request(TAB_W, TAB_H);
        win.resize(TAB_W, TAB_H);
        let canvas = gtk::DrawingArea::new();
        canvas.set_size_request(TAB_W, TAB_H);
        win.add(&canvas);

        let in_d = inner.clone();
        canvas.connect_draw(move |_, cr| {
            let d = in_d.borrow();
            draw_topbar_tab(cr, theme_by_id(&d.theme_id), d.opacity, d.hovered, d.dock_open);
            glib::Propagation::Proceed
        });

        let (in_e, c_e) = (inner.clone(), canvas.clone());
        win.connect_enter_notify_event(move |w, _| {
            in_e.borrow_mut().hovered = true;
            if let Some(gw) = w.window() {
                let cur = Cursor::from_name(&w.display(), "pointer");
                gw.set_cursor(cur.as_ref());
            }
            c_e.queue_draw();
            glib::Propagation::Proceed
        });
        let (in_l, c_l) = (inner.clone(), canvas.clone());
        win.connect_leave_notify_event(move |_, ev| {
            if ev.detail() != NotifyType::Inferior {
                in_l.borrow_mut().hovered = false;
                c_l.queue_draw();
            }
            glib::Propagation::Proceed
        });
        win.connect_button_press_event(move |w, ev| {
            if ev.button() == 1 {
                on_toggle();
                return glib::Propagation::Stop;
            }
            if ev.button() == 3 {
                on_settings(w);
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });

        Self { win, canvas, native_ext_active, inner }
    }

    pub fn sync(&self, cfg: &AppConfig, dock_open: bool, ext_active: bool) {
        {
            let mut d = self.inner.borrow_mut();
            d.dock_open = dock_open;
            d.theme_id = cfg.theme.clone();
            d.opacity = cfg.opacity;
        }
        if self.native_ext_active || ext_active || !cfg.dock_enabled || !cfg.dock_show_topbar_icon {
            self.win.hide();
            return;
        }
        if let Some((mon, wa)) = primary_monitor_rects() {
            let x = (mon.x + mon.w - TAB_W - 8).clamp(wa.x, wa.x + (wa.w - TAB_W).max(0));
            let y = wa.y.max(mon.y);
            self.win.show_all();
            self.win.set_keep_above(true);
            self.win.stick();
            self.win.move_(x, y);
        }
        self.canvas.queue_draw();
    }

    pub fn destroy(&self) {
        self.win.close();
    }
}

fn draw_topbar_tab(cr: &Context, t: &ThemePalette, opacity: f64, hovered: bool, dock_open: bool) {
    let _ = cr.save();
    cr.set_source_rgba(0.0, 0.0, 0.0, 0.0);
    cr.set_operator(Operator::Source);
    let _ = cr.paint();
    let _ = cr.restore();

    let (w, h) = (TAB_W as f64, TAB_H as f64);
    let bg_a = if hovered { (t.bg.3.max(0.55) + 0.16).min(0.95) } else { t.bg.3.max(0.48) };
    rounded_rect(cr, 1.0, -6.0, w - 2.0, h + 5.0, 7.0);
    cr.set_source_rgba(t.bg.0, t.bg.1, t.bg.2, bg_a * opacity);
    let _ = cr.fill_preserve();
    let brd = if hovered || dock_open { t.primary } else { (t.border.0, t.border.1, t.border.2) };
    let brd_a = if hovered || dock_open { 0.72 } else { t.border.3.max(0.22) };
    cr.set_source_rgba(brd.0, brd.1, brd.2, brd_a * opacity);
    cr.set_line_width(1.0);
    let _ = cr.stroke();

    // Windows-style 4-pane grid icon (2x2 tiles)
    let tile = 5.2;
    let gap = 2.0;
    let x0 = (w - (tile * 2.0 + gap)) * 0.5;
    let y0 = (h - (tile * 2.0 + gap)) * 0.5 + 0.5;
    for row in 0..2 {
        for col in 0..2 {
            let tx = x0 + col as f64 * (tile + gap);
            let ty = y0 + row as f64 * (tile + gap);
            rounded_rect(cr, tx, ty, tile, tile, 1.1);
            if dock_open && row == 1 && col == 1 {
                cr.set_source_rgba(t.primary.0, t.primary.1, t.primary.2, 0.96);
            } else {
                let ink_a = if hovered { 0.98 } else { 0.86 };
                cr.set_source_rgba(t.text_hi.0, t.text_hi.1, t.text_hi.2, ink_a);
            }
            let _ = cr.fill();
        }
    }
}
