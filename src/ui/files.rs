//! Dział „Pliki”: instalacja z pliku i lista tego, co zainstalował.

use std::cell::Cell;
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{gio, glib};

use super::packages::{badge, job_panel, monogram};
use super::widgets::{label, line, paragraph};
use super::Store;
use crate::external::{self, KINDS};

/// Klucz dziennika prac na programach z plików.
pub const JOB: &str = "files";

fn choose(store: &Rc<Store>) {
    let filter = gtk4::FileFilter::new();
    filter.set_name(Some("Programy"));
    for pattern in ["*.AppImage", "*.appimage", "*.deb", "*.rpm", "*.pkg.tar.zst", "*.pkg.tar.xz", "*.exe", "*.msi", "*.flatpak", "*.flatpakref"] {
        filter.add_pattern(pattern);
    }
    let filters = gio::ListStore::new::<gtk4::FileFilter>();
    filters.append(&filter);
    let dialog = gtk4::FileDialog::builder().title("Wybierz plik do zainstalowania").filters(&filters).build();
    if let Some(downloads) = glib::user_special_dir(glib::UserDirectory::Downloads) {
        dialog.set_initial_folder(Some(&gio::File::for_path(downloads)));
    }
    let this = store.clone();
    dialog.open(Some(&store.window), gio::Cancellable::NONE, move |picked| {
        if let Some(path) = picked.ok().and_then(|f| f.path()) {
            this.open_file(path);
        }
    });
}

fn kind_row(store: &Rc<Store>, kind: external::Kind) -> gtk4::Widget {
    let text = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(3)
        .hexpand(true)
        .valign(gtk4::Align::Center)
        .build();
    text.append(&line(kind.title(), "name"));
    let missing = external::missing(kind);
    let detail = missing.map_or_else(|| kind.how().to_string(), |why| format!("{} · {why}", kind.how()));
    text.append(&line(&detail, if missing.is_some() { "warning" } else { "dim" }));
    let row = gtk4::Box::builder().spacing(12).css_classes(["list-row", "package-installed"]).build();
    row.append(&text);
    if let (Some(name), None) = (kind.setup_name(), missing) {
        let prepare = gtk4::Button::builder()
            .label("Przygotuj")
            .tooltip_text("Tworzy środowisko z góry, żeby pierwsza instalacja była szybka")
            .valign(gtk4::Align::Center)
            .css_classes(["chip"])
            .build();
        let this = store.clone();
        prepare.connect_clicked(move |_| this.setup_external(name));
        row.append(&prepare);
    }
    row.upcast()
}

fn record_row(store: &Rc<Store>, record: &external::Record) -> gtk4::Widget {
    let row = gtk4::Box::builder().spacing(14).css_classes(["list-row", "package-installed"]).build();
    row.append(&monogram(&record.name, "small"));
    row.append(&line(&record.name, "name"));
    row.append(&badge(&record.kind));
    let remove = gtk4::Button::builder()
        .icon_name("user-trash-symbolic")
        .tooltip_text("Odinstaluj")
        .valign(gtk4::Align::Center)
        .css_classes(["icon-button"])
        .build();
    let (this, owned) = (store.clone(), record.clone());
    remove.connect_clicked(move |_| this.remove_file_app(&owned));
    row.append(&remove);
    let open = gtk4::Button::builder().label("Otwórz").valign(gtk4::Align::Center).css_classes(["pill"]).build();
    let (this, owned) = (store.clone(), record.clone());
    open.connect_clicked(move |_| {
        if let Err(e) = external::launch(&owned) {
            this.toast(&e);
        }
    });
    row.append(&open);
    row.upcast()
}

/// Lista programów z plików, odświeżana po każdej pracy.
#[allow(dead_code)]
pub fn installed_section(store: &Rc<Store>) -> gtk4::Box {
    let out = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).spacing(10).build();
    let shown: Rc<Cell<Option<u64>>> = Rc::default();
    let weak = out.downgrade();
    let update = move |s: &Store| {
        let Some(out) = weak.upgrade() else { return false };
        if shown.get() == Some(s.lpm_revision.get()) {
            return true;
        }
        shown.set(Some(s.lpm_revision.get()));
        while let Some(child) = out.first_child() {
            out.remove(&child);
        }
        let Some(store) = s.this.upgrade() else { return false };
        let records = external::installed();
        if !records.is_empty() {
            out.append(&label("Zainstalowane z plików", "heading"));
            for record in &records {
                out.append(&record_row(&store, record));
            }
        }
        true
    };
    update(store);
    store.watchers.borrow_mut().push(Box::new(update));
    out
}

pub fn page(store: &Rc<Store>) -> gtk4::Widget {
    let page = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(18)
        .css_classes(["page"])
        .build();

    let zone = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(10)
        .css_classes(["drop-zone"])
        .build();
    let title = label("Upuść tu plik", "banner-title");
    title.set_halign(gtk4::Align::Center);
    zone.append(&title);
    let hint = label(".AppImage, .deb, .rpm, pakiet Archa, .exe, .msi albo .flatpakref", "banner-text");
    hint.set_halign(gtk4::Align::Center);
    zone.append(&hint);
    let pick = gtk4::Button::builder()
        .label("Wybierz plik…")
        .halign(gtk4::Align::Center)
        .css_classes(["pill", "primary", "big"])
        .build();
    let this = store.clone();
    pick.connect_clicked(move |_| choose(&this));
    zone.append(&pick);
    page.append(&zone);

    page.append(&job_panel(store, JOB));
    page.append(&installed_section(store));

    page.append(&label("Jakie pliki zainstaluję", "heading"));
    for kind in KINDS {
        page.append(&kind_row(store, kind));
    }
    let note = paragraph(
        "Kontener nie jest piaskownicą: program widzi Twój katalog domowy. Sterowniki i usługi systemowe w nim nie zadziałają.",
        "dim",
    );
    note.set_selectable(false);
    page.append(&note);

    let update = gtk4::Button::builder()
        .label("Aktualizuj programy i kontenery")
        .halign(gtk4::Align::Start)
        .css_classes(["pill"])
        .build();
    let this = store.clone();
    update.connect_clicked(move |_| this.update_external());
    page.append(&update);

    gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .child(&page)
        .build()
        .upcast()
}
