//! Matte tactile Cairo cards, buttons, and Wi-Fi selector rows for the Network section.

use crate::render::primitives::{clamp, rounded_rect};
use crate::sysmon::net_probe::WifiNetwork;
use crate::theme::{Rgb, ThemePalette};
use cairo::{Context, FontSlant, FontWeight};

pub const ROW_H: f64 = 28.0;

#[allow(clippy::too_many_arguments)]
pub fn draw_metric_card(
    cr: &Context,
    x: f64,
    y: f64,
    w: f64,
    title: &str,
    val: &str,
    sub: &str,
    frac: f64,
    accent: Rgb,
    t: &ThemePalette,
    opacity: f64,
) {
    rounded_rect(cr, x, y, w, 46.0, 9.0);
    cr.set_source_rgba(t.card_bg.0, t.card_bg.1, t.card_bg.2, t.card_bg.3 * opacity);
    let _ = cr.fill_preserve();
    cr.set_source_rgba(t.border.0, t.border.1, t.border.2, t.border.3 * opacity);
    cr.set_line_width(1.0);
    let _ = cr.stroke();

    cr.select_font_face("Adwaita Sans", FontSlant::Normal, FontWeight::Bold);
    cr.set_font_size(9.0);
    cr.set_source_rgba(t.text_mid.0, t.text_mid.1, t.text_mid.2, 0.92 * opacity);
    cr.move_to(x + 8.0, y + 14.0);
    let _ = cr.show_text(title);

    cr.set_font_size(12.0);
    cr.set_source_rgba(t.text_hi.0, t.text_hi.1, t.text_hi.2, 0.98 * opacity);
    cr.move_to(x + 8.0, y + 29.0);
    let _ = cr.show_text(val);

    cr.select_font_face("Adwaita Sans", FontSlant::Normal, FontWeight::Normal);
    cr.set_font_size(8.8);
    cr.set_source_rgba(t.text_mid.0, t.text_mid.1, t.text_mid.2, 0.85 * opacity);
    cr.move_to(x + 8.0, y + 40.5);
    let _ = cr.show_text(sub);

    let bx = x + w - 48.0;
    rounded_rect(cr, bx, y + 8.0, 40.0, 4.5, 2.2);
    cr.set_source_rgba(t.border.0, t.border.1, t.border.2, 0.35 * opacity);
    let _ = cr.fill();
    let fw = (40.0 * clamp(frac, 0.0, 1.0)).max(if frac > 0.0 { 3.0 } else { 0.0 });
    if fw > 0.0 {
        rounded_rect(cr, bx, y + 8.0, fw, 4.5, 2.2);
        cr.set_source_rgba(accent.0, accent.1, accent.2, 0.92 * opacity);
        let _ = cr.fill();
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_action_btn(
    cr: &Context,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    label: &str,
    active: bool,
    hovered: bool,
    t: &ThemePalette,
    opacity: f64,
) {
    rounded_rect(cr, x, y, w, h, 7.0);
    if active {
        cr.set_source_rgba(t.primary.0, t.primary.1, t.primary.2, 0.22 * opacity);
    } else {
        let alpha = if hovered { 0.96 } else { 0.78 };
        cr.set_source_rgba(t.card_bg.0, t.card_bg.1, t.card_bg.2, alpha * opacity);
    }
    let _ = cr.fill_preserve();
    if active || hovered {
        cr.set_source_rgba(t.primary.0, t.primary.1, t.primary.2, (if hovered { 0.9 } else { 0.65 }) * opacity);
    } else {
        cr.set_source_rgba(t.border.0, t.border.1, t.border.2, t.border.3 * opacity);
    }
    cr.set_line_width(1.0);
    let _ = cr.stroke();

    cr.select_font_face("Adwaita Sans", FontSlant::Normal, FontWeight::Bold);
    cr.set_font_size(9.8);
    let tc = if active { t.text_hi } else { t.text_mid };
    cr.set_source_rgba(tc.0, tc.1, tc.2, 0.96 * opacity);
    if let Ok(ext) = cr.text_extents(label) {
        cr.move_to(x + (w - ext.width()) / 2.0, y + 15.5);
        let _ = cr.show_text(label);
    }
}

pub fn draw_empty_row(cr: &Context, x: f64, y: f64, w: f64, t: &ThemePalette, opacity: f64) {
    rounded_rect(cr, x, y, w, ROW_H, 7.0);
    cr.set_source_rgba(t.card_bg.0, t.card_bg.1, t.card_bg.2, 0.55 * opacity);
    let _ = cr.fill();
    cr.select_font_face("Adwaita Sans", FontSlant::Normal, FontWeight::Normal);
    cr.set_font_size(9.8);
    cr.set_source_rgba(t.text_mid.0, t.text_mid.1, t.text_mid.2, 0.85 * opacity);
    cr.move_to(x + 10.0, y + 17.5);
    let _ = cr.show_text("Sin redes Wi-Fi detectadas (pulsa Escanear)");
}

pub fn draw_wifi_row(
    cr: &Context,
    x: f64,
    y: f64,
    w: f64,
    net: &WifiNetwork,
    hovered: bool,
    t: &ThemePalette,
    opacity: f64,
) {
    rounded_rect(cr, x, y, w, ROW_H, 7.0);
    cr.set_source_rgba(t.card_bg.0, t.card_bg.1, t.card_bg.2, (if hovered { 0.98 } else { 0.72 }) * opacity);
    let _ = cr.fill_preserve();
    if net.in_use {
        cr.set_source_rgba(t.secondary.0, t.secondary.1, t.secondary.2, 0.88 * opacity);
    } else if hovered {
        cr.set_source_rgba(t.primary.0, t.primary.1, t.primary.2, 0.88 * opacity);
    } else {
        cr.set_source_rgba(t.border.0, t.border.1, t.border.2, 0.45 * opacity);
    }
    cr.set_line_width(1.0);
    let _ = cr.stroke();

    let name: String = if net.ssid.chars().count() > 16 {
        format!("{}…", net.ssid.chars().take(15).collect::<String>())
    } else {
        net.ssid.clone()
    };
    cr.select_font_face("Adwaita Sans", FontSlant::Normal, FontWeight::Bold);
    cr.set_font_size(10.0);
    cr.set_source_rgba(t.text_hi.0, t.text_hi.1, t.text_hi.2, 0.96 * opacity);
    cr.move_to(x + 8.0, y + 17.5);
    let _ = cr.show_text(&name);

    let info = format!("{} · {}% ({} dBm) · {}M", net.band_label(), net.signal_pct, net.approx_dbm(), net.rate_mbps);
    cr.select_font_face("Adwaita Sans", FontSlant::Normal, FontWeight::Normal);
    cr.set_font_size(8.8);
    cr.set_source_rgba(t.text_mid.0, t.text_mid.1, t.text_mid.2, 0.9 * opacity);
    cr.move_to(x + 128.0, y + 17.5);
    let _ = cr.show_text(&info);

    let badge = if net.in_use { "ACTIVA" } else { "Conectar" };
    let bc = if net.in_use { t.secondary } else { t.primary };
    cr.select_font_face("Adwaita Sans", FontSlant::Normal, FontWeight::Bold);
    cr.set_font_size(8.8);
    cr.set_source_rgba(bc.0, bc.1, bc.2, 0.95 * opacity);
    if let Ok(ext) = cr.text_extents(badge) {
        cr.move_to(x + w - ext.width() - 8.0, y + 17.5);
        let _ = cr.show_text(badge);
    }
}
