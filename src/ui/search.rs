//! Strona wyników wyszukiwania: Flatpak + pakiety z innych źródeł (lpm)
//! z filtrami źródeł, bez osobnego działu „Pakiety”.

use std::cell::Cell;
use std::rc::Rc;

use gtk4::prelude::*;

use calcite::segmented::{Item as Segment, Segmented};
use calcite::ui::{Kind, monogram};
use super::widgets::{
    action_button, clear, column, group, icon, label, line, offline_banner, scrolled, source_badge, status_view,
};
use super::{Page, Store};
use crate::catalog::{App, Catalog};
use crate::lpm::Package;

const FILTERS: [(&str, &str); 6] = [
    ("", "Wszystkie źródła"),
    ("flathub", "Flathub"),
    ("system", "System"),
    ("pacman", "Pacman"),
    ("aur", "AUR"),
    ("snap", "Snap"),
];

fn flatpak_row(store: &Rc<Store>, app: &App) -> gtk4::Box {
    let row = gtk4::Box::builder()
        .spacing(14)
                .build();
    row.append(&icon(Some(app), 48));

    let text = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(2)
        .valign(gtk4::Align::Center)
        .hexpand(true)
        .build();
    let title_row = gtk4::Box::builder().spacing(8).build();
    let name = label(&app.name, "cl-name");
    name.set_valign(gtk4::Align::Center);
    title_row.append(&name);
    let remote = if app.remote.is_empty() { "Flathub" } else { &app.remote };
    title_row.append(&source_badge(remote));
    text.append(&title_row);

    let mut meta = app.summary.clone();
    if !app.release_version.is_empty() {
        meta = format!("{meta} · {}", app.release_version);
    }
    text.append(&line(&meta, "cl-dim"));

    let open = gtk4::Button::builder()
        .child(&text)
        .hexpand(true)
        .css_classes(["cl-flat"])
        .build();
    let (this, id) = (store.clone(), app.id.clone());
    open.connect_clicked(move |_| this.open(Page::Details(id.clone())));
    row.append(&open);

    let btn = action_button(store, &app.id);
    row.append(&btn);
    row
}

fn lpm_row(store: &Rc<Store>, pkg: &Package) -> gtk4::Box {
    let row = gtk4::Box::builder()
        .spacing(14)
                .build();
    row.append(&monogram(&pkg.name, 40));

    let text = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(2)
        .valign(gtk4::Align::Center)
        .hexpand(true)
        .build();
    let title_row = gtk4::Box::builder().spacing(8).build();
    let name = label(&pkg.name, "cl-name");
    name.set_valign(gtk4::Align::Center);
    title_row.append(&name);
    for v in &pkg.variants {
        title_row.append(&source_badge(&v.source));
    }
    text.append(&title_row);
    text.append(&line(&pkg.summary, "cl-dim"));

    let open = gtk4::Button::builder()
        .child(&text)
        .hexpand(true)
        .css_classes(["cl-flat"])
        .build();
    let (this, name) = (store.clone(), pkg.name.clone());
    open.connect_clicked(move |_| this.open(Page::Package(name.clone())));
    row.append(&open);

    if pkg.variants.iter().any(|v| v.installed) {
        let done = label("Zainstalowany", "cl-ok");
        done.set_valign(gtk4::Align::Center);
        row.append(&done);
    } else {
        let details = calcite::ui::button("Szczegóły", Kind::Tonal);
        let (this, name) = (store.clone(), pkg.name.clone());
        details.connect_clicked(move |_| this.open(Page::Package(name.clone())));
        row.append(&details);
    }
    row
}

fn best_card(store: &Rc<Store>, app: &App) -> gtk4::Box {
    let card = gtk4::Box::builder().spacing(16).css_classes(["cl-card", "large"]).build();
    card.append(&icon(Some(app), 64));
    let text = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(2)
        .valign(gtk4::Align::Center)
        .hexpand(true)
        .build();
    text.append(&label("Najlepsze trafienie", "cl-small"));
    text.append(&line(&app.name, "cl-heading"));
    text.append(&line(&app.summary, "cl-body"));
    card.append(&text);
    let details = calcite::ui::button("Szczegóły", Kind::Tonal);
    details.add_css_class("big");
    let (this, id) = (store.clone(), app.id.clone());
    details.connect_clicked(move |_| this.open(Page::Details(id.clone())));
    card.append(&details);
    let action = action_button(store, &app.id);
    action.add_css_class("big");
    action.add_css_class("primary");
    action.add_css_class("always-primary");
    card.append(&action);
    card
}

pub fn build(store: &Rc<Store>, catalog: Rc<Catalog>, query: &str) -> gtk4::Widget {
    let page = column();
    let query_owned = query.to_string();
    let filter_idx = Rc::new(Cell::new(0usize));

    let header = gtk4::Box::builder().spacing(12).build();
    let filter = Segmented::new(32, 13.0);
    filter.set_items(FILTERS.iter().map(|(_, n)| Segment { label: n.to_string(), tooltip: String::new() }).collect(), 0);
    header.append(&filter);
    header.append(&calcite::ui::spacer());
    let count_label = label("", "cl-dim");
    header.append(&count_label);
    page.append(&header);

    if store.offline.get() {
        page.append(&offline_banner());
    }

    // Najlepsze trafienie z katalogu dostaje własną kartę.
    let best_box = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    page.append(&best_box);

    let apps_box = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(10)
        .build();
    let lpm_box = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(10)
        .build();
    page.append(&apps_box);
    page.append(&lpm_box);

    // Wyzwalacz zapytania lpm (z debounce w Store).
    if query.trim().chars().count() >= 2 {
        store.find_packages(query);
    }

    let render_flatpaks: Rc<dyn Fn()> = {
        let store = store.clone();
        let catalog = catalog.clone();
        let apps_box = apps_box.clone();
        let filter_idx = filter_idx.clone();
        let query = query_owned.clone();
        let count_label = count_label.clone();
        Rc::new(move || {
            clear(&apps_box);
            let source_filter = FILTERS[filter_idx.get()].0;
            let show_flatpak = source_filter.is_empty() || source_filter == "flathub";
            let found_ids: Vec<String> = catalog
                .search(&query, &store.rank())
                .into_iter()
                .map(|i| catalog.apps[i].id.clone())
                .collect();
            let lpm_count = store
                .packages_for(&query)
                .and_then(|r| r.ok())
                .map(|r| r.packages.len())
                .unwrap_or(0);
            count_label.set_text(&format!("Wyniki: {}", found_ids.len() + lpm_count));
            clear(&best_box);

            if !show_flatpak {
                return;
            }

            let apps: Vec<&App> = found_ids.iter().take(8).filter_map(|id| catalog.get(id)).collect();
            let Some((best, rest)) = apps.split_first() else {
                if source_filter == "flathub" {
                    apps_box.append(&status_view(
                        "edit-find-symbolic",
                        "Brak aplikacji Flatpak",
                        &format!("Nie znaleziono aplikacji dla „{query}”."),
                    ));
                }
                return;
            };
            best_box.append(&best_card(&store, best));
            if rest.is_empty() {
                return;
            }
            apps_box.append(&group(rest.iter().map(|app| flatpak_row(&store, app)).collect()));
            if found_ids.len() > apps.len() {
                let all = gtk4::Button::builder()
                    .label(format!("Zobacz wszystkie ({})", found_ids.len()))
                    .halign(gtk4::Align::Start)
                    .css_classes(["cl-link"])
                    .build();
                let (this, q) = (store.clone(), query.clone());
                all.connect_clicked(move |_| this.open(Page::All(q.clone())));
                apps_box.append(&all);
            }
        })
    };

    let shown_lpm: Rc<Cell<Option<(u64, usize)>>> = Rc::default();
    let render_lpm = {
        let weak = lpm_box.downgrade();
        let query = query_owned.clone();
        let filter_idx = filter_idx.clone();
        let shown_lpm = shown_lpm.clone();
        let count_label = count_label.clone();
        let catalog = catalog.clone();
        move |s: &Store| {
            let Some(out) = weak.upgrade() else { return false };
            let state = (s.lpm_revision.get(), filter_idx.get());
            if shown_lpm.get() == Some(state) {
                return true;
            }
            shown_lpm.set(Some(state));
            clear(&out);

            let source_filter = FILTERS[filter_idx.get()].0;
            if source_filter == "flathub" {
                return true;
            }

            let Some(store) = s.this.upgrade() else { return false };
            if query.trim().chars().count() < 2 {
                return true;
            }

            out.append(&label("Z innych źródeł (lpm)", "cl-section"));

            match s.packages_for(&query) {
                None => {
                    let waiting = gtk4::Box::builder().spacing(12).build();
                    waiting.append(&gtk4::Spinner::builder().spinning(true).build());
                    waiting.append(&label("Przeszukiwanie pozostałych źródeł…", "cl-dim"));
                    out.append(&waiting);
                }
                Some(Err(e)) => {
                    out.append(&status_view("dialog-error-symbolic", "Błąd wyszukiwania pakietów", &e));
                }
                Some(Ok(found)) => {
                    let flatpak_count = catalog.search(&query, &s.rank()).len();
                    count_label.set_text(&format!("Wyniki: {}", flatpak_count + found.packages.len()));
                    let matching: Vec<&Package> = found
                        .packages
                        .iter()
                        .filter(|p| {
                            source_filter.is_empty()
                                || p.variants.iter().any(|v| v.source.eq_ignore_ascii_case(source_filter))
                        })
                        .take(10)
                        .collect();
                    if matching.is_empty() {
                        out.append(&status_view(
                            "edit-find-symbolic",
                            "Brak pakietów z tego źródła",
                            "Zmień filtr źródła albo wpisz inne zapytanie.",
                        ));
                    } else {
                        out.append(&group(matching.iter().map(|pkg| lpm_row(&store, pkg)).collect()));
                    }
                    if !found.errors.is_empty() {
                        out.append(&label(
                            &format!("Niedostępne źródła: {}", found.errors.join(", ")),
                            "dim",
                        ));
                    }
                }
            }
            true
        }
    };

    render_flatpaks();
    render_lpm(store);

    let render_lpm_rc = Rc::new(render_lpm);
    {
        let f = render_lpm_rc.clone();
        store.watchers.borrow_mut().push(Box::new(move |s| f(s)));
    }

    let bar = filter.downgrade();
    let store_pick = store.clone();
    filter.connect_picked(move |i| {
        if let Some(bar) = bar.upgrade() {
            bar.select(i);
        }
        filter_idx.set(i);
        shown_lpm.set(None);
        render_flatpaks();
        render_lpm_rc(&store_pick);
    });

    scrolled(&page).upcast()
}
