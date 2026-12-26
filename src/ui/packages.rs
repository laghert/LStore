//! Wspólne klocki pakietów `lpm` (monogram, etykieta źródła, dziennik pracy) oraz strona pakietu.

use std::cell::Cell;
use std::rc::Rc;

use gtk4::prelude::*;

use super::widgets::{label, line, paragraph, scrolled, source_badge};
use super::{Store, background};
use crate::external;
use crate::lpm;

#[allow(dead_code)]
pub fn badge(source: &str) -> gtk4::Label {
    source_badge(source)
}

/// Kolorowa litera zamiast ikony, której pakiety nie mają.
pub fn monogram(name: &str, class: &str) -> gtk4::Label {
    let letter = name
        .chars()
        .next()
        .unwrap_or('?')
        .to_uppercase()
        .to_string();
    let tint = name
        .bytes()
        .fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b.into()))
        % 6;
    let lbl = gtk4::Label::new(Some(&letter));
    lbl.add_css_class("monogram");
    lbl.add_css_class(&format!("tint-{tint}"));
    lbl.add_css_class(class);
    lbl.set_halign(gtk4::Align::Center);
    lbl.set_valign(gtk4::Align::Center);
    lbl
}

fn note(text: &str) -> gtk4::Label {
    let n = paragraph(text, "dim");
    n.set_selectable(false);
    n
}

/// Dziennik trwającej albo ostatniej pracy `lpm`.
pub fn job_panel(store: &Rc<Store>, key: &str) -> gtk4::Box {
    let title = line("", "name");
    let spinner = gtk4::Spinner::new();
    let cancel = gtk4::Button::builder()
        .label("Przerwij")
        .css_classes(["pill"])
        .valign(gtk4::Align::Center)
        .build();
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

/// Strona jednego pakietu: wybór źródła, podgląd polecenia i instalacja/usuwanie.
pub fn details(store: &Rc<Store>, name: &str) -> gtk4::Widget {
    let page = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(18)
        .css_classes(["page"])
        .build();

    let back = gtk4::Button::builder()
        .css_classes(["link"])
        .halign(gtk4::Align::Start)
        .build();
    let back_inner = gtk4::Box::builder().spacing(6).build();
    back_inner.append(&gtk4::Image::from_icon_name("go-previous-symbolic"));
    back_inner.append(&gtk4::Label::new(Some(&store.back_label())));
    back.set_child(Some(&back_inner));
    let this = store.clone();
    back.connect_clicked(move |_| this.back());
    page.append(&back);

    let Some(package) = store.package(name) else {
        page.append(&note("Tego pakietu nie ma już w wynikach. Wyszukaj go jeszcze raz."));
        return scrolled(&page).upcast();
    };

    let split = gtk4::Box::builder().spacing(24).hexpand(true).build();

    let left = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(18)
        .hexpand(true)
        .build();

    let header = gtk4::Box::builder().spacing(20).build();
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
    left.append(&header);

    let chips = gtk4::Box::builder().spacing(8).build();
    left.append(&chips);

    let facts = note("");
    let reason = paragraph("", "warning");
    let command = paragraph("", "command");
    let card = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(8)
        .css_classes(["info-card"])
        .build();
    card.append(&label("Polecenie", "section-title"));
    card.append(&facts);
    card.append(&command);
    card.append(&reason);
    left.append(&card);
    left.append(&job_panel(store, &package.name));

    let right = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(12)
        .width_request(288)
        .valign(gtk4::Align::Start)
        .css_classes(["side-panel"])
        .build();
    let action = gtk4::Button::builder()
        .css_classes(["pill", "primary", "big"])
        .hexpand(true)
        .build();
    right.append(&action);

    let source_row = gtk4::Box::builder().spacing(12).css_classes(["panel-row"]).build();
    source_row.append(&label("Źródło", "dim"));
    let source_val = label("", "name");
    source_val.set_xalign(1.0);
    source_val.set_hexpand(true);
    source_row.append(&source_val);
    right.append(&source_row);

    let version_row = gtk4::Box::builder().spacing(12).css_classes(["panel-row"]).build();
    version_row.append(&label("Wersja", "dim"));
    let version_val = label("", "name");
    version_val.set_xalign(1.0);
    version_val.set_hexpand(true);
    version_row.append(&version_val);
    right.append(&version_row);

    let selected = Rc::new(Cell::new(package.preferred()));
    let package = Rc::new(package);
    let show: Rc<dyn Fn()> = {
        let (action, facts, reason, command) =
            (action.clone(), facts.clone(), reason.clone(), command.clone());
        let (source_val, version_val) = (source_val.clone(), version_val.clone());
        let (package, selected) = (package.clone(), selected.clone());
        Rc::new(move || {
            let v = &package.variants[selected.get()];
            source_val.set_text(&v.source);
            version_val.set_text(if v.version.is_empty() { "—" } else { &v.version });
            let size = if v.size_mb == 0 {
                String::new()
            } else {
                format!("  ·  {} MB", v.size_mb)
            };
            facts.set_text(&format!("{}  ·  wersja {}{size}", v.id, v.version));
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
            let (weak, selected, index) = (command.downgrade(), selected.clone(), selected.get());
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

    let mut group: Option<gtk4::ToggleButton> = None;
    for (i, variant) in package.variants.iter().enumerate() {
        let chip = gtk4::ToggleButton::builder()
            .label(&variant.source)
            .css_classes(["chip"])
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
            if v.source == "aur" && !v.installed && external::missing(external::Kind::Aur).is_none() {
                this.install_aur(&v.id, &package.name);
            } else {
                this.change_package(v.installed, &v.source, &v.id, &package.name);
            }
        });
    }

    split.append(&left);
    split.append(&right);
    page.append(&split);

    scrolled(&page).upcast()
}
