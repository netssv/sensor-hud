//! Systemd failed services and journalctl error counter Cairo renderer.

use crate::render::primitives::rounded_rect;
use crate::render::section_header::{draw_section_header, SectionId, SECTION_HDR_H};
use crate::render::tuning_widgets::{ControlId, HitZone};
use crate::sysmon::health::HealthSnapshot;
use crate::theme::{Rgb, ThemePalette};
use cairo::{Context, FontSlant, FontWeight};

pub const HEALTH_H: f64 = 78.0;

#[allow(clippy::too_many_arguments)]
pub fn draw_health_section(
    cr: &Context,
    x: f64,
    y: f64,
    w: f64,
    health: &HealthSnapshot,
    collapsed: bool,
    hover: Option<ControlId>,
    t: &ThemePalette,
    opacity: f64,
    hits: &mut Vec<HitZone>,
) -> f64 {
    let failed = health.total_failed_units();
    let errs = health.journal_err_count;
    let svc_col = if failed == 0 { t.secondary } else { t.danger };
    let log_col = if errs == 0 { t.secondary } else if errs <= 10 { t.tertiary } else { t.danger };
    let sum_col = if failed > 0 || errs > 10 { t.danger } else if errs > 0 { t.tertiary } else { t.secondary };
    let summary = format!("{failed} fallos · {errs} err");
    let hy = draw_section_header(
        cr, x, y, w, SectionId::Health, "SALUD · LOGS",
        &summary, sum_col, collapsed, hover, t, opacity, hits,
    );
    if collapsed {
        return hy;
    }

    let gap = 8.0;
    let cw = (w - gap) / 2.0;
    let py = y + hy + 4.0;
    let hov = hover == Some(ControlId::OpenLogViewer);

    let svc_val = if failed == 1 { "1 fallo".into() } else { format!("{failed} fallos") };
    draw_status_pill(cr, x, py, cw, "SERVICIOS", &svc_val, svc_col, hov, t, opacity);
    let log_val = format!("{errs} err");
    draw_status_pill(cr, x + cw + gap, py, cw, "LOGS 24h", &log_val, log_col, hov, t, opacity);

    hits.push(HitZone {
        id: ControlId::OpenLogViewer,
        rect: (x, py, w, 28.0),
        track_x: x,
        track_w: w,
    });

    let preview = if let Some(u) = health.failed_system.first().or(health.failed_user.first()) {
        format!("Unidad fallida: {u}")
    } else if let Some(last) = &health.last_error {
        last.clone()
    } else {
        "Sistema limpio · Clic para ver logs".to_string()
    };
    let clipped = if preview.chars().count() > 46 {
        let mut s: String = preview.chars().take(45).collect();
        s.push('…');
        s
    } else {
        preview
    };
    cr.select_font_face("Adwaita Mono", FontSlant::Normal, FontWeight::Normal);
    cr.set_font_size(9.8);
    cr.set_source_rgba(t.text_mid.0, t.text_mid.1, t.text_mid.2, 0.94 * opacity);
    cr.move_to(x, py + 41.5);
    let _ = cr.show_text(&clipped);
    let _ = SECTION_HDR_H;
    HEALTH_H
}

#[allow(clippy::too_many_arguments)]
fn draw_status_pill(
    cr: &Context,
    x: f64,
    y: f64,
    w: f64,
    label: &str,
    val: &str,
    accent: Rgb,
    hover: bool,
    t: &ThemePalette,
    opacity: f64,
) {
    rounded_rect(cr, x, y, w, 26.0, 8.0);
    cr.set_source_rgba(t.card_bg.0, t.card_bg.1, t.card_bg.2, t.card_bg.3 * opacity);
    let _ = cr.fill_preserve();
    let b_alpha = if hover { 0.85 } else { t.border.3 };
    let b_col = if hover { accent } else { (t.border.0, t.border.1, t.border.2) };
    cr.set_source_rgba(b_col.0, b_col.1, b_col.2, b_alpha * opacity);
    cr.set_line_width(1.0);
    let _ = cr.stroke();

    cr.select_font_face("Adwaita Sans", FontSlant::Normal, FontWeight::Bold);
    cr.set_font_size(9.8);
    cr.set_source_rgba(t.text_mid.0, t.text_mid.1, t.text_mid.2, 0.96 * opacity);
    cr.move_to(x + 9.0, y + 16.5);
    let _ = cr.show_text(label);

    cr.select_font_face("Adwaita Mono", FontSlant::Normal, FontWeight::Bold);
    cr.set_font_size(10.2);
    let vw = cr.text_extents(val).map(|e| e.width()).unwrap_or(44.0);
    cr.set_source_rgba(accent.0, accent.1, accent.2, 0.98 * opacity);
    cr.move_to(x + w - vw - 9.0, y + 16.5);
    let _ = cr.show_text(val);
}
