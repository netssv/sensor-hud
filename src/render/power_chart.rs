//! Cubic Bezier live power sparkline renderer.

use crate::render::primitives::{clamp, rounded_rect};
use crate::render::section_header::{draw_section_header, SectionId, SECTION_HDR_H};
use crate::render::tuning_widgets::{ControlId, HitZone};
use crate::sensors::SensorData;
use crate::theme::{Rgb, ThemePalette};
use cairo::{Context, FontSlant, FontWeight, LinearGradient, LineCap};
use std::f64::consts::TAU;

pub const POWER_H: f64 = 154.0;

#[allow(clippy::too_many_arguments)]
pub fn draw_power(
    cr: &Context,
    x: f64,
    y: f64,
    w: f64,
    data: &SensorData,
    collapsed: bool,
    hover: Option<ControlId>,
    t: &ThemePalette,
    opacity: f64,
    hits: &mut Vec<HitZone>,
) -> f64 {
    let (c_bat, c_gpu) = (t.tertiary, t.primary);
    let bat_w_txt = data.bat_w.map(|v| format!("{v:.1}W")).unwrap_or_else(|| "--".into());
    let gpu_w_txt = data.gpu_ppt_w.map(|v| format!("{v:.1}W")).unwrap_or_else(|| "--".into());
    let summary = format!("BAT {bat_w_txt} · GPU {gpu_w_txt}");
    let hy = draw_section_header(
        cr, x, y, w, SectionId::Power, "CONSUMO (W)",
        &summary, c_bat, collapsed, hover, t, opacity, hits,
    );
    if collapsed {
        return hy;
    }

    let cy = y + hy + 4.0;
    cr.set_source_rgba(c_bat.0, c_bat.1, c_bat.2, 0.95 * opacity);
    cr.arc(x + 4.0, cy + 6.0, 3.2, 0.0, TAU);
    let _ = cr.fill();
    cr.select_font_face("Adwaita Sans", FontSlant::Normal, FontWeight::Bold);
    cr.set_font_size(10.2);
    cr.set_source_rgba(t.text_mid.0, t.text_mid.1, t.text_mid.2, 0.96 * opacity);
    cr.move_to(x + 12.0, cy + 9.5);
    let _ = cr.show_text("BATERÍA");

    let bat_full = data.bat_w.map(|v| format!("{v:.2} W")).unwrap_or_else(|| "-- W".into());
    cr.select_font_face("Adwaita Mono", FontSlant::Normal, FontWeight::Bold);
    cr.set_font_size(17.5);
    cr.set_source_rgba(c_bat.0, c_bat.1, c_bat.2, 0.98 * opacity);
    cr.move_to(x, cy + 29.5);
    let _ = cr.show_text(&bat_full);

    let gpu_lbl = "GPU PPT";
    cr.select_font_face("Adwaita Sans", FontSlant::Normal, FontWeight::Bold);
    cr.set_font_size(10.2);
    let gw_lbl = cr.text_extents(gpu_lbl).map(|e| e.width()).unwrap_or(48.0);
    cr.set_source_rgba(t.text_mid.0, t.text_mid.1, t.text_mid.2, 0.96 * opacity);
    cr.move_to(x + w - gw_lbl, cy + 9.5);
    let _ = cr.show_text(gpu_lbl);
    cr.set_source_rgba(c_gpu.0, c_gpu.1, c_gpu.2, 0.95 * opacity);
    cr.arc(x + w - gw_lbl - 8.0, cy + 6.0, 3.2, 0.0, TAU);
    let _ = cr.fill();

    let gpu_full = data.gpu_ppt_w.map(|v| format!("{v:.2} W")).unwrap_or_else(|| "-- W".into());
    cr.select_font_face("Adwaita Mono", FontSlant::Normal, FontWeight::Bold);
    cr.set_font_size(17.5);
    if let Ok(ext) = cr.text_extents(&gpu_full) {
        cr.set_source_rgba(c_gpu.0, c_gpu.1, c_gpu.2, 0.98 * opacity);
        cr.move_to(x + w - ext.width() - ext.x_bearing(), cy + 29.5);
        let _ = cr.show_text(&gpu_full);
    }

    let (gx, gy, gw, gh) = (x, cy + 39.0, w, 82.0);
    rounded_rect(cr, gx, gy, gw, gh, 12.0);
    cr.set_source_rgba(t.well_bg.0, t.well_bg.1, t.well_bg.2, t.well_bg.3 * opacity);
    let _ = cr.fill_preserve();
    cr.set_source_rgba(t.border.0, t.border.1, t.border.2, t.border.3 * opacity);
    cr.set_line_width(1.0);
    let _ = cr.stroke();

    let (plot_x, plot_y, plot_w, plot_h) = (gx + 10.0, gy + 10.0, gw - 48.0, gh - 20.0);
    let peak = data.bat_hist.iter().chain(data.gpu_hist.iter()).copied().fold(8.0_f64, f64::max);
    let max_val = ((peak * 1.25) / 5.0).ceil() * 5.0;

    cr.select_font_face("Adwaita Mono", FontSlant::Normal, FontWeight::Normal);
    cr.set_font_size(9.8);
    for i in 0..3 {
        let frac = i as f64 / 2.0;
        let ly = plot_y + plot_h * frac;
        cr.set_dash(&[2.0, 3.5], 0.0);
        cr.set_source_rgba(t.text_lo.0, t.text_lo.1, t.text_lo.2, 0.30 * opacity);
        cr.set_line_width(0.9);
        cr.move_to(plot_x, ly);
        cr.line_to(plot_x + plot_w, ly);
        let _ = cr.stroke();
        cr.set_dash(&[], 0.0);

        let lbl = format!("{}W", (max_val * (1.0 - frac)).round() as i32);
        cr.set_source_rgba(t.text_mid.0, t.text_mid.1, t.text_mid.2, 0.92 * opacity);
        cr.move_to(plot_x + plot_w + 7.0, ly + 3.0);
        let _ = cr.show_text(&lbl);
    }

    draw_smooth_series(cr, &data.gpu_hist, plot_x, plot_y, plot_w, plot_h, max_val, c_gpu, t, opacity);
    draw_smooth_series(cr, &data.bat_hist, plot_x, plot_y, plot_w, plot_h, max_val, c_bat, t, opacity);
    let _ = SECTION_HDR_H;
    POWER_H
}

fn draw_smooth_series(
    cr: &Context,
    series: &[f64],
    px: f64,
    py: f64,
    pw: f64,
    ph: f64,
    max_val: f64,
    col: Rgb,
    t: &ThemePalette,
    opacity: f64,
) {
    if series.is_empty() {
        return;
    }
    let pts: Vec<(f64, f64)> = if series.len() == 1 {
        vec![(px + pw, py + ph - clamp(series[0] / max_val, 0.0, 1.0) * ph)]
    } else {
        let step = pw / (series.len() - 1) as f64;
        series
            .iter()
            .enumerate()
            .map(|(i, &v)| (px + i as f64 * step, py + ph - clamp(v / max_val, 0.0, 1.0) * ph))
            .collect()
    };

    let trace = |cr: &Context| {
        cr.move_to(pts[0].0, pts[0].1);
        for w in pts.windows(2) {
            let mx = (w[0].0 + w[1].0) * 0.5;
            cr.curve_to(mx, w[0].1, mx, w[1].1, w[1].0, w[1].1);
        }
    };

    if pts.len() >= 2 {
        cr.new_path();
        trace(cr);
        cr.line_to(pts.last().unwrap().0, py + ph);
        cr.line_to(pts[0].0, py + ph);
        cr.close_path();
        let grad = LinearGradient::new(0.0, py, 0.0, py + ph);
        grad.add_color_stop_rgba(0.0, col.0, col.1, col.2, 0.20 * opacity);
        grad.add_color_stop_rgba(1.0, col.0, col.1, col.2, 0.0);
        let _ = cr.set_source(&grad);
        let _ = cr.fill();

        cr.new_path();
        trace(cr);
        cr.set_line_cap(LineCap::Round);
        cr.set_line_width(1.8);
        cr.set_source_rgba(col.0, col.1, col.2, 0.96 * opacity);
        let _ = cr.stroke();
    }

    let (lx, ly) = *pts.last().unwrap();
    cr.set_source_rgba(col.0, col.1, col.2, 0.25 * opacity);
    cr.set_line_width(1.0);
    cr.move_to(lx, ly);
    cr.line_to(lx, py + ph);
    let _ = cr.stroke();

    cr.set_source_rgba(col.0, col.1, col.2, 0.98 * opacity);
    cr.arc(lx, ly, 3.2, 0.0, TAU);
    let _ = cr.fill();
    cr.set_source_rgba(t.text_hi.0, t.text_hi.1, t.text_hi.2, 0.95 * opacity);
    cr.arc(lx, ly, 1.3, 0.0, TAU);
    let _ = cr.fill();
}
