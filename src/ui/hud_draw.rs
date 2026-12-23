//! Desktop HUD canvas drawing and workarea-bounded logical viewport height helpers.

use crate::config::AppConfig;
use crate::render::dock_backdrop::{DOCK_FADE_BAND, DOCK_PERP_PAD};
use crate::render::hud::MARGIN_Y;
use crate::ui::dock_math::{slide_translation, smoothstep, DockEdge};
use crate::ui::hud_host::HudState;
use crate::ui::window_geometry::primary_monitor_rects;
use cairo::{Content, Operator};
use gtk::glib;
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

pub fn max_panel_logical_height(cfg: &AppConfig) -> Option<f64> {
    let (_, wa) = primary_monitor_rects()?;
    let scale = cfg.scale.max(0.5);
    let max_h = if cfg.dock_enabled {
        let pad = if matches!(cfg.dock_edge.as_str(), "top" | "bottom") {
            DOCK_FADE_BAND
        } else {
            DOCK_PERP_PAD * 2.0
        };
        (wa.h as f64 - 16.0) / scale - pad
    } else {
        (wa.h as f64 - 28.0) / scale - (MARGIN_Y * 2.0 + 8.0)
    };
    Some(max_h.max(260.0))
}

pub fn install_canvas_draw(canvas: &gtk::DrawingArea, state: &Rc<RefCell<HudState>>) {
    let st_draw = state.clone();
    canvas.connect_draw(move |w, cr| {
        let _ = cr.save();
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.0);
        cr.set_operator(Operator::Source);
        let _ = cr.paint();
        let _ = cr.restore();
        let mut s = st_draw.borrow_mut();
        let alpha = smoothstep(s.desktop_vis);
        if alpha <= 0.002 {
            return glib::Propagation::Proceed;
        }
        let (cfg_s, snap_s, tun_s) = (s.cfg.borrow().clone(), s.snap.clone(), s.tuning.clone());
        let (gh, hc, dc) = (s.gear_hover, s.hover_ctrl, s.drag.as_ref().map(|d| d.id));
        let scroll_y = s.scroll_y;
        let max_h = max_panel_logical_height(&cfg_s);
        if alpha < 0.998 {
            let _ = cr.push_group_with_content(Content::ColorAlpha);
            if cfg_s.dock_enabled {
                let alloc = w.allocation();
                let edge = DockEdge::from_str(&cfg_s.dock_edge);
                let (tx, ty) = slide_translation(edge, alpha, alloc.width() as f64, alloc.height() as f64);
                cr.translate(tx * 0.08, ty * 0.08);
            }
            s.renderer.render_with_mode(
                cr, &snap_s, &cfg_s, &tun_s, gh, hc, dc, cfg_s.dock_enabled, scroll_y, max_h,
            );
            let _ = cr.pop_group_to_source();
            let _ = cr.paint_with_alpha(alpha);
        } else {
            s.renderer.render_with_mode(
                cr, &snap_s, &cfg_s, &tun_s, gh, hc, dc, cfg_s.dock_enabled, scroll_y, max_h,
            );
        }
        glib::Propagation::Proceed
    });
}
