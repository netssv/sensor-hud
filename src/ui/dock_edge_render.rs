//! Cairo renderer for the edge activation strip, subtle handle, and push-force progress.

use crate::render::primitives::rounded_rect;
use crate::theme::ThemePalette;
use crate::ui::dock_math::DockEdge;
use cairo::{Context, Operator};

#[allow(clippy::too_many_arguments)]
pub fn draw_edge_strip(
    cr: &Context,
    w: f64,
    h: f64,
    edge: DockEdge,
    ratio: f64,
    preview: bool,
    show_handle: bool,
    t: &ThemePalette,
    alpha: f64,
) {
    let _ = cr.save();
    cr.set_source_rgba(0.0, 0.0, 0.0, 0.0);
    cr.set_operator(Operator::Source);
    let _ = cr.paint();
    let _ = cr.restore();

    let a = alpha.clamp(0.0, 1.0);
    if a <= 0.004 {
        return;
    }

    if preview {
        rounded_rect(cr, 0.75, 0.75, (w - 1.5).max(1.0), (h - 1.5).max(1.0), 3.0);
        cr.set_source_rgba(t.primary.0, t.primary.1, t.primary.2, 0.26 * a);
        let _ = cr.fill_preserve();
        cr.set_source_rgba(t.primary.0, t.primary.1, t.primary.2, 0.90 * a);
        cr.set_line_width(1.5);
        let _ = cr.stroke();
    } else if show_handle {
        draw_edge_bar(cr, w, h, edge, 0.34, 2.0, (t.text_mid.0, t.text_mid.1, t.text_mid.2, 0.32 * a));
    }

    if ratio > 0.01 {
        draw_edge_bar(
            cr,
            w,
            h,
            edge,
            0.20 + 0.80 * ratio.clamp(0.0, 1.0),
            3.0,
            (t.primary.0, t.primary.1, t.primary.2, 0.92 * a),
        );
    }
}

fn draw_edge_bar(
    cr: &Context,
    w: f64,
    h: f64,
    edge: DockEdge,
    span_frac: f64,
    thick: f64,
    rgba: (f64, f64, f64, f64),
) {
    let (rx, ry, rw, rh) = match edge {
        DockEdge::Right => {
            let bh = (h * span_frac).max(14.0).min(h);
            ((w - thick).max(0.0), (h - bh) * 0.5, thick.min(w), bh)
        }
        DockEdge::Left => {
            let bh = (h * span_frac).max(14.0).min(h);
            (0.0, (h - bh) * 0.5, thick.min(w), bh)
        }
        DockEdge::Top => {
            let bw = (w * span_frac).max(24.0).min(w);
            ((w - bw) * 0.5, 0.0, bw, thick.min(h))
        }
        DockEdge::Bottom => {
            let bw = (w * span_frac).max(24.0).min(w);
            ((w - bw) * 0.5, (h - thick).max(0.0), bw, thick.min(h))
        }
    };
    rounded_rect(cr, rx, ry, rw, rh, 1.5);
    cr.set_source_rgba(rgba.0, rgba.1, rgba.2, rgba.3);
    let _ = cr.fill();
}
