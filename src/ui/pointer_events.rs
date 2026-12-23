//! GTK pointer event wiring for the desktop HUD window.

use gtk::gdk::{Cursor, ScrollDirection};
use gtk::glib;
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

pub trait PointerHudHost: 'static {
    fn on_motion(&mut self, x: f64, y: f64) -> (bool, bool);
    fn on_leave(&mut self) -> bool;
    fn on_press_control(&mut self, x: f64, y: f64) -> bool;
    fn on_release_control(&mut self) -> bool;
    fn on_scroll(&mut self, delta_y: f64) -> bool;
    fn hits_gear(&self, x: f64, y: f64) -> bool;
}

pub fn attach_pointer_events<H, F>(
    win: &gtk::Window,
    canvas: &gtk::DrawingArea,
    host: Rc<RefCell<H>>,
    on_open_settings: F,
) where
    H: PointerHudHost,
    F: Fn(&gtk::Window) + Clone + 'static,
{
    let (h_m, c_m) = (host.clone(), canvas.clone());
    win.connect_motion_notify_event(move |w, ev| {
        let (x, y) = ev.position();
        let (redraw, pointer) = h_m.borrow_mut().on_motion(x, y);
        if let Some(gw) = w.window() {
            let cur = Cursor::from_name(&w.display(), if pointer { "pointer" } else { "default" });
            gw.set_cursor(cur.as_ref());
        }
        if redraw {
            c_m.queue_draw();
        }
        glib::Propagation::Proceed
    });

    let (h_l, c_l) = (host.clone(), canvas.clone());
    win.connect_leave_notify_event(move |_, _| {
        if h_l.borrow_mut().on_leave() {
            c_l.queue_draw();
        }
        glib::Propagation::Proceed
    });

    let (h_b, c_b) = (host.clone(), canvas.clone());
    win.connect_button_press_event(move |w, ev| {
        let (x, y) = ev.position();
        if (ev.button() == 1 && h_b.borrow().hits_gear(x, y)) || ev.button() == 3 {
            on_open_settings(w);
            return glib::Propagation::Stop;
        }
        if ev.button() == 1 && h_b.borrow_mut().on_press_control(x, y) {
            c_b.queue_draw();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });

    let (h_r, c_r) = (host.clone(), canvas.clone());
    win.connect_button_release_event(move |_, _| {
        if h_r.borrow_mut().on_release_control() {
            c_r.queue_draw();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });

    let (h_s, c_s) = (host, canvas.clone());
    win.connect_scroll_event(move |_, ev| {
        let delta_y = match ev.direction() {
            ScrollDirection::Up => -44.0,
            ScrollDirection::Down => 44.0,
            ScrollDirection::Smooth => ev.delta().1 * 36.0,
            _ => 0.0,
        };
        if delta_y.abs() > 0.01 && h_s.borrow_mut().on_scroll(delta_y) {
            c_s.queue_draw();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
}
