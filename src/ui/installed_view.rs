use gtk4::prelude::*;
use gtk4::{Align, Box, Button, Image, Label, Orientation, Overlay, Picture, ScrolledWindow, SearchEntry};
use std::rc::Rc;

use crate::image_loader::get_global_image_cache;
use crate::installer;
use crate::models::InstalledApp;

/// Widok biblioteki: sekcja "Dostępne aktualizacje" z przyciskiem
/// "Aktualizuj wszystko", filtr lokalny i lista zainstalowanych pakietów.
pub fn create_installed_view<FRefresh, FInstall, FUpdateAll, FUpdateOne>(
    on_request_refresh: FRefresh,
    on_install_file: FInstall,
    on_update_all: FUpdateAll,
    on_update_one: FUpdateOne,
) -> ScrolledWindow
where
    FRefresh: Fn() + 'static + Clone,
    FInstall: Fn(std::path::PathBuf) + Clone + 'static,
    FUpdateAll: Fn() + 'static + Clone,
    FUpdateOne: Fn(String, String) + 'static + Clone,
{
    let scroll = ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .vscrollbar_policy(gtk4::PolicyType::Automatic)
        .propagate_natural_width(false)
        .hexpand(true)
        .vexpand(true)
        .build();

    let root = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(16)
        .margin_top(20)
        .margin_bottom(24)
        .margin_start(24)
        .margin_end(24)
        .build();

    let title_lbl = Label::builder()
        .label("Zainstalowane aplikacje (…)")
        .css_classes(["section-title"])
        .halign(Align::Start)
        .build();
    root.append(&title_lbl);

    // 1. Nagłówek akcji
    let header_row = Box::builder()
        .orientation(Orientation::Horizontal)
        .spacing(10)
        .valign(Align::Center)
        .build();

    let update_all_btn = Button::builder()
        .label("Aktualizuj wszystko")
        .css_classes(["btn-get", "suggested-action"])
        .tooltip_text("Sprawdź i zainstaluj aktualizacje wszystkich pakietów Flatpak")
        .build();
    update_all_btn.set_cursor_from_name(Some("pointer"));

    let install_local_btn = Button::builder()
        .label("Zainstaluj z pliku…")
        .css_classes(["btn-back"])
        .tooltip_text("Zainstaluj lokalny plik .flatpak lub .flatpakref (lub przeciągnij plik na okno)")
        .build();
    install_local_btn.set_cursor_from_name(Some("pointer"));
    let cb_file = on_install_file.clone();
    install_local_btn.connect_clicked(move |btn| {
        let cb_file_inner = cb_file.clone();
        let win_opt = btn.root().and_then(|r| r.downcast::<gtk4::Window>().ok());
        let file_dialog = gtk4::FileDialog::builder()
            .title("Wybierz pakiet do zainstalowania (.flatpak, .flatpakref)")
            .modal(true)
            .build();
        file_dialog.open(win_opt.as_ref(), None::<&gio::Cancellable>, move |res| {
            if let Ok(file) = res {
                if let Some(path) = file.path() {
                    cb_file_inner(path);
                }
            }
        });
    });

    let refresh_btn = Button::builder()
        .label("Odśwież")
        .css_classes(["btn-back"])
        .build();
    refresh_btn.set_cursor_from_name(Some("pointer"));

    let r_clone = on_request_refresh.clone();
    refresh_btn.connect_clicked(move |_| {
        r_clone();
    });

    header_row.append(&install_local_btn);
    header_row.append(&update_all_btn);
    header_row.append(&refresh_btn);
    root.append(&header_row);

    // 2. Sekcja "Dostępne aktualizacje" (asynchronicznie)
    let updates_container = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(8)
        .build();
    root.append(&updates_container);

    {
        let upd_box_cl = updates_container;
        let upd_all_btn = update_all_btn.clone();
        let on_update_one = on_update_one.clone();
        let on_update_all_async = on_update_all.clone();
        let (sender, receiver) = async_channel::bounded::<Vec<crate::models::PendingUpdate>>(1);

        glib::spawn_future_local(async move {
            if let Ok(updates) = receiver.recv().await {
                if updates.is_empty() {
                    upd_all_btn.set_sensitive(false);
                    upd_all_btn.set_tooltip_text(Some("Wszystkie pakiety są aktualne"));
                    return;
                }

                let upd_card = Box::builder()
                    .orientation(Orientation::Vertical)
                    .spacing(10)
                    .css_classes(["whats-new-card"])
                    .build();

                let header_row = Box::builder()
                    .orientation(Orientation::Horizontal)
                    .spacing(12)
                    .valign(Align::Center)
                    .build();

                let header = Label::builder()
                    .label(format!("Dostępne aktualizacje ({})", updates.len()))
                    .halign(Align::Start)
                    .hexpand(true)
                    .css_classes(["compat-hero-title"])
                    .build();

                let upd_all_inner = Button::builder()
                    .label("Aktualizuj wszystko")
                    .css_classes(["btn-get"])
                    .build();
                upd_all_inner.set_cursor_from_name(Some("pointer"));
                let cb_all = on_update_all_async.clone();
                upd_all_inner.connect_clicked(move |btn| {
                    btn.set_label("Aktualizowanie…");
                    btn.set_sensitive(false);
                    cb_all();
                });

                header_row.append(&header);
                header_row.append(&upd_all_inner);
                upd_card.append(&header_row);

                for upd in updates {
                    let u_row = Box::builder()
                        .orientation(Orientation::Horizontal)
                        .spacing(12)
                        .valign(Align::Center)
                        .css_classes(["compat-item-row"])
                        .build();

                    let u_icon = Image::builder()
                        .icon_name("software-update-available-symbolic")
                        .pixel_size(18)
                        .build();

                    let u_lbl = Label::builder()
                        .label(format!(
                            "{}  •  Nowa wersja: {} ({})",
                            upd.name, upd.new_version, upd.download_size
                        ))
                        .halign(Align::Start)
                        .hexpand(true)
                        .css_classes(["app-card-title"])
                        .build();

                    let u_btn = Button::builder()
                        .label("Aktualizuj")
                        .css_classes(["btn-get"])
                        .build();
                    u_btn.set_cursor_from_name(Some("pointer"));

                    let id_c = upd.id.clone();
                    let name_c = upd.name.clone();
                    let cb_one = on_update_one.clone();
                    u_btn.connect_clicked(move |b| {
                        b.set_label("Aktualizowanie…");
                        b.set_sensitive(false);
                        cb_one(id_c.clone(), name_c.clone());
                    });

                    u_row.append(&u_icon);
                    u_row.append(&u_lbl);
                    u_row.append(&u_btn);
                    upd_card.append(&u_row);
                }

                upd_box_cl.append(&upd_card);
            }
        });

        std::thread::spawn(move || {
            let u = installer::list_available_updates();
            let _ = sender.send_blocking(u);
        });
    }

    let on_update_all_btn = on_update_all;
    update_all_btn.connect_clicked(move |btn| {
        btn.set_label("Aktualizowanie…");
        btn.set_sensitive(false);
        on_update_all_btn();
    });

    // 3. Lista zainstalowanych (ładowana w tle, szkielet podczas pobierania)
    let list_box = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(10)
        .build();
    root.append(&list_box);

    let filter_row = Box::builder()
        .orientation(Orientation::Horizontal)
        .spacing(12)
        .valign(Align::Center)
        .build();

    let local_search = SearchEntry::builder()
        .placeholder_text("Filtruj zainstalowane po nazwie lub identyfikatorze…")
        .css_classes(["lstore-search"])
        .hexpand(true)
        .build();
    filter_row.append(&local_search);
    root.append(&filter_row);

    let state_shared: Rc<RefCellFilters> = Rc::new(RefCellFilters {
        query: std::cell::RefCell::new(String::new()),
        apps: std::cell::RefCell::new(Vec::new()),
    });

    let rebuild_list: Rc<dyn Fn()> = {
        let apps = state_shared.clone();
        let list_cl = list_box.clone();
        let title_cl = title_lbl.clone();

        Rc::new(move || {
            while let Some(child) = list_cl.first_child() {
                list_cl.remove(&child);
            }

            let q = apps.query.borrow().trim().to_lowercase();
            let filtered: Vec<InstalledApp> = apps
                .apps
                .borrow()
                .iter()
                .filter(|a| {
                    q.is_empty()
                        || a.name.to_lowercase().contains(&q)
                        || a.id.to_lowercase().contains(&q)
                })
                .cloned()
                .collect();

            title_cl.set_label(&format!("Zainstalowane aplikacje ({})", filtered.len()));

            if filtered.is_empty() {
                let empty_box = Box::builder()
                    .orientation(Orientation::Vertical)
                    .spacing(10)
                    .halign(Align::Center)
                    .margin_top(45)
                    .build();

                let empty_icon = Image::builder()
                    .icon_name("app-installed-symbolic")
                    .pixel_size(44)
                    .opacity(0.4)
                    .build();
                let empty_lbl = Label::builder()
                    .label("Brak zainstalowanych aplikacji pasujących do filtra.")
                    .css_classes(["app-card-dev"])
                    .build();
                empty_box.append(&empty_icon);
                empty_box.append(&empty_lbl);
                list_cl.append(&empty_box);
            } else {
                for app in filtered {
                    let row = create_installed_row(app, on_request_refresh.clone());
                    list_cl.append(&row);
                }
            }
        })
    };

    rebuild_list();

    {
        let q_c = state_shared.clone();
        let reb = rebuild_list.clone();
        local_search.connect_search_changed(move |entry| {
            *q_c.query.borrow_mut() = entry.text().to_string();
            reb();
        });
    }

    // Ładowanie listy w tle (flatpak list to subprocess — nie blokuj UI)
    {
        let apps = state_shared.clone();
        let reb = rebuild_list.clone();
        let list_skel = create_installed_skeleton();
        list_box.append(&list_skel);

        let skel_weak = list_skel.downgrade();
        let (sender, receiver) = async_channel::bounded::<Vec<InstalledApp>>(1);
        glib::spawn_future_local(async move {
            if let Ok(list) = receiver.recv().await {
                if let Some(skel) = skel_weak.upgrade() {
                    skel.set_visible(false);
                }
                *apps.apps.borrow_mut() = list;
                reb();
            }
        });
        std::thread::spawn(move || {
            let list = installer::list_installed_apps();
            let _ = sender.send_blocking(list);
        });
    }

    scroll.set_child(Some(&root));
    scroll
}

struct RefCellFilters {
    query: std::cell::RefCell<String>,
    apps: std::cell::RefCell<Vec<InstalledApp>>,
}

fn create_installed_skeleton() -> Box {
    let box_ = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(10)
        .css_classes(["skeleton-card"])
        .build();
    for _ in 0..4 {
        let line = Box::builder()
            .css_classes(["skeleton-line-sub"])
            .hexpand(true)
            .build();
        box_.append(&line);
    }
    box_
}

fn create_installed_row<FRefresh>(app: InstalledApp, on_refresh: FRefresh) -> Box
where
    FRefresh: Fn() + 'static + Clone,
{
    let row = Box::builder()
        .orientation(Orientation::Horizontal)
        .spacing(16)
        .css_classes(["installed-row-card"])
        .valign(Align::Center)
        .build();

    // Ikona: motyw systemowy, cache LStore lub monogram
    let icon_overlay = Overlay::builder()
        .width_request(52)
        .height_request(52)
        .valign(Align::Center)
        .css_classes(["icon-squircle"])
        .build();

    let first_char = app.name.chars().next().unwrap_or('A').to_uppercase().to_string();
    let monogram_label = Label::builder()
        .label(&first_char)
        .css_classes(["icon-monogram"])
        .halign(Align::Center)
        .valign(Align::Center)
        .build();
    icon_overlay.set_child(Some(&monogram_label));

    let has_system_icon = gdk4::Display::default()
        .map(|d| gtk4::IconTheme::for_display(&d).has_icon(&app.id))
        .unwrap_or(false);

    if has_system_icon {
        let sys_img = Image::builder()
            .icon_name(&app.id)
            .pixel_size(38)
            .halign(Align::Center)
            .valign(Align::Center)
            .build();
        monogram_label.set_visible(false);
        icon_overlay.add_overlay(&sys_img);
    } else {
        let icon_pic = Picture::builder()
            .can_shrink(true)
            .content_fit(gtk4::ContentFit::Cover)
            .width_request(52)
            .height_request(52)
            .css_classes(["icon-squircle"])
            .build();
        icon_overlay.add_overlay(&icon_pic);

        let url = get_global_image_cache().get_app_icon_url(&app.id).unwrap_or_else(|| {
            format!("https://dl.flathub.org/media/icons/128x128/{}.png", app.id)
        });

        let pic_weak = icon_pic.downgrade();
        let mono_weak = monogram_label.downgrade();
        get_global_image_cache().load_async(url, move |tex_opt| {
            if let Some(p) = pic_weak.upgrade() {
                if let Some(tex) = tex_opt {
                    p.set_paintable(Some(&tex));
                    if let Some(m) = mono_weak.upgrade() {
                        m.set_visible(false);
                    }
                }
            }
        });
    }

    let info_col = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(3)
        .hexpand(true)
        .valign(Align::Center)
        .build();

    let name_badge_row = Box::builder()
        .orientation(Orientation::Horizontal)
        .spacing(10)
        .build();

    let name_lbl = Label::builder()
        .label(&app.name)
        .halign(Align::Start)
        .css_classes(["app-card-title"])
        .build();

    let badge_lbl = Label::builder()
        .label(app.platform.badge_name())
        .css_classes([app.platform.css_class()])
        .build();

    name_badge_row.append(&name_lbl);
    name_badge_row.append(&badge_lbl);

    let meta_lbl = Label::builder()
        .label(format!(
            "ID: {}  •  Wersja: {}  •  Rozmiar: {}",
            app.id, app.version, app.size
        ))
        .halign(Align::Start)
        .css_classes(["app-card-dev"])
        .ellipsize(gtk4::pango::EllipsizeMode::End)
        .build();

    info_col.append(&name_badge_row);
    info_col.append(&meta_lbl);

    // Przyciski Otwórz i Odinstaluj z potwierdzeniem
    let btn_box = Box::builder()
        .orientation(Orientation::Horizontal)
        .spacing(10)
        .valign(Align::Center)
        .build();

    let open_btn = Button::builder()
        .label("Otwórz")
        .css_classes(["btn-open"])
        .build();
    open_btn.set_cursor_from_name(Some("pointer"));

    let app_for_open = app.clone();
    open_btn.connect_clicked(move |_| {
        let _ = installer::run_flatpak(&app_for_open.id);
    });

    let uninstall_btn = Button::builder()
        .label("Odinstaluj")
        .css_classes(["btn-uninstall"])
        .build();
    uninstall_btn.set_cursor_from_name(Some("pointer"));

    let app_id = app.id.clone();
    let app_name = app.name.clone();
    let on_ref_outer = on_refresh;
    uninstall_btn.connect_clicked(move |btn| {
        let win_opt = btn.root().and_then(|r| r.downcast::<gtk4::Window>().ok());
        let dialog = gtk4::AlertDialog::builder()
            .message(format!("Odinstalować „{}”?", app_name))
            .detail(format!(
                "Czy na pewno chcesz usunąć pakiet {} z systemu?",
                app_id
            ))
            .buttons(["Anuluj", "Odinstaluj"])
            .cancel_button(0)
            .default_button(1)
            .modal(true)
            .build();

        let btn_clone = btn.clone();
        let id_cl = app_id.clone();
        let on_ref_cl = on_ref_outer.clone();

        dialog.choose(
            win_opt.as_ref(),
            None::<&gio::Cancellable>,
            move |res| {
                if res == Ok(1) {
                    btn_clone.set_label("Usuwanie…");
                    btn_clone.set_sensitive(false);

                    let (sender, receiver) = async_channel::bounded::<Result<(), String>>(1);
                    let id_thread = id_cl.clone();
                    std::thread::spawn(move || {
                        let r = installer::uninstall_flatpak(&id_thread);
                        let _ = sender.send_blocking(r);
                    });

                    let on_ref_inner = on_ref_cl.clone();
                    let btn_inner = btn_clone.clone();
                    let id_ui = id_cl.clone();
                    glib::spawn_future_local(async move {
                        if let Ok(r) = receiver.recv().await {
                            if r.is_ok() {
                                crate::ui::notify_uninstall_finished(&id_ui);
                                on_ref_inner();
                            } else {
                                btn_inner.set_label("Odinstaluj");
                                btn_inner.set_sensitive(true);
                            }
                        }
                    });
                }
            },
        );
    });

    btn_box.append(&open_btn);
    btn_box.append(&uninstall_btn);

    row.append(&icon_overlay);
    row.append(&info_col);
    row.append(&btn_box);

    row
}
