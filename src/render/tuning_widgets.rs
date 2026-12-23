//! Matte tactile Cairo slider and switch primitives plus HitZone descriptors.

use crate::render::primitives::{clamp, rounded_rect};
use crate::render::section_header::SectionId;
use crate::theme::{Rgb, ThemePalette};
use crate::tuning::state::{GpuMode, PowerProfile};
use cairo::{Context, FontSlant, FontWeight};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlId {
    PowerProfileSeg(PowerProfile),
    LunaProfileSeg,
    WifiPowerSaveToggle,
    LaunchLunaAction,
    ColorProfileToggle,
    GpuModeSeg(GpuMode),
    BatteryCareToggle,
    CpuBoostToggle,
    ThermalLimitSlider,
    BrightnessSlider,
    CpuCapSlider,
    CaffeinateToggle,
    NightLightToggle,
    MicMuteToggle,
    BluetoothToggle,
    FnLockToggle,
    UsbChargingToggle,
    CameraPowerToggle,
    OpenLogViewer,
    ToggleSection(SectionId),
    ResetVoltagePeaks,
    NetworkRescan,
    NetworkToggleExpand,
    NetworkConnect(usize),
}

#[derive(Clone, Copy, Debug)]
pub struct HitZone {
    pub id: ControlId,
    pub rect: (f64, f64, f64, f64),
    pub track_x: f64,
    pub track_w: f64,
}

pub struct SliderView<'a> {
    pub id: ControlId,
    pub title: &'a str,
    pub value_text: &'a str,
    pub frac: f64,
    pub accent: Rgb,
    pub badge: Option<(&'a str, Rgb)>,
    pub active: bool,
}

pub fn draw_tactile_slider(
    cr: &Context,
    x: f64,
    y: f64,
    w: f64,
    v: SliderView<'_>,
    t: &ThemePalette,
    opacity: f64,
    hits: &mut Vec<HitZone>,
) {
    cr.select_font_face("Adwaita Sans", FontSlant::Normal, FontWeight::Bold);
    cr.set_font_size(10.6);
    cr.set_source_rgba(t.text_mid.0, t.text_mid.1, t.text_mid.2, 0.96 * opacity);
    cr.move_to(x, y + 11.5);
    let _ = cr.show_text(v.title);
    let title_w = cr.text_extents(v.title).map(|e| e.width() + e.x_bearing()).unwrap_or(80.0);

    if let Some((btxt, bcol)) = v.badge {
        cr.set_font_size(9.2);
        let bw = cr.text_extents(btxt).map(|e| e.width()).unwrap_or(36.0) + 10.0;
        let bx = x + title_w + 8.0;
        rounded_rect(cr, bx, y + 1.0, bw, 14.5, 7.0);
        cr.set_source_rgba(bcol.0, bcol.1, bcol.2, 0.18 * opacity);
        let _ = cr.fill();
        cr.set_source_rgba(bcol.0, bcol.1, bcol.2, 0.98 * opacity);
        cr.move_to(bx + 5.0, y + 11.2);
        let _ = cr.show_text(btxt);
    }

    cr.select_font_face("Adwaita Mono", FontSlant::Normal, FontWeight::Bold);
    cr.set_font_size(11.0);
    if let Ok(ext) = cr.text_extents(v.value_text) {
        cr.set_source_rgba(t.text_hi.0, t.text_hi.1, t.text_hi.2, 0.98 * opacity);
        cr.move_to(x + w - ext.width() - ext.x_bearing(), y + 11.5);
        let _ = cr.show_text(v.value_text);
    }

    let (tx, ty, tw, th) = (x + 6.0, y + 27.0, w - 12.0, 5.0);
    let f = clamp(v.frac, 0.0, 1.0);
    rounded_rect(cr, tx, ty, tw, th, 2.5);
    cr.set_source_rgba(t.track.0, t.track.1, t.track.2, t.track.3 * opacity);
    let _ = cr.fill();

    let fill_w = (tw * f).max(th);
    rounded_rect(cr, tx, ty, fill_w, th, 2.5);
    cr.set_source_rgba(v.accent.0, v.accent.1, v.accent.2, 0.92 * opacity);
    let _ = cr.fill();

    let kx = tx + tw * f;
    let ky = ty + th / 2.0;
    let kr = if v.active { 6.8 } else { 5.8 };
    cr.arc(kx, ky, kr, 0.0, std::f64::consts::TAU);
    cr.set_source_rgba(t.bg.0, t.bg.1, t.bg.2, opacity);
    let _ = cr.fill_preserve();
    cr.set_source_rgba(v.accent.0, v.accent.1, v.accent.2, 0.98 * opacity);
    cr.set_line_width(2.0);
    let _ = cr.stroke();

    hits.push(HitZone { id: v.id, rect: (x, y + 15.0, w, 24.0), track_x: tx, track_w: tw });
}

pub fn draw_toggle_row(
    cr: &Context,
    x: f64,
    y: f64,
    w: f64,
    id: ControlId,
    title: &str,
    sub: &str,
    enabled: bool,
    hover: bool,
    t: &ThemePalette,
    opacity: f64,
    hits: &mut Vec<HitZone>,
) {
    if hover {
        rounded_rect(cr, x - 4.0, y, w + 8.0, 26.0, 7.0);
        cr.set_source_rgba(t.card_bg.0, t.card_bg.1, t.card_bg.2, 0.72 * opacity);
        let _ = cr.fill();
    }

    cr.select_font_face("Adwaita Sans", FontSlant::Normal, FontWeight::Bold);
    cr.set_font_size(10.6);
    cr.set_source_rgba(t.text_mid.0, t.text_mid.1, t.text_mid.2, 0.98 * opacity);
    cr.move_to(x, y + 17.5);
    let _ = cr.show_text(title);

    let (sw, sh) = (36.0, 18.0);
    let sx = x + w - sw;
    let sy = y + 5.0;

    if !sub.is_empty() {
        cr.select_font_face("Adwaita Mono", FontSlant::Normal, FontWeight::Normal);
        cr.set_font_size(10.0);
        if let Ok(ext) = cr.text_extents(sub) {
            cr.set_source_rgba(t.text_lo.0, t.text_lo.1, t.text_lo.2, 0.96 * opacity);
            cr.move_to(sx - ext.width() - ext.x_bearing() - 8.0, y + 17.0);
            let _ = cr.show_text(sub);
        }
    }

    rounded_rect(cr, sx, sy, sw, sh, sh / 2.0);
    if enabled {
        cr.set_source_rgba(t.secondary.0, t.secondary.1, t.secondary.2, 0.88 * opacity);
        let _ = cr.fill();
    } else {
        cr.set_source_rgba(t.well_bg.0, t.well_bg.1, t.well_bg.2, t.well_bg.3 * opacity);
        let _ = cr.fill_preserve();
        cr.set_source_rgba(t.border.0, t.border.1, t.border.2, t.border.3 * opacity);
        cr.set_line_width(1.0);
        let _ = cr.stroke();
    }

    let kx = if enabled { sx + sw - sh / 2.0 } else { sx + sh / 2.0 };
    cr.arc(kx, sy + sh / 2.0, 6.2, 0.0, std::f64::consts::TAU);
    cr.set_source_rgba(t.text_hi.0, t.text_hi.1, t.text_hi.2, 0.98 * opacity);
    let _ = cr.fill();

    hits.push(HitZone { id, rect: (x, y, w, 26.0), track_x: sx, track_w: sw });
}
