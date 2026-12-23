//! Visible telemetry metrics switches tab for Preferences.

use crate::config::AppConfig;
use crate::ui::settings_widgets::{section_label, switch_row};
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

pub struct MetricsSwitches {
    pub clock: gtk::Switch,
    pub usbc: gtk::Switch,
    pub peripherals: gtk::Switch,
    pub voltage_health: gtk::Switch,
    pub power: gtk::Switch,
    pub thermals: gtk::Switch,
    pub sysmon: gtk::Switch,
    pub procs: gtk::Switch,
    pub health: gtk::Switch,
    pub network: gtk::Switch,
}

impl MetricsSwitches {
    pub fn sync_from_config(&self, cfg: &AppConfig) {
        self.clock.set_active(cfg.show_clock);
        self.usbc.set_active(cfg.show_usbc);
        self.peripherals.set_active(cfg.show_peripherals);
        self.voltage_health.set_active(cfg.show_voltage_health);
        self.power.set_active(cfg.show_power);
        self.thermals.set_active(cfg.show_thermals);
        self.sysmon.set_active(cfg.show_sysmon);
        self.procs.set_active(cfg.show_procs);
        self.health.set_active(cfg.show_health);
        self.network.set_active(cfg.show_network);
    }
}

pub fn build_metrics_tab<F>(cfg: &Rc<RefCell<AppConfig>>, on_change: &F) -> (gtk::Box, MetricsSwitches)
where
    F: Fn(&str) + Clone + 'static,
{
    let vbox = gtk::Box::new(gtk::Orientation::Vertical, 9);
    let snap = cfg.borrow().clone();

    vbox.pack_start(&section_label("ENERGÍA Y SENSORES"), false, false, 0);
    let (r_clk, sw_clk) = switch_row("Mostrar reloj en encabezado", snap.show_clock, {
        let (c, f) = (cfg.clone(), on_change.clone());
        move |v| { c.borrow_mut().show_clock = v; f("show_clock"); }
    });
    let (r_usb, sw_usb) = switch_row("Estado USB-C PD y cargador AC", snap.show_usbc, {
        let (c, f) = (cfg.clone(), on_change.clone());
        move |v| { c.borrow_mut().show_usbc = v; f("show_usbc"); }
    });
    let (r_per, sw_per) = switch_row("Salud de batería y periféricos", snap.show_peripherals, {
        let (c, f) = (cfg.clone(), on_change.clone());
        move |v| { c.borrow_mut().show_peripherals = v; f("show_peripherals"); }
    });
    let (r_vh, sw_vh) = switch_row("Márgenes de voltaje, picos y consumidores", snap.show_voltage_health, {
        let (c, f) = (cfg.clone(), on_change.clone());
        move |v| { c.borrow_mut().show_voltage_health = v; f("show_voltage_health"); }
    });
    let (r_pwr, sw_pwr) = switch_row("Gráfica de energía (W)", snap.show_power, {
        let (c, f) = (cfg.clone(), on_change.clone());
        move |v| { c.borrow_mut().show_power = v; f("show_power"); }
    });
    let (r_thm, sw_thm) = switch_row("Temperaturas (CPU, GPU, NVMe)", snap.show_thermals, {
        let (c, f) = (cfg.clone(), on_change.clone());
        move |v| { c.borrow_mut().show_thermals = v; f("show_thermals"); }
    });
    for r in [&r_clk, &r_usb, &r_per, &r_vh, &r_pwr, &r_thm] {
        vbox.pack_start(r, false, false, 0);
    }

    vbox.pack_start(&section_label("SISTEMA Y SALUD"), false, false, 0);
    let (r_sys, sw_sys) = switch_row("CPU, Memoria, Swap y Presión PSI", snap.show_sysmon, {
        let (c, f) = (cfg.clone(), on_change.clone());
        move |v| { c.borrow_mut().show_sysmon = v; f("show_sysmon"); }
    });
    let (r_prc, sw_prc) = switch_row("Procesos Top (CPU y RAM)", snap.show_procs, {
        let (c, f) = (cfg.clone(), on_change.clone());
        move |v| { c.borrow_mut().show_procs = v; f("show_procs"); }
    });
    let (r_hlt, sw_hlt) = switch_row("Salud: Logs journalctl y servicios", snap.show_health, {
        let (c, f) = (cfg.clone(), on_change.clone());
        move |v| { c.borrow_mut().show_health = v; f("show_health"); }
    });
    let (r_net, sw_net) = switch_row("Red Wi-Fi: Señal, jitter y selector", snap.show_network, {
        let (c, f) = (cfg.clone(), on_change.clone());
        move |v| { c.borrow_mut().show_network = v; f("show_network"); }
    });
    for r in [&r_sys, &r_prc, &r_hlt, &r_net] {
        vbox.pack_start(r, false, false, 0);
    }

    let switches = MetricsSwitches {
        clock: sw_clk,
        usbc: sw_usb,
        peripherals: sw_per,
        voltage_health: sw_vh,
        power: sw_pwr,
        thermals: sw_thm,
        sysmon: sw_sys,
        procs: sw_prc,
        health: sw_hlt,
        network: sw_net,
    };
    (vbox, switches)
}
