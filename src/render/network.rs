//! Network quality (signal strength, jitter, latency) and manual Wi-Fi selector Cairo renderer.

use crate::render::network_rows::{draw_action_btn, draw_empty_row, draw_metric_card, draw_wifi_row, ROW_H};
use crate::render::section_header::{draw_section_header, SectionId, SECTION_HDR_H};
use crate::render::tuning_widgets::{ControlId, HitZone};
use crate::sysmon::network::NetworkSnapshot;
use crate::theme::{Rgb, ThemePalette};
use cairo::{Context, FontSlant, FontWeight};

const MAX_LIST_ROWS: usize = 6;
const BASE_NET_H: f64 = 108.0;

pub fn compute_network_height(net: &NetworkSnapshot, expanded: bool, collapsed: bool) -> f64 {
    if collapsed {
        return SECTION_HDR_H;
    }
    let rows = if expanded { net.networks.len().min(MAX_LIST_ROWS).max(1) } else { 0 };
    let list_h = if rows > 0 { 6.0 + rows as f64 * (ROW_H + 4.0) } else { 0.0 };
    let msg_h = if net.status_msg.is_some() { 16.0 } else { 0.0 };
    BASE_NET_H + list_h + msg_h
}

#[allow(clippy::too_many_arguments)]
pub fn draw_network_section(
    cr: &Context,
    x: f64,
    y: f64,
    w: f64,
    net: &NetworkSnapshot,
    expanded: bool,
    collapsed: bool,
    hover: Option<ControlId>,
    t: &ThemePalette,
    opacity: f64,
    hits: &mut Vec<HitZone>,
) -> f64 {
    let ssid_lbl = net.active_ssid.as_deref().unwrap_or("Sin Wi-Fi");
    let sig_lbl = net.signal_dbm.map(|d| format!("{d} dBm")).unwrap_or_else(|| "--".into());
    let jit_lbl = net.jitter_ms.map(|j| format!("J {j:.1}ms")).unwrap_or_else(|| "J --".into());
    let summary = format!("{ssid_lbl} · {sig_lbl} · {jit_lbl}");
    let sum_col = jitter_color(net.jitter_ms, t);
    let hy = draw_section_header(
        cr, x, y, w, SectionId::Network, "RED & JITTER",
        &summary, sum_col, collapsed, hover, t, opacity, hits,
    );
    if collapsed {
        return hy;
    }

    let gap = 8.0;
    let cw = (w - gap) / 2.0;
    let cy = y + hy + 4.0;
    let sig_pct = net.signal_pct.unwrap_or(0) as f64;
    let sig_col = if sig_pct >= 65.0 { t.secondary } else if sig_pct >= 40.0 { t.tertiary } else { t.danger };
    let sig_val = match (net.signal_dbm, net.signal_pct) {
        (Some(d), Some(p)) => format!("{d} dBm ({p}%)"),
        (None, Some(p)) => format!("{p}%"),
        _ => "--".into(),
    };
    let band = net.freq_mhz.map(freq_band).unwrap_or("Wi-Fi");
    let rate = net.tx_mbps.map(|r| format!("{r:.0} Mbps")).unwrap_or_else(|| "-- Mbps".into());
    let sig_sub = format!("{band} · {rate}");
    draw_metric_card(cr, x, cy, cw, "POTENCIA SEÑAL", &sig_val, &sig_sub, sig_pct / 100.0, sig_col, t, opacity);

    let jit_val = net.jitter_ms.map(|j| format!("{j:.1} ms")).unwrap_or_else(|| "-- ms".into());
    let lat = net.latency_ms.map(|l| format!("{l:.0}ms")).unwrap_or_else(|| "--".into());
    let loss = net.loss_pct.map(|l| format!("{l:.0}%")).unwrap_or_else(|| "--".into());
    let jit_sub = format!("Lat {lat} · Loss {loss}");
    let jit_frac = net.jitter_ms.map(|j| (1.0 - (j / 30.0).min(1.0)).max(0.08)).unwrap_or(0.0);
    draw_metric_card(cr, x + cw + gap, cy, cw, "JITTER · PING", &jit_val, &jit_sub, jit_frac, sum_col, t, opacity);

    let btn_y = cy + 52.0;
    let sel_w = w * 0.64;
    let scan_w = w - sel_w - gap;
    let sel_lbl = if expanded {
        "Ocultar redes [-]" .to_string()
    } else {
        format!("Elegir red ({}) [+]", net.networks.len())
    };
    draw_action_btn(cr, x, btn_y, sel_w, 24.0, &sel_lbl, expanded, hover == Some(ControlId::NetworkToggleExpand), t, opacity);
    hits.push(HitZone { id: ControlId::NetworkToggleExpand, rect: (x, btn_y, sel_w, 24.0), track_x: x, track_w: sel_w });

    draw_action_btn(cr, x + sel_w + gap, btn_y, scan_w, 24.0, "Escanear", false, hover == Some(ControlId::NetworkRescan), t, opacity);
    hits.push(HitZone { id: ControlId::NetworkRescan, rect: (x + sel_w + gap, btn_y, scan_w, 24.0), track_x: x + sel_w + gap, track_w: scan_w });

    let mut cur_y = btn_y + 28.0;
    if expanded {
        if net.networks.is_empty() {
            draw_empty_row(cr, x, cur_y + 4.0, w, t, opacity);
            cur_y += ROW_H + 8.0;
        } else {
            cur_y += 4.0;
            for (i, item) in net.networks.iter().take(MAX_LIST_ROWS).enumerate() {
                let hov = hover == Some(ControlId::NetworkConnect(i));
                draw_wifi_row(cr, x, cur_y, w, item, hov, t, opacity);
                hits.push(HitZone { id: ControlId::NetworkConnect(i), rect: (x, cur_y, w, ROW_H), track_x: x, track_w: w });
                cur_y += ROW_H + 4.0;
            }
        }
    }
    if let Some(msg) = &net.status_msg {
        cr.select_font_face("Adwaita Sans", FontSlant::Normal, FontWeight::Normal);
        cr.set_font_size(9.5);
        cr.set_source_rgba(t.text_mid.0, t.text_mid.1, t.text_mid.2, 0.9 * opacity);
        cr.move_to(x + 2.0, cur_y + 11.0);
        let _ = cr.show_text(msg);
    }
    compute_network_height(net, expanded, false)
}

fn jitter_color(jitter: Option<f64>, t: &ThemePalette) -> Rgb {
    match jitter {
        Some(j) if j <= 5.0 => t.secondary,
        Some(j) if j <= 15.0 => t.tertiary,
        Some(_) => t.danger,
        None => t.text_mid,
    }
}

fn freq_band(mhz: u32) -> &'static str {
    match mhz {
        5925..=7125 => "6G",
        4900..=5924 => "5G",
        2400..=2500 => "2.4G",
        _ => "Wi-Fi",
    }
}
