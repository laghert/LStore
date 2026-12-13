use gtk4::prelude::*;
use gtk4::{Align, Box, Button, GestureClick, Label, Orientation, Overlay, Picture};

use crate::image_loader::get_global_image_cache;
use crate::installer;
use crate::models::AppSummary;

/// Karta aplikacji do FlowBoxa: ikona 64px, nazwa, wykonawca/summary,
/// meta (ocena / pobrania), badge stanu instalacji i przycisk akcji.
pub fn create_app_card<FSelect, FInstall>(
    app: AppSummary,
    on_select: FSelect,
    on_install: FInstall,
) -> Box
where
    FSelect: Fn(AppSummary) + 'static,
    FInstall: Fn(&AppSummary) + 'static,
{
    let card = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(4)
        .css_classes(["app-card"])
        .valign(Align::Fill)
        .vexpand(true)
        .build();

    let clickable_area = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(6)
        .hexpand(true)
        .vexpand(true)
        .build();
    clickable_area.set_cursor_from_name(Some("pointer"));

    // 1. Ikona 64px w squircle z monogramem jako fallbackiem
    let icon_overlay = Overlay::builder()
        .width_request(64)
        .height_request(64)
        .valign(Align::Start)
        .halign(Align::Start)
        .css_classes(["icon-squircle"])
        .build();

    let first_char = app.name.chars().next().unwrap_or('A').to_uppercase().to_string();
    let monogram_label = Label::builder()
        .label(&first_char)
        .css_classes(["icon-monogram"])
        .halign(Align::Center)
        .valign(Align::Center)
        .build();

    let icon_pic = Picture::builder()
        .can_shrink(true)
        .content_fit(gtk4::ContentFit::Cover)
        .width_request(64)
        .height_request(64)
        .css_classes(["icon-squircle"])
        .build();

    icon_overlay.set_child(Some(&monogram_label));
    icon_overlay.add_overlay(&icon_pic);

    get_global_image_cache().register_app_icon(&app.id, &app.icon_url);
    let icon_weak = icon_pic.downgrade();
    get_global_image_cache().load_async(app.icon_url.clone(), move |texture_opt| {
        if let Some(pic) = icon_weak.upgrade() {
            if let Some(tex) = texture_opt {
                pic.set_paintable(Some(&tex));
            }
        }
    });

    // 2. Tytuł + badge stanu instalacji / weryfikacji
    let title_row = Box::builder()
        .orientation(Orientation::Horizontal)
        .spacing(8)
        .valign(Align::Center)
        .build();

    let title_label = Label::builder()
        .label(&app.name)
        .halign(Align::Start)
        .hexpand(true)
        .css_classes(["app-card-title"])
        .ellipsize(gtk4::pango::EllipsizeMode::End)
        .max_width_chars(18)
        .build();
    title_row.append(&title_label);

    let installed = installer::is_app_installed(&app.id, app.platform);
    if installed {
        let badge = Label::builder()
            .label("Zainstalowane")
            .css_classes(["badge-installed"])
            .valign(Align::Center)
            .build();
        title_row.append(&badge);
    } else if app.verified {
        let verified_badge = Label::builder()
            .label("✓")
            .css_classes(["badge-verified"])
            .tooltip_text("Zweryfikowany wydawca")
            .valign(Align::Center)
            .build();
        title_row.append(&verified_badge);
    }

    let dev_label = Label::builder()
        .label(&app.developer)
        .halign(Align::Start)
        .css_classes(["app-card-dev"])
        .ellipsize(gtk4::pango::EllipsizeMode::End)
        .max_width_chars(24)
        .build();

    let summary_label = Label::builder()
        .label(&app.summary)
        .halign(Align::Start)
        .css_classes(["app-card-summary"])
        .ellipsize(gtk4::pango::EllipsizeMode::End)
        .max_width_chars(30)
        .lines(1)
        .build();

    clickable_area.append(&icon_overlay);
    clickable_area.append(&title_row);
    clickable_area.append(&dev_label);
    clickable_area.append(&summary_label);

    let gesture = GestureClick::new();
    let app_clone = app.clone();
    gesture.connect_released(move |_, _, _, _| {
        on_select(app_clone.clone());
    });
    clickable_area.add_controller(gesture);

    card.append(&clickable_area);

    // 3. Dolny rząd: meta (ocena, pobrania) + przycisk akcji
    let meta_row = Box::builder()
        .orientation(Orientation::Horizontal)
        .spacing(8)
        .valign(Align::End)
        .hexpand(true)
        .vexpand(true)
        .build();

    let meta_labels = Box::builder()
        .orientation(Orientation::Horizontal)
        .spacing(8)
        .valign(Align::Center)
        .hexpand(true)
        .build();

    if let Some(rating) = app.rating {
        let stars_label = Label::builder()
            .label(format!("★ {:.1}", rating))
            .css_classes(["review-stars"])
            .build();
        meta_labels.append(&stars_label);
    }

    if let Some(installs) = &app.installs_display {
        if !installs.contains('<') && !installs.contains("img") {
            let installs_lbl = Label::builder()
                .label(installs)
                .css_classes(["app-card-dev"])
                .ellipsize(gtk4::pango::EllipsizeMode::End)
                .max_width_chars(14)
                .build();
            meta_labels.append(&installs_lbl);
        }
    }
    meta_row.append(&meta_labels);

    let get_btn = Button::builder()
        .label(if installed { "Otwórz" } else { "Instaluj" })
        .css_classes(if installed { vec!["btn-open"] } else { vec!["btn-get"] })
        .valign(Align::Center)
        .build();
    get_btn.set_cursor_from_name(Some("pointer"));
    crate::ui::register_install_button(&app.id, &get_btn);

    let app_for_btn = app.clone();
    get_btn.connect_clicked(move |btn| {
        if installer::is_app_installed(&app_for_btn.id, app_for_btn.platform) {
            let _ = installer::run_flatpak(&app_for_btn.id);
        } else {
            btn.set_label("Instalowanie…");
            btn.set_sensitive(false);
            on_install(&app_for_btn);
        }
    });
    meta_row.append(&get_btn);

    card.append(&meta_row);

    card
}
