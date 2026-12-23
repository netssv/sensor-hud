//! Thermal hero mini-cards (CPU/GPU) and compact thermal rows.

use crate::render::primitives::{clamp, rounded_rect};
use crate::render::section_header::{draw_section_header, SectionId, SECTION_HDR_H};
use crate::render::tuning_widgets::{ControlId, HitZone};
use crate::sensors::SensorData;
use crate::theme::{Rgb, ThemePalette};
use cairo::{Context, FontSlant, FontWeight};

pub const THERMALS_H: f64 = 172.0;

pub fn temp_color_and_tag(c: Option<f64>, t: &ThemePalette) -> (Rgb, &'static str) {
    match c {
        None => (t.text_lo, "--"),
        Some(v) if v < 44.0 => (t.secondary, "FRÍO"),
        Some(v) if v < 58.0 => (t.secondary, "ÓPTIMO"),
        Some(v) if v < 74.0 => (t.tertiary, "TIBIO"),
        Some(_) => (t.danger, "ALTO"),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_thermals(
    cr: &Context,
    x: f64,
    y: f64,
    w: f64,
    data: &SensorData,
    max_temp_c: f64,
    collapsed: bool,
    hover: Option<ControlId>,
    t: &ThemePalette,
    opacity: f64,
    hits: &mut Vec<HitZone>,
) -> f64 {
    let cpu_s = data.cpu_t.map(|v| format!("{v:.0}°")).unwrap_or_else(|| "--".into());
    let gpu_s = data.gpu_t.map(|v| format!("{v:.0}°")).unwrap_or_else(|| "--".into());
    let summary = format!("CPU {cpu_s} · GPU {gpu_s}");
    let peak_t = match (data.cpu_t, data.gpu_t) { (Some(a), Some(b)) => Some(a.max(b)), (a, b) => a.or(b) };
    let (sc, _) = temp_color_and_tag(peak_t, t);
    let hy = draw_section_header(
        cr, x, y, w, SectionId::Thermals, "TÉRMICAS",
        &summary, sc, collapsed, hover, t, opacity, hits,
    );
    if collapsed {
        return hy;
    }

    let mw = (w - 10.0) / 2.0;
    let mh = 60.0;
    let my = y + hy + 4.0;
    draw_hero_card(cr, x, my, mw, mh, "CPU Tctl", data.cpu_t, 95.0, max_temp_c, t, opacity);
    draw_hero_card(cr, x + mw + 10.0, my, mw, mh, "GPU Edge", data.gpu_t, 95.0, max_temp_c, t, opacity);

    let ry = my + mh + 13.0;
    for (idx, item) in data.temps_other.iter().take(3).enumerate() {
        draw_compact_row(cr, x, ry + idx as f64 * 22.5, w, &item.label, item.temp_c, item.max_c, t, opacity);
    }
    let _ = SECTION_HDR_H;
    THERMALS_H
}

#[allow(clippy::too_many_arguments)]
fn draw_hero_card(
    cr: &Context,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    title: &str,
    temp: Option<f64>,
    max_c: f64,
    limit_c: f64,
    t: &ThemePalette,
    opacity: f64,
) {
    let (mut col, mut tag) = temp_color_and_tag(temp, t);
    if temp.map(|v| v >= limit_c).unwrap_or(false) {
        col = t.danger;
        tag = "LÍMITE";
    }
    rounded_rect(cr, x, y, w, h, 11.0);
    cr.set_source_rgba(t.card_bg.0, t.card_bg.1, t.card_bg.2, t.card_bg.3 * opacity);
    let _ = cr.fill_preserve();
    cr.set_source_rgba(t.border.0, t.border.1, t.border.2, t.border.3 * opacity);
    cr.set_line_width(1.0);
    let _ = cr.stroke();

    cr.select_font_face("Adwaita Sans", FontSlant::Normal, FontWeight::Bold);
    cr.set_font_size(10.6);
    cr.set_source_rgba(t.text_mid.0, t.text_mid.1, t.text_mid.2, 0.97 * opacity);
    cr.move_to(x + 11.0, y + 17.5);
    let _ = cr.show_text(title);

    cr.set_font_size(9.2);
    let tw = cr.text_extents(tag).map(|e| e.width()).unwrap_or(34.0) + 10.0;
    rounded_rect(cr, x + w - tw - 9.0, y + 7.5, tw, 15.0, 7.5);
    cr.set_source_rgba(col.0, col.1, col.2, 0.18 * opacity);
    let _ = cr.fill();
    cr.set_source_rgba(col.0, col.1, col.2, 0.98 * opacity);
    cr.move_to(x + w - tw - 4.0, y + 18.0);
    let _ = cr.show_text(tag);

    let t_str = temp.map(|v| format!("{v:.1}°C")).unwrap_or_else(|| "--°C".into());
    cr.select_font_face("Adwaita Mono", FontSlant::Normal, FontWeight::Bold);
    cr.set_font_size(17.5);
    cr.set_source_rgba(t.text_hi.0, t.text_hi.1, t.text_hi.2, 0.99 * opacity);
    cr.move_to(x + 11.0, y + 40.5);
    let _ = cr.show_text(&t_str);

    let (bx, by, bw, bh) = (x + 11.0, y + h - 10.0, w - 22.0, 4.5);
    rounded_rect(cr, bx, by, bw, bh, bh / 2.0);
    cr.set_source_rgba(t.track.0, t.track.1, t.track.2, t.track.3 * opacity);
    let _ = cr.fill();

    if let Some(v) = temp {
        let fw = (bw * clamp((v - 15.0) / (max_c - 15.0), 0.06, 1.0)).max(bh);
        rounded_rect(cr, bx, by, fw, bh, bh / 2.0);
        cr.set_source_rgba(col.0, col.1, col.2, 0.95 * opacity);
        let _ = cr.fill();
    }

    let lx = bx + bw * clamp((limit_c - 15.0) / (max_c - 15.0), 0.05, 0.98);
    cr.set_source_rgba(t.text_hi.0, t.text_hi.1, t.text_hi.2, 0.65 * opacity);
    cr.set_line_width(1.5);
    cr.move_to(lx, by - 2.0);
    cr.line_to(lx, by + bh + 2.0);
    let _ = cr.stroke();
}

fn draw_compact_row(
    cr: &Context,
    x: f64,
    y: f64,
    w: f64,
    label: &str,
    temp_c: f64,
    max_c: f64,
    t: &ThemePalette,
    opacity: f64,
) {
    let (col, _) = temp_color_and_tag(Some(temp_c), t);
    cr.select_font_face("Adwaita Sans", FontSlant::Normal, FontWeight::Bold);
    cr.set_font_size(10.4);
    cr.set_source_rgba(t.text_mid.0, t.text_mid.1, t.text_mid.2, 0.96 * opacity);
    cr.move_to(x, y + 11.0);
    let _ = cr.show_text(label);

    let t_str = format!("{temp_c:.1}°C");
    cr.select_font_face("Adwaita Mono", FontSlant::Normal, FontWeight::Bold);
    cr.set_font_size(10.4);
    if let Ok(ext) = cr.text_extents(&t_str) {
        cr.set_source_rgba(col.0, col.1, col.2, 0.98 * opacity);
        cr.move_to(x + w - ext.width() - ext.x_bearing(), y + 10.5);
        let _ = cr.show_text(&t_str);
    }

    let (bx, by, bw, bh) = (x + 104.0, y + 4.5, w - 158.0, 5.0);
    rounded_rect(cr, bx, by, bw, bh, bh / 2.0);
    cr.set_source_rgba(t.track.0, t.track.1, t.track.2, t.track.3 * opacity);
    let _ = cr.fill();

    let fw = (bw * clamp((temp_c - 15.0) / (max_c - 15.0), 0.05, 1.0)).max(bh);
    rounded_rect(cr, bx, by, fw, bh, bh / 2.0);
    cr.set_source_rgba(col.0, col.1, col.2, 0.95 * opacity);
    let _ = cr.fill();
}
