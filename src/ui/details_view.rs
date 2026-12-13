use gtk4::prelude::*;
use gtk4::{
    Align, Box, Button, GestureClick, Image, Label, Orientation, Overlay, Picture, ProgressBar,
    Revealer, RevealerTransitionType, ScrolledWindow, Spinner,
};
use libadwaita as adw;
use adw::prelude::*;
use std::cell::{Cell, RefCell};

type LightboxStepCell = RefCell<Option<Rc<dyn Fn(isize)>>>;
use std::rc::Rc;

use crate::image_loader::get_global_image_cache;
use crate::models::{AppDetails, AppSummary};

pub struct DetailsViewHandle {
    pub root_widget: Overlay,
    dynamic_container: Box,
    loading_box: Box,
    lightbox_layer: Box,
    lightbox_step_fn: LightboxStepCell,
    progress_revealer: Revealer,
    progress_bar: ProgressBar,
    progress_label: Label,
    row_version: adw::ActionRow,
    row_download_size: adw::ActionRow,
    row_installed_size: adw::ActionRow,
    row_license: adw::ActionRow,
    row_category: adw::ActionRow,
    row_age: adw::ActionRow,
    row_downloads: adw::ActionRow,
    row_homepage: adw::ActionRow,
    summary: AppSummary,
    on_install: Rc<dyn Fn(&AppSummary)>,
    on_select_app: Rc<dyn Fn(AppSummary)>,
}

pub fn create_details_view<FBack, FSearchDev>(
    summary: AppSummary,
    _on_back: FBack,
    on_search_dev: FSearchDev,
    on_install: Rc<dyn Fn(&AppSummary)>,
    on_select_app: Rc<dyn Fn(AppSummary)>,
) -> Rc<DetailsViewHandle>
where
    FBack: Fn() + 'static,
    FSearchDev: Fn(String) + 'static,
{
    let root_overlay = Overlay::builder()
        .hexpand(true)
        .vexpand(true)
        .build();

    let scroll = ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .vscrollbar_policy(gtk4::PolicyType::Automatic)
        .propagate_natural_width(false)
        .hexpand(true)
        .vexpand(true)
        .build();

    let root = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(20)
        .css_classes(["details-container"])
        .build();

    // Warstwa na pełnoekranowy Lightbox zrzutów ekranu
    let lightbox_layer = Box::builder()
        .orientation(Orientation::Vertical)
        .hexpand(true)
        .vexpand(true)
        .visible(false)
        .build();

    // 1. Hero: ikona 96px, tytuł, wykonawca, ulubione, przycisk Instaluj
    let hero_box = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(16)
        .css_classes(["details-hero-box"])
        .build();

    let header_row = Box::builder()
        .orientation(Orientation::Horizontal)
        .spacing(24)
        .build();

    let icon_overlay = Overlay::builder()
        .width_request(96)
        .height_request(96)
        .valign(Align::Center)
        .halign(Align::Start)
        .css_classes(["hero-icon-squircle"])
        .build();

    let first_char = summary.name.chars().next().unwrap_or('A').to_uppercase().to_string();
    let monogram_label = Label::builder()
        .label(&first_char)
        .css_classes(["hero-icon-monogram"])
        .halign(Align::Center)
        .valign(Align::Center)
        .build();

    let icon_pic = Picture::builder()
        .can_shrink(true)
        .content_fit(gtk4::ContentFit::Cover)
        .width_request(96)
        .height_request(96)
        .css_classes(["hero-icon-squircle"])
        .build();

    icon_overlay.set_child(Some(&monogram_label));
    icon_overlay.add_overlay(&icon_pic);

    get_global_image_cache().register_app_icon(&summary.id, &summary.icon_url);
    let icon_weak = icon_pic.downgrade();
    get_global_image_cache().load_async(summary.icon_url.clone(), move |texture_opt| {
        if let Some(pic) = icon_weak.upgrade() {
            if let Some(tex) = texture_opt {
                pic.set_paintable(Some(&tex));
            }
        }
    });

    let titles_box = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(6)
        .hexpand(true)
        .valign(Align::Center)
        .build();

    let title_badge_row = Box::builder()
        .orientation(Orientation::Horizontal)
        .spacing(12)
        .build();

    let title_lbl = Label::builder()
        .label(&summary.name)
        .halign(Align::Start)
        .hexpand(true)
        .css_classes(["details-hero-title"])
        .wrap(true)
        .wrap_mode(gtk4::pango::WrapMode::WordChar)
        .max_width_chars(36)
        .build();

    let badge_lbl = Label::builder()
        .label(summary.platform.badge_name())
        .css_classes([summary.platform.css_class()])
        .valign(Align::Center)
        .build();

    title_badge_row.append(&title_lbl);
    title_badge_row.append(&badge_lbl);

    let dev_row = Box::builder()
        .orientation(Orientation::Horizontal)
        .spacing(8)
        .valign(Align::Center)
        .build();

    let dev_btn = Button::builder()
        .label(format!("{} ›", summary.developer))
        .halign(Align::Start)
        .css_classes(["btn-dev-link"])
        .tooltip_text("Kliknij, aby zobaczyć więcej aplikacji tego wydawcy")
        .build();
    dev_btn.set_cursor_from_name(Some("pointer"));

    let dev_name_for_search = summary.developer.clone();
    let on_search_for_btn = Rc::new(on_search_dev);
    dev_btn.connect_clicked(move |_| {
        on_search_for_btn(dev_name_for_search.clone());
    });
    dev_row.append(&dev_btn);

    if summary.verified {
        let ver_badge = Label::builder()
            .label("✓ Zweryfikowany")
            .css_classes(["badge-verified"])
            .tooltip_text("Zweryfikowany wydawca oprogramowania")
            .valign(Align::Center)
            .build();
        dev_row.append(&ver_badge);
    }

    titles_box.append(&title_badge_row);
    titles_box.append(&dev_row);

    // Akcje w hero: ulubione + Instaluj (stany Instaluj/Otwórz zarządza rejestr w ui::mod)
    let hero_actions_box = Box::builder()
        .orientation(Orientation::Horizontal)
        .spacing(10)
        .valign(Align::Center)
        .build();

    let is_installed = crate::installer::is_app_installed(&summary.id, summary.platform);

    let is_fav = crate::models::is_favorite(&summary.id);
    let fav_hero_btn = Button::builder()
        .label(if is_fav { "♥" } else { "♡" })
        .css_classes(if is_fav {
            vec!["btn-fav-heart-hero", "active"]
        } else {
            vec!["btn-fav-heart-hero"]
        })
        .valign(Align::Center)
        .tooltip_text(if is_fav {
            "Usuń z ulubionych"
        } else {
            "Dodaj do ulubionych"
        })
        .build();
    fav_hero_btn.set_cursor_from_name(Some("pointer"));

    let summary_for_fav = summary.clone();
    fav_hero_btn.connect_clicked(move |btn| {
        let now_fav = crate::models::toggle_favorite(&summary_for_fav);
        if now_fav {
            btn.set_label("♥");
            btn.add_css_class("active");
            btn.set_tooltip_text(Some("Usuń z ulubionych"));
            crate::ui::show_toast(&format!("Dodano „{}” do ulubionych", summary_for_fav.name));
        } else {
            btn.set_label("♡");
            btn.remove_css_class("active");
            btn.set_tooltip_text(Some("Dodaj do ulubionych"));
            crate::ui::show_toast(&format!("Usunięto „{}” z ulubionych", summary_for_fav.name));
        }
    });

    let hero_btn_label = if is_installed { "Otwórz" } else { "Instaluj" };
    let hero_btn_class = if is_installed { "btn-open" } else { "btn-get-hero" };

    let get_hero_btn = Button::builder()
        .label(hero_btn_label)
        .css_classes([hero_btn_class])
        .valign(Align::Center)
        .build();
    get_hero_btn.set_cursor_from_name(Some("pointer"));
    crate::ui::register_install_button(&summary.id, &get_hero_btn);

    let summary_for_install = summary.clone();
    let on_install_hero = on_install.clone();
    get_hero_btn.connect_clicked(move |btn| {
        if crate::installer::is_app_installed(&summary_for_install.id, summary_for_install.platform) {
            let _ = crate::installer::run_flatpak(&summary_for_install.id);
        } else {
            btn.set_label("Instalowanie…");
            btn.set_sensitive(false);
            on_install_hero(&summary_for_install);
        }
    });

    hero_actions_box.append(&fav_hero_btn);
    hero_actions_box.append(&get_hero_btn);

    header_row.append(&icon_overlay);
    header_row.append(&titles_box);
    header_row.append(&hero_actions_box);
    hero_box.append(&header_row);

    // Rząd metryk (Ocena, Pobrania, Rozmiar, Kategoria)
    let metrics_row = Box::builder()
        .orientation(Orientation::Horizontal)
        .spacing(14)
        .halign(Align::Start)
        .css_classes(["metrics-box"])
        .build();

    let (col_rating, _) = create_metric_column(
        "OCENA",
        &summary.rating.map(|r| format!("{:.1} ★", r)).unwrap_or_else(|| "—".to_string()),
        summary.rating_count.as_deref().unwrap_or("Opinie"),
    );
    let (col_downloads, _) = create_metric_column(
        "POBRANIA",
        summary.installs_display.as_deref().unwrap_or("—"),
        "Instalacje",
    );
    let (col_cat, _) = create_metric_column(
        "KATEGORIA",
        summary.category.as_deref().unwrap_or("—"),
        "Dystrybucja",
    );
    let (col_arch, _) = create_metric_column(
        "ARCHITEKTURA",
        if summary.supports_arm64 { "ARM64 + x86_64" } else { "x86_64" },
        "Kompatybilność",
    );

    metrics_row.append(&col_rating);
    metrics_row.append(&col_downloads);
    metrics_row.append(&col_cat);
    metrics_row.append(&col_arch);
    hero_box.append(&metrics_row);

    // Pasek postępu zadania dla tej aplikacji (widoczny, gdy trwa instalacja/aktualizacja)
    let progress_revealer = Revealer::builder()
        .transition_type(RevealerTransitionType::SlideDown)
        .transition_duration(240)
        .reveal_child(false)
        .build();
    let progress_box = Box::builder().orientation(Orientation::Vertical).spacing(4).build();
    let progress_label = Label::builder()
        .halign(Align::Start)
        .css_classes(["app-card-dev"])
        .ellipsize(gtk4::pango::EllipsizeMode::End)
        .build();
    let progress_bar = ProgressBar::builder()
        .fraction(0.0)
        .css_classes(["shelf-progressbar"])
        .build();
    progress_box.append(&progress_label);
    progress_box.append(&progress_bar);
    progress_revealer.set_child(Some(&progress_box));
    hero_box.append(&progress_revealer);

    root.append(&hero_box);

    // 2. Metadane aplikacji w AdwActionRow
    let meta_group = adw::PreferencesGroup::builder()
        .title("Informacje o pakiecie")
        .description("Dane z katalogu Flathub")
        .css_classes(["details-meta-group"])
        .build();

    let make_row = |title: &str| {
        adw::ActionRow::builder()
            .title(title)
            .subtitle("—")
            .css_classes(["details-meta-row"])
            .build()
    };
    let row_version = make_row("Wersja");
    let row_download_size = make_row("Rozmiar pobierania");
    let row_installed_size = make_row("Rozmiar po instalacji");
    let row_license = make_row("Licencja");
    let row_category = make_row("Kategoria");
    let row_age = make_row("Klasyfikacja wiekowa");
    let row_downloads = make_row("Liczba pobrań");
    let row_homepage = make_row("Strona projektu");

    meta_group.add(&row_version);
    meta_group.add(&row_download_size);
    meta_group.add(&row_installed_size);
    meta_group.add(&row_license);
    meta_group.add(&row_category);
    meta_group.add(&row_age);
    meta_group.add(&row_downloads);
    meta_group.add(&row_homepage);
    root.append(&meta_group);

    // 3. Sekcja ładowania oraz kontener dynamiczny
    let loading_box = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(12)
        .halign(Align::Center)
        .margin_top(36)
        .margin_bottom(24)
        .build();

    let spinner = Spinner::builder()
        .spinning(true)
        .width_request(42)
        .height_request(42)
        .build();

    let loading_lbl = Label::builder()
        .label("Pobieranie zrzutów ekranu i opinii...")
        .css_classes(["app-card-dev"])
        .build();

    loading_box.append(&spinner);
    loading_box.append(&loading_lbl);
    root.append(&loading_box);

    let dynamic_container = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(20)
        .build();
    root.append(&dynamic_container);

    scroll.set_child(Some(&root));
    root_overlay.set_child(Some(&scroll));
    root_overlay.add_overlay(&lightbox_layer);

    Rc::new(DetailsViewHandle {
        root_widget: root_overlay,
        dynamic_container,
        loading_box,
        lightbox_layer,
        lightbox_step_fn: RefCell::new(None),
        progress_revealer,
        progress_bar,
        progress_label,
        row_version,
        row_download_size,
        row_installed_size,
        row_license,
        row_category,
        row_age,
        row_downloads,
        row_homepage,
        summary,
        on_install,
        on_select_app,
    })
}

impl DetailsViewHandle {
    pub fn close_lightbox_if_open(&self) -> bool {
        if self.lightbox_layer.is_visible() {
            *self.lightbox_step_fn.borrow_mut() = None;
            while let Some(child) = self.lightbox_layer.first_child() {
                self.lightbox_layer.remove(&child);
            }
            self.lightbox_layer.set_visible(false);
            true
        } else {
            false
        }
    }

    pub fn step_lightbox(&self, delta: isize) -> bool {
        if self.lightbox_layer.is_visible() {
            let step_fn_opt = self.lightbox_step_fn.borrow().clone();
            if let Some(f) = step_fn_opt {
                f(delta);
                return true;
            }
        }
        false
    }

    pub fn summary(&self) -> &AppSummary {
        &self.summary
    }

    /// Aktualizuje pasek postępu zadania dla tej aplikacji.
    /// `None` ukrywa pasek (brak aktywnego zadania).
    pub fn set_task_progress(&self, fraction: Option<f64>, text: &str) {
        match fraction {
            Some(f) => {
                self.progress_label.set_label(text);
                self.progress_bar.set_fraction(f.clamp(0.0, 1.0));
                self.progress_revealer.set_reveal_child(true);
            }
            None => {
                self.progress_revealer.set_reveal_child(false);
            }
        }
    }

    pub fn populate_details(self: &Rc<Self>, details: AppDetails) {
        self.loading_box.set_visible(false);

        let set_row = |row: &adw::ActionRow, value: Option<&String>| {
            if let Some(v) = value {
                if !v.trim().is_empty() {
                    row.set_subtitle(v);
                }
            }
        };
        set_row(&self.row_version, details.version.as_ref());
        set_row(&self.row_download_size, details.download_size.as_ref());
        set_row(&self.row_installed_size, details.installed_size.as_ref());
        set_row(&self.row_license, details.license.as_ref());
        set_row(&self.row_category, details.category.as_ref());
        set_row(&self.row_age, details.age_rating.as_ref());
        if let Some(ref inst) = details.summary.installs_display {
            if !inst.contains('<') && !inst.contains("img") {
                self.row_downloads.set_subtitle(inst);
            }
        }
        if let Some(ref hp) = details.homepage_url {
            self.row_homepage.set_subtitle(hp);
            let link_btn = gtk4::LinkButton::builder()
                .uri(hp)
                .label("Otwórz")
                .css_classes(["flat"])
                .build();
            link_btn.set_halign(gtk4::Align::End);
            link_btn.set_valign(gtk4::Align::Center);
            self.row_homepage.add_suffix(&link_btn);
        }

        while let Some(child) = self.dynamic_container.first_child() {
            self.dynamic_container.remove(&child);
        }

        let revealer = Revealer::builder()
            .transition_type(RevealerTransitionType::Crossfade)
            .transition_duration(280)
            .reveal_child(false)
            .build();

        let inner_box = Box::builder()
            .orientation(Orientation::Vertical)
            .spacing(20)
            .build();

        // 4. Galeria zrzutów ekranu z przyciskami przewijania i podglądem pełnoekranowym
        if !details.screenshots.is_empty() {
            let scr_header_row = Box::builder()
                .orientation(Orientation::Horizontal)
                .spacing(12)
                .valign(Align::Center)
                .build();

            let scr_title = Label::builder()
                .label("Podgląd i zrzuty ekranu")
                .halign(Align::Start)
                .hexpand(true)
                .css_classes(["section-title"])
                .build();

            let hint_lbl = Label::builder()
                .label("Kliknij obrazek, aby powiększyć")
                .css_classes(["app-card-dev"])
                .valign(Align::Center)
                .build();

            let nav_prev_btn = Button::builder()
                .label("‹")
                .css_classes(["carousel-arrow-btn"])
                .tooltip_text("Przewiń w lewo")
                .valign(Align::Center)
                .build();
            nav_prev_btn.set_cursor_from_name(Some("pointer"));

            let nav_next_btn = Button::builder()
                .label("›")
                .css_classes(["carousel-arrow-btn"])
                .tooltip_text("Przewiń w prawo")
                .valign(Align::Center)
                .build();
            nav_next_btn.set_cursor_from_name(Some("pointer"));

            scr_header_row.append(&scr_title);
            scr_header_row.append(&hint_lbl);
            scr_header_row.append(&nav_prev_btn);
            scr_header_row.append(&nav_next_btn);
            inner_box.append(&scr_header_row);

            let scr_scroll = ScrolledWindow::builder()
                .hscrollbar_policy(gtk4::PolicyType::Automatic)
                .vscrollbar_policy(gtk4::PolicyType::Never)
                .propagate_natural_width(false)
                .propagate_natural_height(true)
                .min_content_height(290)
                .hexpand(true)
                .build();

            let scroll_left_weak = scr_scroll.downgrade();
            nav_prev_btn.connect_clicked(move |_| {
                if let Some(sc) = scroll_left_weak.upgrade() {
                    animate_horizontal_scroll(&sc, -360.0);
                }
            });

            let scroll_right_weak = scr_scroll.downgrade();
            nav_next_btn.connect_clicked(move |_| {
                if let Some(sc) = scroll_right_weak.upgrade() {
                    animate_horizontal_scroll(&sc, 360.0);
                }
            });

            let scr_box = Box::builder()
                .orientation(Orientation::Horizontal)
                .spacing(6)
                .build();

            let all_screenshots = Rc::new(details.screenshots.clone());

            for (idx, scr_url) in details.screenshots.iter().enumerate() {
                let item_overlay = Overlay::builder()
                    .css_classes(["screenshot-clickable-wrapper"])
                    .valign(Align::Center)
                    .build();
                item_overlay.set_cursor_from_name(Some("pointer"));

                let pic = Picture::builder()
                    .can_shrink(true)
                    .content_fit(gtk4::ContentFit::Cover)
                    .width_request(160)
                    .height_request(280)
                    .css_classes(["screenshot-card-frame"])
                    .build();

                let zoom_badge = Label::builder()
                    .label("Powiększ")
                    .halign(Align::End)
                    .valign(Align::End)
                    .css_classes(["screenshot-zoom-badge"])
                    .build();
                zoom_badge.set_can_target(false);

                item_overlay.set_child(Some(&pic));
                item_overlay.add_overlay(&zoom_badge);

                let pic_weak = pic.downgrade();
                get_global_image_cache().load_async(scr_url.clone(), move |texture_opt| {
                    if let Some(p) = pic_weak.upgrade() {
                        if let Some(tex) = texture_opt {
                            let w = tex.intrinsic_width() as f64;
                            let h = tex.intrinsic_height() as f64;
                            if h > 0.0 {
                                let aspect = w / h;
                                let target_h = 280.0;
                                let target_w = (target_h * aspect).round().clamp(140.0, 520.0) as i32;
                                p.set_size_request(target_w, target_h as i32);
                            }
                            p.set_paintable(Some(&tex));
                        }
                    }
                });

                let gesture = GestureClick::new();
                let handle_clone = self.clone();
                let scr_list_clone = all_screenshots.clone();
                gesture.connect_released(move |_, _, _, _| {
                    handle_clone.open_screenshot_lightbox(scr_list_clone.clone(), idx);
                });
                item_overlay.add_controller(gesture);

                scr_box.append(&item_overlay);
            }

            scr_scroll.set_child(Some(&scr_box));
            inner_box.append(&scr_scroll);
        }

        // 4b. KARTA "CO NOWEGO"
        if let Some(ref notes) = details.release_notes {
            if !notes.trim().is_empty() {
                let whats_new_card = Box::builder()
                    .orientation(Orientation::Vertical)
                    .spacing(10)
                    .css_classes(["whats-new-card"])
                    .build();

                let wn_top = Box::builder()
                    .orientation(Orientation::Horizontal)
                    .spacing(12)
                    .valign(Align::Center)
                    .build();

                let wn_title = Label::builder()
                    .label("Co nowego")
                    .halign(Align::Start)
                    .css_classes(["compat-hero-title"])
                    .build();

                let ver_str = details
                    .version
                    .as_deref()
                    .map(|v| format!("Wersja {}", v))
                    .unwrap_or_else(|| "Najnowsze wydanie".to_string());

                let ver_pill = Label::builder()
                    .label(&ver_str)
                    .css_classes(["version-pill"])
                    .valign(Align::Center)
                    .build();

                let spacer = Box::builder().hexpand(true).build();

                wn_top.append(&wn_title);
                wn_top.append(&ver_pill);
                wn_top.append(&spacer);

                if let Some(ref rdate) = details.release_date {
                    let date_lbl = Label::builder()
                        .label(rdate)
                        .css_classes(["review-date"])
                        .valign(Align::Center)
                        .build();
                    wn_top.append(&date_lbl);
                }

                let notes_lbl = Label::builder()
                    .label(notes)
                    .halign(Align::Start)
                    .wrap(true)
                    .selectable(true)
                    .css_classes(["details-description"])
                    .build();

                whats_new_card.append(&wn_top);
                whats_new_card.append(&notes_lbl);
                inner_box.append(&whats_new_card);
            }
        }

        // 4c. UPRAWNIENIA I PIASKOWNICA
        if !details.permissions.is_empty() {
            let perm_card = Box::builder()
                .orientation(Orientation::Vertical)
                .spacing(12)
                .css_classes(["compat-embedded-card"])
                .build();

            let perm_header = Box::builder()
                .orientation(Orientation::Horizontal)
                .spacing(12)
                .valign(Align::Center)
                .build();

            let shield_icon = Image::builder()
                .icon_name("security-high-symbolic")
                .pixel_size(22)
                .build();

            let perm_title = Label::builder()
                .label("Uprawnienia i Bezpieczeństwo (Piaskownica)")
                .halign(Align::Start)
                .css_classes(["compat-hero-title"])
                .hexpand(true)
                .build();

            perm_header.append(&shield_icon);
            perm_header.append(&perm_title);
            perm_card.append(&perm_header);

            let perm_grid = gtk4::Grid::builder()
                .column_spacing(12)
                .row_spacing(10)
                .column_homogeneous(true)
                .hexpand(true)
                .build();

            for (idx, pbadge) in details.permissions.iter().enumerate() {
                let col = (idx % 2) as i32;
                let row = (idx / 2) as i32;

                let p_box = Box::builder()
                    .orientation(Orientation::Horizontal)
                    .spacing(12)
                    .css_classes(if pbadge.is_safe {
                        vec!["perm-badge-card", "safe"]
                    } else {
                        vec!["perm-badge-card"]
                    })
                    .valign(Align::Center)
                    .build();

                let p_icon_wrap = Box::builder()
                    .css_classes(["compat-badge-icon"])
                    .valign(Align::Center)
                    .build();

                let p_icon = Image::builder()
                    .icon_name(&pbadge.icon_name)
                    .pixel_size(18)
                    .build();
                p_icon_wrap.append(&p_icon);

                let p_text_col = Box::builder()
                    .orientation(Orientation::Vertical)
                    .spacing(2)
                    .hexpand(true)
                    .build();

                let p_t = Label::builder()
                    .label(&pbadge.title)
                    .halign(Align::Start)
                    .css_classes(["compat-item-title"])
                    .build();

                let p_sub = Label::builder()
                    .label(&pbadge.subtitle)
                    .halign(Align::Start)
                    .wrap(true)
                    .css_classes(["compat-item-desc"])
                    .build();

                p_text_col.append(&p_t);
                p_text_col.append(&p_sub);

                p_box.append(&p_icon_wrap);
                p_box.append(&p_text_col);

                perm_grid.attach(&p_box, col, row, 1, 1);
            }

            perm_card.append(&perm_grid);
            inner_box.append(&perm_card);
        }

        // 5. Zgodność ze sprzętem i wejściem
        let compat_section = create_embedded_compatibility_section(
            &self.summary.name,
            details.summary.supports_arm64,
        );
        inner_box.append(&compat_section);

        // 6. Opis
        let desc_title = Label::builder()
            .label("Informacje o aplikacji")
            .halign(Align::Start)
            .css_classes(["section-title"])
            .build();
        inner_box.append(&desc_title);

        let desc_content = if details.description.trim().is_empty() {
            self.summary.summary.clone()
        } else {
            details.description.clone()
        };

        let desc_lbl = Label::builder()
            .label(&desc_content)
            .halign(Align::Start)
            .wrap(true)
            .css_classes(["details-description"])
            .selectable(true)
            .build();
        inner_box.append(&desc_lbl);

        // 7. Oceny i recenzje
        let rev_title = Label::builder()
            .label("Oceny i opinie użytkowników")
            .halign(Align::Start)
            .css_classes(["section-title"])
            .build();
        inner_box.append(&rev_title);

        for rev in &details.reviews {
            let rev_card = Box::builder()
                .orientation(Orientation::Vertical)
                .spacing(8)
                .css_classes(["review-card"])
                .build();

            let rev_top = Box::builder()
                .orientation(Orientation::Horizontal)
                .spacing(12)
                .valign(Align::Center)
                .build();

            let avatar_overlay = Overlay::new();
            let fallback_avatar = Image::builder()
                .icon_name("avatar-default-symbolic")
                .pixel_size(24)
                .width_request(38)
                .height_request(38)
                .css_classes(["review-avatar"])
                .build();

            let avatar_pic = Picture::builder()
                .can_shrink(true)
                .content_fit(gtk4::ContentFit::Cover)
                .width_request(38)
                .height_request(38)
                .css_classes(["review-avatar"])
                .build();

            avatar_overlay.set_child(Some(&fallback_avatar));
            avatar_overlay.add_overlay(&avatar_pic);

            if let Some(ref av_url) = rev.avatar_url {
                let av_weak = avatar_pic.downgrade();
                get_global_image_cache().load_async(av_url.clone(), move |texture_opt| {
                    if let Some(p) = av_weak.upgrade() {
                        if let Some(tex) = texture_opt {
                            p.set_paintable(Some(&tex));
                        }
                    }
                });
            }

            let author_col = Box::builder()
                .orientation(Orientation::Vertical)
                .spacing(2)
                .hexpand(true)
                .build();

            let author_lbl = Label::builder()
                .label(&rev.author)
                .halign(Align::Start)
                .css_classes(["review-author"])
                .build();

            let stars_count = rev.rating.clamp(1, 5) as usize;
            let mut stars_str = String::new();
            for _ in 0..stars_count {
                stars_str.push('★');
            }
            for _ in stars_count..5 {
                stars_str.push('☆');
            }

            let stars_lbl = Label::builder()
                .label(&stars_str)
                .halign(Align::Start)
                .css_classes(["review-stars"])
                .build();

            author_col.append(&author_lbl);
            author_col.append(&stars_lbl);

            let date_lbl = Label::builder()
                .label(&rev.date)
                .halign(Align::End)
                .valign(Align::Start)
                .css_classes(["review-date"])
                .build();

            rev_top.append(&avatar_overlay);
            rev_top.append(&author_col);
            rev_top.append(&date_lbl);

            let rev_text = Label::builder()
                .label(&rev.text)
                .halign(Align::Start)
                .wrap(true)
                .css_classes(["review-text"])
                .selectable(true)
                .build();

            rev_card.append(&rev_top);
            rev_card.append(&rev_text);

            inner_box.append(&rev_card);
        }

        // 8. Linki projektu i szybkie akcje
        let links_card = Box::builder()
            .orientation(Orientation::Vertical)
            .spacing(12)
            .css_classes(["compat-embedded-card"])
            .build();

        let links_title = Label::builder()
            .label("Linki projektu i szybkie akcje")
            .halign(Align::Start)
            .css_classes(["compat-hero-title"])
            .build();
        links_card.append(&links_title);

        let links_row = Box::builder()
            .orientation(Orientation::Horizontal)
            .spacing(10)
            .build();

        let mk_link_btn = |label: &str, url: &str, tooltip: &str| {
            let btn = Button::builder()
                .label(label)
                .css_classes(["btn-back"])
                .tooltip_text(tooltip)
                .build();
            btn.set_cursor_from_name(Some("pointer"));
            let url_cl = url.to_string();
            btn.connect_clicked(move |_| {
                let _ = std::process::Command::new("xdg-open").arg(&url_cl).spawn();
            });
            btn
        };

        if let Some(ref hp_url) = details.homepage_url {
            links_row.append(&mk_link_btn("🌐 Strona domowa", hp_url, hp_url));
        }
        if let Some(ref bug_url) = details.bugtracker_url {
            links_row.append(&mk_link_btn("🐞 Zgłoś problem", bug_url, bug_url));
        }
        if let Some(ref don_url) = details.donation_url {
            links_row.append(&mk_link_btn("💝 Wspomóż twórcę", don_url, don_url));
        }

        let cli_cmd = format!("flatpak install flathub {}", self.summary.id);
        let copy_cmd_btn = Button::builder()
            .label("📋 Kopiuj komendę CLI")
            .css_classes(["btn-back"])
            .tooltip_text(&cli_cmd)
            .build();
        copy_cmd_btn.set_cursor_from_name(Some("pointer"));
        let cmd_for_clip = cli_cmd.clone();
        copy_cmd_btn.connect_clicked(move |_| {
            if let Some(display) = gdk4::Display::default() {
                display.clipboard().set_text(&cmd_for_clip);
                crate::ui::show_toast(&format!("Skopiowano: {}", cmd_for_clip));
            }
        });
        links_row.append(&copy_cmd_btn);

        let copy_id_btn = Button::builder()
            .label("🔗 Kopiuj ID pakietu")
            .css_classes(["btn-back"])
            .tooltip_text(&self.summary.id)
            .build();
        copy_id_btn.set_cursor_from_name(Some("pointer"));
        let id_for_clip = self.summary.id.clone();
        copy_id_btn.connect_clicked(move |_| {
            if let Some(display) = gdk4::Display::default() {
                display.clipboard().set_text(&id_for_clip);
                crate::ui::show_toast(&format!("Skopiowano ID: {}", id_for_clip));
            }
        });
        links_row.append(&copy_id_btn);

        links_card.append(&links_row);
        inner_box.append(&links_card);

        // 9. Podobne aplikacje
        let mut candidates = crate::api::curated::get_curated_today();
        let current_id = &self.summary.id;
        let current_cat = self.summary.category.as_deref();
        let current_plat = self.summary.platform;

        candidates.retain(|a| a.id != *current_id);
        candidates.sort_by_key(|a| {
            let same_cat = current_cat.is_some() && a.category.as_deref() == current_cat;
            let same_plat = a.platform == current_plat;
            match (same_cat, same_plat) {
                (true, true) => 0,
                (true, false) => 1,
                (false, true) => 2,
                (false, false) => 3,
            }
        });

        let similar_apps: Vec<AppSummary> = candidates.into_iter().take(4).collect();
        if !similar_apps.is_empty() {
            let sim_title = Label::builder()
                .label("Podobne aplikacje, które mogą Ci się spodobać")
                .halign(Align::Start)
                .css_classes(["section-title"])
                .build();
            inner_box.append(&sim_title);

            let sim_grid = gtk4::Grid::builder()
                .column_spacing(16)
                .row_spacing(14)
                .column_homogeneous(true)
                .hexpand(true)
                .build();

            for (idx, sim_app) in similar_apps.into_iter().enumerate() {
                let col = (idx % 2) as i32;
                let row = (idx / 2) as i32;
                let on_sel = self.on_select_app.clone();
                let on_install_cl = self.on_install.clone();
                let card = crate::ui::app_card::create_app_card(
                    sim_app,
                    move |selected| on_sel(selected),
                    move |app_ref| (on_install_cl)(app_ref),
                );
                sim_grid.attach(&card, col, row, 1, 1);
            }

            inner_box.append(&sim_grid);
        }

        revealer.set_child(Some(&inner_box));
        self.dynamic_container.append(&revealer);
        revealer.set_reveal_child(true);
    }

    pub fn open_screenshot_lightbox(
        self: &Rc<Self>,
        screenshots: Rc<Vec<String>>,
        initial_index: usize,
    ) {
        if screenshots.is_empty() {
            return;
        }

        while let Some(child) = self.lightbox_layer.first_child() {
            self.lightbox_layer.remove(&child);
        }

        let current_idx = Rc::new(Cell::new(initial_index.min(screenshots.len() - 1)));

        let backdrop = Box::builder()
            .orientation(Orientation::Vertical)
            .hexpand(true)
            .vexpand(true)
            .halign(Align::Fill)
            .valign(Align::Fill)
            .css_classes(["lightbox-backdrop"])
            .build();

        let center_wrap = Box::builder()
            .orientation(Orientation::Vertical)
            .halign(Align::Center)
            .valign(Align::Center)
            .hexpand(true)
            .vexpand(true)
            .build();

        let modal_card = Box::builder()
            .orientation(Orientation::Vertical)
            .spacing(16)
            .css_classes(["lightbox-modal-card"])
            .halign(Align::Center)
            .valign(Align::Center)
            .build();

        let card_click = GestureClick::new();
        card_click.connect_released(|gesture, _, _, _| {
            gesture.set_state(gtk4::EventSequenceState::Claimed);
        });
        modal_card.add_controller(card_click);

        let backdrop_click = GestureClick::new();
        let handle_for_backdrop = self.clone();
        backdrop_click.connect_released(move |_, _, _, _| {
            handle_for_backdrop.close_lightbox_if_open();
        });
        backdrop.add_controller(backdrop_click);

        // Top Bar w Lightboxie: tytuł, licznik, zamknij
        let top_bar = Box::builder()
            .orientation(Orientation::Horizontal)
            .spacing(16)
            .valign(Align::Center)
            .build();

        let app_title_lbl = Label::builder()
            .label(format!("{} — Podgląd zrzutu ekranu", self.summary.name))
            .halign(Align::Start)
            .hexpand(true)
            .css_classes(["app-card-title"])
            .build();

        let counter_lbl = Label::builder()
            .label(format!("{} / {}", initial_index + 1, screenshots.len()))
            .css_classes(["lightbox-counter-pill"])
            .build();

        let close_btn = Button::builder()
            .label("✕ Zamknij")
            .css_classes(["lightbox-close-btn"])
            .build();
        close_btn.set_cursor_from_name(Some("pointer"));

        let handle_for_close = self.clone();
        close_btn.connect_clicked(move |_| {
            handle_for_close.close_lightbox_if_open();
        });

        top_bar.append(&app_title_lbl);
        top_bar.append(&counter_lbl);
        top_bar.append(&close_btn);
        modal_card.append(&top_bar);

        let viewer_row = Box::builder()
            .orientation(Orientation::Horizontal)
            .spacing(18)
            .halign(Align::Center)
            .valign(Align::Center)
            .build();

        let prev_btn = Button::builder()
            .label("‹")
            .css_classes(["carousel-arrow-btn"])
            .valign(Align::Center)
            .tooltip_text("Poprzedni zrzut ekranu")
            .visible(screenshots.len() > 1)
            .build();
        prev_btn.set_cursor_from_name(Some("pointer"));

        let next_btn = Button::builder()
            .label("›")
            .css_classes(["carousel-arrow-btn"])
            .valign(Align::Center)
            .tooltip_text("Następny zrzut ekranu")
            .visible(screenshots.len() > 1)
            .build();
        next_btn.set_cursor_from_name(Some("pointer"));

        let large_pic = Picture::builder()
            .can_shrink(true)
            .content_fit(gtk4::ContentFit::Contain)
            .width_request(680)
            .height_request(460)
            .css_classes(["lightbox-image-frame"])
            .build();

        viewer_row.append(&prev_btn);
        viewer_row.append(&large_pic);
        viewer_row.append(&next_btn);
        modal_card.append(&viewer_row);

        let dots_box = Box::builder()
            .orientation(Orientation::Horizontal)
            .spacing(8)
            .halign(Align::Center)
            .margin_top(4)
            .visible(screenshots.len() > 1)
            .build();

        let mut dot_buttons: Vec<Button> = Vec::new();
        for i in 0..screenshots.len() {
            let dot = Button::builder()
                .css_classes(if i == initial_index {
                    vec!["lightbox-dot-btn", "active"]
                } else {
                    vec!["lightbox-dot-btn"]
                })
                .build();
            dot.set_cursor_from_name(Some("pointer"));
            dots_box.append(&dot);
            dot_buttons.push(dot);
        }
        modal_card.append(&dots_box);

        let dot_buttons_rc = Rc::new(dot_buttons);

        let update_view: Rc<dyn Fn(usize)> = {
            let screenshots_cl = screenshots.clone();
            let pic_cl = large_pic.clone();
            let counter_cl = counter_lbl.clone();
            let dots_cl = dot_buttons_rc.clone();
            let idx_cell = current_idx.clone();

            Rc::new(move |new_idx: usize| {
                let total = screenshots_cl.len();
                if total == 0 {
                    return;
                }
                let bounded = new_idx % total;
                idx_cell.set(bounded);

                counter_cl.set_label(&format!("{} / {}", bounded + 1, total));
                for (i, d_btn) in dots_cl.iter().enumerate() {
                    if i == bounded {
                        d_btn.add_css_class("active");
                    } else {
                        d_btn.remove_css_class("active");
                    }
                }

                let url = screenshots_cl[bounded].clone();
                let pic_weak = pic_cl.downgrade();
                get_global_image_cache().load_async(url, move |tex_opt| {
                    if let Some(p) = pic_weak.upgrade() {
                        if let Some(tex) = tex_opt {
                            let w = tex.intrinsic_width() as f64;
                            let h = tex.intrinsic_height() as f64;
                            if h > 0.0 {
                                let aspect = w / h;
                                if aspect < 0.85 {
                                    let target_h = 500.0;
                                    let target_w = (target_h * aspect).round().clamp(260.0, 460.0) as i32;
                                    p.set_size_request(target_w, target_h as i32);
                                } else {
                                    let target_w = 720.0;
                                    let target_h = (target_w / aspect).round().clamp(340.0, 500.0) as i32;
                                    p.set_size_request(target_w as i32, target_h);
                                }
                            }
                            p.set_paintable(Some(&tex));
                        }
                    }
                });
            })
        };

        update_view(current_idx.get());

        {
            let upd = update_view.clone();
            let idx_c = current_idx.clone();
            let total = screenshots.len();
            prev_btn.connect_clicked(move |_| {
                let cur = idx_c.get();
                let prev = if cur == 0 { total - 1 } else { cur - 1 };
                upd(prev);
            });
        }
        {
            let upd = update_view.clone();
            let idx_c = current_idx.clone();
            let total = screenshots.len();
            next_btn.connect_clicked(move |_| {
                let cur = idx_c.get();
                let next = (cur + 1) % total;
                upd(next);
            });
        }

        for (i, d_btn) in dot_buttons_rc.iter().enumerate() {
            let upd = update_view.clone();
            d_btn.connect_clicked(move |_| {
                upd(i);
            });
        }

        let step_closure: Rc<dyn Fn(isize)> = {
            let upd = update_view.clone();
            let idx_c = current_idx.clone();
            let total = screenshots.len();
            Rc::new(move |delta: isize| {
                if total == 0 {
                    return;
                }
                let cur = idx_c.get() as isize;
                let next = (cur + delta).rem_euclid(total as isize) as usize;
                upd(next);
            })
        };

        *self.lightbox_step_fn.borrow_mut() = Some(step_closure.clone());

        let scroll_ctrl = gtk4::EventControllerScroll::new(
            gtk4::EventControllerScrollFlags::VERTICAL | gtk4::EventControllerScrollFlags::DISCRETE,
        );
        let step_for_scroll = step_closure;
        scroll_ctrl.connect_scroll(move |_, dx, dy| {
            if dy > 0.1 || dx > 0.1 {
                step_for_scroll(1);
                glib::Propagation::Stop
            } else if dy < -0.1 || dx < -0.1 {
                step_for_scroll(-1);
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
        backdrop.add_controller(scroll_ctrl);

        center_wrap.append(&modal_card);
        backdrop.append(&center_wrap);

        self.lightbox_layer.append(&backdrop);
        self.lightbox_layer.set_visible(true);
    }
}

fn animate_horizontal_scroll(scroll: &ScrolledWindow, delta: f64) {
    let adj = scroll.hadjustment();
    let start = adj.value();
    let max_val = (adj.upper() - adj.page_size()).max(0.0);
    let target = (start + delta).clamp(0.0, max_val);

    let step_count = 14;
    let current_step = Rc::new(Cell::new(0));
    let adj_weak = adj.downgrade();

    glib::timeout_add_local(std::time::Duration::from_millis(14), move || {
        let Some(a) = adj_weak.upgrade() else {
            return glib::ControlFlow::Break;
        };
        let s = current_step.get() + 1;
        current_step.set(s);
        let t = (s as f64) / (step_count as f64);
        // Krzywa ease-out cubic
        let eased = 1.0 - (1.0 - t).powi(3);
        a.set_value(start + (target - start) * eased);

        if s >= step_count {
            glib::ControlFlow::Break
        } else {
            glib::ControlFlow::Continue
        }
    });
}

fn create_metric_column(title: &str, value: &str, subtitle: &str) -> (Box, Label) {
    let col = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(2)
        .halign(Align::Center)
        .css_classes(["metric-column"])
        .build();

    let title_lbl = Label::builder()
        .label(title)
        .css_classes(["metric-title"])
        .build();

    let val_lbl = Label::builder()
        .label(value)
        .css_classes(["metric-value"])
        .ellipsize(gtk4::pango::EllipsizeMode::End)
        .max_width_chars(14)
        .tooltip_text(value)
        .build();

    let sub_lbl = Label::builder()
        .label(subtitle)
        .css_classes(["metric-sub"])
        .ellipsize(gtk4::pango::EllipsizeMode::End)
        .max_width_chars(16)
        .build();

    col.append(&title_lbl);
    col.append(&val_lbl);
    col.append(&sub_lbl);
    (col, val_lbl)
}

fn create_embedded_compatibility_section(app_name: &str, supports_arm: bool) -> Box {
    let section_box = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(12)
        .css_classes(["compat-embedded-card"])
        .build();

    let top_header = Box::builder()
        .orientation(Orientation::Horizontal)
        .spacing(14)
        .valign(Align::Center)
        .build();

    let hero_circle = Box::builder()
        .orientation(Orientation::Vertical)
        .halign(Align::Center)
        .css_classes(["compat-hero-circle"])
        .build();

    let check_icon = Image::builder()
        .icon_name("emblem-ok-symbolic")
        .pixel_size(24)
        .build();
    hero_circle.append(&check_icon);

    let hero_title = Label::builder()
        .label(format!("Aplikacja {} działa na większości urządzeń", app_name))
        .css_classes(["compat-hero-title"])
        .wrap(true)
        .halign(Align::Start)
        .build();

    top_header.append(&hero_circle);
    top_header.append(&hero_title);
    section_box.append(&top_header);

    let group_box = Box::builder()
        .orientation(Orientation::Vertical)
        .css_classes(["compat-group-box"])
        .build();

    group_box.append(&create_compat_row(
        "computer-symbolic",
        "Wspiera komputery stacjonarne",
        "Działa dobrze na dużych ekranach, monitorach i tabletach",
    ));

    group_box.append(&create_compat_row(
        "input-keyboard-symbolic",
        "Obsługa klawiatury",
        "Obsługuje klawiatury fizyczne i ekranowe",
    ));

    group_box.append(&create_compat_row(
        "input-mouse-symbolic",
        "Obsługa myszy",
        "Obsługuje myszy i urządzenia wskazujące",
    ));

    group_box.append(&create_compat_row(
        "input-touchpad-symbolic",
        "Obsługa ekranów dotykowych",
        "Obsługuje ekrany dotykowe i gesty multitouch",
    ));

    let arm_desc = if supports_arm {
        "Pełne wsparcie dla 64-bitowych procesorów ARM (np. Raspberry Pi 5)"
    } else {
        "Dostępna wersja x86_64; na ARM64 wsparcie zależy od pakietu"
    };

    group_box.append(&create_compat_row(
        "system-software-install-symbolic",
        "Architektura procesora (ARM64 / x86_64)",
        arm_desc,
    ));

    section_box.append(&group_box);
    section_box
}

fn create_compat_row(icon_name: &str, title: &str, desc: &str) -> Box {
    let row = Box::builder()
        .orientation(Orientation::Horizontal)
        .spacing(16)
        .css_classes(["compat-item-row"])
        .valign(Align::Center)
        .build();

    let icon_box = Box::builder()
        .css_classes(["compat-badge-icon"])
        .valign(Align::Center)
        .build();

    let icon = Image::builder()
        .icon_name(icon_name)
        .pixel_size(20)
        .build();
    icon_box.append(&icon);

    let text_col = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(2)
        .hexpand(true)
        .build();

    let title_lbl = Label::builder()
        .label(title)
        .halign(Align::Start)
        .css_classes(["compat-item-title"])
        .build();

    let desc_lbl = Label::builder()
        .label(desc)
        .halign(Align::Start)
        .css_classes(["compat-item-desc"])
        .wrap(true)
        .build();

    text_col.append(&title_lbl);
    text_col.append(&desc_lbl);

    row.append(&icon_box);
    row.append(&text_col);
    row
}
