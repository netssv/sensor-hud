//! Real-time voltage peaks, manual healthy margins, and hardware power consumers renderer.

use crate::render::primitives::{clamp, rounded_rect};
use crate::render::section_header::{draw_section_header, SectionId, SECTION_HDR_H};
use crate::render::tuning_widgets::{ControlId, HitZone};
use crate::sensors::SensorData;
use crate::sensors_consumers::PowerConsumer;
use crate::sensors_voltage::{RailHealth, RailSeverity};
use crate::theme::{Rgb, ThemePalette};
use cairo::{Context, FontSlant, FontWeight};

const RAIL_H: f64 = 44.0;
const CONSUMER_H: f64 = 24.0;

pub fn compute_voltage_health_height(data: &SensorData, collapsed: bool) -> f64 {
    if collapsed { return SECTION_HDR_H; }
    let rails_h = data.voltage_report.rails.len() as f64 * RAIL_H;
    let cons_n = data.consumers.len().min(5);
    let cons_h = if cons_n > 0 { 22.0 + cons_n as f64 * CONSUMER_H } else { 0.0 };
    SECTION_HDR_H + 26.0 + rails_h + 30.0 + cons_h + 4.0
}

fn severity_style(sev: RailSeverity, t: &ThemePalette) -> (Rgb, &'static str) {
    match sev {
        RailSeverity::Optimal => (t.secondary, "ÓPTIMO"),
        RailSeverity::Elevated => (t.tertiary, "VIGILAR"),
        RailSeverity::Risk => (t.danger, "RIESGO"),
    }
}

fn fmt_val(v: f64, unit: &str) -> String {
    if unit == "V" { format!("{v:.2}V") } else { format!("{v:.0}mV") }
}

fn text_at(cr: &Context, x: f64, y: f64, txt: &str, font: &str, wt: FontWeight, sz: f64, c: Rgb, a: f64) {
    cr.select_font_face(font, FontSlant::Normal, wt);
    cr.set_font_size(sz);
    cr.set_source_rgba(c.0, c.1, c.2, a);
    cr.move_to(x, y);
    let _ = cr.show_text(txt);
}

#[allow(clippy::too_many_arguments)]
pub fn draw_voltage_health_section(
    cr: &Context, x: f64, y: f64, w: f64, data: &SensorData, collapsed: bool,
    hover: Option<ControlId>, t: &ThemePalette, opacity: f64, hits: &mut Vec<HitZone>,
) -> f64 {
    let rep = &data.voltage_report;
    let (sev_col, sev_lbl) = severity_style(rep.worst, t);
    let cell_s = rep.rails.first().and_then(|r| r.per_cell_v)
        .map(|c| format!("{}S · {c:.2}V/c · ", rep.bat_cells)).unwrap_or_default();
    let summary = if rep.total_spikes > 0 { format!("{cell_s}{}p · {sev_lbl}", rep.total_spikes) } else { format!("{cell_s}{sev_lbl}") };

    let mut cy = y + draw_section_header(
        cr, x, y, w, SectionId::VoltageHealth, "MÁRGENES Y CONSUMO",
        &summary, sev_col, collapsed, hover, t, opacity, hits,
    );
    if collapsed { return SECTION_HDR_H; }

    let badge_w = 58.0;
    rounded_rect(cr, x, cy + 2.0, badge_w, 18.0, 9.0);
    cr.set_source_rgba(sev_col.0, sev_col.1, sev_col.2, 0.18 * opacity);
    let _ = cr.fill();
    cr.select_font_face("Adwaita Sans", FontSlant::Normal, FontWeight::Bold);
    cr.set_font_size(9.2);
    let bw = cr.text_extents(sev_lbl).map(|e| e.width() + e.x_bearing()).unwrap_or(42.0);
    text_at(cr, x + (badge_w - bw) / 2.0, cy + 14.2, sev_lbl, "Adwaita Sans", FontWeight::Bold, 9.2, sev_col, 0.98 * opacity);

    let dir = if rep.bat_charging { "↑" } else { "↓" };
    let rate_txt = match (rep.bat_current_a, rep.bat_c_rate) {
        (Some(a), Some(c)) => format!("{}S · {dir}{a:.2}A · {c:.2}C", rep.bat_cells),
        _ => format!("{}S · Sin descarga", rep.bat_cells),
    };
    text_at(cr, x + badge_w + 8.0, cy + 14.5, &rate_txt, "Adwaita Mono", FontWeight::Normal, 9.8, t.text_mid, 0.96 * opacity);

    let (rw, rx) = (64.0, x + w - 64.0);
    let r_hov = hover == Some(ControlId::ResetVoltagePeaks);
    rounded_rect(cr, rx, cy + 1.0, rw, 19.0, 7.0);
    cr.set_source_rgba(t.card_bg.0, t.card_bg.1, t.card_bg.2, (if r_hov { 0.96 } else { t.card_bg.3 }) * opacity);
    let _ = cr.fill_preserve();
    let bc = if r_hov { t.primary } else { (t.border.0, t.border.1, t.border.2) };
    cr.set_source_rgba(bc.0, bc.1, bc.2, (if r_hov { 0.85 } else { t.border.3 }) * opacity);
    cr.set_line_width(1.0);
    let _ = cr.stroke();
    let tc = if r_hov { t.primary } else { t.text_mid };
    text_at(cr, rx + 8.0, cy + 13.8, "↺ Picos", "Adwaita Sans", FontWeight::Bold, 9.6, tc, 0.98 * opacity);
    hits.push(HitZone { id: ControlId::ResetVoltagePeaks, rect: (rx, cy, rw, 22.0), track_x: rx, track_w: rw });
    cy += 26.0;

    for rail in &rep.rails {
        draw_rail_card(cr, x, cy, w, rail, t, opacity);
        cy += RAIL_H;
    }

    rounded_rect(cr, x, cy + 1.0, w, 24.0, 8.0);
    cr.set_source_rgba(t.well_bg.0, t.well_bg.1, t.well_bg.2, t.well_bg.3 * opacity);
    let _ = cr.fill_preserve();
    cr.set_source_rgba(sev_col.0, sev_col.1, sev_col.2, 0.35 * opacity);
    cr.set_line_width(1.0);
    let _ = cr.stroke();
    text_at(cr, x + 9.0, cy + 16.5, &rep.advice, "Adwaita Sans", FontWeight::Normal, 9.8, t.text_hi, 0.96 * opacity);
    cy += 30.0;

    if !data.consumers.is_empty() {
        text_at(cr, x, cy + 12.0, "DISPOSITIVOS Y CONSUMO", "Adwaita Sans", FontWeight::Bold, 10.0, t.text_mid, 0.96 * opacity);
        cy += 22.0;
        let max_w = data.consumers.iter().map(|c| c.watts).fold(6.0_f64, f64::max);
        for c in data.consumers.iter().take(5) {
            draw_consumer_row(cr, x, cy, w, c, max_w, t, opacity);
            cy += CONSUMER_H;
        }
    }
    cy - y + 4.0
}

fn draw_rail_card(cr: &Context, x: f64, y: f64, w: f64, r: &RailHealth, t: &ThemePalette, opacity: f64) {
    let (sc, _) = severity_style(r.status, t);
    rounded_rect(cr, x, y, w, RAIL_H - 4.0, 9.0);
    cr.set_source_rgba(t.card_bg.0, t.card_bg.1, t.card_bg.2, t.card_bg.3 * opacity);
    let _ = cr.fill_preserve();
    cr.set_source_rgba(t.border.0, t.border.1, t.border.2, t.border.3 * opacity);
    cr.set_line_width(1.0);
    let _ = cr.stroke();

    text_at(cr, x + 10.0, y + 14.5, r.label, "Adwaita Sans", FontWeight::Bold, 10.4, t.text_hi, 0.98 * opacity);
    let peak_txt = format!("{} · Pico {}", fmt_val(r.cur, r.unit), fmt_val(r.peak, r.unit));
    cr.select_font_face("Adwaita Mono", FontSlant::Normal, FontWeight::Bold);
    cr.set_font_size(10.0);
    let pw = cr.text_extents(&peak_txt).map(|e| e.width()).unwrap_or(110.0);
    text_at(cr, x + w - pw - 10.0, y + 14.5, &peak_txt, "Adwaita Mono", FontWeight::Bold, 10.0, sc, 0.98 * opacity);
    text_at(cr, x + 10.0, y + 30.5, &r.range_hint, "Adwaita Mono", FontWeight::Normal, 9.4, t.text_lo, 0.96 * opacity);

    let (bx, by, bw, bh) = (x + w - 122.0, y + 24.5, 112.0, 4.5);
    let span_lo = (r.ideal_lo * 0.88).max(0.0);
    let span_hi = (r.warn_hi * 1.06).max(span_lo + 1.0);
    rounded_rect(cr, bx, by, bw, bh, 2.2);
    cr.set_source_rgba(t.track.0, t.track.1, t.track.2, t.track.3 * opacity);
    let _ = cr.fill();

    let ok_x = bx + bw * clamp((r.ideal_lo - span_lo) / (span_hi - span_lo), 0.0, 1.0);
    let ok_x2 = bx + bw * clamp((r.ideal_hi - span_lo) / (span_hi - span_lo), 0.0, 1.0);
    rounded_rect(cr, ok_x, by, (ok_x2 - ok_x).max(4.0), bh, 2.0);
    cr.set_source_rgba(t.secondary.0, t.secondary.1, t.secondary.2, 0.45 * opacity);
    let _ = cr.fill();

    let cur_x = bx + bw * clamp((r.cur - span_lo) / (span_hi - span_lo), 0.0, 1.0);
    let pk_x = bx + bw * clamp((r.peak - span_lo) / (span_hi - span_lo), 0.0, 1.0);
    cr.set_source_rgba(t.tertiary.0, t.tertiary.1, t.tertiary.2, 0.92 * opacity);
    cr.set_line_width(1.6);
    cr.move_to(pk_x, by - 2.0);
    cr.line_to(pk_x, by + bh + 2.0);
    let _ = cr.stroke();
    cr.set_source_rgba(sc.0, sc.1, sc.2, 0.98 * opacity);
    cr.arc(cur_x, by + bh / 2.0, 3.2, 0.0, std::f64::consts::TAU);
    let _ = cr.fill();
}

fn draw_consumer_row(
    cr: &Context, x: f64, y: f64, w: f64, c: &PowerConsumer, max_w: f64, t: &ThemePalette, opacity: f64,
) {
    let accent = if c.high_draw { t.danger } else if c.watts >= 4.0 { t.tertiary } else if c.active { t.secondary } else { t.text_lo };
    text_at(cr, x, y + 11.5, &c.name, "Adwaita Sans", FontWeight::Bold, 10.0, t.text_hi, (if c.active { 0.96 } else { 0.78 }) * opacity);
    text_at(cr, x + 124.0, y + 11.5, &c.detail, "Adwaita Mono", FontWeight::Normal, 9.4, t.text_lo, 0.94 * opacity);

    let w_txt = if c.active && c.watts > 0.01 { format!("{:.1} W", c.watts) } else if c.active { "Activo".into() } else { "Susp".into() };
    cr.select_font_face("Adwaita Mono", FontSlant::Normal, FontWeight::Bold);
    cr.set_font_size(10.0);
    let ww = cr.text_extents(&w_txt).map(|e| e.width()).unwrap_or(44.0);
    text_at(cr, x + w - ww, y + 11.5, &w_txt, "Adwaita Mono", FontWeight::Bold, 10.0, accent, 0.98 * opacity);

    rounded_rect(cr, x, y + 16.5, w, 3.5, 1.75);
    cr.set_source_rgba(t.track.0, t.track.1, t.track.2, t.track.3 * opacity);
    let _ = cr.fill();
    if c.watts > 0.01 {
        let fw = (w * clamp(c.watts / max_w.max(1.0), 0.04, 1.0)).max(4.0);
        rounded_rect(cr, x, y + 16.5, fw, 3.5, 1.75);
        cr.set_source_rgba(accent.0, accent.1, accent.2, 0.92 * opacity);
        let _ = cr.fill();
    }
}
