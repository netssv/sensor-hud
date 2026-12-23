//! Card and borderless edge-diffused Dock backdrop renderers.

use crate::render::primitives::rounded_rect;
use crate::theme::ThemePalette;
use cairo::{Context, Content, LinearGradient, Operator};

pub const DOCK_FADE_BAND: f64 = 44.0;
pub const DOCK_PERP_PAD: f64 = 18.0;

pub fn compute_dock_layout(edge: &str, panel_w: f64, panel_h: f64) -> (f64, f64, f64, f64) {
    match edge {
        "left" => (panel_w + DOCK_FADE_BAND, panel_h + DOCK_PERP_PAD * 2.0, 0.0, DOCK_PERP_PAD),
        "top" => (panel_w + DOCK_PERP_PAD * 2.0, panel_h + DOCK_FADE_BAND, DOCK_PERP_PAD, 0.0),
        "bottom" => (panel_w + DOCK_PERP_PAD * 2.0, panel_h + DOCK_FADE_BAND, DOCK_PERP_PAD, DOCK_FADE_BAND),
        _ => (panel_w + DOCK_FADE_BAND, panel_h + DOCK_PERP_PAD * 2.0, DOCK_FADE_BAND, DOCK_PERP_PAD),
    }
}

pub fn draw_card_backdrop(
    cr: &Context,
    px: f64,
    py: f64,
    pw: f64,
    ph: f64,
    rad: f64,
    t: &ThemePalette,
    opacity: f64,
) {
    if t.is_transparent() {
        rounded_rect(cr, px - 0.75, py - 0.75, pw + 1.5, ph + 1.5, rad + 0.75);
        let outer_a = if t.is_light { 0.09 } else { 0.26 };
        cr.set_source_rgba(0.0, 0.0, 0.0, outer_a * opacity);
        cr.set_line_width(1.5);
        let _ = cr.stroke();
    } else {
        for (expand, dy, alpha) in [(8.0, 6.0, 0.08), (4.0, 3.0, 0.14), (1.5, 1.5, 0.18)] {
            rounded_rect(cr, px - expand * 0.5, py - expand * 0.2 + dy, pw + expand, ph + expand * 0.6, rad + expand * 0.3);
            cr.set_source_rgba(0.0, 0.0, 0.0, alpha * opacity);
            let _ = cr.fill();
        }
    }
    rounded_rect(cr, px, py, pw, ph, rad);
    cr.set_source_rgba(t.bg.0, t.bg.1, t.bg.2, t.bg.3 * opacity);
    let _ = cr.fill_preserve();
    cr.set_source_rgba(t.border.0, t.border.1, t.border.2, t.border.3 * opacity);
    cr.set_line_width(1.0);
    let _ = cr.stroke();
}

pub fn draw_dock_backdrop(
    cr: &Context,
    base_w: f64,
    base_h: f64,
    edge: &str,
    t: &ThemePalette,
    opacity: f64,
) {
    let a = (t.bg.3 * opacity).clamp(0.0, 1.0);
    let grad = match edge {
        "left" => LinearGradient::new(0.0, 0.0, base_w, 0.0),
        "top" => LinearGradient::new(0.0, 0.0, 0.0, base_h),
        "bottom" => LinearGradient::new(0.0, base_h, 0.0, 0.0),
        _ => LinearGradient::new(base_w, 0.0, 0.0, 0.0),
    };
    grad.add_color_stop_rgba(0.00, t.bg.0, t.bg.1, t.bg.2, a);
    grad.add_color_stop_rgba(0.68, t.bg.0, t.bg.1, t.bg.2, a * 0.92);
    grad.add_color_stop_rgba(0.84, t.bg.0, t.bg.1, t.bg.2, a * 0.62);
    grad.add_color_stop_rgba(0.94, t.bg.0, t.bg.1, t.bg.2, a * 0.22);
    grad.add_color_stop_rgba(1.00, t.bg.0, t.bg.1, t.bg.2, 0.0);

    let _ = cr.push_group_with_content(Content::ColorAlpha);
    let _ = cr.set_source(&grad);
    cr.rectangle(0.0, 0.0, base_w, base_h);
    let _ = cr.fill();

    let horizontal_edge = matches!(edge, "top" | "bottom");
    let span = if horizontal_edge { base_w } else { base_h };
    let feather = (DOCK_PERP_PAD / span.max(1.0)).clamp(0.01, 0.45);
    let mask = if horizontal_edge {
        LinearGradient::new(0.0, 0.0, base_w, 0.0)
    } else {
        LinearGradient::new(0.0, 0.0, 0.0, base_h)
    };
    mask.add_color_stop_rgba(0.0, 1.0, 1.0, 1.0, 0.0);
    mask.add_color_stop_rgba(feather, 1.0, 1.0, 1.0, 1.0);
    mask.add_color_stop_rgba(1.0 - feather, 1.0, 1.0, 1.0, 1.0);
    mask.add_color_stop_rgba(1.0, 1.0, 1.0, 1.0, 0.0);

    cr.set_operator(Operator::DestIn);
    let _ = cr.set_source(&mask);
    cr.rectangle(0.0, 0.0, base_w, base_h);
    let _ = cr.fill();
    cr.set_operator(Operator::Over);

    let _ = cr.pop_group_to_source();
    let _ = cr.paint();
}
