//! Shared Cairo geometry helpers, dividers, battery pill, and header gear button.

use crate::config::AppConfig;
use crate::sensors::SensorData;
use crate::theme::ThemePalette;
use cairo::{Context, FontSlant, FontWeight};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    v.max(lo).min(hi)
}

pub fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

pub fn rounded_rect(cr: &Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let rad = r.min(w / 2.0).min(h / 2.0);
    cr.new_sub_path();
    cr.arc(x + w - rad, y + rad, rad, -FRAC_PI_2, 0.0);
    cr.arc(x + w - rad, y + h - rad, rad, 0.0, FRAC_PI_2);
    cr.arc(x + rad, y + h - rad, rad, FRAC_PI_2, PI);
    cr.arc(x + rad, y + rad, rad, PI, 3.0 * FRAC_PI_2);
    cr.close_path();
}

pub fn draw_divider(cr: &Context, x: f64, y: f64, w: f64, t: &ThemePalette, opacity: f64) {
    let (r, g, b, a) = t.divider;
    cr.set_source_rgba(r, g, b, a * opacity);
    cr.set_line_width(1.0);
    cr.move_to(x, y);
    cr.line_to(x + w, y);
    let _ = cr.stroke();
}

/// Draws the top HUD header and returns the scaled hit-rect `(x, y, w, h)` for the `⚙` button.
pub fn draw_header(
    cr: &Context,
    x: f64,
    y: f64,
    w: f64,
    phase: f64,
    data: &SensorData,
    cfg: &AppConfig,
    t: &ThemePalette,
    gear_hover: bool,
) -> (f64, f64, f64, f64) {
    let opacity = cfg.opacity;
    let scale = cfg.scale;
    let pulse = 0.65 + 0.35 * phase.sin();

    // Matte status dot (no neon halo)
    let (dr, dg, db) = t.dot;
    cr.set_source_rgba(dr, dg, db, pulse * opacity);
    cr.arc(x + 4.5, y + 14.0, 4.0, 0.0, TAU);
    let _ = cr.fill();

    // Title & subtitle
    cr.select_font_face("Adwaita Sans", FontSlant::Normal, FontWeight::Bold);
    cr.set_font_size(13.4);
    cr.set_source_rgba(t.text_hi.0, t.text_hi.1, t.text_hi.2, 0.99 * opacity);
    cr.move_to(x + 15.0, y + 15.0);
    let _ = cr.show_text("SENSOR HUD");

    cr.select_font_face("Adwaita Sans", FontSlant::Normal, FontWeight::Normal);
    cr.set_font_size(9.8);
    cr.set_source_rgba(t.text_mid.0, t.text_mid.1, t.text_mid.2, 0.96 * opacity);
    cr.move_to(x + 15.0, y + 28.5);
    let _ = cr.show_text("LM-SENSORS · TELEMETRÍA");

    // Visible tactile Settings Gear button (top-right)
    let gs = 26.0;
    let gx = x + w - gs;
    let gy = y + 3.0;
    let gear_rect = (gx * scale, gy * scale, gs * scale, gs * scale);

    rounded_rect(cr, gx, gy, gs, gs, 8.0);
    let bg_a = if gear_hover { (t.card_bg.3 * 1.25).min(0.95) } else { t.card_bg.3 };
    cr.set_source_rgba(t.card_bg.0, t.card_bg.1, t.card_bg.2, bg_a * opacity);
    let _ = cr.fill_preserve();
    if gear_hover {
        cr.set_source_rgba(t.primary.0, t.primary.1, t.primary.2, 0.80 * opacity);
    } else {
        cr.set_source_rgba(t.border.0, t.border.1, t.border.2, t.border.3 * opacity);
    }
    cr.set_line_width(1.0);
    let _ = cr.stroke();

    let (gcx, gcy) = (gx + gs / 2.0, gy + gs / 2.0);
    let gcol = if gear_hover { t.primary } else { t.text_mid };
    cr.set_source_rgba(gcol.0, gcol.1, gcol.2, 0.95 * opacity);
    for i in 0..8 {
        let ang = (i as f64) * (TAU / 8.0);
        let _ = cr.save();
        cr.translate(gcx, gcy);
        cr.rotate(ang);
        rounded_rect(cr, -1.2, -7.2, 2.4, 2.5, 0.6);
        let _ = cr.fill();
        let _ = cr.restore();
    }
    cr.set_line_width(1.8);
    cr.arc(gcx, gcy, 4.4, 0.0, TAU);
    let _ = cr.stroke();

    // Battery capsule left of gear button
    let charging = data.bat_status == "Charging";
    let badge_txt = match data.bat_cap {
        Some(c) => format!("{c}%"),
        None => "--%".to_string(),
    };
    cr.select_font_face("Adwaita Mono", FontSlant::Normal, FontWeight::Bold);
    cr.set_font_size(11.0);
    let ext = cr.text_extents(&badge_txt).map(|e| e.width()).unwrap_or(26.0);

    let bw = ext + 34.0;
    let bh = 25.0;
    let bx = gx - bw - 8.0;
    let by = y + 3.5;
    let bc = if charging { t.tertiary } else { t.secondary };

    rounded_rect(cr, bx, by, bw, bh, 8.0);
    cr.set_source_rgba(bc.0, bc.1, bc.2, 0.14 * opacity);
    let _ = cr.fill_preserve();
    cr.set_source_rgba(bc.0, bc.1, bc.2, 0.36 * opacity);
    cr.set_line_width(1.0);
    let _ = cr.stroke();

    let (ix, iy, iw, ih) = (bx + 8.5, by + 7.5, 14.0, 10.0);
    rounded_rect(cr, ix, iy, iw, ih, 2.0);
    cr.set_source_rgba(bc.0, bc.1, bc.2, 0.90 * opacity);
    cr.set_line_width(1.2);
    let _ = cr.stroke();
    cr.rectangle(ix + iw + 1.0, iy + 2.8, 1.6, 4.4);
    let _ = cr.fill();

    let lvl = clamp(data.bat_cap.unwrap_or(0) as f64 / 100.0, 0.08, 1.0);
    rounded_rect(cr, ix + 2.0, iy + 2.0, (iw - 4.0) * lvl, ih - 4.0, 1.0);
    let _ = cr.fill();

    cr.set_source_rgba(bc.0, bc.1, bc.2, opacity);
    cr.move_to(ix + iw + 6.5, by + 16.5);
    let _ = cr.show_text(&badge_txt);

    // Optional live clock
    if cfg.show_clock {
        let now_s = chrono::Local::now().format("%H:%M").to_string();
        cr.select_font_face("Adwaita Mono", FontSlant::Normal, FontWeight::Normal);
        cr.set_font_size(10.4);
        let cw = cr.text_extents(&now_s).map(|e| e.width()).unwrap_or(32.0);
        cr.set_source_rgba(t.text_mid.0, t.text_mid.1, t.text_mid.2, 0.96 * opacity);
        cr.move_to(bx - cw - 8.0, by + 16.0);
        let _ = cr.show_text(&now_s);
    }

    gear_rect
}
