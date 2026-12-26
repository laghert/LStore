//! Klocki używane na wielu stronach.

use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{gdk, pango};

use super::{ButtonState, Page, Store, background};
use crate::catalog::App;
use crate::online;

pub fn icon(app: Option<&App>, size: i32) -> gtk4::Image {
    let image = gtk4::Image::builder().pixel_size(size).valign(gtk4::Align::Center).build();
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
    label.set_width_chars(8);
    label.set_max_width_chars(1);
    label.set_hexpand(true);
    label
}

pub fn paragraph(text: &str, class: &str) -> gtk4::Label {
    let label = label(text, class);
    label.set_wrap(true);
    label.set_wrap_mode(pango::WrapMode::WordChar);
    label.set_selectable(true);
    // Zaznaczalny tekst nie może przejmować fokusu przy otwieraniu strony.
    label.set_focusable(false);
    label.set_max_width_chars(90);
    label
}

pub fn apply_state(button: &gtk4::Button, state: &ButtonState) {
    let (text, sensitive) = match state {
        ButtonState::Get => ("Pobierz".to_string(), true),
        ButtonState::Open => ("Otwórz".to_string(), true),
        ButtonState::Update => ("Aktualizuj".to_string(), true),
        ButtonState::Busy(Some(p)) => (format!("{p}%"), false),
        ButtonState::Busy(None) => ("Czeka".to_string(), false),
    };
    button.set_label(&text);
    button.set_sensitive(sensitive);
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

/// Wiersz aplikacji: kliknięcie otwiera stronę, przycisk działa od razu.
pub fn app_row(store: &Rc<Store>, app: &App) -> gtk4::Box {
    let text = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(3)
        .valign(gtk4::Align::Center)
        .hexpand(true)
        .build();
    text.append(&line(&app.name, "name"));
    text.append(&line(&app.summary, "dim"));
    let inner = gtk4::Box::builder().spacing(13).build();
    inner.append(&icon(Some(app), 52));
    inner.append(&text);
    let open = gtk4::Button::builder().child(&inner).hexpand(true).css_classes(["row-open"]).build();
    let (this, id) = (store.clone(), app.id.clone());
    open.connect_clicked(move |_| this.open(Page::Details(id.clone())));
    let row = gtk4::Box::builder().spacing(8).build();
    row.append(&open);
    row.append(&action_button(store, &app.id));
    row
}

/// Obrazek z sieci o stałym miejscu na ekranie, więc po wczytaniu nic nie przeskakuje.
pub fn remote_picture(url: &str, width: i32, height: i32) -> gtk4::Overlay {
    let picture = gtk4::Picture::builder()
        .content_fit(gtk4::ContentFit::Cover)
        .can_shrink(true)
        .build();
    // Nakładka nie bierze udziału w mierzeniu: duży plik nie rozepchnie układu.
    let frame = gtk4::Overlay::builder()
        .css_classes(["shot"])
        .overflow(gtk4::Overflow::Hidden)
        .build();
    frame.set_child(Some(&gtk4::Box::builder().width_request(width).height_request(height).build()));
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
