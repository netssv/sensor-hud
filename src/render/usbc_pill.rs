//! USB-C Power Delivery, AC charger, battery health, and peripheral status capsules.

use crate::render::primitives::rounded_rect;
use crate::sensors::SensorData;
use crate::theme::ThemePalette;
use cairo::{Context, FontSlant, FontWeight};

pub fn draw_usbc_pill(
    cr: &Context,
    x: f64,
    py: f64,
    w: f64,
    data: &SensorData,
    t: &ThemePalette,
    opacity: f64,
) {
    let ph = 34.0;
    let active = data.usbc_present && (data.usbc_v > 0.5 || data.usbc_a > 0.05);
    let ac_on = data.power_extra.ac_online;
    let slow_pd = active && data.power_extra.pd_max_w > 1.0 && data.power_extra.pd_max_w < 45.0;

    rounded_rect(cr, x, py, w, ph, 10.0);
    cr.set_source_rgba(t.card_bg.0, t.card_bg.1, t.card_bg.2, t.card_bg.3 * opacity);
    let _ = cr.fill_preserve();
    let border_col = if slow_pd {
        (t.tertiary.0, t.tertiary.1, t.tertiary.2, 0.72 * opacity)
    } else if active {
        (t.primary.0, t.primary.1, t.primary.2, 0.60 * opacity)
    } else if ac_on {
        (t.secondary.0, t.secondary.1, t.secondary.2, 0.55 * opacity)
    } else {
        (t.border.0, t.border.1, t.border.2, t.border.3 * opacity)
    };
    cr.set_source_rgba(border_col.0, border_col.1, border_col.2, border_col.3);
    cr.set_line_width(1.0);
    let _ = cr.stroke();

    let (ux, uy) = (x + 11.0, py + 10.5);
    rounded_rect(cr, ux, uy, 17.0, 10.0, 5.0);
    let ucol = if slow_pd { t.tertiary } else if active { t.primary } else if ac_on { t.secondary } else { t.text_lo };
    cr.set_source_rgba(ucol.0, ucol.1, ucol.2, 0.90 * opacity);
    cr.set_line_width(1.2);
    let _ = cr.stroke();
    cr.move_to(ux + 4.5, uy + 5.0);
    cr.line_to(ux + 12.5, uy + 5.0);
    cr.set_line_width(1.5);
    let _ = cr.stroke();

    cr.select_font_face("Adwaita Sans", FontSlant::Normal, FontWeight::Bold);
    cr.set_font_size(10.6);
    cr.set_source_rgba(t.text_mid.0, t.text_mid.1, t.text_mid.2, 0.97 * opacity);
    cr.move_to(ux + 24.0, py + 20.5);
    let _ = cr.show_text("USB-C PD");

    if slow_pd {
        let bx = ux + 86.0;
        rounded_rect(cr, bx, py + 9.5, 48.0, 15.0, 7.5);
        cr.set_source_rgba(t.tertiary.0, t.tertiary.1, t.tertiary.2, 0.20 * opacity);
        let _ = cr.fill();
        cr.set_font_size(9.2);
        cr.set_source_rgba(t.tertiary.0, t.tertiary.1, t.tertiary.2, 0.98 * opacity);
        cr.move_to(bx + 6.0, py + 20.2);
        let _ = cr.show_text("LENTO");
    }

    let val_txt = if !data.usbc_present && !ac_on {
        "No detectado".to_string()
    } else if active {
        let proto = data.power_extra.pd_protocol.as_deref().unwrap_or("PD");
        format!("{proto} {:.1}V · {:.1}A · {:.1}W", data.usbc_v, data.usbc_a, data.usbc_w)
    } else if ac_on {
        "AC conectado · 0.00 V".to_string()
    } else {
        "0.00 V · En batería".to_string()
    };

    let weight = if active || ac_on { FontWeight::Bold } else { FontWeight::Normal };
    cr.select_font_face("Adwaita Mono", FontSlant::Normal, weight);
    cr.set_font_size(10.2);
    let tc = if active || ac_on { t.text_hi } else { t.text_mid };
    let vw = cr.text_extents(&val_txt).map(|e| e.width()).unwrap_or(120.0);
    cr.set_source_rgba(tc.0, tc.1, tc.2, 0.97 * opacity);
    cr.move_to(x + w - vw - 11.0, py + 20.5);
    let _ = cr.show_text(&val_txt);
}

pub fn draw_peripherals_strip(
    cr: &Context,
    x: f64,
    py: f64,
    w: f64,
    data: &SensorData,
    t: &ThemePalette,
    opacity: f64,
) {
    rounded_rect(cr, x, py, w, 26.0, 8.0);
    cr.set_source_rgba(t.well_bg.0, t.well_bg.1, t.well_bg.2, t.well_bg.3 * opacity);
    let _ = cr.fill_preserve();
    cr.set_source_rgba(t.border.0, t.border.1, t.border.2, t.border.3 * opacity);
    cr.set_line_width(1.0);
    let _ = cr.stroke();

    let ex = &data.power_extra;
    let cyc = ex.bat_cycles.map(|c| format!("{c}c")).unwrap_or_else(|| "--".into());
    let hlth = ex.bat_health_pct.map(|h| format!("{h:.0}%")).unwrap_or_else(|| "--".into());
    let eta = ex
        .bat_eta_mins
        .map(|m| format!(" · {}h{:02}m", m / 60, m % 60))
        .unwrap_or_default();
    let left_txt = format!("BAT0: {cyc} · Salud {hlth}{eta}");

    cr.select_font_face("Adwaita Mono", FontSlant::Normal, FontWeight::Normal);
    cr.set_font_size(9.8);
    cr.set_source_rgba(t.text_mid.0, t.text_mid.1, t.text_mid.2, 0.96 * opacity);
    cr.move_to(x + 10.0, py + 16.5);
    let _ = cr.show_text(&left_txt);

    let right_txt = if let Some(p) = ex.peripherals.first() {
        format!("{} · {}%", p.name, p.capacity)
    } else {
        "Sin periféricos".to_string()
    };
    let rc = if ex.peripherals.is_empty() { t.text_lo } else { t.secondary };
    let rw = cr.text_extents(&right_txt).map(|e| e.width()).unwrap_or(80.0);
    cr.set_source_rgba(rc.0, rc.1, rc.2, 0.96 * opacity);
    cr.move_to(x + w - rw - 10.0, py + 16.5);
    let _ = cr.show_text(&right_txt);
}
