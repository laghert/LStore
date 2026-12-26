//! Strona aplikacji (kierunek D):
//! lewa kolumna: ikona, nazwa, duży zrzut ekranu z miniaturami, „O programie”, „Co nowego”;
//! prawa kolumna (szklany panel): przyciski akcji, postęp/anulowanie, szczegóły i opinie.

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

pub fn build(store: &Rc<Store>, catalog: &Catalog, app: &App) -> gtk4::Widget {
    let page = column();
    page.set_spacing(16);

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

    // Dwie kolumny: lewa treść + prawy panel szklany (288 px)
    let split = gtk4::Box::builder()
        .spacing(24)
        .hexpand(true)
        .build();

    let left = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(18)
        .hexpand(true)
        .build();

    // Nagłówek aplikacji
    let header = gtk4::Box::builder().spacing(20).build();
    header.append(&icon(Some(app), 96));
    let titles = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(4)
        .valign(gtk4::Align::Center)
        .hexpand(true)
        .build();
    titles.append(&line(&app.name, "app-title"));
    titles.append(&line(&app.summary, "dim"));
    header.append(&titles);
    left.append(&header);

    // Galeria zrzutów ekranu (duży podgląd + klikalne miniatury)
    if !app.screenshots.is_empty() {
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

    // Informacje o wydaniu
    if !app.release_notes.is_empty() {
        let notes = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(8)
            .build();
        let title = if app.release_version.is_empty() {
            "Co nowego".to_string()
        } else {
            format!("Co nowego w {}", app.release_version)
        };
        notes.append(&label(&title, "heading"));
        notes.append(&paragraph(&app.release_notes, "body"));
        left.append(&notes);
    }

    if app.homepage.starts_with("https://") || app.homepage.starts_with("http://") {
        let link = gtk4::LinkButton::with_label(&app.homepage, "Strona projektu");
        link.set_halign(gtk4::Align::Start);
        left.append(&link);
    }

    // Prawy panel szklany (przyciski, szczegóły, opinie)
    let right = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(12)
        .width_request(288)
        .valign(gtk4::Align::Start)
        .css_classes(["side-panel"])
        .build();

    let main_btn = action_button(store, &app.id);
    main_btn.add_css_class("always-primary");
    main_btn.add_css_class("primary");
    main_btn.add_css_class("big");
    main_btn.set_hexpand(true);
    right.append(&main_btn);

    right.append(&progress_panel(store, &app.id));

    let fav_btn = gtk4::Button::builder()
        .css_classes(["pill", "big"])
        .hexpand(true)
        .build();
    let paint_fav = |b: &gtk4::Button, on: bool| {
        b.set_label(if on { "W ulubionych" } else { "Dodaj do ulubionych" });
    };
    paint_fav(&fav_btn, store.favorites.borrow().contains(&app.id));
    let (this, id) = (store.clone(), app.id.clone());
    fav_btn.connect_clicked(move |b| paint_fav(b, this.toggle_favorite(&id)));
    right.append(&fav_btn);

    let remove_btn = gtk4::Button::builder()
        .label("Odinstaluj")
        .css_classes(["pill", "danger"])
        .hexpand(true)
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
    right.append(&remove_btn);

    // Szczegóły techniczne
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
    let publisher = match (app.developer.is_empty(), app.verified) {
        (false, true) => format!("{}, zweryfikowany", app.developer),
        (false, false) => app.developer.clone(),
        (true, true) => "Zweryfikowany".into(),
        (true, false) => "Niezweryfikowany".into(),
    };
    let (pub_row, _) = detail_row("Wydawca", &publisher);

    for r in [size_row, source_row, license_row, access_row, pub_row] {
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
            size_val.set_text(&size_text(shown_size));
            access_val.set_text(&if d.download_size == 0 && d.installed_size == 0 {
                "—".to_string()
            } else if d.permissions.is_empty() {
                "Tylko własne dane".to_string()
            } else {
                d.permissions.join(", ")
            });
        },
    );

    // Sekcja opinii (ODRS) w prawym panelu
    let reviews_box = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(8)
        .css_classes(["panel-row"])
        .build();
    reviews_box.append(&label("Opinie", "section-title"));
    let reviews_hint = label("Wczytywanie opinii…", "dim");
    reviews_box.append(&reviews_hint);
    right.append(&reviews_box);

    let app_id = app.id.clone();
    let weak_reviews = reviews_box.downgrade();
    background(
        move || online::reviews(&app_id),
        move |list| {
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

    // Podobne aplikacje pod główną treścią
    let similar = catalog.similar(&app.id, &store.rank(), 4);
    if !similar.is_empty() {
        page.append(&label("Podobne aplikacje", "heading"));
        let grid = gtk4::Grid::builder()
            .column_spacing(28)
            .column_homogeneous(true)
            .build();
        for (i, idx) in similar.into_iter().enumerate() {
            grid.attach(&ranked_row(store, &catalog.apps[idx], None), (i % 2) as i32, (i / 2) as i32, 1, 1);
        }
        page.append(&grid);
    }

    scrolled(&page).upcast()
}
