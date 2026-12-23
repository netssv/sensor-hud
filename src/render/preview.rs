//! Headless PNG preview renderer for visual verification of dark and light themes.

use crate::config::AppConfig;
use crate::render::hud::HudRenderer;
use crate::sysmon::hub::TelemetryHub;
use crate::theme::theme_by_id;
use crate::tuning::state::TuningState;
use cairo::{Context, Format, ImageSurface, LinearGradient};
use std::fs::File;

fn draw_preview_backdrop(cr: &Context, w: f64, h: f64, is_light: bool, transparent: bool) {
    if !transparent {
        if is_light {
            cr.set_source_rgb(0.84, 0.81, 0.76);
        } else {
            cr.set_source_rgb(0.075, 0.072, 0.068);
        }
        let _ = cr.paint();
        return;
    }
    let grad = LinearGradient::new(0.0, 0.0, w, h);
    if is_light {
        grad.add_color_stop_rgb(0.0, 0.80, 0.76, 0.69);
        grad.add_color_stop_rgb(0.55, 0.70, 0.67, 0.60);
        grad.add_color_stop_rgb(1.0, 0.56, 0.58, 0.52);
    } else {
        grad.add_color_stop_rgb(0.0, 0.22, 0.18, 0.15);
        grad.add_color_stop_rgb(0.55, 0.34, 0.22, 0.16);
        grad.add_color_stop_rgb(1.0, 0.16, 0.20, 0.17);
    }
    let _ = cr.set_source(&grad);
    let _ = cr.paint();

    cr.set_source_rgba(if is_light { 0.92 } else { 0.78 }, if is_light { 0.88 } else { 0.52 }, if is_light { 0.82 } else { 0.34 }, 0.22);
    cr.move_to(0.0, h * 0.28);
    cr.line_to(w, h * 0.14);
    cr.line_to(w, h * 0.42);
    cr.line_to(0.0, h * 0.58);
    cr.close_path();
    let _ = cr.fill();
}

pub fn render_preview_png(out_path: &str, theme_id: &str, focus_tuning: bool) -> Result<(), String> {
    let mut cfg = AppConfig::default();
    cfg.theme = theme_id.to_string();
    if focus_tuning {
        cfg.collapsed_sections = vec![
            "voltages".into(),
            "voltage_health".into(),
            "power".into(),
            "thermals".into(),
            "sysmon".into(),
            "health".into(),
        ];
    }
    let t = theme_by_id(&cfg.theme);
    let tuning = TuningState::load_initial();

    let mut hub = TelemetryHub::new();
    let mut snap = hub.poll(cfg.show_procs, cfg.show_health, cfg.show_network);
    let bw = snap.sensors.bat_w.unwrap_or(5.0);
    let gw = snap.sensors.gpu_ppt_w.unwrap_or(1.2);
    for i in 0..28 {
        let f = i as f64;
        hub.sensors.bat_hist.push_back((bw + (f * 0.4).sin() * 0.85 + (f * 0.17).cos() * 0.45).max(1.0));
        hub.sensors.gpu_hist.push_back((gw + (f * 0.55 + 1.0).sin() * 0.55 + 0.5).max(0.2));
    }
    snap.sensors.bat_hist = hub.sensors.bat_hist.iter().copied().collect();
    snap.sensors.gpu_hist = hub.sensors.gpu_hist.iter().copied().collect();

    let mut renderer = HudRenderer::new();
    renderer.step_animation(&snap.sensors, 0.065);

    let max_h = Some(720.0);
    let (cw, ch) = HudRenderer::compute_canvas_size_bounded(&cfg, &snap, max_h);
    let surf = ImageSurface::create(Format::ARgb32, cw + 36, ch + 36).map_err(|e| e.to_string())?;
    let cr = Context::new(&surf).map_err(|e| e.to_string())?;

    draw_preview_backdrop(&cr, (cw + 36) as f64, (ch + 36) as f64, t.is_light, t.is_transparent());

    cr.translate(18.0, 18.0);
    let scroll_y = if focus_tuning { 0.0 } else { 60.0 };
    renderer.render(&cr, &snap, &cfg, &tuning, false, None, None, scroll_y, max_h);
    drop(cr);

    let mut file = File::create(out_path).map_err(|e| e.to_string())?;
    surf.write_to_png(&mut file).map_err(|e| e.to_string())?;
    println!("Preview written to {out_path}");
    Ok(())
}

pub fn render_dock_preview_png(out_path: &str, theme_id: &str, edge: &str) -> Result<(), String> {
    let mut cfg = AppConfig::default();
    cfg.theme = theme_id.to_string();
    cfg.dock_edge = edge.to_string();
    let t = theme_by_id(&cfg.theme);
    let tuning = TuningState::load_initial();

    let mut hub = TelemetryHub::new();
    let mut snap = hub.poll(cfg.show_procs, cfg.show_health, cfg.show_network);
    let bw = snap.sensors.bat_w.unwrap_or(5.0);
    let gw = snap.sensors.gpu_ppt_w.unwrap_or(1.2);
    for i in 0..28 {
        let f = i as f64;
        hub.sensors.bat_hist.push_back((bw + (f * 0.4).sin() * 0.85 + (f * 0.17).cos() * 0.45).max(1.0));
        hub.sensors.gpu_hist.push_back((gw + (f * 0.55 + 1.0).sin() * 0.55 + 0.5).max(0.2));
    }
    snap.sensors.bat_hist = hub.sensors.bat_hist.iter().copied().collect();
    snap.sensors.gpu_hist = hub.sensors.gpu_hist.iter().copied().collect();

    let mut renderer = HudRenderer::new();
    renderer.step_animation(&snap.sensors, 0.065);

    let max_h = Some(760.0);
    let (cw, ch) = HudRenderer::compute_dock_canvas_size_bounded(&cfg, &snap, max_h);
    let (pw, ph) = (cw + 48, ch + 36);
    let surf = ImageSurface::create(Format::ARgb32, pw, ph).map_err(|e| e.to_string())?;
    let cr = Context::new(&surf).map_err(|e| e.to_string())?;
    draw_preview_backdrop(&cr, pw as f64, ph as f64, t.is_light, true);

    let (ox, oy) = match edge {
        "left" => (0.0, 18.0),
        "top" => (24.0, 0.0),
        "bottom" => (24.0, (ph - ch) as f64),
        _ => ((pw - cw) as f64, 18.0),
    };
    cr.translate(ox, oy);
    renderer.render_with_mode(&cr, &snap, &cfg, &tuning, false, None, None, true, 0.0, max_h);
    drop(cr);

    let mut file = File::create(out_path).map_err(|e| e.to_string())?;
    surf.write_to_png(&mut file).map_err(|e| e.to_string())?;
    println!("Dock preview written to {out_path}");
    Ok(())
}
