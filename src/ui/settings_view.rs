use gtk4::prelude::*;
use gtk4::{Align, Box, Button, DropDown, Label, Orientation, ScrolledWindow, Switch};
use std::cell::RefCell;
use std::rc::Rc;

use crate::image_loader::get_global_image_cache;
use crate::settings::AppSettings;

pub fn create_settings_view<FChange>(on_settings_changed: FChange) -> ScrolledWindow
where
    FChange: Fn(AppSettings) + 'static,
{
    let scroll = ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .vscrollbar_policy(gtk4::PolicyType::Automatic)
        .propagate_natural_width(false)
        .hexpand(true)
        .vexpand(true)
        .build();

    let root = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(20)
        .margin_top(20)
        .margin_bottom(24)
        .margin_start(24)
        .margin_end(24)
        .build();

    let title_lbl = Label::builder()
        .label("Ustawienia i konfiguracja")
        .css_classes(["section-title"])
        .halign(Align::Start)
        .build();
    root.append(&title_lbl);

    let settings = Rc::new(RefCell::new(AppSettings::load()));
    let on_change = Rc::new(on_settings_changed);

    // 1. Architektura i zgodność (ARM64)
    let sec1_card = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(12)
        .css_classes(["settings-section-card"])
        .build();

    let sec1_title = Label::builder()
        .label("Architektura procesora i zgodność")
        .css_classes(["hero-editorial-label"])
        .halign(Align::Start)
        .build();
    sec1_card.append(&sec1_title);

    let arm_switch = Switch::builder()
        .active(settings.borrow().filter_arm64_only)
        .valign(Align::Center)
        .build();
    arm_switch.set_cursor_from_name(Some("pointer"));

    let s1 = settings.clone();
    let cb1 = on_change.clone();
    arm_switch.connect_active_notify(move |sw| {
        let mut st = s1.borrow_mut();
        st.filter_arm64_only = sw.is_active();
        st.save();
        let cloned = st.clone();
        drop(st);
        cb1(cloned);
    });

    let arm_row = create_switch_row(
        "Filtruj aplikacje pod architekturę ARM64 (Raspberry Pi 5)",
        "Ukrywa pakiety Flatpak bez wsparcia dla ARM64 (np. Discord, Blender).",
        &arm_switch,
    );
    sec1_card.append(&arm_row);

    let detected_arch = std::env::consts::ARCH;
    let arch_status = if detected_arch == "aarch64" {
        "Wykryto 64-bitowy procesor ARM (aarch64)"
    } else {
        "Wykryto procesor x86_64 (komputer stacjonarny)"
    };

    let arch_info_row = create_info_row("Wykryta architektura sprzętowa:", arch_status);
    sec1_card.append(&arch_info_row);
    root.append(&sec1_card);

    // 2. Cache obrazów
    let sec2_card = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(12)
        .css_classes(["settings-section-card"])
        .build();

    let sec2_title = Label::builder()
        .label("Pamięć podręczna obrazów")
        .css_classes(["hero-editorial-label"])
        .halign(Align::Start)
        .build();
    sec2_card.append(&sec2_title);

    let cache_size_str = get_global_image_cache().cache_size_display();
    let clear_cache_btn = Button::builder()
        .label(format!("Wyczyść cache ({})", cache_size_str))
        .css_classes(["btn-back"])
        .valign(Align::Center)
        .build();
    clear_cache_btn.set_cursor_from_name(Some("pointer"));

    clear_cache_btn.connect_clicked(|btn| {
        get_global_image_cache().clear_cache();
        btn.set_label("Wyczyszczono (0.0 MB)");
        btn.set_sensitive(false);
        crate::ui::show_toast("Wyczyszczono pamięć podręczną obrazów");
    });

    let cache_row = create_widget_row(
        "Pamięć podręczna ikon i zrzutów ekranu:",
        "Zapisane lokalnie tekstury w ~/.cache/lstore/images przyspieszają ładowanie widoku.",
        &clear_cache_btn,
    );
    sec2_card.append(&cache_row);
    root.append(&sec2_card);

    // 3. Język
    let sec3_card = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(12)
        .css_classes(["settings-section-card"])
        .build();

    let sec3_title = Label::builder()
        .label("Język i region sklepu")
        .css_classes(["hero-editorial-label"])
        .halign(Align::Start)
        .build();
    sec3_card.append(&sec3_title);

    let languages = ["Polski (pl_PL)", "English (en_US)"];
    let lang_dropdown = DropDown::from_strings(&languages);
    let initial_lang_idx = if settings.borrow().language.starts_with("English") {
        1
    } else {
        0
    };
    lang_dropdown.set_selected(initial_lang_idx);

    let s3 = settings.clone();
    let cb3 = on_change;
    lang_dropdown.connect_selected_notify(move |dd| {
        let mut st = s3.borrow_mut();
        st.language = if dd.selected() == 0 {
            "Polski".to_string()
        } else {
            "English".to_string()
        };
        st.save();
        let cloned = st.clone();
        drop(st);
        cb3(cloned);
    });

    let lang_row = create_widget_row(
        "Język interfejsu:",
        "Dostosowuje nazewnictwo i opisy w sklepie.",
        &lang_dropdown,
    );
    sec3_card.append(&lang_row);
    root.append(&sec3_card);

    // 4. O aplikacji
    let sec4_card = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(8)
        .css_classes(["settings-section-card"])
        .build();

    let sec4_title = Label::builder()
        .label("O programie LStore")
        .css_classes(["hero-editorial-label"])
        .halign(Align::Start)
        .build();
    sec4_card.append(&sec4_title);

    sec4_card.append(&create_info_row("Identyfikator aplikacji:", "dev.crystalde.LStore"));
    sec4_card.append(&create_info_row("Wersja aplikacji:", "2.0.0 (Liquid Glass Edition)"));
    sec4_card.append(&create_info_row("Stos technologiczny:", "Rust + GTK4 + Libadwaita + Wayland"));
    sec4_card.append(&create_info_row("Źródło katalogu:", "Flathub API v2 + ODRS"));
    root.append(&sec4_card);

    scroll.set_child(Some(&root));
    scroll
}

fn create_switch_row(title: &str, subtitle: &str, switch: &Switch) -> Box {
    let row = Box::builder()
        .orientation(Orientation::Horizontal)
        .spacing(16)
        .css_classes(["settings-row"])
        .valign(Align::Center)
        .build();

    let text_col = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(3)
        .hexpand(true)
        .build();

    let title_lbl = Label::builder()
        .label(title)
        .halign(Align::Start)
        .css_classes(["settings-label"])
        .build();

    let sub_lbl = Label::builder()
        .label(subtitle)
        .halign(Align::Start)
        .wrap(true)
        .css_classes(["settings-subtitle"])
        .build();

    text_col.append(&title_lbl);
    text_col.append(&sub_lbl);

    row.append(&text_col);
    row.append(switch);
    row
}

fn create_info_row(label: &str, value: &str) -> Box {
    let row = Box::builder()
        .orientation(Orientation::Horizontal)
        .spacing(16)
        .css_classes(["settings-row"])
        .valign(Align::Center)
        .build();

    let title_lbl = Label::builder()
        .label(label)
        .halign(Align::Start)
        .hexpand(true)
        .css_classes(["settings-label"])
        .build();

    let val_lbl = Label::builder()
        .label(value)
        .halign(Align::End)
        .css_classes(["settings-subtitle"])
        .build();

    row.append(&title_lbl);
    row.append(&val_lbl);
    row
}

fn create_widget_row<W: IsA<gtk4::Widget>>(title: &str, subtitle: &str, widget: &W) -> Box {
    let row = Box::builder()
        .orientation(Orientation::Horizontal)
        .spacing(16)
        .css_classes(["settings-row"])
        .valign(Align::Center)
        .build();

    let text_col = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(3)
        .hexpand(true)
        .build();

    let title_lbl = Label::builder()
        .label(title)
        .halign(Align::Start)
        .css_classes(["settings-label"])
        .build();

    let sub_lbl = Label::builder()
        .label(subtitle)
        .halign(Align::Start)
        .wrap(true)
        .css_classes(["settings-subtitle"])
        .build();

    text_col.append(&title_lbl);
    text_col.append(&sub_lbl);

    row.append(&text_col);
    row.append(widget);
    row
}
