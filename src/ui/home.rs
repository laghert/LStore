//! Strona „Odkrywaj”: dwie karty polecanych i popularne aplikacje z filtrem.

use std::rc::Rc;

use calcite::segmented::{Item as Segment, Segmented};
use gtk4::glib;
use gtk4::prelude::*;

use super::state::GROUPS;
use super::widgets::{action_button, clear, clickable_card, column, icon, label, line, offline_banner, ranked_row, scrolled};
use super::Store;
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
    "org.mozilla.firefox",
    "org.gimp.GIMP",
    "org.videolan.VLC",
    "org.libreoffice.LibreOffice",
    "com.obsproject.Studio",
    "org.inkscape.Inkscape",
    "org.telegram.desktop",
    "org.kde.krita",
    "org.blender.Blender",
    "org.kde.kdenlive",
    "org.audacityteam.Audacity",
    "com.discordapp.Discord",
];

fn hero_card(store: &Rc<Store>, app: &App, kicker: &str, headline: &str, color: &str) -> gtk4::Box {
    let card = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(8)
        .height_request(200)
        .hexpand(true)
        .css_classes(["hero", color])
        .build();
    card.append(&label(kicker, "hero-kicker"));
    let title = label(headline, "cl-title");
    title.set_wrap(true);
    title.set_max_width_chars(20);
    title.set_vexpand(true);
    title.set_valign(gtk4::Align::Start);
    card.append(&title);
    let bottom = gtk4::Box::builder().spacing(10).build();
    bottom.append(&icon(Some(app), 40));
    bottom.append(&line(&app.name, "cl-name"));
    let button = action_button(store, &app.id);
    button.add_css_class("on-hero");
    button.remove_css_class("primary");
    bottom.append(&button);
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
        (available[start], available[(start + 1) % available.len()])
    } else {
        let [a, b, ..] = catalog.apps.as_slice() else { return None };
        ((a, "Wybór tygodnia", a.summary.as_str()), (b, "Na początek", b.summary.as_str()))
    };
    let row = gtk4::Grid::builder().column_spacing(12).column_homogeneous(true).build();
    let left = hero_card(store, first.0, first.1, first.2, "hero-0");
    let right = hero_card(store, second.0, second.1, second.2, "hero-1");
    row.attach(&left, 0, 0, 3, 1);
    row.attach(&right, 3, 0, 2, 1);
    calcite::motion::fade_in_after(&left, 0.0);
    calcite::motion::fade_in_after(&right, 0.05);
    Some(row.upcast())
}

/// Do dziesięciu aplikacji od najpopularniejszych, opcjonalnie z jednej grupy.
fn popular<'a>(store: &Store, catalog: &'a Catalog, keys: Option<&[(&str, &str)]>) -> Vec<&'a App> {
    let rank = store.rank();
    let fits = |a: &App| keys.is_none_or(|k| a.categories.iter().any(|c| k.iter().any(|(key, _)| key == c)));
    let mut ranked: Vec<(usize, &App)> = catalog
        .apps
        .iter()
        .filter(|a| fits(a))
        .map(|a| (rank(&a.id), a))
        .filter(|(r, _)| *r != usize::MAX)
        .collect();
    if ranked.is_empty() {
        ranked = STAPLES.iter().filter_map(|id| catalog.get(id)).filter(|a| fits(a)).enumerate().collect();
    }
    if ranked.is_empty() {
        ranked = catalog.apps.iter().filter(|a| fits(a)).take(10).enumerate().collect();
    }
    ranked.sort_by_key(|p| p.0);
    ranked.into_iter().take(10).map(|p| p.1).collect()
}

pub fn build(store: &Rc<Store>, catalog: &Rc<Catalog>) -> gtk4::Widget {
    let page = column();
    page.append(&label("Odkrywaj", "cl-title"));
    if store.offline.get() {
        page.append(&offline_banner());
    }
    if let Some(pair) = featured_pair(store, catalog) {
        page.append(&pair);
    }

    let head = super::widgets::section("Popularne");
    let filter = Segmented::new(32, 13.0);
    let mut names = vec!["Wszystkie"];
    names.extend(GROUPS.iter().map(|g| g.title));
    filter.set_items(names.iter().map(|n| Segment { label: n.to_string(), tooltip: String::new() }).collect(), 0);
    head.append(&filter);
    page.append(&head);

    let list = gtk4::Grid::builder().column_spacing(24).column_homogeneous(true).build();
    let holder = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    holder.append(&list);
    page.append(&holder);

    let fill: Rc<dyn Fn(usize)> = {
        let (store, catalog, holder) = (store.clone(), catalog.clone(), holder.clone());
        Rc::new(move |pick: usize| {
            clear(&holder);
            let keys = pick.checked_sub(1).and_then(|i| GROUPS.get(i)).map(|g| g.keys);
            let grid = gtk4::Grid::builder().column_spacing(24).column_homogeneous(true).build();
            for (i, app) in popular(&store, &catalog, keys).into_iter().enumerate() {
                grid.attach(&ranked_row(&store, app, None), (i % 2) as i32, (i / 2) as i32, 1, 1);
            }
            holder.append(&grid);
        })
    };
    fill(0);
    let bar = filter.downgrade();
    filter.connect_picked(move |i| {
        if let Some(bar) = bar.upgrade() {
            bar.select(i);
        }
        fill(i);
    });

    // Świeże wydania spoza listy popularnych.
    let top = popular(store, catalog, None);
    let mut fresh: Vec<&App> = catalog
        .apps
        .iter()
        .filter(|a| a.updated > 0 && !top.iter().any(|t| t.id == a.id))
        .collect();
    fresh.sort_by_key(|a| std::cmp::Reverse(a.updated));
    fresh.truncate(6);
    if !fresh.is_empty() {
        page.append(&label("Świeże wydania", "cl-section"));
        let grid = gtk4::Grid::builder().column_spacing(24).column_homogeneous(true).build();
        for (i, app) in fresh.into_iter().enumerate() {
            grid.attach(&ranked_row(store, app, None), (i % 2) as i32, (i / 2) as i32, 1, 1);
        }
        page.append(&grid);
    }

    scrolled(&page).upcast()
}
