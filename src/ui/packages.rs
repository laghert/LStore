//! Pakiety `lpm`: wybór źródła, podgląd polecenia, dziennik pracy i strona pakietu.

use std::cell::Cell;
use std::rc::Rc;

use calcite::segmented::{Item as Segment, Segmented};
use calcite::ui::{Kind, monogram};
use gtk4::prelude::*;

use super::widgets::{column, label, line, paragraph, scrolled};
use super::{Store, background};
use crate::external;
use crate::lpm;

fn note(text: &str) -> gtk4::Label {
    let n = paragraph(text, "cl-dim");
    n.set_selectable(false);
    n
}

/// Dziennik trwającej albo ostatniej pracy `lpm`.
pub fn job_panel(store: &Rc<Store>, key: &str) -> gtk4::Box {
    let title = line("", "cl-name");
    let spinner = gtk4::Spinner::new();
    let cancel = gtk4::Button::builder()
        .label("Przerwij")
        .css_classes(["cl-btn"])
        .valign(gtk4::Align::Center)
        .build();
    let this = store.clone();
    cancel.connect_clicked(move |_| this.cancel_package());
    let top = gtk4::Box::builder().spacing(10).build();
    top.append(&spinner);
    top.append(&title);
    top.append(&cancel);
    let log = paragraph("", "cl-mono");
    let panel = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(8)
        .css_classes(["cl-card"])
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

pub fn source_title(source: &str) -> &str {
    match source {
        "system" => "System",
        "aur" => "AUR",
        "pacman" => "Pacman",
        "snap" => "Snap",
        "apt" => "apt",
        "dnf" => "dnf",
        other => other,
    }
}

/// Wybrany wariant pakietu: przycisk do nagłówka i karta z poleceniem.
pub struct VariantView {
    pub action: gtk4::Button,
    pub card: gtk4::Box,
    show: Rc<dyn Fn(usize)>,
}

impl VariantView {
    pub fn new(store: &Rc<Store>, package: Rc<lpm::Package>) -> Self {
        let facts = note("");
        let reason = paragraph("", "cl-warning");
        let command = paragraph("", "cl-mono");
        let card = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(8)
            .css_classes(["cl-card"])
            .build();
        card.append(&label("Co zostanie uruchomione", "cl-section"));
        card.append(&facts);
        card.append(&command);
        card.append(&reason);

        let action = calcite::ui::button("", Kind::Primary);
        action.add_css_class("big");
        let selected = Rc::new(Cell::new(package.preferred()));
        let show: Rc<dyn Fn(usize)> = {
            let (action, package, selected) = (action.clone(), package.clone(), selected.clone());
            Rc::new(move |index: usize| {
                selected.set(index);
                let v = &package.variants[index];
                let version = if v.version.is_empty() { "—" } else { &v.version };
                let size = if v.size_mb == 0 { String::new() } else { format!("  ·  {} MB", v.size_mb) };
                facts.set_text(&format!("{}  ·  {}  ·  wersja {version}{size}", source_title(&v.source), v.id));
                if v.source == "aur" && !v.installed && external::missing(external::Kind::Aur).is_none() {
                    action.set_label("Zainstaluj (AUR)");
                    action.set_sensitive(true);
                    reason.set_text("AUR to skrypty od użytkowników. Instaluje się w kontenerze Archa.");
                    reason.set_visible(true);
                    command.set_text(&format!("$ lpm aur {}", v.id));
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
                let (weak, selected) = (command.downgrade(), selected.clone());
                background(
                    move || lpm::plan(remove, &source, &id),
                    move |plan| {
                        let Some(command) = weak.upgrade().filter(|_| selected.get() == index) else {
                            return;
                        };
                        match plan {
                            Ok(plan) => command.set_text(&format!("$ {}", plan.commands.join("\n$ "))),
                            Err(e) => command.set_text(&e),
                        }
                    },
                );
            })
        };
        show(selected.get());
        {
            let (this, selected) = (store.clone(), selected.clone());
            action.connect_clicked(move |_| {
                let v = &package.variants[selected.get()];
                if v.source == "aur" && !v.installed && external::missing(external::Kind::Aur).is_none() {
                    this.install_aur(&v.id, &package.name);
                } else {
                    this.change_package(v.installed, &v.source, &v.id, &package.name);
                }
            });
        }
        Self { action, card, show }
    }

    pub fn show(&self, index: usize) {
        (self.show)(index);
    }
}

/// Przełącznik źródeł pod nagłówkiem.
pub fn source_picker(names: &[String], selected: usize, pick: impl Fn(usize) + 'static) -> gtk4::Box {
    let row = gtk4::Box::builder().spacing(12).build();
    let caption = label("Źródło", "cl-dim");
    caption.set_valign(gtk4::Align::Center);
    row.append(&caption);
    let bar = Segmented::new(32, 13.0);
    bar.set_items(names.iter().map(|n| Segment { label: n.clone(), tooltip: String::new() }).collect(), selected);
    row.append(&bar);
    let weak = bar.downgrade();
    bar.connect_picked(move |i| {
        if let Some(bar) = weak.upgrade() {
            bar.select(i);
        }
        pick(i);
    });
    row
}

/// Strona programu spoza Flathuba: ten sam układ, co strona aplikacji.
pub fn details(store: &Rc<Store>, name: &str) -> gtk4::Widget {
    let page = column();
    let Some(package) = store.package(name) else {
        page.append(&note("Tego pakietu nie ma już w wynikach. Wyszukaj go jeszcze raz."));
        return scrolled(&page).upcast();
    };
    let package = Rc::new(package);
    let view = Rc::new(VariantView::new(store, package.clone()));

    let header = gtk4::Box::builder().spacing(20).build();
    header.append(&monogram(&package.name, 96));
    let text = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(6)
        .valign(gtk4::Align::Center)
        .hexpand(true)
        .build();
    text.append(&line(&package.name, "cl-title"));
    text.append(&line(&package.summary, "cl-body"));
    header.append(&text);
    header.append(&view.action);
    page.append(&header);

    let names: Vec<String> = package.variants.iter().map(|v| source_title(&v.source).to_string()).collect();
    let chosen = view.clone();
    page.append(&source_picker(&names, package.preferred(), move |i| chosen.show(i)));
    page.append(&view.card);
    page.append(&job_panel(store, &package.name));
    page.append(&note("Pakiet spoza Flathuba nie działa w piaskownicy: ma takie same prawa jak reszta systemu."));

    scrolled(&page).upcast()
}
