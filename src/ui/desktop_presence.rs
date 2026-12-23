//! Desktop-vs-fullscreen presence detection via GNOME extension state or X11 fallback.

use crate::config::AppConfig;
use crate::render::dock_backdrop::{DOCK_FADE_BAND, DOCK_PERP_PAD};
use crate::render::hud::{MARGIN_X, MARGIN_Y};
use crate::ui::dock_math::RectI32;
use gtk::gdk::{Atom, Screen, WindowState, WindowTypeHint};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

static LAST_RECT: Mutex<Option<(i32, i32, i32, i32)>> = Mutex::new(None);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PresenceSnapshot {
    pub hud_covered: bool,
    pub ext_active: bool,
}

fn runtime_dir() -> PathBuf {
    let dir = std::env::var("XDG_RUNTIME_DIR")
        .unwrap_or_else(|_| format!("/run/user/{}", unsafe { libc::geteuid() }));
    PathBuf::from(dir)
}

pub fn state_file_path() -> PathBuf { runtime_dir().join("sensor-hud-desktop-state") }
pub fn hud_rect_file_path() -> PathBuf { runtime_dir().join("sensor-hud-rect") }

pub fn visible_hud_rect(wx: i32, wy: i32, cw: i32, ch: i32, cfg: &AppConfig) -> (i32, i32, i32, i32) {
    if cfg.dock_enabled {
        let fade = (DOCK_FADE_BAND * cfg.scale).round() as i32;
        let perp = (DOCK_PERP_PAD * cfg.scale).round() as i32;
        match cfg.dock_edge.as_str() {
            "left" => (wx, wy + perp, (cw - fade).max(1), (ch - 2 * perp).max(1)),
            "top" => (wx + perp, wy, (cw - 2 * perp).max(1), (ch - fade).max(1)),
            "bottom" => (wx + perp, wy + fade, (cw - 2 * perp).max(1), (ch - fade).max(1)),
            _ => (wx + fade, wy + perp, (cw - fade).max(1), (ch - 2 * perp).max(1)),
        }
    } else {
        let mx = (MARGIN_X * cfg.scale).round() as i32;
        let my = (MARGIN_Y * cfg.scale).round() as i32;
        (wx + mx, wy + my, (cw - 2 * mx).max(1), (ch - 2 * my).max(1))
    }
}

pub fn clamp_rect_to_bounds(rect: (i32, i32, i32, i32), bounds: RectI32) -> (i32, i32, i32, i32) {
    let (bx2, by2) = (bounds.x + bounds.w.max(1), bounds.y + bounds.h.max(1));
    let x1 = rect.0.clamp(bounds.x, bx2 - 1);
    let y1 = rect.1.clamp(bounds.y, by2 - 1);
    let x2 = (rect.0 + rect.2.max(1)).clamp(x1 + 1, bx2);
    let y2 = (rect.1 + rect.3.max(1)).clamp(y1 + 1, by2);
    (x1, y1, x2 - x1, y2 - y1)
}

pub fn rect_covers(win: (i32, i32, i32, i32), hud: (i32, i32, i32, i32), tol: i32) -> bool {
    win.0 <= hud.0 + tol && win.1 <= hud.1 + tol
        && (win.0 + win.2) >= (hud.0 + hud.2 - tol) && (win.1 + win.3) >= (hud.1 + hud.3 - tol)
}

pub fn publish_hud_rect(wx: i32, wy: i32, cw: i32, ch: i32, bounds: RectI32, cfg: &AppConfig) {
    let rect = clamp_rect_to_bounds(visible_hud_rect(wx, wy, cw, ch, cfg), bounds);
    if let Ok(mut last) = LAST_RECT.lock() {
        if *last == Some(rect) {
            return;
        }
        *last = Some(rect);
    }
    let (vx, vy, vw, vh) = rect;
    let _ = fs::write(hud_rect_file_path(), format!("x={vx}\ny={vy}\nw={vw}\nh={vh}\n"));
}

pub fn cleanup_hud_rect() { let _ = fs::remove_file(hud_rect_file_path()); }

fn parse_flag(val: &str) -> Option<bool> {
    match val.trim() { "0" => Some(false), "1" => Some(true), _ => None }
}

pub fn parse_ext_state(raw: &str) -> Option<(u32, bool)> {
    let (mut pid, mut cov, mut fg) = (None, None, None);
    for line in raw.lines() {
        if let Some(v) = line.strip_prefix("pid=") { pid = v.trim().parse::<u32>().ok(); }
        else if let Some(v) = line.strip_prefix("covering=") { cov = parse_flag(v); }
        else if let Some(v) = line.strip_prefix("foreground=") { fg = parse_flag(v); }
    }
    pid.filter(|&p| p > 0).zip(cov.or(fg))
}

pub fn is_cardinal_nonzero(format: i32, data: &[u8]) -> bool {
    format == 32 && data.len() >= 4 && data[..data.len().min(8)].iter().any(|&b| b != 0)
}

fn read_x11_showing_desktop() -> bool {
    let Some(root) = Screen::default().and_then(|s| s.root_window()) else { return false };
    gtk::gdk::property_get(&root, &Atom::intern("_NET_SHOWING_DESKTOP"), &Atom::intern("CARDINAL"), 0, 8, 0)
        .map(|(_, format, data)| is_cardinal_nonzero(format, &data))
        .unwrap_or(false)
}

fn has_x11_covering_fullscreen() -> bool {
    if read_x11_showing_desktop() { return false; }
    let Some(screen) = Screen::default() else { return false };
    let hud = LAST_RECT.lock().ok().and_then(|g| *g);
    let (cls_atom, str_atom) = (Atom::intern("WM_CLASS"), Atom::intern("STRING"));
    for w in screen.window_stack() {
        let st = w.state();
        if st.intersects(WindowState::ICONIFIED | WindowState::WITHDRAWN)
            || matches!(w.type_hint(), WindowTypeHint::Desktop | WindowTypeHint::Dock)
            || (!st.contains(WindowState::FULLSCREEN) && !st.contains(WindowState::MAXIMIZED))
        {
            continue;
        }
        if let Some((_, _, data)) = gtk::gdk::property_get(&w, &cls_atom, &str_atom, 0, 128, 0) {
            if data.windows(17).any(|s| s == b"sensor-hud-widget") { continue; }
        }
        let fe = w.frame_extents();
        let wr = (fe.x(), fe.y(), fe.width(), fe.height());
        if hud.map(|h| rect_covers(wr, h, 8)).unwrap_or(true) { return true; }
    }
    false
}

pub fn detect_presence() -> PresenceSnapshot {
    if let Ok(raw) = fs::read_to_string(state_file_path()) {
        if let Some((pid, hud_covered)) = parse_ext_state(&raw) {
            if Path::new(&format!("/proc/{pid}")).exists() {
                return PresenceSnapshot { hud_covered, ext_active: true };
            }
        }
    }
    PresenceSnapshot { hud_covered: has_x11_covering_fullscreen(), ext_active: false }
}

#[derive(Default)]
pub struct DesktopPresenceTracker {
    last_check: Option<Instant>,
    snapshot: PresenceSnapshot,
}

impl DesktopPresenceTracker {
    pub fn poll(&mut self, force: bool) -> PresenceSnapshot {
        let now = Instant::now();
        let stale = self.last_check.map(|t| now.duration_since(t) >= Duration::from_millis(120)).unwrap_or(true);
        if force || stale {
            self.snapshot = detect_presence();
            self.last_check = Some(now);
        }
        self.snapshot
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_extension_state_and_rejects_malformed() {
        assert_eq!(parse_ext_state("pid=1234\ncovering=1\nforeground=0\n"), Some((1234, true)));
        assert_eq!(parse_ext_state("pid=1234\ncovering=0\nforeground=1\n"), Some((1234, false)));
        assert_eq!(parse_ext_state("pid=42\nforeground=1\n"), Some((42, true)));
        assert_eq!(parse_ext_state("pid=42\nforeground=0\n"), Some((42, false)));
        assert_eq!(parse_ext_state(""), None);
        assert_eq!(parse_ext_state("pid=0\ncovering=1\n"), None);
        assert_eq!(parse_ext_state("pid=123\ncovering=2\n"), None);
        assert_eq!(parse_ext_state("covering=1\n"), None);
    }

    #[test]
    fn checks_cardinal_and_visible_hud_rect() {
        assert!(!is_cardinal_nonzero(32, &[0, 0, 0, 0]));
        assert!(is_cardinal_nonzero(32, &[1, 0, 0, 0]));
        assert!(!is_cardinal_nonzero(8, &[1, 0, 0, 0]));
        let mut cfg = AppConfig::default();
        cfg.scale = 1.0;
        cfg.dock_enabled = true;
        cfg.dock_edge = "right".into();
        assert_eq!(visible_hud_rect(1500, 100, 416, 636, &cfg), (1544, 118, 372, 600));
        cfg.dock_edge = "left".into();
        assert_eq!(visible_hud_rect(0, 100, 416, 636, &cfg), (0, 118, 372, 600));
        cfg.dock_edge = "top".into();
        assert_eq!(visible_hud_rect(700, 32, 408, 644, &cfg), (718, 32, 372, 600));
        cfg.dock_edge = "bottom".into();
        assert_eq!(visible_hud_rect(700, 436, 408, 644, &cfg), (718, 480, 372, 600));
        cfg.dock_enabled = false;
        assert_eq!(visible_hud_rect(100, 50, 404, 624, &cfg), (116, 62, 372, 600));
    }

    #[test]
    fn clamps_overflowing_hud_rect_and_checks_coverage() {
        let wa = RectI32 { x: 0, y: 32, w: 1920, h: 1048 };
        let clamped = clamp_rect_to_bounds((1586, 48, 334, 1104), wa);
        assert_eq!(clamped, (1586, 48, 334, 1032));
        assert!(rect_covers((0, 32, 1920, 1048), clamped, 8));
        assert!(rect_covers((0, 0, 1920, 1080), clamped, 8));
        assert!(!rect_covers((100, 100, 900, 700), clamped, 8));
    }
}
