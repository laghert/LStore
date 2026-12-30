//! Strona aplikacji (styl Apple App Store × Calcite):
//! ambientowy nagłówek z przyciskami akcji, pasek 5 metryk,
//! galeria zrzutów ekranu + opis po lewej, inspektor źródła/uprawnień/opinii po prawej.

use std::rc::Rc;

use gtk4::prelude::*;

use super::widgets::{
    action_button, clear, column, icon, label, line, paragraph, progress_panel, ranked_row, remote_picture,
    scrolled, size_text,
};
use super::{ButtonState, Store, background};
use crate::catalog::{App, Catalog};
use crate::{flatpak, online};

fn detail_row(key: &str, value: &str) -> (gtk4::Box, gtk4::Label) {
    let row = gtk4::Box::builder()
        .spacing(12)
        .css_classes(["panel-row"])
        .build();
    let k = label(key, "dim");
    k.set_valign(gtk4::Align::Start);
    row.append(&k);
    let v = label(value, "name");
    v.set_xalign(1.0);
    v.set_hexpand(true);
    v.set_wrap(true);
    v.set_max_width_chars(18);
    row.append(&v);
    (row, v)
}

fn meta_cell(title: &str, value: &str, sub: &str, ok: bool, last: bool) -> (gtk4::Box, gtk4::Label, gtk4::Label) {
    let cell = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(2)
        .halign(gtk4::Align::Fill)
        .hexpand(true)
        .css_classes([if last { "meta-cell-last" } else { "meta-cell" }])
        .build();
    let t = label(title, "meta-label");
    t.set_xalign(0.5);
    let v = label(value, if ok { "meta-value-ok" } else { "meta-value" });
    v.set_xalign(0.5);
    let s = label(sub, "dim");
    s.set_xalign(0.5);
    cell.append(&t);
    cell.append(&v);
    cell.append(&s);
    (cell, v, s)
}

pub fn build(store: &Rc<Store>, catalog: &Catalog, app: &App) -> gtk4::Widget {
    let page = column();
    page.set_spacing(20);

    // Przycisk powrotu
    let back_text = store.back_label();
    let back = gtk4::Button::builder()
        .css_classes(["link"])
        .halign(gtk4::Align::Start)
        .build();
    let back_inner = gtk4::Box::builder().spacing(6).build();
    back_inner.append(&gtk4::Image::from_icon_name("go-previous-symbolic"));
    back_inner.append(&gtk4::Label::new(Some(&back_text)));
    back.set_child(Some(&back_inner));
    let this = store.clone();
    back.connect_clicked(move |_| this.back());
    page.append(&back);

    // Ambientowy nagłówek aplikacji (z akcją bezpośrednio w nagłówku)
    let hero = gtk4::Box::builder()
        .spacing(22)
        .css_classes(["detail-hero"])
        .build();
    hero.append(&icon(Some(app), 96));

    let hero_info = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(6)
        .valign(gtk4::Align::Center)
        .hexpand(true)
        .build();
    let title_row = gtk4::Box::builder().spacing(10).build();
    title_row.append(&label(&app.name, "app-title"));
    if app.verified {
        let verified = label("✓ Zweryfikowany", "verified-pill");
        verified.set_valign(gtk4::Align::Center);
        title_row.append(&verified);
    }
    hero_info.append(&title_row);
    hero_info.append(&line(&app.summary, "body"));

    let actions = gtk4::Box::builder().spacing(10).margin_top(6).build();
    let main_btn = action_button(store, &app.id);
    main_btn.add_css_class("always-primary");
    main_btn.add_css_class("primary");
    main_btn.add_css_class("big");
    actions.append(&main_btn);

    let fav_btn = gtk4::Button::builder()
        .css_classes(["pill", "ghost", "big"])
        .build();
    let paint_fav = |b: &gtk4::Button, on: bool| {
        b.set_label(if on { "★ W ulubionych" } else { "☆ Ulubione" });
    };
    paint_fav(&fav_btn, store.favorites.borrow().contains(&app.id));
    let (this, id) = (store.clone(), app.id.clone());
    fav_btn.connect_clicked(move |b| paint_fav(b, this.toggle_favorite(&id)));
    actions.append(&fav_btn);

    let remove_btn = gtk4::Button::builder()
        .label("Odinstaluj")
        .css_classes(["pill", "danger", "big"])
        .build();
    let (this, id) = (store.clone(), app.id.clone());
    remove_btn.connect_clicked(move |_| this.uninstall(&id));
    let (weak, id) = (remove_btn.downgrade(), app.id.clone());
    let show_remove = move |s: &Store| {
        let Some(btn) = weak.upgrade() else { return false };
        let busy = matches!(s.button_state(&id), ButtonState::Busy(_));
        btn.set_visible(!busy && s.installed.borrow().contains_key(&id));
        true
    };
    show_remove(store);
    store.watchers.borrow_mut().push(Box::new(show_remove));
    actions.append(&remove_btn);
    hero_info.append(&actions);
    hero.append(&hero_info);
    page.append(&hero);

    page.append(&progress_panel(store, &app.id));

    // Pasek 5 kluczowych metryk w stylu Apple App Store
    let strip = gtk4::Grid::builder()
        .column_homogeneous(true)
        .css_classes(["meta-strip"])
        .build();
    let (rating_cell, rating_val, rating_sub) = meta_cell("OCENY", "—", "Wczytywanie…", false, false);
    let (size_cell, size_meta_val, size_meta_sub) = meta_cell("ROZMIAR", "…", "Flatpak", false, false);
    let (sec_cell, _, _) = meta_cell("BEZPIECZEŃSTWO", "Piaskownica", "Izolowany dostęp", true, false);
    let ver_str = if app.release_version.is_empty() { "—" } else { &app.release_version };
    let (ver_cell, _, _) = meta_cell("WERSJA", ver_str, "Wydanie stabilne", false, false);
    let dev_str = if app.developer.is_empty() { "Społeczność" } else { &app.developer };
    let (dev_cell, _, _) = meta_cell("WYDAWCA", dev_str, if app.verified { "Zweryfikowany" } else { "Źródło zewnętrzne" }, false, true);
    strip.attach(&rating_cell, 0, 0, 1, 1);
    strip.attach(&size_cell, 1, 0, 1, 1);
    strip.attach(&sec_cell, 2, 0, 1, 1);
    strip.attach(&ver_cell, 3, 0, 1, 1);
    strip.attach(&dev_cell, 4, 0, 1, 1);
    page.append(&strip);

    // Dwie kolumny: lewa treść + prawy panel inspektora (296 px)
    let split = gtk4::Box::builder().spacing(24).hexpand(true).build();

    let left = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(20)
        .hexpand(true)
        .build();

    // Galeria zrzutów ekranu (duży podgląd + klikalne miniatury)
    if !app.screenshots.is_empty() {
        left.append(&label("Podgląd", "heading"));
        let preview = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .build();
        preview.append(&remote_picture(&app.screenshots[0], 540, 310));
        left.append(&preview);

        if app.screenshots.len() > 1 {
            let thumbs = gtk4::Grid::builder()
                .column_spacing(12)
                .column_homogeneous(true)
                .build();
            let thumb_buttons = Rc::new(std::cell::RefCell::new(Vec::<gtk4::Button>::new()));
            for (i, url) in app.screenshots.iter().take(4).enumerate() {
                let btn = gtk4::Button::builder()
                    .child(&remote_picture(url, 150, 88))
                    .css_classes(["shot-thumb"])
                    .build();
                if i == 0 {
                    btn.add_css_class("active");
                }
                let preview = preview.clone();
                let url = url.clone();
                let thumb_buttons_ref = thumb_buttons.clone();
                btn.connect_clicked(move |_| {
                    clear(&preview);
                    preview.append(&remote_picture(&url, 540, 310));
                    for (j, tb) in thumb_buttons_ref.borrow().iter().enumerate() {
                        if i == j {
                            tb.add_css_class("active");
                        } else {
                            tb.remove_css_class("active");
                        }
                    }
                });
                thumbs.attach(&btn, i as i32, 0, 1, 1);
                thumb_buttons.borrow_mut().push(btn);
            }
            left.append(&thumbs);
        }
    }

    // Opis „O programie”
    if !app.description.is_empty() {
        let about = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(8)
            .build();
        about.append(&label("O programie", "heading"));
        about.append(&paragraph(&app.description, "body"));
        left.append(&about);
    }

    // Karta „Co nowego”
    if !app.release_notes.is_empty() {
        let notes = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(8)
            .css_classes(["info-card"])
            .build();
        let title = if app.release_version.is_empty() {
            "Co nowego".to_string()
        } else {
            format!("Co nowego w wersji {}", app.release_version)
        };
        notes.append(&label(&title, "section-title"));
        notes.append(&paragraph(&app.release_notes, "body"));
        left.append(&notes);
    }

    if app.homepage.starts_with("https://") || app.homepage.starts_with("http://") {
        let link = gtk4::LinkButton::with_label(&app.homepage, "Strona projektu ›");
        link.set_halign(gtk4::Align::Start);
        left.append(&link);
    }

    // Prawy panel szklany (źródło, szczegóły, uprawnienia, opinie)
    let right = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(12)
        .width_request(296)
        .valign(gtk4::Align::Start)
        .css_classes(["side-panel"])
        .build();

    right.append(&label("Informacje", "section-title"));
    let (size_row, size_val) = detail_row("Rozmiar", "…");
    let source_name = if app.remote.is_empty() { "Flathub" } else { &app.remote };
    let (source_row, _) = detail_row("Źródło", source_name);
    let license_text = if app.license.is_empty() {
        "—"
    } else if app.license.starts_with("LicenseRef") {
        "Własnościowa"
    } else {
        &app.license
    };
    let (license_row, _) = detail_row("Licencja", license_text);
    let (access_row, access_val) = detail_row("Dostęp", "…");
    for r in [size_row, source_row, license_row, access_row] {
        right.append(&r);
    }

    let (system, remote, full) = (app.system, app.remote.clone(), app.flatpak_ref.clone());
    background(
        move || flatpak::details(system, &remote, &full),
        move |d| {
            let shown_size = if d.installed_size > 0 {
                d.installed_size
            } else {
                d.download_size
            };
            let s_txt = size_text(shown_size);
            size_val.set_text(&s_txt);
            size_meta_val.set_text(&s_txt);
            size_meta_sub.set_text(&if d.download_size > 0 {
                format!("Pobranie: {}", size_text(d.download_size))
            } else {
                "Flatpak".to_string()
            });
            access_val.set_text(&if d.download_size == 0 && d.installed_size == 0 {
                "—".to_string()
            } else if d.permissions.is_empty() {
                "Tylko własne dane".to_string()
            } else {
                d.permissions.join(", ")
            });
        },
    );

    // Opinie ODRS w prawym panelu + aktualizacja metryki ocen
    let reviews_box = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(8)
        .css_classes(["panel-row"])
        .build();
    reviews_box.append(&label("Opinie", "section-title"));
    reviews_box.append(&label("Wczytywanie opinii…", "dim"));
    right.append(&reviews_box);

    let app_id = app.id.clone();
    let weak_reviews = reviews_box.downgrade();
    let weak_rating_val = rating_val.downgrade();
    let weak_rating_sub = rating_sub.downgrade();
    background(
        move || online::reviews(&app_id),
        move |list| {
            if let (Some(rv), Some(rs)) = (weak_rating_val.upgrade(), weak_rating_sub.upgrade()) {
                if list.is_empty() {
                    rv.set_text("—");
                    rs.set_text("Brak ocen");
                } else {
                    let sum: f64 = list.iter().map(|r| f64::from(r.stars)).sum();
                    let avg = sum / (list.len() as f64);
                    rv.set_text(&format!("{avg:.1}"));
                    rs.set_text(&format!("{} opinii", list.len()));
                }
            }
            let Some(box_) = weak_reviews.upgrade() else { return };
            clear(&box_);
            box_.append(&label("Opinie", "section-title"));
            if list.is_empty() {
                box_.append(&label("Brak opinii do wyświetlenia.", "dim"));
                return;
            }
            for r in list.into_iter().take(3) {
                let item = gtk4::Box::builder()
                    .orientation(gtk4::Orientation::Vertical)
                    .spacing(2)
                    .margin_top(4)
                    .build();
                let stars = format!(
                    "{}{}",
                    "★".repeat(r.stars.into()),
                    "☆".repeat(5 - usize::from(r.stars))
                );
                item.append(&line(&format!("{stars}  {}", r.title), "name"));
                let txt = paragraph(&r.text, "body");
                txt.set_max_width_chars(32);
                item.append(&txt);
                item.append(&label(&r.author, "dim"));
                box_.append(&item);
            }
        },
    );

    split.append(&left);
    split.append(&right);
    page.append(&split);

    // Podobne aplikacje
    let similar = catalog.similar(&app.id, &store.rank(), 4);
    if !similar.is_empty() {
        page.append(&label("Podobne aplikacje", "heading"));
        let grid = gtk4::Grid::builder()
            .column_spacing(32)
            .column_homogeneous(true)
            .build();
        for (i, idx) in similar.into_iter().enumerate() {
            grid.attach(&ranked_row(store, &catalog.apps[idx], None), (i % 2) as i32, (i / 2) as i32, 1, 1);
        }
        page.append(&grid);
    }

    scrolled(&page).upcast()
}
