//! Read-only matte GTK3 popup window for systemd failed services and journalctl errors.

use crate::sysmon::health::HealthSnapshot;
use crate::ui::settings_widgets::SETTINGS_CSS;
use gtk::prelude::*;

fn format_health_report(h: &HealthSnapshot) -> String {
    let mut out = String::new();
    out.push_str("=== SERVICIOS SYSTEMD FALLIDOS ===\n");
    if h.failed_system.is_empty() && h.failed_user.is_empty() {
        out.push_str("  Ninguno (sistema y sesión limpios).\n");
    } else {
        for u in &h.failed_system {
            out.push_str(&format!("  [system] {u}\n"));
        }
        for u in &h.failed_user {
            out.push_str(&format!("  [user]   {u}\n"));
        }
    }
    out.push_str(&format!(
        "\n=== ERRORES JOURNALCTL (ÚLTIMAS 24H: {}) ===\n",
        h.journal_err_count
    ));
    if h.recent_errors.is_empty() {
        out.push_str("  Sin errores recientes en journalctl.\n");
    } else {
        for line in &h.recent_errors {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

pub fn open_log_viewer_window<F>(health: HealthSnapshot, on_refresh: F) -> gtk::Window
where
    F: Fn() -> HealthSnapshot + Clone + 'static,
{
    let win = gtk::Window::new(gtk::WindowType::Toplevel);
    win.set_title("Salud del Sistema — Sensor HUD");
    win.set_default_size(580, 420);
    win.set_position(gtk::WindowPosition::Center);
    win.style_context().add_class("settings-win");

    if let Some(screen) = gtk::prelude::WidgetExt::screen(&win) {
        let provider = gtk::CssProvider::new();
        let _ = provider.load_from_data(SETTINGS_CSS.as_bytes());
        gtk::StyleContext::add_provider_for_screen(
            &screen,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }

    let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
    root.set_margin_top(16);
    root.set_margin_bottom(16);
    root.set_margin_start(18);
    root.set_margin_end(18);
    win.add(&root);

    let title = gtk::Label::new(Some("Servicios systemd y errores en journalctl"));
    title.set_xalign(0.0);
    title.style_context().add_class("settings-title");
    root.pack_start(&title, false, false, 0);

    let summary = gtk::Label::new(Some(&format!(
        "Fallos systemd: {}   ·   Errores 24h: {}",
        health.total_failed_units(),
        health.journal_err_count
    )));
    summary.set_xalign(0.0);
    summary.style_context().add_class("settings-sec");
    root.pack_start(&summary, false, false, 0);

    let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    scroll.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
    scroll.set_vexpand(true);

    let view = gtk::TextView::new();
    view.set_editable(false);
    view.set_cursor_visible(false);
    view.set_monospace(true);
    view.set_wrap_mode(gtk::WrapMode::WordChar);
    view.style_context().add_class("log-view");
    if let Some(buf) = view.buffer() {
        buf.set_text(&format_health_report(&health));
    }
    scroll.add(&view);
    root.pack_start(&scroll, true, true, 0);

    let fbox = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let ref_btn = gtk::Button::with_label("Refrescar");
    ref_btn.style_context().add_class("footer-btn");
    let (v_c, s_c) = (view.clone(), summary.clone());
    ref_btn.connect_clicked(move |_| {
        let fresh = on_refresh();
        s_c.set_text(&format!(
            "Fallos systemd: {}   ·   Errores 24h: {}",
            fresh.total_failed_units(),
            fresh.journal_err_count
        ));
        if let Some(buf) = v_c.buffer() {
            buf.set_text(&format_health_report(&fresh));
        }
    });

    let close_btn = gtk::Button::with_label("Cerrar");
    close_btn.style_context().add_class("footer-btn");
    let w_c = win.clone();
    close_btn.connect_clicked(move |_| w_c.close());

    fbox.pack_start(&ref_btn, false, false, 0);
    fbox.pack_end(&close_btn, false, false, 0);
    root.pack_start(&fbox, false, false, 0);

    win.show_all();
    win
}

pub fn present_or_open_log_viewer<F>(
    slot: &mut Option<gtk::Window>,
    on_snapshot: F,
    on_destroy: impl Fn() + 'static,
) where
    F: Fn() -> HealthSnapshot + Clone + 'static,
{
    if let Some(existing) = slot.clone() {
        existing.present();
        return;
    }
    let fresh = on_snapshot();
    let lw = open_log_viewer_window(fresh, on_snapshot);
    lw.connect_destroy(move |_| on_destroy());
    *slot = Some(lw);
}
