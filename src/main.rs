//! Sensor HUD CLI entrypoint, SIGUSR1 handler, and mode dispatch.

mod config;
mod config_ops;
mod render;
mod sensors;
mod sensors_consumers;
mod sensors_parse;
mod sensors_power;
mod sensors_voltage;
mod sysmon;
mod theme;
mod theme_glass;
mod tuning;
mod ui;

use config::pid_path;
use render::preview::{render_dock_preview_png, render_preview_png};
use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use ui::desktop_window::run_desktop_app;

static SETTINGS_SIGNALED: AtomicBool = AtomicBool::new(false);
static TOGGLE_DOCK_SIGNALED: AtomicBool = AtomicBool::new(false);

extern "C" fn handle_sigusr1(_sig: libc::c_int) {
    SETTINGS_SIGNALED.store(true, Ordering::SeqCst);
}

extern "C" fn handle_sigusr2(_sig: libc::c_int) {
    TOGGLE_DOCK_SIGNALED.store(true, Ordering::SeqCst);
}

pub fn take_settings_signal() -> bool {
    SETTINGS_SIGNALED.swap(false, Ordering::SeqCst)
}

pub fn take_toggle_dock_signal() -> bool {
    TOGGLE_DOCK_SIGNALED.swap(false, Ordering::SeqCst)
}

fn install_signal_handlers() {
    unsafe {
        libc::signal(libc::SIGUSR1, handle_sigusr1 as *const () as libc::sighandler_t);
        libc::signal(libc::SIGUSR2, handle_sigusr2 as *const () as libc::sighandler_t);
    }
}

fn send_signal_to_running_hud(sig: libc::c_int) -> bool {
    let Ok(raw) = fs::read_to_string(pid_path()) else {
        return false;
    };
    let Ok(pid) = raw.trim().parse::<libc::pid_t>() else {
        return false;
    };
    if pid <= 0 {
        return false;
    }
    unsafe { libc::kill(pid, sig) == 0 }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();

    if args.len() >= 3 && args[1] == "--preview" {
        let theme = args.get(3).map(String::as_str).unwrap_or("graphite");
        let focus_tuning = args.get(4).map(String::as_str) == Some("tuning");
        if let Err(err) = render_preview_png(&args[2], theme, focus_tuning) {
            eprintln!("Preview error: {err}");
            std::process::exit(1);
        }
        return;
    }

    if args.len() >= 3 && args[1] == "--preview-dock" {
        let theme = args.get(3).map(String::as_str).unwrap_or("smoked-glass");
        let edge = args.get(4).map(String::as_str).unwrap_or("right");
        if let Err(err) = render_dock_preview_png(&args[2], theme, edge) {
            eprintln!("Dock preview error: {err}");
            std::process::exit(1);
        }
        return;
    }

    if args.get(1).map(String::as_str) == Some("--toggle-dock") {
        let _ = send_signal_to_running_hud(libc::SIGUSR2);
        return;
    }

    let settings_only = args.get(1).map(String::as_str) == Some("--settings");
    if settings_only && send_signal_to_running_hud(libc::SIGUSR1) {
        return;
    }

    // Force XWayland backend so Mutter honors _NET_WM_WINDOW_TYPE_DESKTOP
    std::env::set_var("GDK_BACKEND", "x11");
    install_signal_handlers();

    if let Err(err) = gtk::init() {
        eprintln!("GTK initialization failed: {err}");
        std::process::exit(1);
    }

    run_desktop_app(settings_only);
}
