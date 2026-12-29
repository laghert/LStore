//! Strona aplikacji: nagłówek z akcją, wybór źródła, fakty, zrzuty, opis, dostęp i opinie.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::prelude::*;

use super::packages::{VariantView, job_panel, source_picker, source_title};
use super::widgets::{
    action_button, clear, column, icon, label, line, paragraph, progress_panel, ranked_row, remote_picture,
    scrolled, size_text,
};
use super::{ButtonState, Store, background};
use crate::catalog::{App, Catalog};
use crate::{flatpak, online};

fn chip(title: &str, value: &str) -> (gtk4::Box, gtk4::Label) {
    let chip = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(2)
        .hexpand(true)
        .css_classes(["cl-card"])
        .build();
    chip.append(&label(title, "cl-small"));
    let value = line(value, "cl-name");
    chip.append(&value);
    (chip, value)
}

fn license_text(license: &str) -> &str {
    if license.is_empty() {
        "Nie podano"
    } else if license.starts_with("LicenseRef") {
        "Własnościowa"
    } else {
        license
    }
}

/// Uprawnienie piaskownicy pełnym zdaniem.
fn permission_text(permission: &str) -> &str {
    match permission {
        "Wszystkie pliki" => "Czyta i zapisuje Twoje pliki",
        "Wybrane foldery" => "Ma dostęp do wybranych folderów",
        "Sieć" => "Łączy się z siecią",
        "Wszystkie urządzenia" => "Widzi wszystkie urządzenia, także kamerę i USB",
        "Karta graficzna" => "Korzysta z karty graficznej",
        "Starsze okna X11" => "Używa starszych okien X11, które słabiej izolują",
        other => other,
    }
}

fn screenshots(app: &App) -> Option<gtk4::Box> {
    let first = app.screenshots.first()?;
    let out = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).spacing(12).build();
    let preview = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    preview.append(&remote_picture(first, 540, 320));
    out.append(&preview);
    if app.screenshots.len() > 1 {
        let thumbs = gtk4::Box::builder().spacing(8).homogeneous(true).build();
        let buttons = Rc::new(RefCell::new(Vec::<gtk4::Button>::new()));
        for (i, url) in app.screenshots.iter().take(4).enumerate() {
            let button = gtk4::Button::builder()
                .child(&remote_picture(url, 120, 72))
                .css_classes(["shot-thumb"])
                .build();
            button.update_property(&[gtk4::accessible::Property::Label(&format!("Zrzut ekranu {}", i + 1))]);
            if i == 0 {
                button.add_css_class("active");
            }
            let (preview, url, all) = (preview.clone(), url.clone(), buttons.clone());
            button.connect_clicked(move |_| {
                clear(&preview);
                preview.append(&remote_picture(&url, 540, 320));
                for (j, b) in all.borrow().iter().enumerate() {
                    if i == j {
                        b.add_css_class("active");
                    } else {
                        b.remove_css_class("active");
                    }
                }
            });
            thumbs.append(&button);
            buttons.borrow_mut().push(button);
        }
        out.append(&thumbs);
    }
    Some(out)
}

/// Gwiazdki z opinii ODRS (to, co przyszło: do sześciu najnowszych).
fn average(reviews: &[online::Review]) -> Option<f32> {
    let rated: Vec<u8> = reviews.iter().map(|r| r.stars).filter(|&s| s > 0).collect();
    (!rated.is_empty()).then(|| rated.iter().map(|&s| f32::from(s)).sum::<f32>() / rated.len() as f32)
}

fn reviews(app_id: &str, rating: gtk4::Label) -> gtk4::Box {
    let out = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).spacing(8).build();
    out.append(&label("Opinie", "cl-section"));
    out.append(&label("Wczytywanie opinii…", "cl-dim"));
    let (id, weak) = (app_id.to_string(), out.downgrade());
    background(
        move || online::reviews(&id),
        move |list| {
            let Some(out) = weak.upgrade() else { return };
            clear(&out);
            out.append(&label("Opinie", "cl-section"));
            rating.set_text(&average(&list).map_or_else(|| "Brak opinii".into(), |a| format!("★ {a:.1}")));
            if list.is_empty() {
                out.append(&label("Brak opinii do wyświetlenia.", "cl-dim"));
                return;
            }
            for r in list.into_iter().take(3) {
                let item = gtk4::Box::builder()
                    .orientation(gtk4::Orientation::Vertical)
                    .spacing(4)
                    .css_classes(["cl-card"])
                    .build();
                let stars = format!("{}{}", "★".repeat(r.stars.into()), "☆".repeat(5 - usize::from(r.stars)));
                item.append(&line(&format!("{stars}  {}", r.title), "cl-name"));
                item.append(&paragraph(&r.text, "cl-body"));
                item.append(&label(&r.author, "cl-small"));
                out.append(&item);
            }
        },
    );
    out
}

pub fn build(store: &Rc<Store>, catalog: &Catalog, app: &App) -> gtk4::Widget {
    let page = column();

    // Nagłówek: ikona, nazwa, ulubione i główna akcja.
    let header = gtk4::Box::builder().spacing(20).build();
    header.append(&icon(Some(app), 96));
    let titles = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(4)
        .valign(gtk4::Align::Center)
        .hexpand(true)
        .build();
    titles.append(&line(&app.name, "cl-title"));
    titles.append(&line(&app.summary, "cl-body"));
    let publisher = match (app.developer.is_empty(), app.verified) {
        (false, true) => format!("{} · zweryfikowany wydawca", app.developer),
        (false, false) => app.developer.clone(),
        (true, true) => "Zweryfikowany wydawca".into(),
        (true, false) => "Niezweryfikowany wydawca".into(),
    };
    titles.append(&line(&publisher, if app.verified { "cl-accent" } else { "cl-small" }));
    header.append(&titles);

    let favorite = calcite::ui::icon_toggle("non-starred-symbolic", "Dodaj do ulubionych");
    let paint = |b: &gtk4::ToggleButton, on: bool| {
        b.set_icon_name(if on { "starred-symbolic" } else { "non-starred-symbolic" });
        b.set_tooltip_text(Some(if on { "Usuń z ulubionych" } else { "Dodaj do ulubionych" }));
    };
    let on = store.favorites.borrow().contains(&app.id);
    favorite.set_active(on);
    paint(&favorite, on);
    let (this, id) = (store.clone(), app.id.clone());
    favorite.connect_toggled(move |b| paint(b, this.toggle_favorite(&id)));
    header.append(&favorite);

    let remove = calcite::ui::button("Odinstaluj", calcite::ui::Kind::Danger);
    remove.add_css_class("big");
    let (this, id) = (store.clone(), app.id.clone());
    remove.connect_clicked(move |_| this.uninstall(&id));
    header.append(&remove);

    let main = action_button(store, &app.id);
    main.add_css_class("primary");
    main.add_css_class("big");
    main.set_width_request(128);
    header.append(&main);
    page.append(&header);

    // „Odinstaluj” tylko dla zainstalowanych i gdy nic się z aplikacją nie dzieje.
    let from_flathub = Rc::new(Cell::new(true));
    {
        let (weak, id, from_flathub) = (remove.downgrade(), app.id.clone(), from_flathub.clone());
        let update = move |s: &Store| {
            let Some(button) = weak.upgrade() else { return false };
            let busy = matches!(s.button_state(&id), ButtonState::Busy(_));
            button.set_visible(from_flathub.get() && !busy && s.installed.borrow().contains_key(&id));
            true
        };
        update(store);
        store.watchers.borrow_mut().push(Box::new(update));
    }
    page.append(&progress_panel(store, &app.id));

    // Inne źródła tego samego programu pojawiają się, gdy odpowie `lpm`.
    let sources = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    let other = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).spacing(12).visible(false).build();
    page.append(&sources);
    page.append(&other);
    page.append(&job_panel(store, &app.name.to_lowercase()));

    // Fakty w rzędzie.
    let facts = gtk4::Box::builder().spacing(8).homogeneous(true).build();
    let (sandbox, sandbox_value) = chip("Piaskownica", "Sprawdzam…");
    let (size, size_value) = chip("Rozmiar", "…");
    let (rating, rating_value) = chip("Ocena", "…");
    let (license, _) = chip("Licencja", license_text(&app.license));
    for c in [&sandbox, &size, &rating, &license] {
        facts.append(c);
    }
    page.append(&facts);

    if let Some(shots) = screenshots(app) {
        page.append(&shots);
    }
    if !app.description.is_empty() {
        page.append(&label("O programie", "cl-section"));
        page.append(&paragraph(&app.description, "cl-body"));
    }
    if !app.release_notes.is_empty() {
        let title = if app.release_version.is_empty() {
            "Co nowego".to_string()
        } else {
            format!("Co nowego w {}", app.release_version)
        };
        page.append(&label(&title, "cl-section"));
        page.append(&paragraph(&app.release_notes, "cl-body"));
    }

    // Dostęp po ludzku.
    let access = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(6)
        .css_classes(["cl-card"])
        .build();
    access.append(&label("Do czego ma dostęp", "cl-section"));
    access.append(&label("Sprawdzam…", "cl-dim"));
    page.append(&access);

    if app.homepage.starts_with("https://") || app.homepage.starts_with("http://") {
        let link = gtk4::LinkButton::with_label(&app.homepage, "Strona projektu");
        link.set_halign(gtk4::Align::Start);
        page.append(&link);
    }

    let (system, remote, full) = (app.system, app.remote.clone(), app.flatpak_ref.clone());
    let access_box = access.downgrade();
    background(
        move || flatpak::details(system, &remote, &full),
        move |d| {
            let shown = if d.installed_size > 0 { d.installed_size } else { d.download_size };
            size_value.set_text(&size_text(shown));
            let known = d.download_size != 0 || d.installed_size != 0;
            let wide = d.permissions.iter().any(|p| matches!(*p, "Wszystkie pliki" | "Wszystkie urządzenia"));
            sandbox_value.set_text(match (known, wide) {
                (false, _) => "Nie wiadomo",
                (true, true) => "Szeroki dostęp",
                (true, false) => "Ograniczony dostęp",
            });
            let Some(access) = access_box.upgrade() else { return };
            clear(&access);
            access.append(&label("Do czego ma dostęp", "cl-section"));
            if !known {
                access.append(&label("Nie udało się pobrać listy uprawnień.", "cl-dim"));
            } else if d.permissions.is_empty() {
                access.append(&label("Tylko do własnych danych.", "cl-body"));
            } else {
                for p in &d.permissions {
                    access.append(&label(&format!("•  {}", permission_text(p)), "cl-body"));
                }
            }
        },
    );

    page.append(&reviews(&app.id, rating_value));

    let similar = catalog.similar(&app.id, &store.rank(), 4);
    if !similar.is_empty() {
        page.append(&label("Podobne aplikacje", "cl-section"));
        let grid = gtk4::Grid::builder().column_spacing(24).column_homogeneous(true).build();
        for (i, idx) in similar.into_iter().enumerate() {
            grid.attach(&ranked_row(store, &catalog.apps[idx], None), (i % 2) as i32, (i / 2) as i32, 1, 1);
        }
        page.append(&grid);
    }

    // Źródła z lpm o tej samej nazwie.
    let query = app.name.to_lowercase();
    if query.chars().count() >= 2 {
        store.find_packages(&query);
        let done = Cell::new(false);
        let (sources, other, main) = (sources.downgrade(), other.downgrade(), main.downgrade());
        let update = move |s: &Store| {
            let (Some(sources), Some(other), Some(main)) = (sources.upgrade(), other.upgrade(), main.upgrade()) else {
                return false;
            };
            if done.get() {
                return true;
            }
            let Some(result) = s.packages_for(&query) else { return true };
            done.set(true);
            let Some(mut package) = result
                .ok()
                .and_then(|r| r.packages.into_iter().find(|p| p.name.eq_ignore_ascii_case(&query)))
            else {
                return true;
            };
            let Some(store) = s.this.upgrade() else { return false };
            package.name = query.clone();
            let mut names = vec!["Flathub (zalecane)".to_string()];
            names.extend(package.variants.iter().map(|v| source_title(&v.source).to_string()));
            let view = Rc::new(VariantView::new(&store, Rc::new(package)));
            view.action.set_visible(false);
            other.append(&view.card);
            if let Some(header) = main.parent().and_downcast::<gtk4::Box>() {
                header.append(&view.action);
            }
            let (from_flathub, main, store) = (from_flathub.clone(), main.clone(), store.clone());
            let other = other.clone();
            sources.append(&source_picker(&names, 0, move |i| {
                let flathub = i == 0;
                from_flathub.set(flathub);
                main.set_visible(flathub);
                view.action.set_visible(!flathub);
                other.set_visible(!flathub);
                if let Some(i) = i.checked_sub(1) {
                    view.show(i);
                }
                store.changed();
            }));
            true
        };
        // Wynik mógł już być w pamięci.
        if update(store) {
            store.watchers.borrow_mut().push(Box::new(update));
        }
    }

    scrolled(&page).upcast()
}
