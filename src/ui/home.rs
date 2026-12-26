//! Strona „Odkrywaj” (kierunek D): nagłówek, dwie karty polecanych (3:2),
//! ponumerowana lista w dwóch kolumnach.

use std::rc::Rc;

use gtk4::glib;
use gtk4::prelude::*;

use super::widgets::{action_button, clickable_card, column, icon, label, line, offline_banner, ranked_row, scrolled};
use super::{Page, Store};
use crate::catalog::{App, Catalog};

const PICKS: [(&str, &str, &str); 8] = [
    ("org.blender.Blender", "Wybór tygodnia", "Od pierwszej bryły do gotowej animacji"),
    ("org.kde.kdenlive", "Na początek", "Zmontuj film w jeden wieczór"),
    ("org.kde.krita", "Twórczość", "Studio malarskie dla ilustratorów"),
    ("com.obsproject.Studio", "Nagrania", "Nagrywanie ekranu i transmisje na żywo"),
    ("org.inkscape.Inkscape", "Projektowanie", "Precyzyjna grafika wektorowa"),
    ("org.audacityteam.Audacity", "Dźwięk", "Nagrywanie i montaż ścieżek audio"),
    ("org.gimp.GIMP", "Fotografia", "Zaawansowana edycja zdjęć i grafiki"),
    ("org.videolan.VLC", "Multimedia", "Odtwarzacz niemal każdego formatu"),
];

const STAPLES: [&str; 12] = [
    "org.kde.krita",
    "org.blender.Blender",
    "org.kde.kdenlive",
    "com.obsproject.Studio",
    "org.inkscape.Inkscape",
    "org.audacityteam.Audacity",
    "org.gimp.GIMP",
    "org.videolan.VLC",
    "org.mozilla.firefox",
    "org.libreoffice.LibreOffice",
    "com.discordapp.Discord",
    "org.telegram.desktop",
];

fn hero_card(store: &Rc<Store>, app: &App, kicker: &str, headline: &str, color_class: &str) -> gtk4::Box {
    let top = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(8)
        .vexpand(true)
        .build();
    top.append(&label(kicker, "hero-kicker"));
    let title = label(headline, "hero-title");
    title.set_wrap(true);
    title.set_max_width_chars(24);
    top.append(&title);

    let bottom = gtk4::Box::builder()
        .spacing(12)
        .valign(gtk4::Align::End)
        .build();
    bottom.append(&icon(Some(app), 48));
    let app_name = line(&app.name, "hero-app-name");
    app_name.set_valign(gtk4::Align::Center);
    bottom.append(&app_name);

    let btn = action_button(store, &app.id);
    btn.add_css_class("on-hero");
    btn.remove_css_class("primary");
    bottom.append(&btn);

    let card = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(20)
        .css_classes(["hero-card", color_class])
        .hexpand(true)
        .build();
    card.append(&top);
    card.append(&bottom);
    clickable_card(&card, store, &app.id);
    card
}

fn featured_pair(store: &Rc<Store>, catalog: &Catalog) -> Option<gtk4::Widget> {
    let week = (glib::real_time() / 1_000_000 / (7 * 24 * 3600)) as usize;
    let available: Vec<(&App, &str, &str)> = PICKS
        .iter()
        .filter_map(|(id, kicker, headline)| catalog.get(id).map(|a| (a, *kicker, *headline)))
        .collect();

    let (first, second) = if available.len() >= 2 {
        let start = week * 2 % available.len();
        (
            available[start],
            available[(start + 1) % available.len()],
        )
    } else {
        let mut fallback: Vec<&App> = catalog.apps.iter().take(2).collect();
        if fallback.len() < 2 {
            return None;
        }
        let b = fallback.pop()?;
        let a = fallback.pop()?;
        ((a, "Wybór tygodnia", a.summary.as_str()), (b, "Na początek", b.summary.as_str()))
    };

    let row = gtk4::Grid::builder()
        .column_spacing(14)
        .column_homogeneous(true)
        .build();
    let left = hero_card(store, first.0, first.1, first.2, "hero-cat-0");
    let right = hero_card(store, second.0, second.1, second.2, "hero-cat-1");
    // Układ magazynowy 3:2 (5 kolumn siatki).
    row.attach(&left, 0, 0, 3, 1);
    row.attach(&right, 3, 0, 2, 1);
    calcite::motion::fade_in_after(&left, 0.0);
    calcite::motion::fade_in_after(&right, 0.05);
    Some(row.upcast())
}

pub fn build(store: &Rc<Store>, catalog: &Catalog) -> gtk4::Widget {
    let page = column();
    page.append(&label("Odkrywaj", "page-title"));

    if store.offline.get() {
        page.append(&offline_banner());
    }

    if let Some(pair) = featured_pair(store, catalog) {
        page.append(&pair);
    }

    let rank = store.rank();
    let mut popular: Vec<(usize, &App)> = catalog
        .apps
        .iter()
        .map(|a| (rank(&a.id), a))
        .filter(|(r, _)| *r != usize::MAX)
        .collect();
    let heading = if popular.is_empty() {
        popular = STAPLES
            .iter()
            .filter_map(|id| catalog.get(id))
            .enumerate()
            .collect();
        if popular.is_empty() {
            popular = catalog.apps.iter().take(12).enumerate().collect();
        }
        "Często wybierane"
    } else {
        popular.sort_by_key(|p| p.0);
        "Często wybierane"
    };

    let top: Vec<&App> = popular.iter().take(10).map(|p| p.1).collect();
    if !top.is_empty() {
        page.append(&label(heading, "heading"));
        let grid = gtk4::Grid::builder()
            .column_spacing(28)
            .row_spacing(0)
            .column_homogeneous(true)
            .build();
        for (i, app) in top.iter().enumerate() {
            grid.attach(&ranked_row(store, app, Some(i + 1)), (i % 2) as i32, (i / 2) as i32, 1, 1);
        }
        page.append(&grid);
    }

    // Ostatnio zaktualizowane aplikacje z katalogu.
    let mut fresh: Vec<&App> = catalog
        .apps
        .iter()
        .filter(|a| a.updated > 0 && !top.iter().any(|t| t.id == a.id))
        .collect();
    fresh.sort_by_key(|a| std::cmp::Reverse(a.updated));
    fresh.truncate(6);
    if !fresh.is_empty() {
        let header = gtk4::Box::builder().spacing(12).build();
        header.append(&line("Nowości i aktualizacje w katalogu", "heading"));
        let all_cats = gtk4::Button::builder()
            .label("Wszystkie kategorie")
            .css_classes(["link"])
            .build();
        let this = store.clone();
        all_cats.connect_clicked(move |_| this.open(Page::Categories));
        header.append(&all_cats);
        page.append(&header);

        let grid = gtk4::Grid::builder()
            .column_spacing(28)
            .row_spacing(0)
            .column_homogeneous(true)
            .build();
        for (i, app) in fresh.iter().enumerate() {
            grid.attach(&ranked_row(store, app, None), (i % 2) as i32, (i / 2) as i32, 1, 1);
        }
        page.append(&grid);
    }

    scrolled(&page).upcast()
}
