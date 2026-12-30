//! Strona wyników wyszukiwania: Flatpak + pakiety z innych źródeł (lpm)
//! z filtrami źródeł, bez osobnego działu „Pakiety”.

use std::cell::Cell;
use std::rc::Rc;

use gtk4::prelude::*;

use super::packages::monogram;
use super::widgets::{
    action_button, clear, column, icon, label, line, offline_banner, scrolled, source_badge, status_view,
};
use super::{Page, Store};
use crate::catalog::{App, Catalog};
use crate::lpm::Package;

const FILTERS: [(&str, &str); 6] = [
    ("", "Wszystkie"),
    ("flathub", "Flathub"),
    ("system", "System"),
    ("pacman", "Pacman"),
    ("aur", "AUR"),
    ("snap", "Snap"),
];

fn flatpak_row(store: &Rc<Store>, app: &App, last: bool) -> gtk4::Box {
    let row = gtk4::Box::builder()
        .spacing(14)
        .css_classes([if last { "list-item-last" } else { "list-item" }])
        .build();
    row.append(&icon(Some(app), 48));

    let text = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(2)
        .valign(gtk4::Align::Center)
        .hexpand(true)
        .build();
    let title_row = gtk4::Box::builder().spacing(8).build();
    let name = label(&app.name, "name");
    name.set_valign(gtk4::Align::Center);
    title_row.append(&name);
    let remote = if app.remote.is_empty() { "Flathub" } else { &app.remote };
    title_row.append(&source_badge(remote));
    text.append(&title_row);

    let mut meta = app.summary.clone();
    if !app.release_version.is_empty() {
        meta = format!("{meta} · {}", app.release_version);
    }
    text.append(&line(&meta, "dim"));

    let open = gtk4::Button::builder()
        .child(&text)
        .hexpand(true)
        .css_classes(["row-open"])
        .build();
    let (this, id) = (store.clone(), app.id.clone());
    open.connect_clicked(move |_| this.open(Page::Details(id.clone())));
    row.append(&open);

    let btn = action_button(store, &app.id);
    row.append(&btn);
    row
}

fn lpm_row(store: &Rc<Store>, pkg: &Package, last: bool) -> gtk4::Box {
    let row = gtk4::Box::builder()
        .spacing(14)
        .css_classes([if last { "list-item-last" } else { "list-item" }])
        .build();
    row.append(&monogram(&pkg.name, "small"));

    let text = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(2)
        .valign(gtk4::Align::Center)
        .hexpand(true)
        .build();
    let title_row = gtk4::Box::builder().spacing(8).build();
    let name = label(&pkg.name, "name");
    name.set_valign(gtk4::Align::Center);
    title_row.append(&name);
    for v in &pkg.variants {
        title_row.append(&source_badge(&v.source));
    }
    text.append(&title_row);
    text.append(&line(&pkg.summary, "dim"));

    let open = gtk4::Button::builder()
        .child(&text)
        .hexpand(true)
        .css_classes(["row-open"])
        .build();
    let (this, name) = (store.clone(), pkg.name.clone());
    open.connect_clicked(move |_| this.open(Page::Package(name.clone())));
    row.append(&open);

    if pkg.variants.iter().any(|v| v.installed) {
        let done = label("Zainstalowany", "ok-text");
        done.set_valign(gtk4::Align::Center);
        row.append(&done);
    } else {
        let details = gtk4::Button::builder()
            .label("Szczegóły")
            .css_classes(["pill"])
            .valign(gtk4::Align::Center)
            .build();
        let (this, name) = (store.clone(), pkg.name.clone());
        details.connect_clicked(move |_| this.open(Page::Package(name.clone())));
        row.append(&details);
    }
    row
}

pub fn build(store: &Rc<Store>, catalog: Rc<Catalog>, query: &str) -> gtk4::Widget {
    let page = column();
    let query_owned = query.to_string();
    let filter_idx = Rc::new(Cell::new(0usize));

    let header = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(4)
        .build();
    header.append(&label(&format!("Wyniki dla „{query}”"), "page-title"));
    let count_label = label("", "dim");
    header.append(&count_label);
    page.append(&header);

    if store.offline.get() {
        page.append(&offline_banner());
    }

    let filter_bar = gtk4::FlowBox::builder()
        .selection_mode(gtk4::SelectionMode::None)
        .column_spacing(8)
        .row_spacing(8)
        .build();
    let mut filter_buttons = Vec::new();
    for (i, (_, text)) in FILTERS.iter().enumerate() {
        let btn = gtk4::Button::builder()
            .label(*text)
            .css_classes(["chip"])
            .build();
        if i == 0 {
            btn.add_css_class("active");
        }
        filter_bar.insert(&btn, -1);
        filter_buttons.push(btn);
    }
    page.append(&filter_bar);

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
            count_label.set_text(&format!(
                "{} aplikacji Flatpak · {} pakietów z innych źródeł",
                found_ids.len(),
                lpm_count
            ));

            if !show_flatpak {
                return;
            }

            let apps: Vec<&App> = found_ids.iter().take(8).filter_map(|id| catalog.get(id)).collect();
            if apps.is_empty() {
                if source_filter == "flathub" {
                    let box_ = gtk4::Box::builder()
                        .orientation(gtk4::Orientation::Vertical)
                        .spacing(12)
                        .css_classes(["info-card"])
                        .build();
                    box_.append(&label("Nie znaleziono dokładnego dopasowania", "section-title"));
                    box_.append(&label("Zamiast pustego ekranu wypróbuj popularne hasła:", "dim"));
                    let pills = gtk4::Box::builder().spacing(8).build();
                    for term in ["Przeglądarka", "Grafika", "Wideo", "Notatki", "Gry"] {
                        let b = gtk4::Button::builder()
                            .label(term)
                            .css_classes(["chip"])
                            .build();
                        let this = store.clone();
                        b.connect_clicked(move |_| this.open(Page::Search(term.to_string())));
                        pills.append(&b);
                    }
                    box_.append(&pills);
                    apps_box.append(&box_);
                }
                return;
            }

            let head = gtk4::Box::builder().spacing(12).build();
            head.append(&line("Aplikacje", "heading"));
            if found_ids.len() > apps.len() {
                let all = gtk4::Button::builder()
                    .label(format!("Zobacz wszystkie ({})", found_ids.len()))
                    .css_classes(["link"])
                    .build();
                let (this, q) = (store.clone(), query.clone());
                all.connect_clicked(move |_| this.open(Page::All(q.clone())));
                head.append(&all);
            }
            apps_box.append(&head);

            let panel = gtk4::Box::builder()
                .orientation(gtk4::Orientation::Vertical)
                .css_classes(["glass-panel"])
                .build();
            let last_idx = apps.len().saturating_sub(1);
            for (i, app) in apps.iter().enumerate() {
                panel.append(&flatpak_row(&store, app, i == last_idx));
            }
            apps_box.append(&panel);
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

            let head = gtk4::Box::builder().spacing(12).build();
            head.append(&line("Pakiety z innych źródeł", "heading"));
            head.append(&label("Przez lpm · kliknij, aby zobaczyć warianty", "dim"));
            out.append(&head);

            match s.packages_for(&query) {
                None => {
                    let waiting = gtk4::Box::builder().spacing(12).css_classes(["waiting"]).build();
                    waiting.append(&gtk4::Spinner::builder().spinning(true).build());
                    waiting.append(&label("Przeszukiwanie pozostałych źródeł…", "dim"));
                    out.append(&waiting);
                }
                Some(Err(e)) => {
                    out.append(&status_view("dialog-error-symbolic", "Błąd wyszukiwania pakietów", &e));
                }
                Some(Ok(found)) => {
                    let flatpak_count = catalog.search(&query, &s.rank()).len();
                    count_label.set_text(&format!(
                        "{flatpak_count} aplikacji Flatpak · {} pakietów z innych źródeł",
                        found.packages.len()
                    ));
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
                        let panel = gtk4::Box::builder()
                            .orientation(gtk4::Orientation::Vertical)
                            .css_classes(["glass-panel"])
                            .build();
                        let last_idx = matching.len().saturating_sub(1);
                        for (i, pkg) in matching.iter().enumerate() {
                            panel.append(&lpm_row(&store, pkg, i == last_idx));
                        }
                        out.append(&panel);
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

    let buttons_rc = Rc::new(filter_buttons);
    for (i, btn) in buttons_rc.iter().enumerate() {
        let filter_idx = filter_idx.clone();
        let buttons_rc = buttons_rc.clone();
        let render_flatpaks = render_flatpaks.clone();
        let render_lpm_rc = render_lpm_rc.clone();
        let shown_lpm = shown_lpm.clone();
        let store = store.clone();
        btn.connect_clicked(move |_| {
            filter_idx.set(i);
            shown_lpm.set(None);
            for (j, b) in buttons_rc.iter().enumerate() {
                if i == j {
                    b.add_css_class("active");
                } else {
                    b.remove_css_class("active");
                }
            }
            render_flatpaks();
            render_lpm_rc(&store);
        });
    }

    scrolled(&page).upcast()
}
