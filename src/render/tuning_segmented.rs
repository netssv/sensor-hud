//! Matte tactile segmented capsule selector for Cairo HUD controls.

use crate::render::primitives::rounded_rect;
use crate::render::tuning_widgets::{ControlId, HitZone};
use crate::theme::{Rgb, ThemePalette};
use cairo::{Context, FontSlant, FontWeight};

#[allow(clippy::too_many_arguments)]
pub fn draw_segmented_bar<const N: usize>(
    cr: &Context,
    x: f64,
    y: f64,
    w: f64,
    title: &str,
    items: [(&str, ControlId, Rgb); N],
    active_idx: usize,
    hover: Option<ControlId>,
    t: &ThemePalette,
    opacity: f64,
    hits: &mut Vec<HitZone>,
) {
    cr.select_font_face("Adwaita Sans", FontSlant::Normal, FontWeight::Bold);
    cr.set_font_size(10.6);
    cr.set_source_rgba(t.text_mid.0, t.text_mid.1, t.text_mid.2, 0.97 * opacity);
    cr.move_to(x, y + 11.5);
    let _ = cr.show_text(title);

    let (active_lbl, _, active_col) = items[active_idx.min(N - 1)];
    cr.select_font_face("Adwaita Mono", FontSlant::Normal, FontWeight::Bold);
    cr.set_font_size(10.4);
    if let Ok(ext) = cr.text_extents(active_lbl) {
        cr.set_source_rgba(active_col.0, active_col.1, active_col.2, 0.98 * opacity);
        cr.move_to(x + w - ext.width() - ext.x_bearing(), y + 11.5);
        let _ = cr.show_text(active_lbl);
    }

    let (cy, ch) = (y + 18.0, 26.0);
    rounded_rect(cr, x, cy, w, ch, 8.0);
    cr.set_source_rgba(t.well_bg.0, t.well_bg.1, t.well_bg.2, t.well_bg.3 * opacity);
    let _ = cr.fill_preserve();
    cr.set_source_rgba(t.border.0, t.border.1, t.border.2, t.border.3 * opacity);
    cr.set_line_width(1.0);
    let _ = cr.stroke();

    let (pad, gap) = (3.0, 4.0);
    let sw = (w - pad * 2.0 - gap * (N as f64 - 1.0)) / N as f64;
    let sh = ch - pad * 2.0;

    for (idx, (lbl, id, col)) in items.iter().enumerate() {
        let sx = x + pad + idx as f64 * (sw + gap);
        let sy = cy + pad;
        let is_active = idx == active_idx;
        let is_hover = hover == Some(*id);

        if is_active || is_hover {
            rounded_rect(cr, sx, sy, sw, sh, 6.0);
            if is_active {
                cr.set_source_rgba(col.0, col.1, col.2, 0.22 * opacity);
                let _ = cr.fill_preserve();
                cr.set_source_rgba(col.0, col.1, col.2, 0.78 * opacity);
                cr.set_line_width(1.0);
                let _ = cr.stroke();
            } else {
                cr.set_source_rgba(t.card_bg.0, t.card_bg.1, t.card_bg.2, 0.95 * opacity);
                let _ = cr.fill();
            }
        }

        cr.select_font_face(
            "Adwaita Sans",
            FontSlant::Normal,
            if is_active { FontWeight::Bold } else { FontWeight::Normal },
        );
        cr.set_font_size(10.4);
        let txt_col = if is_active { t.text_hi } else { t.text_mid };
        cr.set_source_rgba(txt_col.0, txt_col.1, txt_col.2, 0.98 * opacity);
        if let Ok(ext) = cr.text_extents(lbl) {
            cr.move_to(sx + (sw - ext.width()) / 2.0 - ext.x_bearing(), sy + 13.8);
            let _ = cr.show_text(lbl);
        }

        hits.push(HitZone { id: *id, rect: (sx, cy, sw, ch), track_x: sx, track_w: sw });
    }
}
