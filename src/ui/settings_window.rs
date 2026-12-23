//! Interactive 3-tab Preferences window: Apariencia, Métricas, and Fine Tuning.

use crate::config::{is_autostart_enabled, set_autostart_enabled, AppConfig};
use crate::ui::settings_dock::build_dock_tab;
use crate::ui::settings_metrics::build_metrics_tab;
use crate::ui::settings_sections::{
    build_position_section, build_theme_section, sync_selector_styles, PosButtons, ThemeButtons,
};
use crate::ui::settings_tuning::build_tuning_tab;
use crate::ui::settings_widgets::{section_label, slider_row, switch_row, SETTINGS_CSS};
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

pub fn open_settings_window<F, R, Q>(
    cfg: Rc<RefCell<AppConfig>>,
    on_change: F,
    on_reset: R,
    on_quit: Q,
) -> gtk::Window
where
    F: Fn(&str) + Clone + 'static,
    R: Fn() + Clone + 'static,
    Q: Fn() + Clone + 'static,
{
    let win = gtk::Window::new(gtk::WindowType::Toplevel);
    win.set_title("Ajustes — Sensor HUD");
    win.set_default_size(480, -1);
    win.set_resizable(false);
    win.set_position(gtk::WindowPosition::Center);
    win.style_context().add_class("settings-win");

    if let Some(screen) = gtk::prelude::WidgetExt::screen(&win) {
        let provider = gtk::CssProvider::new();
        let _ = provider.load_from_data(SETTINGS_CSS.as_bytes());
        gtk::StyleContext::add_provider_for_screen(&screen, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }

    let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
    root.set_margin_top(16);
    root.set_margin_bottom(16);
    root.set_margin_start(18);
    root.set_margin_end(18);
    win.add(&root);

    let hdr = gtk::Label::new(Some("Personalización de Sensor HUD"));
    hdr.set_xalign(0.0);
    hdr.style_context().add_class("settings-title");
    root.pack_start(&hdr, false, false, 0);

    let stack = gtk::Stack::new();
    stack.set_transition_type(gtk::StackTransitionType::Crossfade);
    stack.set_transition_duration(140);
    stack.set_vhomogeneous(false);

    let switcher = gtk::StackSwitcher::new();
    switcher.set_stack(Some(&stack));
    switcher.set_halign(gtk::Align::Fill);
    switcher.set_homogeneous(true);
    root.pack_start(&switcher, false, false, 2);
    root.pack_start(&stack, false, false, 0);

    let app_box = gtk::Box::new(gtk::Orientation::Vertical, 9);
    let theme_items: ThemeButtons = Rc::new(RefCell::new(Vec::new()));
    let pos_items: PosButtons = Rc::new(RefCell::new(Vec::new()));
    build_theme_section(&app_box, &cfg, &on_change, &theme_items, &pos_items);
    build_position_section(&app_box, &cfg, &on_change, &theme_items, &pos_items);

    app_box.pack_start(&section_label("APARIENCIA Y REFRESCO"), false, false, 0);
    let (sc_row, sc_adj) = slider_row("Tamaño", cfg.borrow().scale * 100.0, 80.0, 125.0, 5.0, {
        let (c, f) = (cfg.clone(), on_change.clone());
        move |v| { c.borrow_mut().scale = (v / 100.0 * 100.0).round() / 100.0; f("scale"); }
    });
    let (op_row, op_adj) = slider_row("Opacidad", cfg.borrow().opacity * 100.0, 25.0, 100.0, 5.0, {
        let (c, f) = (cfg.clone(), on_change.clone());
        move |v| { c.borrow_mut().opacity = (v / 100.0 * 100.0).round() / 100.0; f("opacity"); }
    });
    app_box.pack_start(&sc_row, false, false, 0);
    app_box.pack_start(&op_row, false, false, 0);

    let rf_row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let rf_lbl = gtk::Label::new(Some("Actualización"));
    rf_lbl.set_xalign(0.0);
    let combo = gtk::ComboBoxText::new();
    for s in ["1", "2", "3", "5"] { combo.append(Some(s), &format!("Cada {s} s")); }
    let cur_rf = cfg.borrow().refresh_seconds.to_string();
    combo.set_active_id(Some(if ["1", "2", "3", "5"].contains(&cur_rf.as_str()) { &cur_rf } else { "2" }));
    let (c_rf, f_rf) = (cfg.clone(), on_change.clone());
    combo.connect_changed(move |c| {
        if let Some(id) = c.active_id() {
            c_rf.borrow_mut().refresh_seconds = id.parse().unwrap_or(2);
            f_rf("refresh_seconds");
        }
    });
    rf_row.pack_start(&rf_lbl, true, true, 0);
    rf_row.pack_end(&combo, false, false, 0);
    app_box.pack_start(&rf_row, false, false, 0);

    let (r_auto, _) = switch_row("Iniciar automáticamente con la sesión", is_autostart_enabled(), set_autostart_enabled);
    app_box.pack_start(&r_auto, false, false, 0);

    let (dock_box, dock_ctrls) = build_dock_tab(&cfg, &on_change);
    let (met_box, met_sw) = build_metrics_tab(&cfg, &on_change);
    let (tun_box, tun_sw) = build_tuning_tab(&cfg, &on_change);
    stack.add_titled(&app_box, "appearance", "Apariencia");
    stack.add_titled(&dock_box, "dock", "Dock");
    stack.add_titled(&met_box, "metrics", "Métricas");
    stack.add_titled(&tun_box, "tuning", "Fine Tuning");

    let fbox = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    fbox.set_margin_top(6);
    let reset_btn = gtk::Button::with_label("Restablecer");
    reset_btn.style_context().add_class("footer-btn");
    let (c_r, th_r, pos_r) = (cfg.clone(), theme_items.clone(), pos_items.clone());
    reset_btn.connect_clicked(move |_| {
        on_reset();
        let d = AppConfig::default();
        sc_adj.set_value(d.scale * 100.0);
        op_adj.set_value(d.opacity * 100.0);
        dock_ctrls.sync_from_config(&d);
        met_sw.sync_from_config(&d);
        tun_sw.sync_from_config(&d);
        sync_selector_styles(&c_r, &th_r, &pos_r);
    });

    let quit_btn = gtk::Button::with_label("Cerrar HUD");
    quit_btn.style_context().add_class("danger-btn");
    quit_btn.connect_clicked(move |_| on_quit());

    let done_btn = gtk::Button::with_label("Listo");
    done_btn.style_context().add_class("footer-btn");
    let w_close = win.clone();
    done_btn.connect_clicked(move |_| w_close.close());

    fbox.pack_start(&reset_btn, false, false, 0);
    fbox.pack_start(&quit_btn, false, false, 0);
    fbox.pack_end(&done_btn, false, false, 0);
    root.pack_start(&fbox, false, false, 0);

    sync_selector_styles(&cfg, &theme_items, &pos_items);
    win.show_all();
    win
}
