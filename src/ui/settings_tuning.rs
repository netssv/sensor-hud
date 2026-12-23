//! Fine-Tuning visibility and thermal guard switches for Preferences.

use crate::config::AppConfig;
use crate::ui::settings_widgets::{section_label, switch_row};
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

pub struct TuningSwitches {
    pub show_tuning: gtk::Switch,
    pub power_profile: gtk::Switch,
    pub wifi_powersave: gtk::Switch,
    pub launch_luna: gtk::Switch,
    pub thermal_limit: gtk::Switch,
    pub thermal_guard: gtk::Switch,
    pub battery_care: gtk::Switch,
    pub brightness: gtk::Switch,
    pub caffeinate: gtk::Switch,
    pub night_light: gtk::Switch,
    pub mic_mute: gtk::Switch,
    pub bluetooth: gtk::Switch,
    pub cpu_cap: gtk::Switch,
    pub cpu_boost: gtk::Switch,
    pub gpu_mode: gtk::Switch,
    pub fn_lock: gtk::Switch,
    pub usb_charging: gtk::Switch,
    pub camera_power: gtk::Switch,
    pub ps_deep: gtk::Switch,
    pub ps_bright: gtk::Switch,
    pub ps_bt: gtk::Switch,
}

impl TuningSwitches {
    pub fn sync_from_config(&self, cfg: &AppConfig) {
        self.show_tuning.set_active(cfg.show_tuning);
        self.power_profile.set_active(cfg.tune_show_power_profile);
        self.wifi_powersave.set_active(cfg.tune_show_wifi_powersave);
        self.launch_luna.set_active(cfg.tune_show_launch_luna);
        self.thermal_limit.set_active(cfg.tune_show_thermal_limit);
        self.thermal_guard.set_active(cfg.thermal_guard_enabled);
        self.battery_care.set_active(cfg.tune_show_battery_care);
        self.brightness.set_active(cfg.tune_show_brightness);
        self.caffeinate.set_active(cfg.tune_show_caffeinate);
        self.night_light.set_active(cfg.tune_show_night_light);
        self.mic_mute.set_active(cfg.tune_show_mic_mute);
        self.bluetooth.set_active(cfg.tune_show_bluetooth);
        self.cpu_cap.set_active(cfg.tune_show_cpu_cap);
        self.cpu_boost.set_active(cfg.tune_show_cpu_boost);
        self.gpu_mode.set_active(cfg.tune_show_gpu_mode);
        self.fn_lock.set_active(cfg.tune_show_fn_lock);
        self.usb_charging.set_active(cfg.tune_show_usb_charging);
        self.camera_power.set_active(cfg.tune_show_camera_power);
        self.ps_deep.set_active(cfg.powersave_deep_mode);
        self.ps_bright.set_active(cfg.powersave_cap_brightness);
        self.ps_bt.set_active(cfg.powersave_disable_bluetooth);
    }
}

macro_rules! sw_item {
    ($cfg:expr, $on:expr, $lbl:expr, $val:expr, $field:ident, $key:expr) => {{
        let (c, f) = ($cfg.clone(), $on.clone());
        switch_row($lbl, $val, move |v| {
            c.borrow_mut().$field = v;
            f($key);
        })
    }};
}

pub fn build_tuning_tab<F>(
    cfg: &Rc<RefCell<AppConfig>>,
    on_change: &F,
) -> (gtk::ScrolledWindow, TuningSwitches)
where
    F: Fn(&str) + Clone + 'static,
{
    let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroll.set_min_content_height(380);
    scroll.set_max_content_height(440);

    let vbox = gtk::Box::new(gtk::Orientation::Vertical, 8);
    vbox.set_margin_end(6);
    let s = cfg.borrow().clone();

    let (r_mas, sw_mas) = sw_item!(cfg, on_change, "Mostrar panel Fine Tuning en HUD", s.show_tuning, show_tuning, "show_tuning");
    vbox.pack_start(&r_mas, false, false, 0);

    vbox.pack_start(&section_label("CONTROLES INSTANTÁNEOS (SIN CLAVE)"), false, false, 0);
    let (r_pwr, sw_pwr) = sw_item!(cfg, on_change, "Selector: Perfil de energía (incl. Luna)", s.tune_show_power_profile, tune_show_power_profile, "tune_show_power_profile");
    let (r_lun, sw_lun) = sw_item!(cfg, on_change, "Botón: Abrir Amazon Luna (Chrome VA-API)", s.tune_show_launch_luna, tune_show_launch_luna, "tune_show_launch_luna");
    let (r_lim, sw_lim) = sw_item!(cfg, on_change, "Slider: Límite máximo de calor (°C)", s.tune_show_thermal_limit, tune_show_thermal_limit, "tune_show_thermal_limit");
    let (r_grd, sw_grd) = sw_item!(cfg, on_change, "Auto-protección térmica", s.thermal_guard_enabled, thermal_guard_enabled, "thermal_guard_enabled");
    let (r_bat, sw_bat) = sw_item!(cfg, on_change, "On/Off: Cuidado de batería (80%)", s.tune_show_battery_care, tune_show_battery_care, "tune_show_battery_care");
    let (r_bri, sw_bri) = sw_item!(cfg, on_change, "Slider: Brillo de pantalla (%)", s.tune_show_brightness, tune_show_brightness, "tune_show_brightness");
    let (r_caf, sw_caf) = sw_item!(cfg, on_change, "On/Off: Modo Café (no suspender)", s.tune_show_caffeinate, tune_show_caffeinate, "tune_show_caffeinate");
    let (r_nlt, sw_nlt) = sw_item!(cfg, on_change, "On/Off: Luz Nocturna GNOME", s.tune_show_night_light, tune_show_night_light, "tune_show_night_light");
    let (r_mic, sw_mic) = sw_item!(cfg, on_change, "On/Off: Silenciar micrófono", s.tune_show_mic_mute, tune_show_mic_mute, "tune_show_mic_mute");
    let (r_bt, sw_bt) = sw_item!(cfg, on_change, "On/Off: Bluetooth", s.tune_show_bluetooth, tune_show_bluetooth, "tune_show_bluetooth");
    for r in [&r_pwr, &r_lun, &r_lim, &r_grd, &r_bat, &r_bri, &r_caf, &r_nlt, &r_mic, &r_bt] {
        vbox.pack_start(r, false, false, 0);
    }

    vbox.pack_start(&section_label("PERFIL AHORRO (BATERÍA MÁXIMA)"), false, false, 0);
    let (r_psd, sw_psd) = sw_item!(cfg, on_change, "Ahorro profundo (CPU/GPU/ASPM/ACPI)", s.powersave_deep_mode, powersave_deep_mode, "powersave_deep_mode");
    let (r_psb, sw_psb) = sw_item!(cfg, on_change, "Limitar brillo en Ahorro (≤ 35%)", s.powersave_cap_brightness, powersave_cap_brightness, "powersave_cap_brightness");
    let (r_pst, sw_pst) = sw_item!(cfg, on_change, "Apagar Bluetooth en Ahorro", s.powersave_disable_bluetooth, powersave_disable_bluetooth, "powersave_disable_bluetooth");
    for r in [&r_psd, &r_psb, &r_pst] {
        vbox.pack_start(r, false, false, 0);
    }

    vbox.pack_start(&section_label("AVANZADO (SYSFS Y LENOVO ACPI)"), false, false, 0);
    let (r_cap, sw_cap) = sw_item!(cfg, on_change, "Slider: Techo CPU (GHz)", s.tune_show_cpu_cap, tune_show_cpu_cap, "tune_show_cpu_cap");
    let (r_bst, sw_bst) = sw_item!(cfg, on_change, "On/Off: CPU Turbo Boost", s.tune_show_cpu_boost, tune_show_cpu_boost, "tune_show_cpu_boost");
    let (r_gpu, sw_gpu) = sw_item!(cfg, on_change, "Selector: Modo energía GPU", s.tune_show_gpu_mode, tune_show_gpu_mode, "tune_show_gpu_mode");
    let (r_wps, sw_wps) = sw_item!(cfg, on_change, "On/Off: Wi-Fi Powersave", s.tune_show_wifi_powersave, tune_show_wifi_powersave, "tune_show_wifi_powersave");
    let (r_fnl, sw_fnl) = sw_item!(cfg, on_change, "On/Off: Bloqueo de tecla Fn", s.tune_show_fn_lock, tune_show_fn_lock, "tune_show_fn_lock");
    let (r_usb, sw_usb) = sw_item!(cfg, on_change, "On/Off: Carga USB en reposo", s.tune_show_usb_charging, tune_show_usb_charging, "tune_show_usb_charging");
    let (r_cam, sw_cam) = sw_item!(cfg, on_change, "On/Off: Cámara (privacidad ACPI)", s.tune_show_camera_power, tune_show_camera_power, "tune_show_camera_power");
    for r in [&r_cap, &r_bst, &r_gpu, &r_wps, &r_fnl, &r_usb, &r_cam] {
        vbox.pack_start(r, false, false, 0);
    }

    let hint = gtk::Label::new(Some("Los controles sysfs/ACPI piden autorización al aplicar (o sin clave con scripts/install-tuning-helper.sh)."));
    hint.set_line_wrap(true);
    hint.set_xalign(0.0);
    hint.style_context().add_class("settings-hint");
    vbox.pack_start(&hint, false, false, 0);
    scroll.add(&vbox);

    let switches = TuningSwitches {
        show_tuning: sw_mas, power_profile: sw_pwr, wifi_powersave: sw_wps,
        launch_luna: sw_lun, thermal_limit: sw_lim, thermal_guard: sw_grd,
        battery_care: sw_bat, brightness: sw_bri, caffeinate: sw_caf, night_light: sw_nlt,
        mic_mute: sw_mic, bluetooth: sw_bt, cpu_cap: sw_cap, cpu_boost: sw_bst, gpu_mode: sw_gpu,
        fn_lock: sw_fnl, usb_charging: sw_usb, camera_power: sw_cam,
        ps_deep: sw_psd, ps_bright: sw_psb, ps_bt: sw_pst,
    };
    (scroll, switches)
}
