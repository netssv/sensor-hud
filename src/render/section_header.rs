//! Collapsible section headers and matte vertical scrollbar for Cairo HUD sections.

use crate::render::primitives::{clamp, rounded_rect};
use crate::render::tuning_widgets::{ControlId, HitZone};
use crate::theme::{Rgb, ThemePalette};
use cairo::{Context, FontSlant, FontWeight, LinearGradient};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SectionId {
    Voltages,
    VoltageHealth,
    Power,
    Thermals,
    Sysmon,
    Procs,
    Health,
    Network,
    Tuning,
}

impl SectionId {
    pub fn key(self) -> &'static str {
        match self {
            Self::Voltages => "voltages",
            Self::VoltageHealth => "voltage_health",
            Self::Power => "power",
            Self::Thermals => "thermals",
            Self::Sysmon => "sysmon",
            Self::Procs => "procs",
            Self::Health => "health",
            Self::Network => "network",
            Self::Tuning => "tuning",
        }
    }
}

pub const SECTION_HDR_H: f64 = 24.0;

#[allow(clippy::too_many_arguments)]
pub fn draw_section_header(
    cr: &Context,
    x: f64,
    y: f64,
    w: f64,
    id: SectionId,
    title: &str,
    summary: &str,
    summary_col: Rgb,
    collapsed: bool,
    hover: Option<ControlId>,
    t: &ThemePalette,
    opacity: f64,
    hits: &mut Vec<HitZone>,
) -> f64 {
    let is_hov = hover == Some(ControlId::ToggleSection(id));
    if is_hov {
        rounded_rect(cr, x - 4.0, y, w + 8.0, SECTION_HDR_H - 2.0, 6.0);
        cr.set_source_rgba(t.card_bg.0, t.card_bg.1, t.card_bg.2, (t.card_bg.3 * 0.95).min(0.95) * opacity);
        let _ = cr.fill();
    }

    let (cx, cy) = (x + 4.5, y + 11.0);
    let chev_col = if is_hov { t.primary } else { t.text_mid };
    cr.set_source_rgba(chev_col.0, chev_col.1, chev_col.2, 0.96 * opacity);
    cr.new_path();
    if collapsed {
        cr.move_to(cx - 2.0, cy - 4.0);
        cr.line_to(cx + 3.2, cy);
        cr.line_to(cx - 2.0, cy + 4.0);
    } else {
        cr.move_to(cx - 3.5, cy - 2.2);
        cr.line_to(cx + 3.5, cy - 2.2);
        cr.line_to(cx, cy + 2.8);
    }
    cr.close_path();
    let _ = cr.fill();

    cr.select_font_face("Adwaita Sans", FontSlant::Normal, FontWeight::Bold);
    cr.set_font_size(10.8);
    let tc = if is_hov { t.text_hi } else { t.text_mid };
    cr.set_source_rgba(tc.0, tc.1, tc.2, 0.98 * opacity);
    cr.move_to(x + 14.0, y + 14.5);
    let _ = cr.show_text(title);

    if !summary.is_empty() {
        cr.select_font_face("Adwaita Mono", FontSlant::Normal, FontWeight::Bold);
        cr.set_font_size(9.8);
        let sw = cr.text_extents(summary).map(|e| e.width()).unwrap_or(90.0);
        cr.set_source_rgba(summary_col.0, summary_col.1, summary_col.2, 0.96 * opacity);
        cr.move_to(x + w - sw, y + 14.5);
        let _ = cr.show_text(summary);
    }

    hits.push(HitZone {
        id: ControlId::ToggleSection(id),
        rect: (x - 4.0, y, w + 8.0, SECTION_HDR_H),
        track_x: x,
        track_w: w,
    });
    SECTION_HDR_H
}

#[allow(clippy::too_many_arguments)]
pub fn draw_scrollbar(
    cr: &Context,
    panel_x: f64,
    panel_w: f64,
    body_y: f64,
    body_h: f64,
    scroll_y: f64,
    content_h: f64,
    view_h: f64,
    t: &ThemePalette,
    opacity: f64,
) {
    if content_h <= view_h + 1.0 || body_h <= 20.0 {
        return;
    }
    let right_x = panel_x + panel_w - 7.5;
    let max_scroll = (content_h - view_h).max(1.0);
    if scroll_y > 1.0 {
        let g = LinearGradient::new(0.0, body_y, 0.0, body_y + 12.0);
        g.add_color_stop_rgba(0.0, t.bg.0, t.bg.1, t.bg.2, 0.65 * opacity);
        g.add_color_stop_rgba(1.0, t.bg.0, t.bg.1, t.bg.2, 0.0);
        let _ = cr.set_source(&g);
        cr.rectangle(panel_x + 12.0, body_y, panel_w - 24.0, 12.0);
        let _ = cr.fill();
    }
    if scroll_y < max_scroll - 1.0 {
        let g = LinearGradient::new(0.0, body_y + body_h - 12.0, 0.0, body_y + body_h);
        g.add_color_stop_rgba(0.0, t.bg.0, t.bg.1, t.bg.2, 0.0);
        g.add_color_stop_rgba(1.0, t.bg.0, t.bg.1, t.bg.2, 0.65 * opacity);
        let _ = cr.set_source(&g);
        cr.rectangle(panel_x + 12.0, body_y + body_h - 12.0, panel_w - 24.0, 12.0);
        let _ = cr.fill();
    }

    let tw = 3.5;
    rounded_rect(cr, right_x - tw, body_y, tw, body_h, tw / 2.0);
    cr.set_source_rgba(t.track.0, t.track.1, t.track.2, t.track.3 * 0.7 * opacity);
    let _ = cr.fill();

    let thumb_h = clamp((view_h / content_h) * body_h, 28.0, body_h);
    let frac = clamp(scroll_y / max_scroll, 0.0, 1.0);
    let thumb_y = body_y + (body_h - thumb_h) * frac;
    rounded_rect(cr, right_x - tw, thumb_y, tw, thumb_h, tw / 2.0);
    cr.set_source_rgba(t.text_lo.0, t.text_lo.1, t.text_lo.2, 0.78 * opacity);
    let _ = cr.fill();
}
