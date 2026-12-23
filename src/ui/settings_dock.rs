//! Edge-triggered Slider Dock configuration tab for Preferences.

use crate::config::AppConfig;
use crate::ui::desktop_presence::detect_presence;
use crate::ui::settings_widgets::{section_label, slider_row, switch_row};
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

type EdgeButtons = Rc<RefCell<Vec<(&'static str, gtk::Button)>>>;

pub struct DockControls {
    enabled: gtk::Switch,
    keep_desktop: gtk::Switch,
    show_handle: gtk::Switch,
    show_topbar: gtk::Switch,
    force: gtk::Adjustment,
    area_size: gtk::Adjustment,
    area_pos: gtk::Adjustment,
    trigger_px: gtk::Adjustment,
    hide_delay: gtk::Adjustment,
    edge_btns: EdgeButtons,
    cfg: Rc<RefCell<AppConfig>>,
}

impl DockControls {
    pub fn sync_from_config(&self, c: &AppConfig) {
        self.enabled.set_active(c.dock_enabled);
        self.keep_desktop.set_active(c.dock_keep_desktop_widget);
        self.show_handle.set_active(c.dock_show_handle);
        self.show_topbar.set_active(c.dock_show_topbar_icon);
        self.force.set_value(c.dock_force as f64);
        self.area_size.set_value(c.dock_area_size_pct as f64);
        self.area_pos.set_value(c.dock_area_pos_pct as f64);
        self.trigger_px.set_value(c.dock_trigger_px as f64);
        self.hide_delay.set_value(c.dock_hide_delay_ms as f64);
        sync_edge_styles(&self.cfg, &self.edge_btns);
    }
}

fn sync_edge_styles(cfg: &Rc<RefCell<AppConfig>>, btns: &EdgeButtons) {
    let cur = cfg.borrow().dock_edge.clone();
    for (eid, btn) in btns.borrow().iter() {
        let sc = btn.style_context();
        if *eid == cur {
            sc.add_class("pos-btn-active");
        } else {
            sc.remove_class("pos-btn-active");
        }
    }
}

pub fn build_dock_tab<F>(cfg: &Rc<RefCell<AppConfig>>, on_change: &F) -> (gtk::Box, DockControls)
where
    F: Fn(&str) + Clone + 'static,
{
    let vbox = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let s = cfg.borrow().clone();

    let (r_en, sw_en) = switch_row("Activar Slider Dock de borde", s.dock_enabled, {
        let (c, f) = (cfg.clone(), on_change.clone());
        move |v| { c.borrow_mut().dock_enabled = v; f("dock_enabled"); }
    });
    let (r_kp, sw_kp) = switch_row("Mostrar también fijo en el escritorio", s.dock_keep_desktop_widget, {
        let (c, f) = (cfg.clone(), on_change.clone());
        move |v| { c.borrow_mut().dock_keep_desktop_widget = v; f("dock_keep_desktop_widget"); }
    });
    vbox.pack_start(&r_en, false, false, 0);
    vbox.pack_start(&r_kp, false, false, 0);

    vbox.pack_start(&section_label("BORDE DE ACTIVACIÓN"), false, false, 0);
    let edge_grid = gtk::Grid::new();
    edge_grid.set_column_spacing(6);
    edge_grid.set_column_homogeneous(true);
    let edge_btns: EdgeButtons = Rc::new(RefCell::new(Vec::new()));
    for (idx, (eid, lbl)) in [
        ("left", "Izquierda"),
        ("right", "Derecha"),
        ("top", "Arriba"),
        ("bottom", "Abajo"),
    ]
    .into_iter()
    .enumerate()
    {
        let btn = gtk::Button::with_label(lbl);
        btn.style_context().add_class("pos-btn");
        let (c, f, eb) = (cfg.clone(), on_change.clone(), edge_btns.clone());
        btn.connect_clicked(move |_| {
            c.borrow_mut().dock_edge = eid.to_string();
            f("dock_edge");
            sync_edge_styles(&c, &eb);
        });
        edge_btns.borrow_mut().push((eid, btn.clone()));
        edge_grid.attach(&btn, idx as i32, 0, 1, 1);
    }
    vbox.pack_start(&edge_grid, false, false, 0);
    sync_edge_styles(cfg, &edge_btns);

    vbox.pack_start(&section_label("FUERZA Y ÁREA DE ACTIVACIÓN"), false, false, 0);
    let (r_frc, adj_frc) = slider_row("Fuerza", s.dock_force as f64, 10.0, 100.0, 5.0, {
        let (c, f) = (cfg.clone(), on_change.clone());
        move |v| { c.borrow_mut().dock_force = v.round() as u32; f("dock_force"); }
    });
    let (r_sz, adj_sz) = slider_row("Largo área (%)", s.dock_area_size_pct as f64, 15.0, 100.0, 5.0, {
        let (c, f) = (cfg.clone(), on_change.clone());
        move |v| { c.borrow_mut().dock_area_size_pct = v.round() as u32; f("dock_area_size_pct"); }
    });
    let (r_pos, adj_pos) = slider_row("Posición (%)", s.dock_area_pos_pct as f64, 0.0, 100.0, 5.0, {
        let (c, f) = (cfg.clone(), on_change.clone());
        move |v| { c.borrow_mut().dock_area_pos_pct = v.round() as u32; f("dock_area_pos_pct"); }
    });
    let (r_px, adj_px) = slider_row("Grosor (px)", s.dock_trigger_px as f64, 3.0, 24.0, 1.0, {
        let (c, f) = (cfg.clone(), on_change.clone());
        move |v| { c.borrow_mut().dock_trigger_px = v.round() as u32; f("dock_trigger_px"); }
    });
    let (r_dl, adj_dl) = slider_row("Ocultar (ms)", s.dock_hide_delay_ms as f64, 150.0, 1500.0, 50.0, {
        let (c, f) = (cfg.clone(), on_change.clone());
        move |v| { c.borrow_mut().dock_hide_delay_ms = v.round() as u32; f("dock_hide_delay_ms"); }
    });
    for r in [&r_frc, &r_sz, &r_pos, &r_px, &r_dl] {
        vbox.pack_start(r, false, false, 0);
    }

    let (r_hd, sw_hd) = switch_row("Mostrar guía sutil en el borde", s.dock_show_handle, {
        let (c, f) = (cfg.clone(), on_change.clone());
        move |v| { c.borrow_mut().dock_show_handle = v; f("dock_show_handle"); }
    });
    let (r_tb, sw_tb) = switch_row("Icono estilo Windows en barra superior", s.dock_show_topbar_icon, {
        let (c, f) = (cfg.clone(), on_change.clone());
        move |v| { c.borrow_mut().dock_show_topbar_icon = v; f("dock_show_topbar_icon"); }
    });
    vbox.pack_start(&r_hd, false, false, 0);
    vbox.pack_start(&r_tb, false, false, 0);

    let hint = gtk::Label::new(Some("La activación por borde solo funciona cuando una ventana en pantalla completa o maximizada tapa el HUD por completo; si no, el borde se desactiva y el HUD permanece visible en el escritorio."));
    hint.set_line_wrap(true);
    hint.set_xalign(0.0);
    hint.style_context().add_class("settings-hint");
    vbox.pack_start(&hint, false, false, 0);

    let ext_msg = if detect_presence().ext_active {
        "Detector GNOME Shell: activo (Wayland + X11)."
    } else {
        "Detector GNOME Shell: pendiente de reiniciar sesión (cierra sesión y vuelve a entrar para activar sensor-hud-tray@rodrigo en Wayland)."
    };
    let ext_lbl = gtk::Label::new(Some(ext_msg));
    ext_lbl.set_line_wrap(true);
    ext_lbl.set_xalign(0.0);
    ext_lbl.style_context().add_class("settings-hint");
    vbox.pack_start(&ext_lbl, false, false, 0);

    let ctrls = DockControls {
        enabled: sw_en,
        keep_desktop: sw_kp,
        show_handle: sw_hd,
        show_topbar: sw_tb,
        force: adj_frc,
        area_size: adj_sz,
        area_pos: adj_pos,
        trigger_px: adj_px,
        hide_delay: adj_dl,
        edge_btns,
        cfg: cfg.clone(),
    };
    (vbox, ctrls)
}
