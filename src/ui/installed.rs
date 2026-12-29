//! Biblioteka: aktualizacje na górze, pod nimi wszystko, co zainstalowane.

use std::cell::Cell;
use std::rc::Rc;

use calcite::segmented::{Item as Segment, Segmented};
use calcite::ui::{Kind, monogram};
use gtk4::prelude::*;

use super::widgets::{
    action_button, clear, column, group, icon, label, line, offline_banner, progress_panel, scrolled, section,
    size_text, source_badge, status_view,
};
use super::{Page, Store};
use crate::catalog::Catalog;
use crate::{external, flatpak, lpm};

const FILTERS: [&str; 4] = ["Wszystkie", "Flatpak", "System i inne", "Ulubione"];

fn flatpak_installed_row(store: &Rc<Store>, catalog: &Catalog, app: &flatpak::Installed, removing: bool) -> gtk4::Box {
    let entry = catalog.get(&app.id);
    let row = gtk4::Box::builder()
        .spacing(14)
        .build();
    row.append(&icon(entry, 40));

    let text = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(2)
        .valign(gtk4::Align::Center)
        .hexpand(true)
        .build();
    let title_row = gtk4::Box::builder().spacing(8).build();
    let display_name = entry.map_or(&app.name, |a| &a.name);
    let name = label(display_name, "cl-name");
    name.set_valign(gtk4::Align::Center);
    title_row.append(&name);
    let remote = entry
        .map(|a| a.remote.as_str())
        .filter(|r| !r.is_empty())
        .unwrap_or("Flathub");
    title_row.append(&source_badge(remote));
    text.append(&title_row);

    let mut facts = Vec::new();
    if !app.version.is_empty() {
        facts.push(app.version.clone());
    }
    facts.push(size_text(app.size));
    text.append(&line(&facts.join(" · "), "cl-dim"));

    let open = gtk4::Button::builder()
        .child(&text)
        .hexpand(true)
        .css_classes(["cl-flat"])
        .build();
    if entry.is_some() {
        let (this, id) = (store.clone(), app.id.clone());
        open.connect_clicked(move |_| this.open(Page::Details(id.clone())));
    }
    row.append(&open);

    let action = action_button(store, &app.id);
    row.append(&action);

    let remove = gtk4::Button::builder()
        .label("Usuń")
        .css_classes(["cl-btn", "danger"])
        .visible(removing)
        .valign(gtk4::Align::Center)
        .build();
    let (this, id) = (store.clone(), app.id.clone());
    remove.connect_clicked(move |_| this.uninstall(&id));
    row.append(&remove);
    row
}

fn lpm_installed_row(store: &Rc<Store>, entry: &lpm::Entry, removing: bool) -> gtk4::Box {
    let row = gtk4::Box::builder()
        .spacing(14)
        .build();
    row.append(&monogram(&entry.name, 40));

    let text = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(2)
        .valign(gtk4::Align::Center)
        .hexpand(true)
        .build();
    let title_row = gtk4::Box::builder().spacing(8).build();
    let name = label(&entry.name, "cl-name");
    name.set_valign(gtk4::Align::Center);
    title_row.append(&name);
    title_row.append(&source_badge(&entry.source));
    text.append(&title_row);

    let mut meta = Vec::new();
    if !entry.id.is_empty() {
        meta.push(entry.id.clone());
    }
    meta.push("zainstalowano przez lpm".to_string());
    text.append(&line(&meta.join(" · "), "cl-dim"));

    let open = gtk4::Button::builder()
        .child(&text)
        .hexpand(true)
        .css_classes(["cl-flat"])
        .build();
    let (this, name) = (store.clone(), entry.name.clone());
    open.connect_clicked(move |_| this.open(Page::Package(name.clone())));
    row.append(&open);

    let open_btn = gtk4::Button::builder()
        .label("Uruchom")
        .css_classes(["cl-btn"])
        .valign(gtk4::Align::Center)
        .build();
    let (this, owned) = (store.clone(), entry.clone());
    open_btn.connect_clicked(move |_| this.launch_package(&owned));
    row.append(&open_btn);

    let remove = gtk4::Button::builder()
        .label("Usuń")
        .css_classes(["cl-btn", "danger"])
        .visible(removing)
        .valign(gtk4::Align::Center)
        .build();
    let (this, owned) = (store.clone(), entry.clone());
    remove.connect_clicked(move |_| this.change_package(true, &owned.source, &owned.id, &owned.name));
    row.append(&remove);
    row
}

fn file_installed_row(store: &Rc<Store>, record: &external::Record, removing: bool) -> gtk4::Box {
    let row = gtk4::Box::builder()
        .spacing(14)
        .build();
    row.append(&monogram(&record.name, 40));

    let text = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(2)
        .valign(gtk4::Align::Center)
        .hexpand(true)
        .build();
    let title_row = gtk4::Box::builder().spacing(8).build();
    title_row.append(&label(&record.name, "cl-name"));
    title_row.append(&source_badge(&record.kind));
    text.append(&title_row);
    text.append(&line("Zainstalowano z pliku lub z AUR", "cl-dim"));
    row.append(&text);

    let open = gtk4::Button::builder()
        .label("Otwórz")
        .css_classes(["cl-btn"])
        .valign(gtk4::Align::Center)
        .build();
    let (this, owned) = (store.clone(), record.clone());
    open.connect_clicked(move |_| {
        if let Err(e) = external::launch(&owned) {
            this.toast(&e);
        }
    });
    row.append(&open);

    let remove = gtk4::Button::builder()
        .label("Usuń")
        .css_classes(["cl-btn", "danger"])
        .visible(removing)
        .valign(gtk4::Align::Center)
        .build();
    let (this, owned) = (store.clone(), record.clone());
    remove.connect_clicked(move |_| this.remove_file_app(&owned));
    row.append(&remove);
    row
}

/// Wiersz aktualizacji z paskiem postępu pod spodem.
fn update_row(store: &Rc<Store>, catalog: &Catalog, app: &flatpak::Installed) -> gtk4::Box {
    let entry = catalog.get(&app.id);
    let out = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).spacing(6).build();
    let row = gtk4::Box::builder().spacing(12).height_request(56).build();
    row.append(&icon(entry, 40));
    let text = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(2)
        .valign(gtk4::Align::Center)
        .hexpand(true)
        .build();
    text.append(&line(entry.map_or(&app.name, |a| &a.name), "cl-name"));
    let new = entry.map_or("", |a| a.release_version.as_str());
    let versions = if app.version.is_empty() {
        new.to_string()
    } else if new.is_empty() || new == app.version {
        app.version.clone()
    } else {
        format!("{} → {new}", app.version)
    };
    text.append(&line(&format!("{versions} · {}", size_text(app.size)), "cl-dim"));
    row.append(&text);
    row.append(&action_button(store, &app.id));
    out.append(&row);
    out.append(&progress_panel(store, &app.id));
    out
}

pub fn build(store: &Rc<Store>, catalog: Rc<Catalog>, start: usize) -> gtk4::Widget {
    let page = column();
    let selected = Rc::new(Cell::new(start));
    let removing = Rc::new(Cell::new(false));

    let mut flatpaks: Vec<flatpak::Installed> = store.installed.borrow().values().cloned().collect();
    flatpaks.sort_by_cached_key(|a| a.name.to_lowercase());

    let header = gtk4::Box::builder().spacing(12).build();
    let title = label("Biblioteka", "cl-title");
    title.set_hexpand(true);
    header.append(&title);
    let from_file = calcite::ui::button("", Kind::Tonal);
    from_file.set_child(Some(&calcite::ui::labelled("list-add-symbolic", "Zainstaluj z pliku")));
    from_file.add_css_class("big");
    let this = store.clone();
    from_file.connect_clicked(move |_| this.open(Page::Files));
    header.append(&from_file);
    page.append(&header);

    if store.offline.get() {
        page.append(&offline_banner());
    }

    let bar = gtk4::Box::builder().spacing(12).build();
    let filter = Segmented::new(32, 13.0);
    filter.set_items(FILTERS.iter().map(|n| Segment { label: n.to_string(), tooltip: String::new() }).collect(), start);
    bar.append(&filter);
    bar.append(&calcite::ui::spacer());
    let pick = gtk4::ToggleButton::builder().label("Zaznacz do usunięcia").css_classes(["cl-btn", "ghost"]).build();
    bar.append(&pick);
    page.append(&bar);

    let body = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).spacing(12).build();
    page.append(&body);

    let render: Rc<dyn Fn()> = {
        let (store, body, selected, removing) = (store.clone(), body.clone(), selected.clone(), removing.clone());
        Rc::new(move || {
            clear(&body);
            let mode = selected.get();
            let remove = removing.get();
            let lpm_apps = store.packages_installed.borrow().clone();
            let file_apps = external::installed();
            let favorites = store.favorites.borrow().clone();
            let flat: Vec<&flatpak::Installed> = match mode {
                2 => Vec::new(),
                3 => flatpaks.iter().filter(|a| favorites.contains(&a.id)).collect(),
                _ => flatpaks.iter().collect(),
            };

            let updates: Vec<&flatpak::Installed> = flat.iter().copied().filter(|a| a.has_update).collect();
            if !updates.is_empty() {
                let size: u64 = updates.iter().map(|a| a.size).sum();
                let head = section(&format!("Aktualizacje ({}) · {}", updates.len(), size_text(size)));
                let all = calcite::ui::button("Aktualizuj wszystko", Kind::Primary);
                let ids: Vec<String> = updates.iter().map(|a| a.id.clone()).collect();
                let this = store.clone();
                all.connect_clicked(move |b| {
                    b.set_sensitive(false);
                    this.update(&ids);
                });
                head.append(&all);
                body.append(&head);
                body.append(&group(updates.iter().map(|a| update_row(&store, &catalog, a)).collect()));
            }

            let mut rows: Vec<gtk4::Box> = flat
                .iter()
                .filter(|a| !a.has_update)
                .map(|a| flatpak_installed_row(&store, &catalog, a, remove))
                .collect();
            if matches!(mode, 0 | 2) {
                rows.extend(lpm_apps.iter().map(|e| lpm_installed_row(&store, e, remove)));
                rows.extend(file_apps.iter().map(|r| file_installed_row(&store, r, remove)));
            }
            if rows.is_empty() {
                if updates.is_empty() {
                    let (title, hint) = if mode == 3 {
                        ("Brak ulubionych", "Dodaj aplikacje do ulubionych gwiazdką na ich stronie.")
                    } else {
                        ("Nic nie zainstalowano", "Zajrzyj do działu Odkrywaj albo zainstaluj plik.")
                    };
                    body.append(&status_view("folder-download-symbolic", title, hint));
                }
                return;
            }
            let total: u64 = flat.iter().map(|a| a.size).sum();
            body.append(&section(&format!("Zainstalowane ({}) · {}", rows.len(), size_text(total))));
            body.append(&group(rows));
        })
    };
    render();

    let weak = filter.downgrade();
    let again = render.clone();
    filter.connect_picked(move |i| {
        if let Some(filter) = weak.upgrade() {
            filter.select(i);
        }
        selected.set(i);
        again();
    });
    pick.connect_toggled(move |b| {
        removing.set(b.is_active());
        render();
    });

    scrolled(&page).upcast()
}
