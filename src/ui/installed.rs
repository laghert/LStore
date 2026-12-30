//! Strony „Zainstalowane” i „Aktualizacje” (kierunek D).

use std::cell::Cell;
use std::rc::Rc;

use gtk4::prelude::*;

use super::packages::monogram;
use super::widgets::{
    action_button, clear, column, icon, label, line, offline_banner, progress_panel, scrolled, size_text,
    source_badge, status_view,
};
use super::{ButtonState, Page, Store};
use crate::catalog::Catalog;
use crate::{external, flatpak, lpm};

const INSTALLED_FILTERS: [&str; 4] = ["Wszystkie", "Flatpak", "Inne źródła", "Ulubione"];

fn flatpak_installed_row(store: &Rc<Store>, catalog: &Catalog, app: &flatpak::Installed, last: bool) -> gtk4::Box {
    let entry = catalog.get(&app.id);
    let row = gtk4::Box::builder()
        .spacing(14)
        .css_classes([if last { "list-item-last" } else { "list-item" }])
        .build();
    row.append(&icon(entry, 44));

    let text = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(2)
        .valign(gtk4::Align::Center)
        .hexpand(true)
        .build();
    let title_row = gtk4::Box::builder().spacing(8).build();
    let display_name = entry.map_or(&app.name, |a| &a.name);
    let name = label(display_name, "name");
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
    text.append(&line(&facts.join(" · "), "dim"));

    let open = gtk4::Button::builder()
        .child(&text)
        .hexpand(true)
        .css_classes(["row-open"])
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
        .css_classes(["pill", "danger"])
        .valign(gtk4::Align::Center)
        .build();
    let (this, id) = (store.clone(), app.id.clone());
    remove.connect_clicked(move |_| this.uninstall(&id));
    row.append(&remove);
    row
}

fn lpm_installed_row(store: &Rc<Store>, entry: &lpm::Entry, last: bool) -> gtk4::Box {
    let row = gtk4::Box::builder()
        .spacing(14)
        .css_classes([if last { "list-item-last" } else { "list-item" }])
        .build();
    row.append(&monogram(&entry.name, "small"));

    let text = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(2)
        .valign(gtk4::Align::Center)
        .hexpand(true)
        .build();
    let title_row = gtk4::Box::builder().spacing(8).build();
    let name = label(&entry.name, "name");
    name.set_valign(gtk4::Align::Center);
    title_row.append(&name);
    title_row.append(&source_badge(&entry.source));
    text.append(&title_row);

    let mut meta = Vec::new();
    if !entry.id.is_empty() {
        meta.push(entry.id.clone());
    }
    meta.push("zainstalowano przez lpm".to_string());
    text.append(&line(&meta.join(" · "), "dim"));

    let open = gtk4::Button::builder()
        .child(&text)
        .hexpand(true)
        .css_classes(["row-open"])
        .build();
    let (this, name) = (store.clone(), entry.name.clone());
    open.connect_clicked(move |_| this.open(Page::Package(name.clone())));
    row.append(&open);

    let open_btn = gtk4::Button::builder()
        .label("Uruchom")
        .css_classes(["pill"])
        .valign(gtk4::Align::Center)
        .build();
    let (this, owned) = (store.clone(), entry.clone());
    open_btn.connect_clicked(move |_| this.launch_package(&owned));
    row.append(&open_btn);

    let remove = gtk4::Button::builder()
        .label("Usuń")
        .css_classes(["pill", "danger"])
        .valign(gtk4::Align::Center)
        .build();
    let (this, owned) = (store.clone(), entry.clone());
    remove.connect_clicked(move |_| this.change_package(true, &owned.source, &owned.id, &owned.name));
    row.append(&remove);
    row
}

fn file_installed_row(store: &Rc<Store>, record: &external::Record, last: bool) -> gtk4::Box {
    let row = gtk4::Box::builder()
        .spacing(14)
        .css_classes([if last { "list-item-last" } else { "list-item" }])
        .build();
    row.append(&monogram(&record.name, "small"));

    let text = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(2)
        .valign(gtk4::Align::Center)
        .hexpand(true)
        .build();
    let title_row = gtk4::Box::builder().spacing(8).build();
    title_row.append(&label(&record.name, "name"));
    title_row.append(&source_badge(&record.kind));
    text.append(&title_row);
    text.append(&line("Zainstalowano z pliku lub z AUR", "dim"));
    row.append(&text);

    let open = gtk4::Button::builder()
        .label("Otwórz")
        .css_classes(["pill"])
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
        .css_classes(["pill", "danger"])
        .valign(gtk4::Align::Center)
        .build();
    let (this, owned) = (store.clone(), record.clone());
    remove.connect_clicked(move |_| this.remove_file_app(&owned));
    row.append(&remove);
    row
}

pub fn build_installed(store: &Rc<Store>, catalog: Rc<Catalog>) -> gtk4::Widget {
    let page = column();
    let selected = Rc::new(Cell::new(0usize));

    let flatpaks: Vec<flatpak::Installed> = {
        let mut list: Vec<_> = store.installed.borrow().values().cloned().collect();
        list.sort_by_cached_key(|a| a.name.to_lowercase());
        list
    };
    let lpm_apps = store.packages_installed.borrow().clone();
    let file_apps = external::installed();
    let total_size: u64 = flatpaks.iter().map(|a| a.size).sum();

    let header = gtk4::Box::builder().spacing(16).build();
    let titles = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(4)
        .hexpand(true)
        .build();
    titles.append(&label("Zainstalowane", "page-title"));
    let summary = format!(
        "{} aplikacji Flatpak · {} pakietów systemowych · {}",
        flatpaks.len(),
        lpm_apps.len() + file_apps.len(),
        size_text(total_size)
    );
    titles.append(&label(&summary, "dim"));
    header.append(&titles);

    let from_file = gtk4::Button::builder()
        .label("Zainstaluj z pliku…")
        .css_classes(["pill", "ghost", "big"])
        .valign(gtk4::Align::Center)
        .build();
    let this = store.clone();
    from_file.connect_clicked(move |_| this.open(Page::Files));
    header.append(&from_file);
    page.append(&header);

    if store.offline.get() {
        page.append(&offline_banner());
    }

    let filters = gtk4::Box::builder().spacing(8).build();
    let mut filter_buttons = Vec::new();
    for (i, text) in INSTALLED_FILTERS.iter().enumerate() {
        let btn = gtk4::Button::builder()
            .label(*text)
            .css_classes(["chip"])
            .build();
        if i == 0 {
            btn.add_css_class("active");
        }
        filters.append(&btn);
        filter_buttons.push(btn);
    }
    page.append(&filters);

    let body = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(18)
        .build();
    page.append(&body);

    let render_body: Rc<dyn Fn()> = {
        let store = store.clone();
        let catalog = catalog.clone();
        let body = body.clone();
        let selected = selected.clone();
        Rc::new(move || {
            clear(&body);
            let mode = selected.get(); // 0=All, 1=Flatpak, 2=Other, 3=Favorites
            let favs = store.favorites.borrow();

            let shown_flatpaks: Vec<&flatpak::Installed> = match mode {
                2 => Vec::new(),
                3 => flatpaks.iter().filter(|a| favs.contains(&a.id)).collect(),
                _ => flatpaks.iter().collect(),
            };
            let show_other = matches!(mode, 0 | 2);

            if shown_flatpaks.is_empty() && (!show_other || (lpm_apps.is_empty() && file_apps.is_empty())) {
                let (title, hint) = if mode == 3 {
                    ("Brak ulubionych", "Dodaj aplikacje do ulubionych na ich stronie szczegółów.")
                } else {
                    ("Nic nie zainstalowano", "Zajrzyj do działu Odkrywaj albo zainstaluj plik.")
                };
                body.append(&status_view("folder-download-symbolic", title, hint));
                return;
            }

            if !shown_flatpaks.is_empty() {
                body.append(&label("Aplikacje", "heading"));
                let panel = gtk4::Box::builder()
                    .orientation(gtk4::Orientation::Vertical)
                    .css_classes(["glass-panel"])
                    .build();
                let last_idx = shown_flatpaks.len().saturating_sub(1);
                for (i, app) in shown_flatpaks.iter().enumerate() {
                    panel.append(&flatpak_installed_row(&store, &catalog, app, i == last_idx));
                }
                body.append(&panel);
            }

            if show_other && (!lpm_apps.is_empty() || !file_apps.is_empty()) {
                body.append(&label("Pakiety spoza Flatpaka", "heading"));
                let panel = gtk4::Box::builder()
                    .orientation(gtk4::Orientation::Vertical)
                    .css_classes(["glass-panel"])
                    .build();
                let total = lpm_apps.len() + file_apps.len();
                let mut idx = 0;
                for entry in &lpm_apps {
                    idx += 1;
                    panel.append(&lpm_installed_row(&store, entry, idx == total));
                }
                for record in &file_apps {
                    idx += 1;
                    panel.append(&file_installed_row(&store, record, idx == total));
                }
                body.append(&panel);
            }
        })
    };

    render_body();
    let buttons_rc = Rc::new(filter_buttons);
    for (i, btn) in buttons_rc.iter().enumerate() {
        let selected = selected.clone();
        let buttons_rc = buttons_rc.clone();
        let render_body = render_body.clone();
        btn.connect_clicked(move |_| {
            selected.set(i);
            for (j, b) in buttons_rc.iter().enumerate() {
                if i == j {
                    b.add_css_class("active");
                } else {
                    b.remove_css_class("active");
                }
            }
            render_body();
        });
    }

    scrolled(&page).upcast()
}

pub fn build_updates(store: &Rc<Store>, catalog: &Catalog) -> gtk4::Widget {
    let page = column();
    let mut updates: Vec<flatpak::Installed> = store
        .installed
        .borrow()
        .values()
        .filter(|i| i.has_update)
        .cloned()
        .collect();
    updates.sort_by_cached_key(|a| a.name.to_lowercase());

    let header = gtk4::Box::builder().spacing(12).build();
    let titles = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(4)
        .hexpand(true)
        .build();
    titles.append(&label("Aktualizacje", "page-title"));
    let total_bytes: u64 = updates.iter().map(|a| a.size).sum();
    let sub = if updates.is_empty() {
        "Wszystkie aplikacje są aktualne".to_string()
    } else {
        format!(
            "{} dostępne aktualizacje · {} do pobrania",
            updates.len(),
            size_text(total_bytes)
        )
    };
    titles.append(&label(&sub, "dim"));
    header.append(&titles);

    let check_btn = gtk4::Button::builder()
        .label("Sprawdź")
        .css_classes(["pill", "ghost", "big"])
        .valign(gtk4::Align::Center)
        .build();
    let this = store.clone();
    check_btn.connect_clicked(move |_| {
        this.toast("Sprawdzam dostępność aktualizacji…");
        this.refresh_installed(true);
    });
    header.append(&check_btn);

    if !updates.is_empty() {
        let ids: Vec<String> = updates.iter().map(|a| a.id.clone()).collect();
        let all_btn = gtk4::Button::builder()
            .label("Zaktualizuj wszystko")
            .css_classes(["pill", "primary", "big"])
            .valign(gtk4::Align::Center)
            .build();
        let this = store.clone();
        all_btn.connect_clicked(move |b| {
            b.set_sensitive(false);
            let waiting: Vec<String> = ids
                .iter()
                .filter(|id| this.button_state(id) == ButtonState::Update)
                .cloned()
                .collect();
            this.update(&waiting);
        });
        header.append(&all_btn);
    }
    page.append(&header);

    if store.offline.get() {
        page.append(&offline_banner());
    }

    if updates.is_empty() {
        let card = gtk4::Box::builder()
            .spacing(18)
            .css_classes(["all-done-card"])
            .build();
        let icon_img = gtk4::Image::builder()
            .icon_name("emblem-ok-symbolic")
            .pixel_size(36)
            .css_classes(["ok-text"])
            .valign(gtk4::Align::Center)
            .build();
        card.append(&icon_img);
        let text = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(4)
            .hexpand(true)
            .valign(gtk4::Align::Center)
            .build();
        text.append(&label("Wszystko jest aktualne", "section-title"));
        text.append(&label(
            "Twoje aplikacje mają najnowsze poprawki. Nowe wersje pojawią się tutaj automatycznie.",
            "dim",
        ));
        card.append(&text);
        let discover_btn = gtk4::Button::builder()
            .label("Odkrywaj")
            .css_classes(["pill", "ghost"])
            .valign(gtk4::Align::Center)
            .build();
        let this = store.clone();
        discover_btn.connect_clicked(move |_| this.open(Page::Home));
        card.append(&discover_btn);
        page.append(&card);
    } else {
        let panel = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .css_classes(["glass-panel"])
            .build();
        let last_idx = updates.len().saturating_sub(1);
        for (i, app) in updates.iter().enumerate() {
            let entry = catalog.get(&app.id);
            let wrap = gtk4::Box::builder()
                .orientation(gtk4::Orientation::Vertical)
                .spacing(10)
                .css_classes([if i == last_idx { "list-item-last" } else { "list-item" }])
                .build();

            let row = gtk4::Box::builder().spacing(14).build();
            row.append(&icon(entry, 48));

            let text = gtk4::Box::builder()
                .orientation(gtk4::Orientation::Vertical)
                .spacing(2)
                .valign(gtk4::Align::Center)
                .hexpand(true)
                .build();
            let title_row = gtk4::Box::builder().spacing(8).build();
            let name = label(entry.map_or(&app.name, |a| &a.name), "name");
            title_row.append(&name);
            title_row.append(&source_badge("Flathub"));
            text.append(&title_row);
            let meta = if app.version.is_empty() {
                size_text(app.size)
            } else {
                format!("{} · {}", app.version, size_text(app.size))
            };
            text.append(&line(&meta, "dim"));
            row.append(&text);
            row.append(&action_button(store, &app.id));

            wrap.append(&row);
            wrap.append(&progress_panel(store, &app.id));
            panel.append(&wrap);
        }
        page.append(&panel);
    }

    // Ostatnio zaktualizowane (na podstawie zainstalowanych aplikacji bez aktualizacji).
    let mut recent: Vec<flatpak::Installed> = store
        .installed
        .borrow()
        .values()
        .filter(|i| !i.has_update)
        .take(3)
        .cloned()
        .collect();
    recent.sort_by_cached_key(|a| a.name.to_lowercase());
    if !recent.is_empty() {
        page.append(&label("Ostatnio zaktualizowane", "heading"));
        let panel = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .css_classes(["glass-panel-subtle"])
            .build();
        let last_idx = recent.len().saturating_sub(1);
        for (i, app) in recent.iter().enumerate() {
            let entry = catalog.get(&app.id);
            let row = gtk4::Box::builder()
                .spacing(14)
                .css_classes([if i == last_idx { "list-item-last" } else { "list-item" }])
                .build();
            row.append(&icon(entry, 40));
            let text = gtk4::Box::builder()
                .orientation(gtk4::Orientation::Vertical)
                .spacing(2)
                .hexpand(true)
                .valign(gtk4::Align::Center)
                .build();
            text.append(&line(entry.map_or(&app.name, |a| &a.name), "name"));
            text.append(&line(&app.version, "dim"));
            row.append(&text);
            let ok = label("Aktualna", "dim");
            ok.set_valign(gtk4::Align::Center);
            row.append(&ok);
            panel.append(&row);
        }
        page.append(&panel);
    }

    // Stopka informacyjna o Dynamic Island
    let footer = gtk4::Box::builder()
        .spacing(12)
        .css_classes(["footer-bar"])
        .margin_top(6)
        .build();
    let info = line(
        "Postęp jest też na Dynamic Island. Zamknięcie okna nie przerywa pobierania.",
        "dim",
    );
    footer.append(&info);
    let queue_label = label("", "dim");
    let weak_q = queue_label.downgrade();
    let update_q = move |s: &Store| {
        let Some(lbl) = weak_q.upgrade() else { return false };
        let count = s.tasks.borrow().len();
        lbl.set_text(&if count == 0 {
            "Brak zadań w kolejce".to_string()
        } else {
            format!("{count} w kolejce")
        });
        true
    };
    update_q(store);
    store.watchers.borrow_mut().push(Box::new(update_q));
    footer.append(&queue_label);
    page.append(&footer);

    scrolled(&page).upcast()
}
