//! Strona „Odkrywaj” (styl Apple App Store × Calcite):
//! nagłówek redakcyjny, asymetryczna para Hero 3:2 z dolnym paskiem frosted glass,
//! ranking w dwóch kolumnach, baner kolekcji startowej oraz półka niezbędnika.

use std::rc::Rc;

use gtk4::glib;
use gtk4::prelude::*;

use super::widgets::{
    action_button, clickable_card, column, icon, label, line, offline_banner, ranked_row, scrolled,
};
use super::{Page, Store};
use crate::catalog::{App, Catalog};

const PICKS: [(&str, &str, &str, &str); 8] = [
    (
        "org.blender.Blender",
        "HISTORIA TYGODNIA",
        "Od pierwszej bryły do gotowej animacji",
        "Modelowanie 3D, animacja i renderowanie z akceleracją GPU.",
    ),
    (
        "org.kde.kdenlive",
        "NA POCZĄTEK",
        "Zmontuj film w jeden wieczór",
        "Wielokanałowy montaż wideo z efektami i napisami.",
    ),
    (
        "org.kde.krita",
        "WYBÓR REDAKCJI",
        "Maluj bez ograniczeń",
        "Studio malarskie dla ilustratorów i autorów komiksów.",
    ),
    (
        "com.obsproject.Studio",
        "NAGRANIA",
        "Nagrywaj ekran i streamuj",
        "Transmisje na żywo i czyste nagrania pod Waylandem.",
    ),
    (
        "org.inkscape.Inkscape",
        "PROJEKTOWANIE",
        "Precyzyjna grafika wektorowa",
        "Ikony, ilustracje i projekty gotowe do druku.",
    ),
    (
        "org.audacityteam.Audacity",
        "DŹWIĘK",
        "Czyste studio audio",
        "Nagrywanie, montaż i odszumianie ścieżek dźwiękowych.",
    ),
    (
        "org.gimp.GIMP",
        "FOTOGRAFIA",
        "Zaawansowana edycja zdjęć",
        "Retusz, warstwy i profesjonalna obróbka kolorów.",
    ),
    (
        "org.videolan.VLC",
        "MULTIMEDIA",
        "Odtwarza wszystko bez kodeków",
        "Filmy, muzyka i strumienie sieciowe w jednym miejscu.",
    ),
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

fn hero_card(
    store: &Rc<Store>,
    app: &App,
    kicker: &str,
    headline: &str,
    desc: &str,
    color_class: &str,
) -> gtk4::Box {
    let top = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(8)
        .vexpand(true)
        .css_classes(["hero-top"])
        .build();
    top.append(&label(kicker, "hero-kicker"));

    let title = label(headline, "hero-title");
    title.set_wrap(true);
    title.set_max_width_chars(22);
    top.append(&title);

    let sub = label(desc, "hero-app-sub");
    sub.set_wrap(true);
    sub.set_max_width_chars(38);
    top.append(&sub);

    // Sygnowany dolny pasek frosted glass (jak w Apple App Store)
    let bottom = gtk4::Box::builder()
        .spacing(12)
        .valign(gtk4::Align::End)
        .css_classes(["hero-frosted"])
        .build();
    bottom.append(&icon(Some(app), 44));

    let app_meta = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(1)
        .valign(gtk4::Align::Center)
        .hexpand(true)
        .build();
    app_meta.append(&line(&app.name, "hero-app-name"));
    app_meta.append(&line(&app.summary, "hero-app-sub"));
    bottom.append(&app_meta);

    let btn = action_button(store, &app.id);
    btn.add_css_class("on-hero");
    btn.remove_css_class("primary");
    bottom.append(&btn);

    let card = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(0)
        .css_classes(["hero-card", color_class])
        .hexpand(true)
        .overflow(gtk4::Overflow::Hidden)
        .build();
    card.append(&top);
    card.append(&bottom);
    clickable_card(&card, store, &app.id);
    card
}

fn featured_pair(store: &Rc<Store>, catalog: &Catalog) -> Option<gtk4::Widget> {
    let week = (glib::real_time() / 1_000_000 / (7 * 24 * 3600)) as usize;
    let available: Vec<(&App, &str, &str, &str)> = PICKS
        .iter()
        .filter_map(|(id, kicker, headline, desc)| {
            catalog.get(id).map(|a| (a, *kicker, *headline, *desc))
        })
        .collect();

    let (first, second) = if available.len() >= 2 {
        let start = (week * 2) % available.len();
        (available[start], available[(start + 1) % available.len()])
    } else {
        let mut fallback: Vec<&App> = catalog.apps.iter().take(2).collect();
        if fallback.len() < 2 {
            return None;
        }
        let b = fallback.pop()?;
        let a = fallback.pop()?;
        (
            (a, "HISTORIA TYGODNIA", a.name.as_str(), a.summary.as_str()),
            (b, "NA POCZĄTEK", b.name.as_str(), b.summary.as_str()),
        )
    };

    let row = gtk4::Grid::builder()
        .column_spacing(16)
        .column_homogeneous(true)
        .build();
    let left = hero_card(store, first.0, first.1, first.2, first.3, "hero-cat-0");
    let right = hero_card(store, second.0, second.1, second.2, second.3, "hero-cat-1");
    // Asymetryczny układ redakcyjny 3:2 (5 kolumn)
    row.attach(&left, 0, 0, 3, 1);
    row.attach(&right, 3, 0, 2, 1);
    calcite::motion::fade_in_after(&left, 0.0);
    calcite::motion::fade_in_after(&right, 0.05);
    Some(row.upcast())
}

fn shelf_card(store: &Rc<Store>, app: &App) -> gtk4::Box {
    let card = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(12)
        .css_classes(["shelf-card"])
        .hexpand(true)
        .build();

    let top = gtk4::Box::builder().spacing(10).build();
    top.append(&icon(Some(app), 48));
    if app.verified {
        let badge = label("✓", "verified-pill");
        badge.set_valign(gtk4::Align::Start);
        badge.set_halign(gtk4::Align::End);
        let spacer = gtk4::Box::builder().hexpand(true).build();
        top.append(&spacer);
        top.append(&badge);
    }
    card.append(&top);

    let text = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(2)
        .vexpand(true)
        .build();
    text.append(&line(&app.name, "name"));
    text.append(&line(&app.summary, "dim"));
    card.append(&text);

    let btn = action_button(store, &app.id);
    btn.set_hexpand(true);
    card.append(&btn);

    clickable_card(&card, store, &app.id);
    card
}

fn collection_banner(store: &Rc<Store>, catalog: &Catalog) -> gtk4::Box {
    let banner = gtk4::Box::builder()
        .spacing(20)
        .css_classes(["collection-banner"])
        .valign(gtk4::Align::Center)
        .build();

    let left = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(4)
        .hexpand(true)
        .valign(gtk4::Align::Center)
        .build();
    left.append(&label("KOLEKCJA STARTOWA CRYSTALOS", "hero-kicker"));
    left.append(&label("Gotowy zestaw w 60 sekund", "hero-title"));
    let sub = label(
        "Przeglądarka, komunikator, multimedia i narzędzia — bezpiecznie w piaskownicy.",
        "hero-app-sub",
    );
    sub.set_wrap(true);
    left.append(&sub);
    banner.append(&left);

    let icons = gtk4::Box::builder()
        .spacing(8)
        .valign(gtk4::Align::Center)
        .build();
    for id in [
        "org.mozilla.firefox",
        "org.telegram.desktop",
        "org.videolan.VLC",
        "org.libreoffice.LibreOffice",
    ] {
        if let Some(app) = catalog.get(id) {
            icons.append(&icon(Some(app), 38));
        }
    }
    banner.append(&icons);

    let cta = gtk4::Button::builder()
        .label("Przejrzyj")
        .css_classes(["pill", "on-hero"])
        .valign(gtk4::Align::Center)
        .build();
    let this = store.clone();
    cta.connect_clicked(move |_| this.open(Page::Categories));
    banner.append(&cta);

    banner
}

pub fn build(store: &Rc<Store>, catalog: &Catalog) -> gtk4::Widget {
    let page = column();
    page.set_spacing(26);

    // Nagłówek redakcyjny
    let head_wrap = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(2)
        .build();
    head_wrap.append(&label("WYBÓR DLA CRYSTALOS", "eyebrow"));
    head_wrap.append(&label("Odkrywaj", "page-title"));
    page.append(&head_wrap);

    if store.offline.get() {
        page.append(&offline_banner());
    }

    if let Some(pair) = featured_pair(store, catalog) {
        page.append(&pair);
    }

    // Ranking „Najczęściej pobierane” (2 kolumny)
    let rank = store.rank();
    let mut popular: Vec<(usize, &App)> = catalog
        .apps
        .iter()
        .map(|a| (rank(&a.id), a))
        .filter(|(r, _)| *r != usize::MAX)
        .collect();
    if popular.is_empty() {
        popular = STAPLES
            .iter()
            .filter_map(|id| catalog.get(id))
            .enumerate()
            .collect();
        if popular.is_empty() {
            popular = catalog.apps.iter().take(12).enumerate().collect();
        }
    } else {
        popular.sort_by_key(|p| p.0);
    }

    let top: Vec<&App> = popular.iter().take(6).map(|p| p.1).collect();
    if !top.is_empty() {
        let sec_head = gtk4::Box::builder().spacing(12).build();
        sec_head.append(&line("Najczęściej pobierane", "heading"));
        let see_all = gtk4::Button::builder()
            .label("Zobacz wszystkie ›")
            .css_classes(["link"])
            .build();
        let this = store.clone();
        see_all.connect_clicked(move |_| this.open(Page::Categories));
        sec_head.append(&see_all);
        page.append(&sec_head);

        let grid = gtk4::Grid::builder()
            .column_spacing(32)
            .row_spacing(0)
            .column_homogeneous(true)
            .build();
        for (i, app) in top.iter().enumerate() {
            grid.attach(&ranked_row(store, app, Some(i + 1)), (i % 2) as i32, (i / 2) as i32, 1, 1);
        }
        page.append(&grid);
    }

    // Baner kolekcji startowej
    page.append(&collection_banner(store, catalog));

    // Karta pomocnika DaVinci Resolve (instalacja, naprawa skrótów i pluginy)
    let dv = gtk4::Box::builder()
        .spacing(18)
        .css_classes(["davinci-hero"])
        .valign(gtk4::Align::Center)
        .build();
    let dv_text = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(3)
        .hexpand(true)
        .valign(gtk4::Align::Center)
        .build();
    dv_text.append(&label("NARZĘDZIE SYSTEMOWE · VIDEO PRO", "hero-kicker"));
    dv_text.append(&label("DaVinci Resolve Helper", "heading"));
    dv_text.append(&label(
        "Instalacja, naprawa klawiatury (XCB + KDE appmenu), pluginy .fuse/.drfx i diagnostyka logów.",
        "hero-app-sub",
    ));
    dv.append(&dv_text);
    let dv_btn = gtk4::Button::builder()
        .label("Otwórz")
        .css_classes(["pill", "on-hero"])
        .valign(gtk4::Align::Center)
        .build();
    let this = store.clone();
    dv_btn.connect_clicked(move |_| this.open(Page::DaVinci));
    dv.append(&dv_btn);
    page.append(&dv);

    // Półka 4 kart „Niezbędnik twórcy i gracza”
    let shelf: Vec<&App> = popular.iter().skip(6).take(4).map(|p| p.1).collect();
    if !shelf.is_empty() {
        page.append(&label("Niezbędnik twórcy i gracza", "heading"));
        let shelf_grid = gtk4::Grid::builder()
            .column_spacing(14)
            .column_homogeneous(true)
            .build();
        for (i, app) in shelf.iter().enumerate() {
            shelf_grid.attach(&shelf_card(store, app), i as i32, 0, 1, 1);
        }
        page.append(&shelf_grid);
    }

    // Ostatnio zaktualizowane aplikacje z katalogu
    let mut fresh: Vec<&App> = catalog
        .apps
        .iter()
        .filter(|a| a.updated > 0 && !top.iter().any(|t| t.id == a.id))
        .collect();
    fresh.sort_by_key(|a| std::cmp::Reverse(a.updated));
    fresh.truncate(6);
    if !fresh.is_empty() {
        let header = gtk4::Box::builder().spacing(12).build();
        header.append(&line("Nowości i aktualizacje", "heading"));
        let all_cats = gtk4::Button::builder()
            .label("Wszystkie kategorie ›")
            .css_classes(["link"])
            .build();
        let this = store.clone();
        all_cats.connect_clicked(move |_| this.open(Page::Categories));
        header.append(&all_cats);
        page.append(&header);

        let grid = gtk4::Grid::builder()
            .column_spacing(32)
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

/// Bogaty szkielet strony „Odkrywaj” wyświetlany przez pierwsze sekundy ładowania katalogu,
/// żeby okno nigdy nie było puste z samym paskiem bocznym.
pub fn loading_skeleton() -> gtk4::Widget {
    let page = column();
    page.set_spacing(26);

    // Nagłówek + dyskretna pigułka statusu
    let head = gtk4::Box::builder().spacing(12).build();
    let head_wrap = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(2)
        .hexpand(true)
        .build();
    head_wrap.append(&label("WYBÓR DLA CRYSTALOS", "eyebrow"));
    head_wrap.append(&label("Odkrywaj", "page-title"));
    head.append(&head_wrap);

    let status = gtk4::Box::builder()
        .spacing(8)
        .valign(gtk4::Align::End)
        .css_classes(["skel-status-pill"])
        .build();
    let spinner = gtk4::Spinner::builder()
        .spinning(true)
        .width_request(14)
        .height_request(14)
        .build();
    status.append(&spinner);
    status.append(&label("Wczytywanie katalogu…", "dim"));
    head.append(&status);
    page.append(&head);

    // Asymetryczne karty Hero 3:2
    let hero_grid = gtk4::Grid::builder()
        .column_spacing(16)
        .column_homogeneous(true)
        .build();
    for (col, span, cls) in [(0, 3, "hero-cat-0"), (3, 2, "hero-cat-1")] {
        let card = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .css_classes(["hero-card", cls])
            .hexpand(true)
            .build();
        let top = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(12)
            .vexpand(true)
            .css_classes(["hero-top"])
            .build();
        top.append(
            &gtk4::Box::builder()
                .width_request(110)
                .height_request(12)
                .halign(gtk4::Align::Start)
                .css_classes(["skel-line"])
                .build(),
        );
        top.append(
            &gtk4::Box::builder()
                .width_request(if span == 3 { 310 } else { 190 })
                .height_request(28)
                .halign(gtk4::Align::Start)
                .css_classes(["skel-line"])
                .build(),
        );
        top.append(
            &gtk4::Box::builder()
                .width_request(if span == 3 { 240 } else { 150 })
                .height_request(14)
                .halign(gtk4::Align::Start)
                .css_classes(["skel-line"])
                .build(),
        );
        card.append(&top);

        let bottom = gtk4::Box::builder()
            .spacing(12)
            .css_classes(["hero-frosted"])
            .build();
        bottom.append(
            &gtk4::Box::builder()
                .width_request(44)
                .height_request(44)
                .css_classes(["skel-icon"])
                .build(),
        );
        let meta = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(6)
            .valign(gtk4::Align::Center)
            .hexpand(true)
            .build();
        meta.append(
            &gtk4::Box::builder()
                .width_request(120)
                .height_request(13)
                .halign(gtk4::Align::Start)
                .css_classes(["skel-line"])
                .build(),
        );
        meta.append(
            &gtk4::Box::builder()
                .width_request(170)
                .height_request(11)
                .halign(gtk4::Align::Start)
                .css_classes(["skel-line"])
                .build(),
        );
        bottom.append(&meta);
        bottom.append(
            &gtk4::Box::builder()
                .width_request(82)
                .height_request(36)
                .valign(gtk4::Align::Center)
                .css_classes(["skel-pill"])
                .build(),
        );
        card.append(&bottom);
        hero_grid.attach(&card, col, 0, span, 1);
    }
    page.append(&hero_grid);

    // Szkielet rankingu „Najczęściej pobierane” (2x3)
    page.append(&label("Najczęściej pobierane", "heading"));
    let chart = gtk4::Grid::builder()
        .column_spacing(32)
        .column_homogeneous(true)
        .build();
    for i in 0..6 {
        let row = gtk4::Box::builder()
            .spacing(14)
            .css_classes(["ranked-row"])
            .build();
        row.append(&label(&(i + 1).to_string(), "rank-num"));
        row.append(
            &gtk4::Box::builder()
                .width_request(48)
                .height_request(48)
                .valign(gtk4::Align::Center)
                .css_classes(["skel-icon-soft"])
                .build(),
        );
        let text = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(7)
            .valign(gtk4::Align::Center)
            .hexpand(true)
            .build();
        text.append(
            &gtk4::Box::builder()
                .width_request(130)
                .height_request(13)
                .halign(gtk4::Align::Start)
                .css_classes(["skel-line-soft"])
                .build(),
        );
        text.append(
            &gtk4::Box::builder()
                .width_request(195)
                .height_request(11)
                .halign(gtk4::Align::Start)
                .css_classes(["skel-line-soft"])
                .build(),
        );
        row.append(&text);
        row.append(
            &gtk4::Box::builder()
                .width_request(86)
                .height_request(36)
                .valign(gtk4::Align::Center)
                .css_classes(["skel-pill-soft"])
                .build(),
        );
        chart.attach(&row, (i % 2) as i32, (i / 2) as i32, 1, 1);
    }
    page.append(&chart);

    scrolled(&page).upcast()
}
