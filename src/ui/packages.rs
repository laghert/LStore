//! Pakiety z `lpm`: wyniki, strona pakietu i lista zainstalowanych.

use std::cell::Cell;
use std::rc::Rc;

use gtk4::prelude::*;

use super::widgets::{label, line, paragraph};
use super::{Page, Store, background};
use crate::amethyst;
use crate::lpm::{self, Entry, Package};

const FILTERS: [(&str, &str); 6] = [
    ("", "Wszystkie"),
    ("system", "System"),
    ("pacman", "Pacman"),
    ("ubuntu", "Ubuntu"),
    ("snap", "Snap"),
    ("aur", "AUR"),
];

const EXAMPLES: [&str; 6] = ["htop", "neovim", "steam", "git", "fastfetch", "blender"];

pub fn badge(source: &str) -> gtk4::Label {
    let label = gtk4::Label::new(Some(source));
    label.add_css_class("source");
    label.add_css_class(&format!("source-{source}"));
    label.set_valign(gtk4::Align::Center);
    label
}

/// Kolorowa litera zamiast ikony, której pakiety nie mają.
pub fn monogram(name: &str, class: &str) -> gtk4::Label {
    let letter = name.chars().next().unwrap_or('?').to_uppercase().to_string();
    let tint = name.bytes().fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b.into())) % 6;
    let label = gtk4::Label::new(Some(&letter));
    label.add_css_class("monogram");
    label.add_css_class(&format!("tint-{tint}"));
    label.add_css_class(class);
    label.set_halign(gtk4::Align::Center);
    label.set_valign(gtk4::Align::Center);
    label
}

fn row(store: &Rc<Store>, package: &Package) -> gtk4::Widget {
    let text = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(3)
        .valign(gtk4::Align::Center)
        .hexpand(true)
        .build();
    text.append(&line(&package.name, "name"));
    text.append(&line(&package.summary, "dim"));
    let inner = gtk4::Box::builder().spacing(14).build();
    inner.append(&monogram(&package.name, "small"));
    inner.append(&text);
    for variant in &package.variants {
        inner.append(&badge(&variant.source));
    }
    if package.variants.iter().any(|v| v.installed) {
        inner.append(&gtk4::Image::from_icon_name("emblem-ok-symbolic"));
    }
    let button = gtk4::Button::builder().child(&inner).css_classes(["package-row"]).build();
    let (this, name) = (store.clone(), package.name.clone());
    button.connect_clicked(move |_| this.open(Page::Package(name.clone())));
    button.upcast()
}

fn note(text: &str) -> gtk4::Label {
    let note = paragraph(text, "dim");
    note.set_selectable(false);
    note
}

fn waiting(text: &str) -> gtk4::Widget {
    let out = gtk4::Box::builder().spacing(12).css_classes(["waiting"]).build();
    out.append(&gtk4::Spinner::builder().spinning(true).build());
    out.append(&label(text, "dim"));
    out.upcast()
}

fn clear(container: &gtk4::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

/// Wyniki dla `query`, które same się uzupełniają, gdy `lpm` odpowie.
pub fn results(store: &Rc<Store>, query: &str, limit: usize, filter: Rc<Cell<usize>>) -> gtk4::Box {
    let out = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).spacing(8).build();
    if query.trim().chars().count() < 2 {
        out.append(&note("Wpisz co najmniej 2 znaki."));
        return out;
    }
    store.find_packages(query);
    let shown: Rc<Cell<Option<(u64, usize)>>> = Rc::default();
    let (weak, query) = (out.downgrade(), query.to_string());
    let update = move |s: &Store| {
        let Some(out) = weak.upgrade() else { return false };
        let state = (s.lpm_revision.get(), filter.get());
        if shown.get() == Some(state) {
            return true;
        }
        shown.set(Some(state));
        clear(&out);
        let Some(store) = s.this.upgrade() else { return false };
        match s.packages_for(&query) {
            None => out.append(&waiting("lpm przeszukuje pozostałe źródła…")),
            Some(Err(e)) => out.append(&note(&e)),
            Some(Ok(found)) => {
                let source = FILTERS[filter.get()].0;
                let matching: Vec<&Package> = found
                    .packages
                    .iter()
                    .filter(|p| source.is_empty() || p.variants.iter().any(|v| v.source == source))
                    .collect();
                if matching.is_empty() {
                    out.append(&note("Brak pakietów z tego źródła."));
                }
                for package in matching.iter().take(limit) {
                    out.append(&row(&store, package));
                }
                if matching.len() > limit {
                    let more = gtk4::Button::builder()
                        .label(format!("Wszystkie pakiety ({})", matching.len()))
                        .css_classes(["link"])
                        .halign(gtk4::Align::Start)
                        .build();
                    let (this, q) = (store.clone(), query.clone());
                    more.connect_clicked(move |_| this.open(Page::Packages(q.clone())));
                    out.append(&more);
                }
                if !found.errors.is_empty() {
                    out.append(&note(&format!("Niedostępne: {}", found.errors.join(", "))));
                }
            }
        }
        true
    };
    update(store);
    store.watchers.borrow_mut().push(Box::new(update));
    out
}

/// Strona „Pakiety”.
pub fn browse(store: &Rc<Store>, query: &str) -> gtk4::Widget {
    let page = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(18)
        .css_classes(["page"])
        .build();

    let banner = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(10)
        .css_classes(["banner"])
        .build();
    banner.append(&label("Pakiety", "banner-title"));
    banner.append(&line("Programy spoza Flatpaka, z pomocą lpm", "banner-text"));
    let sources = gtk4::Box::builder().spacing(8).build();
    for source in ["system", "pacman", "ubuntu", "snap", "aur"] {
        sources.append(&badge(source));
    }
    banner.append(&sources);
    page.append(&banner);

    if query.is_empty() {
        page.append(&label("Wpisz nazwę w polu szukania albo zacznij od:", "dim"));
        let chips = gtk4::Box::builder().spacing(8).build();
        for example in EXAMPLES {
            let chip = gtk4::Button::builder().label(example).css_classes(["chip"]).build();
            let this = store.clone();
            chip.connect_clicked(move |_| this.search(example));
            chips.append(&chip);
        }
        page.append(&chips);
        let mine = installed_section(store);
        page.append(&mine);
    } else {
        let filter: Rc<Cell<usize>> = Rc::default();
        let chips = gtk4::Box::builder().spacing(8).build();
        let mut first: Option<gtk4::ToggleButton> = None;
        for (i, (_, title)) in FILTERS.iter().enumerate() {
            let chip = gtk4::ToggleButton::builder().label(*title).css_classes(["chip"]).build();
            match &first {
                Some(group) => chip.set_group(Some(group)),
                None => {
                    chip.set_active(true);
                    first = Some(chip.clone());
                }
            }
            let (this, filter) = (store.clone(), filter.clone());
            chip.connect_toggled(move |c| {
                if c.is_active() {
                    filter.set(i);
                    this.changed();
                }
            });
            chips.append(&chip);
        }
        page.append(&chips);
        page.append(&results(store, query, 60, filter));
    }
    gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .child(&page)
        .build()
        .upcast()
}

fn installed_row(store: &Rc<Store>, entry: &Entry) -> gtk4::Widget {
    let text = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(3)
        .valign(gtk4::Align::Center)
        .hexpand(true)
        .build();
    text.append(&line(&entry.name, "name"));
    text.append(&line(&entry.id, "dim"));
    let row = gtk4::Box::builder().spacing(14).css_classes(["list-row", "package-installed"]).build();
    row.append(&monogram(&entry.name, "small"));
    row.append(&text);
    row.append(&badge(&entry.source));
    let remove = gtk4::Button::builder()
        .icon_name("user-trash-symbolic")
        .tooltip_text("Usuń")
        .valign(gtk4::Align::Center)
        .css_classes(["icon-button"])
        .build();
    let (this, owned) = (store.clone(), entry.clone());
    remove.connect_clicked(move |_| this.change_package(true, &owned.source, &owned.id, &owned.name));
    row.append(&remove);
    let open = gtk4::Button::builder().label("Uruchom").valign(gtk4::Align::Center).css_classes(["pill"]).build();
    let (this, owned) = (store.clone(), entry.clone());
    open.connect_clicked(move |_| this.launch_package(&owned));
    row.append(&open);
    row.upcast()
}

/// Zainstalowane przez `lpm`; puste, gdy nic takiego nie ma.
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
        clear(&out);
        let Some(store) = s.this.upgrade() else { return false };
        let entries = s.packages_installed.borrow().clone();
        if !entries.is_empty() {
            out.append(&label("Zainstalowane przez lpm", "heading"));
            for entry in &entries {
                out.append(&installed_row(&store, entry));
            }
        }
        true
    };
    update(store);
    store.watchers.borrow_mut().push(Box::new(update));
    out
}

/// Dziennik trwającej albo ostatniej pracy `lpm`.
pub fn job_panel(store: &Rc<Store>, key: &str) -> gtk4::Box {
    let title = line("", "name");
    let spinner = gtk4::Spinner::new();
    let cancel = gtk4::Button::builder().label("Przerwij").css_classes(["link"]).build();
    let this = store.clone();
    cancel.connect_clicked(move |_| this.cancel_package());
    let top = gtk4::Box::builder().spacing(10).build();
    top.append(&spinner);
    top.append(&title);
    top.append(&cancel);
    let log = paragraph("", "log");
    let panel = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(8)
        .css_classes(["info-card"])
        .visible(false)
        .build();
    panel.append(&top);
    panel.append(&log);

    let (weak, key) = (panel.downgrade(), key.to_string());
    let update = move |s: &Store| {
        let Some(panel) = weak.upgrade() else { return false };
        let job = s.package_job.borrow();
        let job = job.as_ref().filter(|j| j.key == key);
        panel.set_visible(job.is_some());
        if let Some(job) = job {
            title.set_text(&job.title);
            spinner.set_spinning(job.running);
            spinner.set_visible(job.running);
            cancel.set_visible(job.running);
            log.set_text(&job.lines.join("\n"));
        }
        true
    };
    update(store);
    store.watchers.borrow_mut().push(Box::new(update));
    panel
}

/// Strona jednego pakietu: wybór źródła, polecenie i instalacja.
pub fn details(store: &Rc<Store>, name: &str) -> gtk4::Widget {
    let page = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(18)
        .css_classes(["page"])
        .build();
    let back = gtk4::Button::builder().label("‹ Wstecz").css_classes(["link"]).halign(gtk4::Align::Start).build();
    let this = store.clone();
    back.connect_clicked(move |_| this.back());
    page.append(&back);

    let Some(package) = store.package(name) else {
        page.append(&note("Tego pakietu nie ma już w wynikach. Wyszukaj go jeszcze raz."));
        return page.upcast();
    };

    let header = gtk4::Box::builder().spacing(22).build();
    header.append(&monogram(&package.name, "large"));
    let text = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(6)
        .valign(gtk4::Align::Center)
        .hexpand(true)
        .build();
    text.append(&line(&package.name, "app-title"));
    text.append(&line(&package.summary, "dim"));
    header.append(&text);
    let action = gtk4::Button::builder().css_classes(["pill", "primary", "big"]).valign(gtk4::Align::Center).build();
    header.append(&action);
    page.append(&header);

    let chips = gtk4::Box::builder().spacing(8).build();
    page.append(&chips);

    let facts = note("");
    let reason = paragraph("", "warning");
    let command = paragraph("", "command");
    let card = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(8)
        .css_classes(["info-card"])
        .build();
    card.append(&facts);
    card.append(&command);
    card.append(&reason);
    page.append(&card);

    let selected = Rc::new(Cell::new(package.preferred()));
    let package = Rc::new(package);
    let show: Rc<dyn Fn()> = {
        let (action, facts, reason, command) = (action.clone(), facts.clone(), reason.clone(), command.clone());
        let (package, selected) = (package.clone(), selected.clone());
        Rc::new(move || {
            let v = &package.variants[selected.get()];
            let size = if v.size_mb == 0 { String::new() } else { format!("  ·  {} MB", v.size_mb) };
            facts.set_text(&format!("{}  ·  wersja {}{size}", v.id, v.version));
            if v.source == "aur" && !v.installed && amethyst::missing(amethyst::Kind::Aur).is_none() {
                action.set_label("Zainstaluj (Amethyst)");
                action.set_sensitive(true);
                facts.set_text(&format!("{}  ·  wersja {}{size}", v.id, v.version));
                reason.set_text("AUR to skrypty od użytkowników. Instaluje się w kontenerze Archa.");
                reason.set_visible(true);
                command.set_text(&format!("$ amethyst aur {}", v.id));
                command.set_visible(true);
                return;
            }
            action.set_label(if v.installed { "Usuń" } else { "Zainstaluj" });
            action.set_sensitive(v.why_not.is_none());
            reason.set_text(v.why_not.as_deref().unwrap_or(""));
            reason.set_visible(v.why_not.is_some());
            command.set_text("");
            command.set_visible(v.why_not.is_none());
            if v.why_not.is_some() {
                return;
            }
            let (remove, source, id) = (v.installed, v.source.clone(), v.id.clone());
            let (weak, selected, index) = (command.downgrade(), selected.clone(), selected.get());
            background(
                move || lpm::plan(remove, &source, &id),
                move |plan| {
                    // w międzyczasie można było wybrać inne źródło
                    let Some(command) = weak.upgrade().filter(|_| selected.get() == index) else { return };
                    match plan {
                        Ok(plan) => command.set_text(&format!("$ {}", plan.commands.join("\n$ "))),
                        Err(e) => command.set_text(&e),
                    }
                },
            );
        })
    };

    let mut group: Option<gtk4::ToggleButton> = None;
    for (i, variant) in package.variants.iter().enumerate() {
        let chip = gtk4::ToggleButton::builder()
            .label(&variant.source)
            .css_classes(["chip", &format!("source-{}", variant.source)])
            .build();
        match &group {
            Some(first) => chip.set_group(Some(first)),
            None => group = Some(chip.clone()),
        }
        chip.set_active(i == selected.get());
        let (selected, show) = (selected.clone(), show.clone());
        chip.connect_toggled(move |c| {
            if c.is_active() {
                selected.set(i);
                show();
            }
        });
        chips.append(&chip);
    }
    show();

    {
        let (this, package, selected) = (store.clone(), package.clone(), selected.clone());
        action.connect_clicked(move |_| {
            let v = &package.variants[selected.get()];
            if v.source == "aur" && !v.installed && amethyst::missing(amethyst::Kind::Aur).is_none() {
                this.install_aur(&v.id, &package.name);
            } else {
                this.change_package(v.installed, &v.source, &v.id, &package.name);
            }
        });
    }
    page.append(&job_panel(store, &package.name));

    gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .child(&page)
        .build()
        .upcast()
}
