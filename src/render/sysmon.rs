//! System metrics (CPU, Memory/Swap, and Kernel PSI pressure) Cairo renderer.

use crate::render::primitives::{clamp, rounded_rect};
use crate::render::section_header::{draw_section_header, SectionId, SECTION_HDR_H};
use crate::render::tuning_widgets::{ControlId, HitZone};
use crate::sysmon::metrics::SystemMetrics;
use crate::theme::{Rgb, ThemePalette};
use cairo::{Context, FontSlant, FontWeight};

pub const SYSMON_H: f64 = 100.0;

#[allow(clippy::too_many_arguments)]
pub fn draw_sysmon_section(
    cr: &Context,
    x: f64,
    y: f64,
    w: f64,
    m: &SystemMetrics,
    collapsed: bool,
    hover: Option<ControlId>,
    t: &ThemePalette,
    opacity: f64,
    hits: &mut Vec<HitZone>,
) -> f64 {
    let summary = format!("CPU {:.0}% · RAM {:.0}% · L{:.2}", m.cpu_pct, m.ram_pct, m.load_1m);
    let hy = draw_section_header(
        cr, x, y, w, SectionId::Sysmon, "SISTEMA",
        &summary, t.text_mid, collapsed, hover, t, opacity, hits,
    );
    if collapsed {
        return hy;
    }

    let gap = 8.0;
    let cw = (w - gap) / 2.0;
    let cy = y + hy + 4.0;

    let cpu_col = if m.cpu_pct >= 85.0 { t.danger } else if m.cpu_pct >= 65.0 { t.tertiary } else { t.primary };
    let cpu_val = format!("{:.0}%", m.cpu_pct);
    let cpu_sub = m.cpu_avg_ghz.map(|g| format!("{g:.2} GHz")).unwrap_or_else(|| "-- GHz".into());
    draw_sys_card(cr, x, cy, cw, "CPU", &cpu_val, &cpu_sub, m.cpu_pct / 100.0, cpu_col, t, opacity);

    let ram_col = if m.ram_pct >= 88.0 { t.danger } else if m.ram_pct >= 75.0 { t.tertiary } else { t.secondary };
    let ram_val = format!("{:.1}/{:.0}G", m.ram_used_gb, m.ram_total_gb);
    let ram_sub = format!("Swap {:.1}G", m.swap_used_gb);
    draw_sys_card(cr, x + cw + gap, cy, cw, "MEMORIA", &ram_val, &ram_sub, m.ram_pct / 100.0, ram_col, t, opacity);

    draw_psi_strip(cr, x, cy + 53.0, w, m, t, opacity);
    let _ = SECTION_HDR_H;
    SYSMON_H
}

#[allow(clippy::too_many_arguments)]
fn draw_sys_card(
    cr: &Context,
    x: f64,
    y: f64,
    w: f64,
    title: &str,
    val_txt: &str,
    sub_txt: &str,
    frac: f64,
    accent: Rgb,
    t: &ThemePalette,
    opacity: f64,
) {
    let h = 48.0;
    rounded_rect(cr, x, y, w, h, 9.0);
    cr.set_source_rgba(t.card_bg.0, t.card_bg.1, t.card_bg.2, t.card_bg.3 * opacity);
    let _ = cr.fill_preserve();
    cr.set_source_rgba(t.border.0, t.border.1, t.border.2, t.border.3 * opacity);
    cr.set_line_width(1.0);
    let _ = cr.stroke();

    cr.select_font_face("Adwaita Sans", FontSlant::Normal, FontWeight::Bold);
    cr.set_font_size(10.0);
    cr.set_source_rgba(t.text_mid.0, t.text_mid.1, t.text_mid.2, 0.96 * opacity);
    cr.move_to(x + 9.0, y + 15.0);
    let _ = cr.show_text(title);

    cr.select_font_face("Adwaita Mono", FontSlant::Normal, FontWeight::Normal);
    cr.set_font_size(9.6);
    let sw = cr.text_extents(sub_txt).map(|e| e.width()).unwrap_or(44.0);
    cr.set_source_rgba(t.text_lo.0, t.text_lo.1, t.text_lo.2, 0.94 * opacity);
    cr.move_to(x + w - sw - 9.0, y + 15.0);
    let _ = cr.show_text(sub_txt);

    cr.select_font_face("Adwaita Mono", FontSlant::Normal, FontWeight::Bold);
    cr.set_font_size(14.5);
    cr.set_source_rgba(t.text_hi.0, t.text_hi.1, t.text_hi.2, 0.99 * opacity);
    cr.move_to(x + 9.0, y + 33.0);
    let _ = cr.show_text(val_txt);

    let (bx, by, bw, bh) = (x + 9.0, y + 39.0, w - 18.0, 3.8);
    rounded_rect(cr, bx, by, bw, bh, 1.75);
    cr.set_source_rgba(t.track.0, t.track.1, t.track.2, t.track.3 * opacity);
    let _ = cr.fill();

    let fw = (bw * clamp(frac, 0.02, 1.0)).max(bh);
    rounded_rect(cr, bx, by, fw, bh, 1.75);
    cr.set_source_rgba(accent.0, accent.1, accent.2, 0.92 * opacity);
    let _ = cr.fill();
}

fn draw_psi_strip(cr: &Context, x: f64, y: f64, _w: f64, m: &SystemMetrics, t: &ThemePalette, opacity: f64) {
    cr.select_font_face("Adwaita Sans", FontSlant::Normal, FontWeight::Bold);
    cr.set_font_size(9.6);
    cr.set_source_rgba(t.text_mid.0, t.text_mid.1, t.text_mid.2, 0.94 * opacity);
    cr.move_to(x, y + 12.0);
    let _ = cr.show_text("PSI");

    let items = [("CPU", m.psi_cpu), ("RAM", m.psi_mem), ("I/O", m.psi_io)];
    let mut cx = x + 34.0;
    cr.select_font_face("Adwaita Mono", FontSlant::Normal, FontWeight::Normal);
    cr.set_font_size(9.8);
    for (idx, (lbl, val)) in items.iter().enumerate() {
        let col = if *val >= 5.0 { t.danger } else if *val >= 1.0 { t.tertiary } else { t.text_lo };
        let txt = format!("{lbl} {val:.1}%");
        cr.set_source_rgba(col.0, col.1, col.2, 0.96 * opacity);
        cr.move_to(cx, y + 12.0);
        let _ = cr.show_text(&txt);
        cx += 76.0;
        if idx < 2 {
            cr.set_source_rgba(t.text_lo.0, t.text_lo.1, t.text_lo.2, 0.55 * opacity);
            cr.move_to(cx - 10.0, y + 12.0);
            let _ = cr.show_text("·");
        }
    }
}
