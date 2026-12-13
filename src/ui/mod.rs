pub mod app_card;
pub mod details_view;
pub mod installed_view;
pub mod settings_view;

use gtk4::gdk::Display;
use gtk4::prelude::*;
use gtk4::{Button, CssProvider};
use std::cell::RefCell;
use std::collections::HashMap;

type InstallButtonList = Vec<(glib::WeakRef<Button>, bool)>;
type UninstallButtonList = Vec<glib::WeakRef<Button>>;
type ToastCallback = Option<std::rc::Rc<dyn Fn(&str)>>;

thread_local! {
    static INSTALL_BUTTONS: RefCell<HashMap<String, InstallButtonList>> = RefCell::new(HashMap::new());
    static UNINSTALL_BUTTONS: RefCell<HashMap<String, UninstallButtonList>> = RefCell::new(HashMap::new());
    static TOAST_CALLBACK: RefCell<ToastCallback> = RefCell::new(None);
}

pub fn register_toast_handler<F: Fn(&str) + 'static>(cb: F) {
    TOAST_CALLBACK.with(|slot| {
        *slot.borrow_mut() = Some(std::rc::Rc::new(cb));
    });
}

pub fn show_toast(msg: &str) {
    TOAST_CALLBACK.with(|slot| {
        if let Some(ref cb) = *slot.borrow() {
            cb(msg);
        }
    });
}

pub fn register_install_button(app_id: &str, btn: &Button) {
    let is_hero = btn.has_css_class("btn-get-hero") || btn.width_request() > 110;
    let id = app_id.to_string();
    let weak = btn.downgrade();
    INSTALL_BUTTONS.with(|map| {
        let mut m = map.borrow_mut();
        let list = m.entry(id).or_default();
        list.retain(|(w, _)| w.upgrade().is_some());
        list.push((weak, is_hero));
    });
}

pub fn register_uninstall_button(app_id: &str, btn: &Button) {
    let id = app_id.to_string();
    let weak = btn.downgrade();
    UNINSTALL_BUTTONS.with(|map| {
        let mut m = map.borrow_mut();
        let list = m.entry(id).or_default();
        list.retain(|w| w.upgrade().is_some());
        list.push(weak);
    });
}

pub fn notify_install_started(app_id: &str) {
    INSTALL_BUTTONS.with(|map| {
        let mut m = map.borrow_mut();
        if let Some(list) = m.get_mut(app_id) {
            for (weak, _is_hero) in list.iter() {
                if let Some(btn) = weak.upgrade() {
                    btn.set_sensitive(false);
                    btn.set_label("Instalowanie…");
                }
            }
        }
    });
}

pub fn notify_install_finished(app_id: &str, success: bool) {
    INSTALL_BUTTONS.with(|map| {
        let mut m = map.borrow_mut();
        if let Some(list) = m.get_mut(app_id) {
            for (weak, _is_hero) in list.iter() {
                if let Some(btn) = weak.upgrade() {
                    btn.set_sensitive(true);
                    if success {
                        btn.set_label("Otwórz");
                        btn.remove_css_class("btn-get");
                        btn.remove_css_class("btn-get-hero");
                        btn.add_css_class("btn-open");
                    } else {
                        btn.set_label("Instaluj");
                    }
                }
            }
            list.retain(|(w, _)| w.upgrade().is_some());
        }
    });

    if success {
        UNINSTALL_BUTTONS.with(|map| {
            let mut m = map.borrow_mut();
            if let Some(list) = m.get_mut(app_id) {
                for weak in list.iter() {
                    if let Some(btn) = weak.upgrade() {
                        btn.set_visible(true);
                        btn.set_sensitive(true);
                        btn.set_label("Odinstaluj");
                    }
                }
                list.retain(|w| w.upgrade().is_some());
            }
        });
    }
}

pub fn notify_uninstall_finished(app_id: &str) {
    INSTALL_BUTTONS.with(|map| {
        let mut m = map.borrow_mut();
        if let Some(list) = m.get_mut(app_id) {
            for (weak, is_hero) in list.iter() {
                if let Some(btn) = weak.upgrade() {
                    btn.set_sensitive(true);
                    btn.set_label("Instaluj");
                    btn.remove_css_class("btn-open");
                    if *is_hero {
                        btn.add_css_class("btn-get-hero");
                    } else {
                        btn.add_css_class("btn-get");
                    }
                }
            }
            list.retain(|(w, _)| w.upgrade().is_some());
        }
    });

    UNINSTALL_BUTTONS.with(|map| {
        let mut m = map.borrow_mut();
        if let Some(list) = m.get_mut(app_id) {
            for weak in list.iter() {
                if let Some(btn) = weak.upgrade() {
                    btn.set_visible(false);
                }
            }
            list.retain(|w| w.upgrade().is_some());
        }
    });
}

pub fn load_css() {
    let provider = CssProvider::new();
    let css_data = include_str!("style.css");
    provider.load_from_string(css_data);

    if let Some(display) = Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}
