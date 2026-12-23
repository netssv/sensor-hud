//! Precision 270-degree radial voltage dials.

use crate::config::AppConfig;
use crate::render::hud::SmoothValues;
use crate::render::primitives::clamp;
use crate::render::section_header::{draw_section_header, SectionId, SECTION_HDR_H};
use crate::render::tuning_widgets::{ControlId, HitZone};
use crate::render::usbc_pill::{draw_peripherals_strip, draw_usbc_pill};
use crate::sensors::SensorData;
use crate::theme::{Rgb, ThemePalette};
use cairo::{Context, FontSlant, FontWeight, LineCap};
use std::f64::consts::{PI, TAU};

struct GaugeSpec<'a> {
    title: &'a str,
    sub_lbl: &'a str,
    val: Option<f64>,
    peak: Option<f64>,
    vmin: f64,
    vmax: f64,
    unit: &'a str,
    decimals: usize,
    col: Rgb,
}

pub fn compute_voltages_height(cfg: &AppConfig, collapsed: bool) -> f64 {
    if collapsed {
        return SECTION_HDR_H;
    }
    let mut h = 152.0;
    if cfg.show_usbc { h += 40.0; }
    if cfg.show_peripherals { h += 30.0; }
    h + 2.0
}

#[allow(clippy::too_many_arguments)]
pub fn draw_voltages(
    cr: &Context,
    x: f64,
    y: f64,
    w: f64,
    data: &SensorData,
    smooth: &SmoothValues,
    cfg: &AppConfig,
    collapsed: bool,
    hover: Option<ControlId>,
    t: &ThemePalette,
    hits: &mut Vec<HitZone>,
) -> f64 {
    let opacity = cfg.opacity;
    let bat_s = data.bat_v.map(|v| format!("{v:.2}V")).unwrap_or_else(|| "--".into());
    let gfx_s = data.vddgfx_mv.map(|v| format!("{v:.0}mV")).unwrap_or_else(|| "--".into());
    let summary = format!("{bat_s} · {gfx_s}");
    let hy = draw_section_header(
        cr, x, y, w, SectionId::Voltages, "VOLTAJES",
        &summary, t.text_mid, collapsed, hover, t, opacity, hits,
    );
    if collapsed {
        return hy;
    }

    let peak_of = |id: &str| data.voltage_report.rails.iter().find(|r| r.id == id).map(|r| r.peak);
    let specs = [
        GaugeSpec { title: "BATERÍA", sub_lbl: "BAT0", val: smooth.bat_v.or(data.bat_v), peak: peak_of("bat"), vmin: data.bat_min_v, vmax: data.bat_max_v, unit: "V", decimals: 2, col: t.secondary },
        GaugeSpec { title: "GPU CORE", sub_lbl: "vddgfx", val: smooth.vddgfx_mv.or(data.vddgfx_mv), peak: peak_of("vddgfx"), vmin: 0.0, vmax: 1350.0, unit: "mV", decimals: 0, col: t.primary },
        GaugeSpec { title: "GPU SoC", sub_lbl: "vddnb", val: smooth.vddnb_mv.or(data.vddnb_mv), peak: peak_of("vddnb"), vmin: 0.0, vmax: 1200.0, unit: "mV", decimals: 0, col: t.tertiary },
    ];

    let gw = w / 3.0;
    let gy = y + hy + 4.0;
    for (idx, spec) in specs.iter().enumerate() {
        let cx = x + gw * (idx as f64 + 0.5);
        let cy = gy + 49.0;
        draw_radial_gauge(cr, cx, cy, 40.0, spec, t, opacity);
    }

    let mut used_h = 152.0;
    if cfg.show_usbc {
        draw_usbc_pill(cr, x, y + used_h + 2.0, w, data, t, opacity);
        used_h += 40.0;
    }
    if cfg.show_peripherals {
        draw_peripherals_strip(cr, x, y + used_h + 2.0, w, data, t, opacity);
        used_h += 30.0;
    }
    used_h + 2.0
}

fn draw_radial_gauge(
    cr: &Context,
    cx: f64,
    cy: f64,
    r: f64,
    spec: &GaugeSpec<'_>,
    t: &ThemePalette,
    opacity: f64,
) {
    let start = PI * 0.75;
    let sweep = PI * 1.5;
    let end = start + sweep;
    let line_w = 5.6;

    cr.set_source_rgba(t.well_bg.0, t.well_bg.1, t.well_bg.2, t.well_bg.3 * opacity);
    cr.arc(cx, cy, r - 4.5, 0.0, TAU);
    let _ = cr.fill();

    cr.set_source_rgba(t.border.0, t.border.1, t.border.2, t.border.3 * 0.7 * opacity);
    cr.set_line_width(0.8);
    cr.arc(cx, cy, r - 4.5, 0.0, TAU);
    let _ = cr.stroke();

    for i in 0..=24 {
        let ang = start + (sweep * i as f64) / 24.0;
        let major = i % 6 == 0;
        let in_r = r + 4.8;
        let out_r = in_r + if major { 3.8 } else { 2.0 };
        let alpha = if major { 0.58 } else { 0.28 };
        cr.set_source_rgba(t.text_lo.0, t.text_lo.1, t.text_lo.2, alpha * opacity);
        cr.set_line_width(if major { 1.2 } else { 0.8 });
        cr.move_to(cx + ang.cos() * in_r, cy + ang.sin() * in_r);
        cr.line_to(cx + ang.cos() * out_r, cy + ang.sin() * out_r);
        let _ = cr.stroke();
    }

    cr.set_line_cap(LineCap::Round);
    cr.set_line_width(line_w);
    cr.set_source_rgba(t.track.0, t.track.1, t.track.2, t.track.3 * opacity);
    cr.arc(cx, cy, r, start, end);
    let _ = cr.stroke();

    if let Some(val) = spec.val {
        if spec.vmax > spec.vmin {
            let ratio = clamp((val - spec.vmin) / (spec.vmax - spec.vmin), 0.025, 1.0);
            let val_ang = start + sweep * ratio;
            cr.set_line_width(line_w);
            cr.set_source_rgba(spec.col.0, spec.col.1, spec.col.2, 0.96 * opacity);
            cr.arc(cx, cy, r, start, val_ang);
            let _ = cr.stroke();

            let tx = cx + val_ang.cos() * r;
            let ty = cy + val_ang.sin() * r;
            cr.set_source_rgba(t.text_hi.0, t.text_hi.1, t.text_hi.2, 0.96 * opacity);
            cr.arc(tx, ty, 2.2, 0.0, TAU);
            let _ = cr.fill();
        }
        if let Some(pk) = spec.peak.filter(|&p| p > val && spec.vmax > spec.vmin) {
            let pr = clamp((pk - spec.vmin) / (spec.vmax - spec.vmin), 0.025, 1.0);
            let pa = start + sweep * pr;
            cr.set_source_rgba(t.tertiary.0, t.tertiary.1, t.tertiary.2, 0.92 * opacity);
            cr.set_line_width(2.0);
            cr.move_to(cx + pa.cos() * (r - 4.5), cy + pa.sin() * (r - 4.5));
            cr.line_to(cx + pa.cos() * (r + 4.5), cy + pa.sin() * (r + 4.5));
            let _ = cr.stroke();
        }
    }

    let val_txt = match spec.val {
        Some(v) => format!("{v:.dec$}", dec = spec.decimals),
        None => "--".to_string(),
    };
    draw_centered(cr, cx, cy + 4.0, &val_txt, "Adwaita Mono", FontWeight::Bold, if spec.decimals == 0 { 17.5 } else { 16.5 }, t.text_hi, 0.99 * opacity);
    draw_centered(cr, cx, cy + 18.5, spec.unit, "Adwaita Sans", FontWeight::Bold, 10.2, spec.col, 0.98 * opacity);
    draw_centered(cr, cx, cy + r + 15.5, spec.title, "Adwaita Sans", FontWeight::Bold, 10.6, t.text_hi, 0.96 * opacity);
    draw_centered(cr, cx, cy + r + 26.5, spec.sub_lbl, "Adwaita Mono", FontWeight::Normal, 9.6, t.text_mid, 0.95 * opacity);
}

#[allow(clippy::too_many_arguments)]
fn draw_centered(cr: &Context, cx: f64, y: f64, txt: &str, font: &str, wt: FontWeight, size: f64, col: Rgb, alpha: f64) {
    cr.select_font_face(font, FontSlant::Normal, wt);
    cr.set_font_size(size);
    if let Ok(ext) = cr.text_extents(txt) {
        cr.set_source_rgba(col.0, col.1, col.2, alpha);
        cr.move_to(cx - ext.width() / 2.0 - ext.x_bearing(), y);
        let _ = cr.show_text(txt);
    }
}
