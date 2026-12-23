//! Read-only Top 3 CPU and Top 3 RAM processes Cairo renderer.

use crate::render::primitives::rounded_rect;
use crate::render::section_header::{draw_section_header, SectionId, SECTION_HDR_H};
use crate::render::tuning_widgets::{ControlId, HitZone};
use crate::sysmon::procs::{ProcEntry, TopProcs};
use crate::theme::{Rgb, ThemePalette};
use cairo::{Context, FontSlant, FontWeight};

pub const PROCS_H: f64 = 104.0;

#[allow(clippy::too_many_arguments)]
pub fn draw_procs_section(
    cr: &Context,
    x: f64,
    y: f64,
    w: f64,
    procs: &TopProcs,
    collapsed: bool,
    hover: Option<ControlId>,
    t: &ThemePalette,
    opacity: f64,
    hits: &mut Vec<HitZone>,
) -> f64 {
    let summary = procs
        .by_cpu
        .first()
        .map(|p| format!("{} {:.1}%", p.name, p.cpu_pct))
        .unwrap_or_else(|| "Solo lectura".into());
    let hy = draw_section_header(
        cr, x, y, w, SectionId::Procs, "PROCESOS TOP",
        &summary, t.text_mid, collapsed, hover, t, opacity, hits,
    );
    if collapsed {
        return hy;
    }

    let gap = 8.0;
    let cw = (w - gap) / 2.0;
    let cy = y + hy + 4.0;
    draw_proc_card(cr, x, cy, cw, "CPU", &procs.by_cpu, true, t.primary, t, opacity);
    draw_proc_card(cr, x + cw + gap, cy, cw, "MEMORIA", &procs.by_ram, false, t.secondary, t, opacity);
    let _ = SECTION_HDR_H;
    PROCS_H
}

#[allow(clippy::too_many_arguments)]
fn draw_proc_card(
    cr: &Context,
    x: f64,
    y: f64,
    w: f64,
    title: &str,
    items: &[ProcEntry],
    is_cpu: bool,
    accent: Rgb,
    t: &ThemePalette,
    opacity: f64,
) {
    rounded_rect(cr, x, y, w, 74.0, 9.0);
    cr.set_source_rgba(t.card_bg.0, t.card_bg.1, t.card_bg.2, t.card_bg.3 * opacity);
    let _ = cr.fill_preserve();
    cr.set_source_rgba(t.border.0, t.border.1, t.border.2, t.border.3 * opacity);
    cr.set_line_width(1.0);
    let _ = cr.stroke();

    cr.select_font_face("Adwaita Sans", FontSlant::Normal, FontWeight::Bold);
    cr.set_font_size(9.8);
    cr.set_source_rgba(accent.0, accent.1, accent.2, 0.98 * opacity);
    cr.move_to(x + 9.0, y + 15.0);
    let _ = cr.show_text(title);

    for (idx, p) in items.iter().take(3).enumerate() {
        let ry = y + 31.5 + idx as f64 * 16.5;
        let name = if p.name.chars().count() > 12 {
            let mut s: String = p.name.chars().take(11).collect();
            s.push('…');
            s
        } else {
            p.name.clone()
        };
        cr.select_font_face("Adwaita Sans", FontSlant::Normal, FontWeight::Normal);
        cr.set_font_size(10.0);
        cr.set_source_rgba(t.text_mid.0, t.text_mid.1, t.text_mid.2, 0.96 * opacity);
        cr.move_to(x + 9.0, ry);
        let _ = cr.show_text(&name);

        let val = if is_cpu { format!("{:.1}%", p.cpu_pct) } else { format!("{:.0}M", p.ram_mb) };
        cr.select_font_face("Adwaita Mono", FontSlant::Normal, FontWeight::Bold);
        cr.set_font_size(9.8);
        let vw = cr.text_extents(&val).map(|e| e.width()).unwrap_or(32.0);
        cr.set_source_rgba(t.text_hi.0, t.text_hi.1, t.text_hi.2, 0.98 * opacity);
        cr.move_to(x + w - vw - 9.0, ry);
        let _ = cr.show_text(&val);
    }
}
