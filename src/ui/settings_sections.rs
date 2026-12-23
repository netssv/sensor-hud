//! Theme picker and position grid sections for the Preferences window.

use crate::config::AppConfig;
use crate::theme::all_themes;
use crate::ui::settings_widgets::{build_theme_swatch, section_label};
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

pub type ThemeButtons = Rc<RefCell<Vec<(&'static str, gtk::Button, gtk::Label)>>>;
pub type PosButtons = Rc<RefCell<Vec<(&'static str, gtk::Button)>>>;

pub fn sync_selector_styles(cfg: &Rc<RefCell<AppConfig>>, themes: &ThemeButtons, positions: &PosButtons) {
    let cur = cfg.borrow().clone();
    for (tid, btn, check) in themes.borrow().iter() {
        let sc = btn.style_context();
        if *tid == cur.theme {
            sc.add_class("theme-btn-active");
            check.set_text("✓");
        } else {
            sc.remove_class("theme-btn-active");
            check.set_text("");
        }
    }
    for (cid, pbtn) in positions.borrow().iter() {
        let sc = pbtn.style_context();
        if *cid == cur.corner {
            sc.add_class("pos-btn-active");
        } else {
            sc.remove_class("pos-btn-active");
        }
    }
}

pub fn build_theme_section<F>(
    vbox: &gtk::Box,
    cfg: &Rc<RefCell<AppConfig>>,
    on_change: &F,
    themes: &ThemeButtons,
    positions: &PosButtons,
) where
    F: Fn(&str) + Clone + 'static,
{
    vbox.pack_start(&section_label("TEMA VISUAL"), false, false, 0);
    let tgrid = gtk::Grid::new();
    tgrid.set_column_spacing(6);
    tgrid.set_row_spacing(6);
    tgrid.set_column_homogeneous(true);
    for (idx, tdef) in all_themes().into_iter().enumerate() {
        let btn = gtk::Button::new();
        btn.style_context().add_class("theme-btn");
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let lbl = gtk::Label::new(Some(tdef.name));
        lbl.set_xalign(0.0);
        let check = gtk::Label::new(None);
        row.pack_start(&build_theme_swatch(tdef), false, false, 0);
        row.pack_start(&lbl, true, true, 0);
        row.pack_end(&check, false, false, 0);
        btn.add(&row);

        let (cfg_c, on_c, th_c, pos_c, tid) = (cfg.clone(), on_change.clone(), themes.clone(), positions.clone(), tdef.id);
        btn.connect_clicked(move |_| {
            cfg_c.borrow_mut().theme = tid.to_string();
            on_c("theme");
            sync_selector_styles(&cfg_c, &th_c, &pos_c);
        });
        themes.borrow_mut().push((tdef.id, btn.clone(), check));
        tgrid.attach(&btn, (idx % 2) as i32, (idx / 2) as i32, 1, 1);
    }
    vbox.pack_start(&tgrid, false, false, 0);
}

pub fn build_position_section<F>(
    vbox: &gtk::Box,
    cfg: &Rc<RefCell<AppConfig>>,
    on_change: &F,
    themes: &ThemeButtons,
    positions: &PosButtons,
) where
    F: Fn(&str) + Clone + 'static,
{
    vbox.pack_start(&section_label("POSICIÓN EN ESCRITORIO"), false, false, 0);
    let grid = gtk::Grid::new();
    grid.set_column_spacing(8);
    grid.set_row_spacing(8);
    grid.set_column_homogeneous(true);
    for (cid, lbl, col, row) in [
        ("top-left", "Superior izquierda", 0, 0),
        ("top-right", "Superior derecha", 1, 0),
        ("bottom-left", "Inferior izquierda", 0, 1),
        ("bottom-right", "Inferior derecha", 1, 1),
    ] {
        let pbtn = gtk::Button::with_label(lbl);
        pbtn.style_context().add_class("pos-btn");
        let (cfg_c, on_c, th_c, pos_c) = (cfg.clone(), on_change.clone(), themes.clone(), positions.clone());
        pbtn.connect_clicked(move |_| {
            cfg_c.borrow_mut().corner = cid.to_string();
            on_c("corner");
            sync_selector_styles(&cfg_c, &th_c, &pos_c);
        });
        positions.borrow_mut().push((cid, pbtn.clone()));
        grid.attach(&pbtn, col, row, 1, 1);
    }
    vbox.pack_start(&grid, false, false, 0);
}
