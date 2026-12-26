//! Wspólne klocki interfejsu LStore w stylu kierunku D.

use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{gdk, glib, pango};

use super::{ButtonState, Page, Store, background};
use crate::catalog::App;
use crate::online;

pub fn clear(container: &gtk4::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

pub fn column() -> gtk4::Box {
    gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(20)
        .css_classes(["page"])
        .build()
}

pub fn scrolled(child: &impl IsA<gtk4::Widget>) -> gtk4::ScrolledWindow {
    gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .vexpand(true)
        .child(child)
        .build()
}

pub fn icon(app: Option<&App>, size: i32) -> gtk4::Image {
    let image = gtk4::Image::builder()
        .pixel_size(size)
        .valign(gtk4::Align::Center)
        .build();
    set_icon(&image, app);
    image
}

pub fn set_icon(image: &gtk4::Image, app: Option<&App>) {
    match app.and_then(|a| a.icon.as_ref()) {
        Some(path) => image.set_from_file(Some(path)),
        None => image.set_icon_name(Some("application-x-executable")),
    }
}

pub fn label(text: &str, class: &str) -> gtk4::Label {
    let label = gtk4::Label::builder().label(text).xalign(0.0).build();
    if !class.is_empty() {
        label.add_css_class(class);
    }
    label
}

/// Jedna linijka, skracana wielokropkiem.
pub fn line(text: &str, class: &str) -> gtk4::Label {
    let label = label(text, class);
    label.set_ellipsize(pango::EllipsizeMode::End);
    label.set_width_chars(4);
    label.set_max_width_chars(1);
    label.set_hexpand(true);
    label
}

pub fn paragraph(text: &str, class: &str) -> gtk4::Label {
    let label = label(text, class);
    label.set_wrap(true);
    label.set_wrap_mode(pango::WrapMode::WordChar);
    label.set_selectable(true);
    label.set_focusable(false);
    label.set_max_width_chars(86);
    label
}

pub fn size_text(bytes: u64) -> String {
    if bytes == 0 {
        "—".into()
    } else {
        glib::format_size(bytes).to_string()
    }
}

pub fn source_badge(source: &str) -> gtk4::Label {
    let lower = source.to_ascii_lowercase();
    let badge = gtk4::Label::new(Some(source));
    badge.add_css_class("source");
    badge.add_css_class(&format!("source-{lower}"));
    badge.set_valign(gtk4::Align::Center);
    badge
}

pub fn status_view(icon_name: &str, title: &str, hint: &str) -> gtk4::Box {
    let out = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(12)
        .valign(gtk4::Align::Center)
        .halign(gtk4::Align::Center)
        .vexpand(true)
        .margin_top(48)
        .margin_bottom(48)
        .build();
    let image = gtk4::Image::builder()
        .icon_name(icon_name)
        .pixel_size(56)
        .css_classes(["dim"])
        .build();
    out.append(&image);
    let title_label = label(title, "title");
    title_label.set_xalign(0.5);
    out.append(&title_label);
    let hint_label = paragraph(hint, "dim");
    hint_label.set_selectable(false);
    hint_label.set_xalign(0.5);
    hint_label.set_justify(gtk4::Justification::Center);
    hint_label.set_max_width_chars(52);
    out.append(&hint_label);
    out
}

pub fn apply_state(button: &gtk4::Button, state: &ButtonState) {
    let (text, sensitive, primary) = match state {
        ButtonState::Get => ("Pobierz".to_string(), true, false),
        ButtonState::Open => ("Otwórz".to_string(), true, false),
        ButtonState::Update => ("Aktualizuj".to_string(), true, true),
        ButtonState::Busy(Some(p)) => (format!("{p}%"), false, false),
        ButtonState::Busy(None) => ("Czeka".to_string(), false, false),
    };
    button.set_label(&text);
    button.set_sensitive(sensitive);
    if primary && !button.has_css_class("on-hero") {
        button.add_css_class("primary");
    } else if !button.has_css_class("always-primary") {
        button.remove_css_class("primary");
    }
}

/// Przycisk Pobierz / Otwórz / Aktualizuj, który sam nadąża za stanem.
pub fn action_button(store: &Rc<Store>, id: &str) -> gtk4::Button {
    let button = gtk4::Button::builder()
        .css_classes(["pill"])
        .valign(gtk4::Align::Center)
        .build();
    apply_state(&button, &store.button_state(id));
    let (this, owned) = (store.clone(), id.to_string());
    button.connect_clicked(move |_| this.activate(&owned));
    let (weak, owned) = (button.downgrade(), id.to_string());
    store.watchers.borrow_mut().push(Box::new(move |s| match weak.upgrade() {
        Some(b) => {
            apply_state(&b, &s.button_state(&owned));
            true
        }
        None => false,
    }));
    button
}

/// Wiersz aplikacji z opcjonalnym numerem (lista „Często wybierane” w kierunku D).
pub fn ranked_row(store: &Rc<Store>, app: &App, rank: Option<usize>) -> gtk4::Box {
    let inner = gtk4::Box::builder().spacing(14).build();
    if let Some(n) = rank {
        let num = label(&n.to_string(), "rank-num");
        num.set_valign(gtk4::Align::Center);
        num.set_xalign(0.0);
        inner.append(&num);
    }
    inner.append(&icon(Some(app), 48));
    let text = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(2)
        .valign(gtk4::Align::Center)
        .hexpand(true)
        .build();
    text.append(&line(&app.name, "name"));
    text.append(&line(&app.summary, "dim"));
    inner.append(&text);

    let open = gtk4::Button::builder()
        .child(&inner)
        .hexpand(true)
        .css_classes(["row-open"])
        .build();
    let (this, id) = (store.clone(), app.id.clone());
    open.connect_clicked(move |_| this.open(Page::Details(id.clone())));

    let row = gtk4::Box::builder().spacing(8).css_classes(["ranked-row"]).build();
    row.append(&open);
    row.append(&action_button(store, &app.id));
    row
}

/// Pasek postępu z anulowaniem, widoczny tylko w trakcie pracy nad tą aplikacją.
pub fn progress_panel(store: &Rc<Store>, id: &str) -> gtk4::Box {
    let status_label = line("", "dim");
    let cancel = gtk4::Button::builder()
        .label("Anuluj")
        .css_classes(["pill"])
        .valign(gtk4::Align::Center)
        .build();
    let (this, owned) = (store.clone(), id.to_string());
    cancel.connect_clicked(move |_| this.cancel(&owned));
    let top = gtk4::Box::builder().spacing(10).build();
    top.append(&status_label);
    top.append(&cancel);
    let bar = gtk4::ProgressBar::new();
    let panel = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(8)
        .build();
    panel.append(&top);
    panel.append(&bar);

    let (weak, owned) = (panel.downgrade(), id.to_string());
    let update = move |s: &Store| {
        let Some(panel) = weak.upgrade() else { return false };
        let tasks = s.tasks.borrow();
        let task = tasks.iter().find(|(_, t)| t.ids.contains(&owned)).map(|(_, t)| t);
        panel.set_visible(task.is_some());
        if let Some(task) = task {
            status_label.set_text(&task.status);
            bar.set_fraction(task.fraction);
        }
        true
    };
    update(store);
    store.watchers.borrow_mut().push(Box::new(update));
    panel
}

/// Całe pole otwiera stronę aplikacji; kliknięcie w przycisk wewnątrz działa po swojemu.
pub fn clickable_card(widget: &impl IsA<gtk4::Widget>, store: &Rc<Store>, id: &str) {
    let click = gtk4::GestureClick::new();
    let (this, id) = (store.clone(), id.to_string());
    click.connect_released(move |gesture, _, x, y| {
        let on_button = gesture
            .widget()
            .and_then(|w| w.pick(x, y, gtk4::PickFlags::DEFAULT).map(|t| (w, t)))
            .is_some_and(|(w, mut target)| loop {
                if target.is::<gtk4::Button>() {
                    break true;
                }
                match target.parent() {
                    Some(parent) if parent != w => target = parent,
                    _ => break false,
                }
            });
        if !on_button {
            this.open(Page::Details(id.clone()));
        }
    });
    widget.add_controller(click);
    widget.set_cursor_from_name(Some("pointer"));
}

/// Obrazek z sieci o stałym miejscu na ekranie, więc po wczytaniu nic nie przeskakuje.
pub fn remote_picture(url: &str, width: i32, height: i32) -> gtk4::Overlay {
    let picture = gtk4::Picture::builder()
        .content_fit(gtk4::ContentFit::Cover)
        .can_shrink(true)
        .build();
    let frame = gtk4::Overlay::builder()
        .css_classes(["shot"])
        .overflow(gtk4::Overflow::Hidden)
        .build();
    frame.set_child(Some(
        &gtk4::Box::builder()
            .width_request(width)
            .height_request(height)
            .hexpand(true)
            .build(),
    ));
    frame.add_overlay(&picture);
    let (url, weak) = (url.to_string(), picture.downgrade());
    background(
        move || online::image(&url).and_then(|p| gdk::Texture::from_filename(p).ok()),
        move |texture| {
            if let (Some(picture), Some(texture)) = (weak.upgrade(), texture) {
                picture.set_paintable(Some(&texture));
                calcite::motion::fade_in(&picture);
            }
        },
    );
    frame
}

/// Pasek offline, gdy katalog jest wczytany bez sieci.
pub fn offline_banner() -> gtk4::Box {
    let row = gtk4::Box::builder()
        .spacing(12)
        .css_classes(["offline-banner"])
        .build();
    row.append(&gtk4::Image::from_icon_name("network-offline-symbolic"));
    let text = line(
        "Brak połączenia z siecią. Przeglądanie lokalnego katalogu i zainstalowanych działa normalnie.",
        "",
    );
    row.append(&text);
    row
}
