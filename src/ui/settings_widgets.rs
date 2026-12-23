//! Neutral GTK3 styling, theme swatches, and reusable Preferences widget builders.

use crate::render::primitives::rounded_rect;
use crate::theme::ThemePalette;
use gtk::glib;
use gtk::prelude::*;

pub const SETTINGS_CSS: &str = r#"
window.settings-win {
    background-color: #1c1b19;
    color: #f2eee6;
}
.settings-title {
    font-size: 15px;
    font-weight: 800;
    color: #f2eee6;
}
.settings-sec {
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.8px;
    color: #9b948a;
    margin-top: 8px;
}
button.theme-btn {
    background: #252320;
    border: 1px solid rgba(255, 248, 238, 0.12);
    border-radius: 10px;
    padding: 8px 12px;
    color: #e6e1d8;
}
button.theme-btn:hover {
    background: #2d2b27;
}
button.theme-btn-active {
    background: #2f2c27;
    border: 1.5px solid #d96b38;
    color: #f8f5ef;
}
button.pos-btn {
    background: #252320;
    border: 1px solid rgba(255, 248, 238, 0.12);
    border-radius: 8px;
    padding: 7px 10px;
    color: #d6d0c6;
}
button.pos-btn-active {
    background: #d96b38;
    border: 1px solid #d96b38;
    color: #ffffff;
    font-weight: 700;
}
button.footer-btn {
    background: #282623;
    border: 1px solid rgba(255, 248, 238, 0.14);
    border-radius: 8px;
    padding: 6px 14px;
    color: #e6e1d8;
}
button.danger-btn {
    background: rgba(207, 82, 70, 0.16);
    border: 1px solid rgba(207, 82, 70, 0.45);
    border-radius: 8px;
    padding: 6px 14px;
    color: #f2a49c;
}
stackswitcher button {
    background: #252320;
    border: 1px solid rgba(255, 248, 238, 0.12);
    border-radius: 8px;
    padding: 6px 14px;
    color: #c3bdb3;
}
stackswitcher button:checked {
    background: #d96b38;
    border: 1px solid #d96b38;
    color: #ffffff;
    font-weight: 700;
}
.settings-hint {
    font-size: 10px;
    color: #9b948a;
    margin-top: 6px;
}
.log-view, .log-view text {
    background-color: #161513;
    color: #e6e1d8;
    font-family: "Adwaita Mono", monospace;
    font-size: 11px;
}
"#;

pub fn build_theme_swatch(t: &'static ThemePalette) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_size_request(54, 18);
    area.connect_draw(move |_w, cr| {
        let cols = [
            (t.bg.0, t.bg.1, t.bg.2),
            t.primary,
            t.secondary,
            t.tertiary,
        ];
        for (idx, c) in cols.iter().enumerate() {
            let sx = idx as f64 * 14.0;
            rounded_rect(cr, sx, 2.0, 11.0, 14.0, 3.0);
            if idx == 0 && t.is_transparent() {
                let _ = cr.save();
                cr.clip_preserve();
                for row_i in 0..2 {
                    for col_i in 0..2 {
                        let light = (row_i + col_i) % 2 == 0;
                        let v = if light { 0.55 } else { 0.26 };
                        cr.set_source_rgb(v, v * 0.96, v * 0.91);
                        cr.rectangle(sx + col_i as f64 * 5.5, 2.0 + row_i as f64 * 7.0, 5.5, 7.0);
                        let _ = cr.fill();
                    }
                }
                let _ = cr.restore();
                cr.set_source_rgba(t.bg.0, t.bg.1, t.bg.2, t.bg.3);
            } else {
                cr.set_source_rgb(c.0, c.1, c.2);
            }
            let _ = cr.fill_preserve();
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.18);
            cr.set_line_width(0.8);
            let _ = cr.stroke();
        }
        glib::Propagation::Proceed
    });
    area
}

pub fn section_label(text: &str) -> gtk::Label {
    let lbl = gtk::Label::new(Some(text));
    lbl.set_xalign(0.0);
    lbl.style_context().add_class("settings-sec");
    lbl
}

pub fn slider_row<F>(title: &str, value: f64, lower: f64, upper: f64, step: f64, on_change: F) -> (gtk::Box, gtk::Adjustment)
where
    F: Fn(f64) + 'static,
{
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let lbl = gtk::Label::new(Some(title));
    lbl.set_xalign(0.0);
    lbl.set_size_request(114, -1);

    let adj = gtk::Adjustment::new(value, lower, upper, step, step, 0.0);
    let scale = gtk::Scale::new(gtk::Orientation::Horizontal, Some(&adj));
    scale.set_digits(0);
    scale.set_value_pos(gtk::PositionType::Right);
    scale.connect_value_changed(move |s| on_change(s.value()));

    row.pack_start(&lbl, false, false, 0);
    row.pack_start(&scale, true, true, 0);
    (row, adj)
}

pub fn switch_row<F>(title: &str, initial: bool, on_toggle: F) -> (gtk::Box, gtk::Switch)
where
    F: Fn(bool) + 'static,
{
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let lbl = gtk::Label::new(Some(title));
    lbl.set_xalign(0.0);
    let sw = gtk::Switch::new();
    sw.set_active(initial);
    sw.connect_active_notify(move |s| on_toggle(s.is_active()));
    row.pack_start(&lbl, true, true, 0);
    row.pack_end(&sw, false, false, 0);
    (row, sw)
}
