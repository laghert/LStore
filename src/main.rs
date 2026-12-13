mod api;
mod image_loader;
mod installer;
mod models;
mod settings;
mod ui;

use gtk4::prelude::*;
use gtk4::{
    Align, Box, Button, EventControllerKey, GestureClick, Image, Label,
    Orientation, Overlay, Picture, ProgressBar, Revealer, RevealerTransitionType, ScrolledWindow,
    SearchEntry, Spinner, Stack, StackTransitionType,
};
use libadwaita as adw;
use adw::prelude::*;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;

use crate::image_loader::get_global_image_cache;
use crate::models::{AppSummary, InstallProgress, PendingUpdate, Platform};
use crate::settings::AppSettings;
use crate::ui::details_view::DetailsViewHandle;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    Home,
    Catalog,
    Favorites,
    Installed,
    Settings,
    Search,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SortOrder {
    Popular,
    Rating,
    NameAsc,
}

// ============================================================================
// KOLEJKA INSTALACJI
// ============================================================================
#[derive(Clone)]
enum TaskKind {
    Install,
    Update,
    UpdateAll,
    LocalFile(PathBuf),
}

#[derive(Clone)]
enum TaskStatus {
    Queued,
    Running { fraction: f64, text: String },
    Done,
    Failed(String),
    Cancelled,
}

#[derive(Clone)]
struct QueueTask {
    id: u64,
    app_id: String,
    name: String,
    icon_url: Option<String>,
    kind: TaskKind,
    status: TaskStatus,
}

impl QueueTask {
    fn status_text(&self) -> String {
        match &self.status {
            TaskStatus::Queued => "W kolejce".to_string(),
            TaskStatus::Running { text, .. } => text.clone(),
            TaskStatus::Done => "Gotowe".to_string(),
            TaskStatus::Failed(e) => format!("Błąd: {}", e),
            TaskStatus::Cancelled => "Anulowano".to_string(),
        }
    }

    fn is_running(&self) -> bool {
        matches!(self.status, TaskStatus::Running { .. } | TaskStatus::Queued)
    }
}

type QueueTasks = Rc<RefCell<Vec<QueueTask>>>;
type CancelledSet = Rc<RefCell<HashSet<u64>>>;

struct AppState {
    active_view: View,
    selected_category: String,
    sort_order: SortOrder,
    search_query: String,
    search_debounce: Option<glib::SourceId>,
    load_generation: u64,
    settings: AppSettings,
    header: gtk4::HeaderBar,
    stack: Stack,
    content_scroll: ScrolledWindow,
    content_container: Box,
    nav_back_btn: Button,
    search_entry: SearchEntry,
    tab_home_btn: Button,
    tab_catalog_btn: Button,
    tab_favorites_btn: Button,
    tab_installed_btn: Button,
    tab_settings_btn: Button,
    saved_scroll_pos: f64,
    details_handle: Option<Rc<DetailsViewHandle>>,
    details_actions: Option<Box>,
    queue: QueueTasks,
    cancelled: CancelledSet,
    queue_rows_container: glib::WeakRef<Box>,
    queue_count_label: glib::WeakRef<Label>,
    installed_updates_badge: glib::WeakRef<Label>,
    progress_tx: async_channel::Sender<InstallProgress>,
}

struct BottomShelfWidget {
    revealer: Revealer,
    icon_monogram: Label,
    icon_pic: Picture,
    title_label: Label,
    queue_badge: Label,
    status_label: Label,
    progress_bar: ProgressBar,
    action_btn: Button,
    active_downloads: RefCell<HashSet<String>>,
    last_finished_app_id: RefCell<String>,
}

fn parse_search_arg<I, S>(args: I) -> Option<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut iter = args.into_iter().skip(1);
    while let Some(arg) = iter.next() {
        let s = arg.as_ref();
        if let Some(val) = s.strip_prefix("--search=") {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        } else if s == "--search" {
            if let Some(val) = iter.next() {
                let trimmed = val.as_ref().trim();
                if !trimmed.is_empty() {
                    return Some(trimmed.to_string());
                }
            }
        }
    }
    None
}

fn main() -> glib::ExitCode {
    let initial_search = Rc::new(RefCell::new(parse_search_arg(std::env::args())));
    let app = adw::Application::builder()
        .application_id("dev.crystalde.LStore")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.connect_startup(|app| {
        ui::load_css();
        app.style_manager().set_color_scheme(adw::ColorScheme::ForceDark);
    });

    let search_for_activate = initial_search.clone();
    app.connect_activate(move |app| {
        let query = search_for_activate.borrow_mut().take();
        build_ui(app, query);
    });
    let prog = std::env::args().next().unwrap_or_else(|| "lstore".to_string());
    app.run_with_args(&[prog])
}

fn build_ui(app: &adw::Application, initial_search: Option<String>) {
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("LStore")
        .default_width(1100)
        .default_height(700)
        .css_classes(["lstore-window"])
        .build();

    // 1. HeaderBar (AdwToolbarView): wstecz + wycentrowana wyszukiwarka
    let header = gtk4::HeaderBar::builder()
        .css_classes(["lstore-header"])
        .show_title_buttons(true)
        .build();

    let brand_box = Box::builder()
        .orientation(Orientation::Horizontal)
        .spacing(10)
        .valign(Align::Center)
        .build();

    let nav_back_btn = Button::builder()
        .label("‹ Wróć")
        .css_classes(["btn-back"])
        .visible(false)
        .tooltip_text("Wróć do katalogu (Escape / Przycisk Wstecz myszy)")
        .build();
    nav_back_btn.set_cursor_from_name(Some("pointer"));

    let brand_icon = Image::builder()
        .icon_name("system-software-install-symbolic")
        .pixel_size(20)
        .build();

    let brand_title = Label::builder()
        .label("LStore")
        .css_classes(["lstore-brand-title"])
        .build();

    brand_box.append(&nav_back_btn);
    brand_box.append(&brand_icon);
    brand_box.append(&brand_title);
    header.pack_start(&brand_box);

    let search_entry = SearchEntry::builder()
        .placeholder_text("Szukaj aplikacji na Flathub…")
        .css_classes(["lstore-search"])
        .width_request(320)
        .build();
    header.set_title_widget(Some(&search_entry));

    // 2. AdwToolbarView: top bar + zawartość
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);

    let window_overlay = Overlay::new();

    let main_layout = Box::builder()
        .orientation(Orientation::Horizontal)
        .spacing(0)
        .build();

    // 3. SIDEBAR
    let sidebar = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(4)
        .width_request(185)
        .hexpand(false)
        .halign(Align::Start)
        .css_classes(["sidebar-container"])
        .build();
    let sec1_lbl = Label::builder()
        .label("Przeglądaj")
        .halign(Align::Start)
        .css_classes(["sidebar-section-header"])
        .build();
    sidebar.append(&sec1_lbl);

    let tab_home_btn = create_sidebar_tab("go-home-symbolic", "Odkrywaj", true);
    let tab_catalog_btn = create_sidebar_tab("view-grid-symbolic", "Katalog", false);
    sidebar.append(&tab_home_btn);
    sidebar.append(&tab_catalog_btn);

    let sec2_lbl = Label::builder()
        .label("Biblioteka")
        .halign(Align::Start)
        .css_classes(["sidebar-section-header"])
        .margin_top(10)
        .build();
    sidebar.append(&sec2_lbl);

    let tab_favorites_btn = create_sidebar_tab("emblem-favorite-symbolic", "Ulubione", false);
    let (tab_installed_btn, installed_updates_badge) =
        create_sidebar_tab_with_badge("system-software-install-symbolic", "Zainstalowane", false);
    let tab_settings_btn = create_sidebar_tab("emblem-system-symbolic", "Ustawienia", false);
    sidebar.append(&tab_favorites_btn);
    sidebar.append(&tab_installed_btn);
    sidebar.append(&tab_settings_btn);

    // 4. Stos widoków
    let stack = Stack::builder()
        .transition_type(StackTransitionType::Crossfade)
        .transition_duration(240)
        .hexpand(true)
        .vexpand(true)
        .build();

    let content_scroll = ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .vscrollbar_policy(gtk4::PolicyType::Automatic)
        .propagate_natural_width(false)
        .hexpand(true)
        .vexpand(true)
        .build();
    let content_container = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(16)
        .margin_top(20)
        .margin_bottom(32)
        .margin_start(18)
        .margin_end(18)
        .build();
    content_scroll.set_child(Some(&content_container));

    stack.add_named(&content_scroll, Some("browse"));

    main_layout.append(&sidebar);
    main_layout.append(&stack);
    window_overlay.set_child(Some(&main_layout));

    // 5. Pływająca szafka kolejkı instalacji na dole
    let bottom_shelf = build_bottom_shelf();
    window_overlay.add_overlay(&bottom_shelf.revealer);

    // 6. Toast (pływający baner u góry)
    let toast_revealer = Revealer::builder()
        .transition_type(RevealerTransitionType::SlideDown)
        .transition_duration(240)
        .reveal_child(false)
        .valign(Align::Start)
        .halign(Align::Center)
        .can_target(false)
        .build();
    let toast_lbl = Label::builder()
        .label("Gotowe")
        .css_classes(["toast-pill-banner"])
        .margin_top(14)
        .build();
    toast_revealer.set_child(Some(&toast_lbl));
    window_overlay.add_overlay(&toast_revealer);

    {
        let rev_weak = toast_revealer.downgrade();
        let lbl_weak = toast_lbl.downgrade();
        let hide_source: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
        ui::register_toast_handler(move |msg| {
            if let (Some(rev), Some(lbl)) = (rev_weak.upgrade(), lbl_weak.upgrade()) {
                lbl.set_label(msg);
                rev.set_reveal_child(true);
                if let Some(old_src) = hide_source.borrow_mut().take() {
                    old_src.remove();
                }
                let r_w2 = rev.downgrade();
                let hs_cl = hide_source.clone();
                let src = glib::timeout_add_local_once(
                    std::time::Duration::from_millis(2600),
                    move || {
                        *hs_cl.borrow_mut() = None;
                        if let Some(r) = r_w2.upgrade() {
                            r.set_reveal_child(false);
                        }
                    },
                );
                *hide_source.borrow_mut() = Some(src);
            }
        });
    }

    toolbar.set_content(Some(&window_overlay));
    window.set_content(Some(&toolbar));

    let settings = AppSettings::load();
    let (progress_tx, progress_rx) = async_channel::unbounded::<InstallProgress>();

    // 7. Drag & Drop lokalnych pakietów (.flatpak / .flatpakref) na okno LStore
    let drop_target = gtk4::DropTarget::new(gio::File::static_type(), gdk4::DragAction::COPY);
    let tx_drop = progress_tx.clone();
    drop_target.connect_drop(move |_, val, _, _| {
        if let Ok(file) = val.get::<gio::File>() {
            if let Some(path) = file.path() {
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.to_lowercase())
                    .unwrap_or_default();
                if ext == "flatpak" || ext == "flatpakref" {
                    ui::show_toast(&format!(
                        "Rozpoczęto instalację z pliku: {}",
                        path.file_name().and_then(|s| s.to_str()).unwrap_or("pakiet")
                    ));
                    let task_id = installer::next_task_id();
                    installer::install_local_package_with_progress(task_id, path, tx_drop.clone());
                    return true;
                }
            }
        }
        false
    });
    window.add_controller(drop_target);

    // 8. Sprawdzenie dostępnych aktualizacji w tle (badge na zakładce Zainstalowane)

    let badge_weak = installed_updates_badge.downgrade();
    let state = Rc::new(RefCell::new(AppState {
        active_view: View::Home,
        selected_category: "Wszystkie".to_string(),
        sort_order: SortOrder::Popular,
        search_query: String::new(),
        search_debounce: None,
        load_generation: 0,
        settings,
        header: header.clone(),
        stack: stack.clone(),
        content_scroll: content_scroll.clone(),
        content_container: content_container.clone(),
        nav_back_btn: nav_back_btn.clone(),
        search_entry: search_entry.clone(),
        tab_home_btn: tab_home_btn.clone(),
        tab_catalog_btn: tab_catalog_btn.clone(),
        tab_favorites_btn: tab_favorites_btn.clone(),
        tab_installed_btn: tab_installed_btn.clone(),
        tab_settings_btn: tab_settings_btn.clone(),
        saved_scroll_pos: 0.0,
        details_handle: None,
        details_actions: None,
        queue: Rc::new(RefCell::new(Vec::new())),
        cancelled: Rc::new(RefCell::new(HashSet::new())),
        queue_rows_container: glib::WeakRef::new(),
        queue_count_label: glib::WeakRef::new(),
        installed_updates_badge: badge_weak,
        progress_tx: progress_tx.clone(),
    }));

    // 9. Pętla postępu instalacji (kolejka + szafka + paski)
    {
        let s_loop = state.clone();
        let bs = bottom_shelf.clone();
        glib::spawn_future_local(async move {
            while let Ok(progress) = progress_rx.recv().await {
                handle_install_progress(&s_loop, &bs, progress);
            }
        });
    }

    // 10. Przycisk "‹ Wróć" w HeaderBarze
    let s_nav_back = state.clone();
    nav_back_btn.connect_clicked(move |_| {
        return_from_details(&s_nav_back);
    });

    // Obsługa bocznego przycisku myszy Wstecz (Button 8)
    let mouse_back_gesture = GestureClick::builder().button(8).build();
    let s_mouse_back = state.clone();
    mouse_back_gesture.connect_released(move |_, _, _, _| {
        let st = s_mouse_back.borrow();
        if st.stack.visible_child_name().as_deref() == Some("details") {
            if let Some(ref handle) = st.details_handle {
                if handle.close_lightbox_if_open() {
                    return;
                }
            }
            drop(st);
            return_from_details(&s_mouse_back);
        }
    });
    window.add_controller(mouse_back_gesture);

    // 11. Zakładki sidebara
    let s_home = state.clone();
    tab_home_btn.connect_clicked(move |_| {
        load_view(s_home.clone(), View::Home);
    });
    let s_cat = state.clone();
    tab_catalog_btn.connect_clicked(move |_| {
        s_cat.borrow_mut().selected_category = "Wszystkie".to_string();
        load_view(s_cat.clone(), View::Catalog);
    });
    let s_fav = state.clone();
    tab_favorites_btn.connect_clicked(move |_| {
        s_fav.borrow_mut().selected_category = "Wszystkie".to_string();
        load_view(s_fav.clone(), View::Favorites);
    });
    let s_inst = state.clone();
    tab_installed_btn.connect_clicked(move |_| {
        load_view(s_inst.clone(), View::Installed);
    });
    let s_sett = state.clone();
    tab_settings_btn.connect_clicked(move |_| {
        load_view(s_sett.clone(), View::Settings);
    });

    // 12. Wyszukiwarka z debouncem 280ms (filtruje na żywo)
    let s_search_entry = state.clone();
    search_entry.connect_search_changed(move |entry| {
        let text = entry.text().to_string();
        let mut st = s_search_entry.borrow_mut();
        st.search_query = text.clone();
        if let Some(old_source) = st.search_debounce.take() {
            old_source.remove();
        }
        drop(st);

        let s_delayed = s_search_entry.clone();
        let source_id = glib::timeout_add_local_once(
            std::time::Duration::from_millis(280),
            move || {
                s_delayed.borrow_mut().search_debounce = None;
                let q = s_delayed.borrow().search_query.clone();
                if !q.trim().is_empty() {
                    load_view(s_delayed.clone(), View::Search);
                } else {
                    load_view(s_delayed.clone(), View::Home);
                }
            },
        );
        s_search_entry.borrow_mut().search_debounce = Some(source_id);
    });

    // 13. Skróty klawiszowe (Escape, strzałki lightboxa, Ctrl+F / Ctrl+K)
    let key_controller = EventControllerKey::new();
    let s_keys = state.clone();
    let search_for_keys = search_entry.clone();
    let search_in_keys = search_for_keys.clone();
    key_controller.connect_key_pressed(move |_, keyval, _, modifiers| {
        if keyval == gdk4::Key::Escape {
            let st = s_keys.borrow();
            if st.stack.visible_child_name().as_deref() == Some("details") {
                if let Some(ref handle) = st.details_handle {
                    if handle.close_lightbox_if_open() {
                        return glib::Propagation::Stop;
                    }
                }
                drop(st);
                return_from_details(&s_keys);
                return glib::Propagation::Stop;
            }
        } else if keyval == gdk4::Key::Left {
            let st = s_keys.borrow();
            if st.stack.visible_child_name().as_deref() == Some("details") {
                if let Some(ref handle) = st.details_handle {
                    if handle.step_lightbox(-1) {
                        return glib::Propagation::Stop;
                    }
                }
            }
        } else if keyval == gdk4::Key::Right {
            let st = s_keys.borrow();
            if st.stack.visible_child_name().as_deref() == Some("details") {
                if let Some(ref handle) = st.details_handle {
                    if handle.step_lightbox(1) {
                        return glib::Propagation::Stop;
                    }
                }
            }
        } else if modifiers.contains(gdk4::ModifierType::CONTROL_MASK)
            && (keyval == gdk4::Key::f
                || keyval == gdk4::Key::F
                || keyval == gdk4::Key::k
                || keyval == gdk4::Key::K)
        {
            search_in_keys.grab_focus();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    window.add_controller(key_controller);

    // Ciepły start: wypełnij cache zainstalowanych pakietów w tle
    std::thread::spawn(installer::refresh_installed_cache);
    refresh_updates_badge(&state);

    if let Some(q) = initial_search.filter(|s| !s.trim().is_empty()) {
        search_for_keys.set_text(&q);
        state.borrow_mut().search_query = q;
        load_view(state.clone(), View::Search);
    } else {
        load_view(state.clone(), View::Home);
    }

    window.present();
}

// ============================================================================
// SIDEBAR
// ============================================================================
fn create_sidebar_tab(icon_name: &str, label_text: &str, is_active: bool) -> Button {
    let (btn, _) = create_sidebar_tab_with_badge(icon_name, label_text, is_active);
    btn
}

fn create_sidebar_tab_with_badge(
    icon_name: &str,
    label_text: &str,
    is_active: bool,
) -> (Button, Label) {
    let btn = Button::builder()
        .css_classes(if is_active {
            vec!["sidebar-tab-button", "active"]
        } else {
            vec!["sidebar-tab-button"]
        })
        .build();
    btn.set_cursor_from_name(Some("pointer"));

    let content = Box::builder()
        .orientation(Orientation::Horizontal)
        .spacing(12)
        .build();

    let icon = Image::builder()
        .icon_name(icon_name)
        .pixel_size(18)
        .build();

    let label = Label::builder()
        .label(label_text)
        .halign(Align::Start)
        .hexpand(true)
        .build();

    let badge = Label::builder()
        .label("0")
        .css_classes(["sidebar-badge-count"])
        .valign(Align::Center)
        .visible(false)
        .build();

    content.append(&icon);
    content.append(&label);
    content.append(&badge);
    btn.set_child(Some(&content));
    (btn, badge)
}

// ============================================================================
// ŁADOWANIE WIDOKÓW
// ============================================================================
fn update_sidebar_pills(st: &AppState, active: View) {
    let tabs = [
        (&st.tab_home_btn, View::Home),
        (&st.tab_catalog_btn, View::Catalog),
        (&st.tab_favorites_btn, View::Favorites),
        (&st.tab_installed_btn, View::Installed),
        (&st.tab_settings_btn, View::Settings),
    ];
    for (btn, view) in tabs {
        btn.remove_css_class("active");
        if active == view {
            btn.add_css_class("active");
        }
    }
    st.nav_back_btn.set_visible(false);
}

fn load_view(state: Rc<RefCell<AppState>>, view: View) {
    {
        let mut st = state.borrow_mut();
        st.active_view = view;
        st.load_generation += 1;
        update_sidebar_pills(&st, view);
    }

    if view == View::Installed {
        let stack;
        {
            let st = state.borrow_mut();
            if let Some(old) = st.stack.child_by_name("installed") {
                st.stack.remove(&old);
            }
            stack = st.stack.clone();
        }
        let s_cl = state.clone();
        let installed_view = ui::installed_view::create_installed_view(
            move || load_view(s_cl.clone(), View::Installed),
            {
                let s2 = state.clone();
                move |path| start_local_file(&s2, path)
            },
            {
                let s3 = state.clone();
                move || start_update_all(&s3)
            },
            {
                let s4 = state.clone();
                move |id: String, name: String| start_update_one(&s4, &id, &name)
            },
        );
        stack.add_named(&installed_view, Some("installed"));
        stack.set_visible_child_name("installed");
        return;
    }

    if view == View::Settings {
        let stack;
        {
            let st = state.borrow_mut();
            if let Some(old) = st.stack.child_by_name("settings") {
                st.stack.remove(&old);
            }
            stack = st.stack.clone();
        }
        let s_for_settings = state.clone();
        let settings_view = ui::settings_view::create_settings_view(move |new_settings| {
            s_for_settings.borrow_mut().settings = new_settings;
        });
        stack.add_named(&settings_view, Some("settings"));
        stack.set_visible_child_name("settings");
        return;
    }

    {
        let st = state.borrow_mut();
        st.stack.set_visible_child_name("browse");

        // Wyczyść dynamiczną zawartość kontenera browse
        while let Some(last) = st.content_container.last_child() {
            st.content_container.remove(&last);
        }
    }

    let (query, selected_cat, sort_order, arm64_only, gen) = {
        let st = state.borrow();
        (
            st.search_query.clone(),
            st.selected_category.clone(),
            st.sort_order,
            st.settings.filter_arm64_only,
            st.load_generation,
        )
    };

    match view {
        View::Home => render_home(state.clone(), gen),
        View::Catalog => render_catalog(state.clone(), gen, &selected_cat, sort_order, arm64_only),
        View::Favorites => {
            let favs = models::get_favorites();
            if favs.is_empty() {
                render_empty_state(&state, "Brak ulubionych aplikacji. Dodaj aplikację serduszkiem na karcie katalogu.");
            } else {
                append_flowbox_grid(&state, favs);
            }
        }
        View::Search => render_search(state.clone(), gen, &query, arm64_only),
        _ => {}
    }
}

// ============================================================================
// HOME — sekcje: Polecane (karuzela editorial), Kolejka, Aktualizacje, Popularne, Kategorie
// ============================================================================
fn render_home(state: Rc<RefCell<AppState>>, gen: u64) {
    let container = state.borrow().content_container.clone();

    // Szkielet ładowania
    let loading = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(12)
        .halign(Align::Center)
        .margin_top(60)
        .build();
    loading.append(&Spinner::builder().spinning(true).width_request(32).height_request(32).build());
    loading.append(
        &Label::builder()
            .label("Ładowanie wyboru redakcji…")
            .css_classes(["app-card-dev"])
            .build(),
    );
    container.append(&loading);
    let loading_weak = loading.downgrade();

    let (sender, receiver) = async_channel::bounded::<Vec<AppSummary>>(1);
    let s_clone = state.clone();

    glib::spawn_future_local(async move {
        if let Ok(items) = receiver.recv().await {
            let _ = gen;
            if s_clone.borrow().load_generation != gen {
                return;
            }
            if let Some(l) = loading_weak.upgrade() {
                l.set_visible(false);
            }
            build_home_content(&s_clone, items);
        }
    });

    std::thread::spawn(move || {
        let items = api::flathub::fetch_popular_flathub().unwrap_or_else(|_| {
            let mut curated = api::curated::get_curated_today();
            let featured = api::curated::get_featured();
            for f in featured {
                curated.retain(|c| c.id != f.id);
                curated.insert(0, f);
            }
            curated
        });
        let _ = sender.send_blocking(items);
    });
}

fn build_home_content(state: &Rc<RefCell<AppState>>, items: Vec<AppSummary>) {
    let container = state.borrow().content_container.clone();

    // --- Sekcja 1: Polecane (editorial featured, max 2) ---
    let featured_title = Label::builder()
        .label("Polecane dziś")
        .halign(Align::Start)
        .css_classes(["section-title"])
        .build();
    container.append(&featured_title);

    let featured: Vec<AppSummary> = if items.len() >= 2 {
        items.iter().take(2).cloned().collect()
    } else {
        api::curated::get_featured()
    };

    let carousel_box = Box::builder().orientation(Orientation::Vertical).spacing(8).build();
    if featured.is_empty() {
        container.append(&render_simple_empty("Brak polecanych aplikacji."));
    } else {
        let carousel = adw::Carousel::builder()
            .spacing(16)
            .orientation(Orientation::Horizontal)
            .build();

        for app in &featured {
            let card = create_featured_card(state, app);
            carousel.append(&card);
        }

        if featured.len() > 1 {
            let carousel_weak = carousel.downgrade();
            let idx = Cell::new(0usize);
            let count = featured.len();
            glib::timeout_add_local(std::time::Duration::from_secs(7), move || {
                if let Some(c) = carousel_weak.upgrade() {
                    if c.is_mapped() {
                        idx.set((idx.get() + 1) % count);
                        let page = c.nth_page(idx.get() as u32);
                        c.scroll_to(&page, true);
                    }
                    glib::ControlFlow::Continue
                } else {
                    glib::ControlFlow::Break
                }
            });
        }

        carousel_box.append(&carousel);
        let dots = adw::CarouselIndicatorDots::builder()
            .carousel(&carousel)
            .visible(featured.len() > 1)
            .halign(Align::Center)
            .css_classes(["featured-dots"])
            .build();
        carousel_box.append(&dots);
    }
    container.append(&carousel_box);

    // --- Sekcja 2: Kolejka instalacji ("Trwa instalacja") ---
    container.append(&build_queue_card(state));

    // --- Sekcja 3: Nowości i aktualizacje ---
    container.append(&build_updates_card(state));

    // --- Sekcja 4: Popularne ---
    let popular: Vec<AppSummary> = items.iter().skip(2).cloned().collect();
    if !popular.is_empty() {
        let popular_title = Label::builder()
            .label("Popularne w tym tygodniu")
            .halign(Align::Start)
            .css_classes(["section-title"])
            .margin_top(10)
            .build();
        container.append(&popular_title);
        append_flowbox_grid(state, popular);
    }

    // --- Sekcja 5: Kategorie w rzędzie chipów ---
    let cat_title = Label::builder()
        .label("Przeglądaj kategorie")
        .halign(Align::Start)
        .css_classes(["section-title"])
        .margin_top(10)
        .build();
    container.append(&cat_title);

    let cat_scroll = ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Automatic)
        .vscrollbar_policy(gtk4::PolicyType::Never)
        .propagate_natural_width(false)
        .propagate_natural_height(true)
        .hexpand(true)
        .build();
    let cat_bar = Box::builder().orientation(Orientation::Horizontal).spacing(8).build();
    for &cat in api::curated::CATEGORIES.iter().skip(1) {
        let pill = Button::builder()
            .label(cat)
            .css_classes(["category-pill"])
            .build();
        pill.set_cursor_from_name(Some("pointer"));
        let s_cl = state.clone();
        let cat_str = cat.to_string();
        pill.connect_clicked(move |_| {
            s_cl.borrow_mut().selected_category = cat_str.clone();
            load_view(s_cl.clone(), View::Catalog);
        });
        cat_bar.append(&pill);
    }
    cat_scroll.set_child(Some(&cat_bar));
    container.append(&cat_scroll);
}

fn create_featured_card(
    state: &Rc<RefCell<AppState>>,
    app: &AppSummary,
) -> Box {
    let app = app.clone();
    let card = Box::builder()
        .orientation(Orientation::Horizontal)
        .spacing(20)
        .valign(Align::Center)
        .hexpand(true)
        .css_classes(["featured-card"])
        .build();

    // Ikona + monogram
    let icon_overlay = Overlay::builder()
        .width_request(88)
        .height_request(88)
        .valign(Align::Center)
        .halign(Align::Start)
        .css_classes(["hero-icon-squircle"])
        .build();
    let first_char = app.name.chars().next().unwrap_or('A').to_uppercase().to_string();
    let monogram = Label::builder()
        .label(&first_char)
        .css_classes(["hero-icon-monogram"])
        .halign(Align::Center)
        .valign(Align::Center)
        .build();
    let icon_pic = Picture::builder()
        .can_shrink(true)
        .content_fit(gtk4::ContentFit::Cover)
        .width_request(88)
        .height_request(88)
        .css_classes(["hero-icon-squircle"])
        .build();
    icon_overlay.set_child(Some(&monogram));
    icon_overlay.add_overlay(&icon_pic);

    get_global_image_cache().register_app_icon(&app.id, &app.icon_url);
    get_global_image_cache().load_async(app.icon_url.clone(), {
        let pic_weak = icon_pic.downgrade();
        let card_weak = card.downgrade();
        let app_id = app.id.clone();
        move |tex_opt| {
            if let Some(pic) = pic_weak.upgrade() {
                if let Some(tex) = tex_opt {
                    pic.set_paintable(Some(&tex));
                    if let Some(c) = card_weak.upgrade() {
                        apply_featured_gradient(&c, &app_id, &tex);
                    }
                }
            }
        }
    });

    // Teksty
    let text_col = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(6)
        .hexpand(true)
        .valign(Align::Center)
        .build();

    let kicker = Label::builder()
        .label("Wybór redakcji")
        .halign(Align::Start)
        .css_classes(["hero-editorial-label"])
        .build();

    let title_lbl = Label::builder()
        .label(&app.name)
        .halign(Align::Start)
        .css_classes(["featured-title"])
        .ellipsize(gtk4::pango::EllipsizeMode::End)
        .max_width_chars(40)
        .build();

    let desc_lbl = Label::builder()
        .label(&app.summary)
        .halign(Align::Start)
        .wrap(true)
        .css_classes(["hero-spotlight-desc"])
        .max_width_chars(64)
        .lines(2)
        .build();

    let meta_lbl = Label::builder()
        .halign(Align::Start)
        .css_classes(["review-stars"])
        .build();
    meta_lbl.set_label(&format!(
        "★ {:.1}  •  {}",
        app.rating.unwrap_or(4.8),
        app.installs_display.as_deref().unwrap_or("Flathub")
    ));

    text_col.append(&kicker);
    text_col.append(&title_lbl);
    text_col.append(&desc_lbl);
    text_col.append(&meta_lbl);

    // Przycisk akcji
    let is_installed = installer::is_app_installed(&app.id, app.platform);
    let action_btn = Button::builder()
        .label(if is_installed { "Otwórz" } else { "Instaluj" })
        .css_classes(if is_installed {
            vec!["btn-open"]
        } else {
            vec!["btn-get-hero"]
        })
        .valign(Align::Center)
        .build();
    action_btn.set_cursor_from_name(Some("pointer"));
    crate::ui::register_install_button(&app.id, &action_btn);

    let app_for_btn = app.clone();
    let s_for_install = state.clone();
    action_btn.connect_clicked(move |btn| {
        if installer::is_app_installed(&app_for_btn.id, app_for_btn.platform) {
            let _ = installer::run_flatpak(&app_for_btn.id);
        } else {
            btn.set_label("Instalowanie…");
            btn.set_sensitive(false);
            start_install(&s_for_install, &app_for_btn);
        }
    });

    // Kliknięcie karty otwiera szczegóły
    let gesture = GestureClick::new();
    let s_for_open = state.clone();
    let app_for_open = app.clone();
    gesture.connect_released(move |_, _, _, _| {
        open_details(s_for_open.clone(), app_for_open.clone());
    });
    card.add_controller(gesture);

    card.append(&icon_overlay);
    card.append(&text_col);
    card.append(&action_btn);

    card
}

/// Gradient karty editorial wyprowadzony ze średniego koloru ikony aplikacji.
fn apply_featured_gradient(card: &Box, app_id: &str, tex: &gdk4::Texture) {
        let avg = average_texture_color(tex).unwrap_or_else(|| hash_color(app_id));
    let (r, g, b) = avg;

    let tag: String = app_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let css = format!(
        ".feat-grad-{tag} {{ background-image: linear-gradient(115deg, \
            rgba({r1}, {g1}, {b1}, 0.92) 0%, \
            rgba({r2}, {g2}, {b2}, 0.88) 55%, \
            rgba(18, 18, 22, 0.97) 100%); }}",
        tag = tag,
        r1 = (r * 255.0).clamp(40.0, 240.0) as u32,
        g1 = (g * 255.0).clamp(40.0, 240.0) as u32,
        b1 = (b * 255.0).clamp(40.0, 240.0) as u32,
        r2 = (r * 120.0).clamp(24.0, 150.0) as u32,
        g2 = (g * 120.0).clamp(24.0, 150.0) as u32,
        b2 = (b * 120.0).clamp(30.0, 160.0) as u32,
    );

    if let Some(display) = gdk4::Display::default() {
        let provider = gtk4::CssProvider::new();
        provider.load_from_string(&css);
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
        );
    }
    card.add_css_class(&format!("feat-grad-{tag}"));
}

/// Średni kolor tekstury (ARGB32 download: bajty w kolejności B,G,R,A).
fn average_texture_color(tex: &gdk4::Texture) -> Option<(f32, f32, f32)> {
    let w = tex.width().max(0) as usize;
    let h = tex.height().max(0) as usize;
    if w == 0 || h == 0 {
        return None;
    }
    let stride = w * 4;
    let mut data = vec![0u8; stride * h];
    tex.download(&mut data, stride);

    // Próbkowanie co drugi piksel dla wydajności
    let mut r = 0u64;
    let mut g = 0u64;
    let mut b = 0u64;
    let mut n = 0u64;
    for y in (0..h).step_by(2) {
        for x in (0..w).step_by(2) {
            let off = y * stride + x * 4;
            if off + 2 < data.len() {
                // premultiplied BGRA — odwróć premultiply przez alpha
                let a = data[off + 3] as u64;
                if a == 0 {
                    continue;
                }
                r += (data[off + 2] as u64 * 255) / a.max(1);
                g += (data[off + 1] as u64 * 255) / a.max(1);
                b += (data[off] as u64 * 255) / a.max(1);
                n += 1;
            }
        }
    }
    if n == 0 {
        return None;
    }
    Some((
        (r as f32 / n as f32) / 255.0,
        (g as f32 / n as f32) / 255.0,
        (b as f32 / n as f32) / 255.0,
    ))
}

/// Deterministyczna paleta brandu, gdy ikona nie jest dostępna (offline).
fn hash_color(app_id: &str) -> (f32, f32, f32) {
    const PALETTE: [(f32, f32, f32); 6] = [
        (0.20, 0.44, 0.85), // niebieski brand
        (0.28, 0.60, 0.78),
        (0.46, 0.38, 0.82),
        (0.18, 0.62, 0.55),
        (0.62, 0.40, 0.30),
        (0.30, 0.36, 0.62),
    ];
    let mut h: u64 = 0xcbf29ce484222325;
    for byte in app_id.bytes() {
        h = (h ^ byte as u64).wrapping_mul(0x100000001b3);
    }
    PALETTE[(h % 6) as usize]
}

// ============================================================================
// KOLEJKA INSTALACJI (karta "Trwa instalacja")
// ============================================================================
fn build_queue_card(state: &Rc<RefCell<AppState>>) -> Box {
    let card = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(10)
        .css_classes(["queue-card"])
        .visible(false)
        .build();

    let header_row = Box::builder()
        .orientation(Orientation::Horizontal)
        .spacing(12)
        .valign(Align::Center)
        .build();

    let icon = Image::builder()
        .icon_name("document-save-symbolic")
        .pixel_size(18)
        .build();

    let count_lbl = Label::builder()
        .label("Trwa instalacja")
        .halign(Align::Start)
        .hexpand(true)
        .css_classes(["compat-hero-title"])
        .build();

    header_row.append(&icon);
    header_row.append(&count_lbl);
    card.append(&header_row);

    let rows = Box::builder().orientation(Orientation::Vertical).spacing(8).build();
    card.append(&rows);

    state.borrow().queue_rows_container.set(Some(&rows));
    state.borrow().queue_count_label.set(Some(&count_lbl));

    card
}

// ============================================================================
// KARTA "NOWOŚCI I AKTUALIZACJE" (home, asynchronicznie)
// ============================================================================
fn build_updates_card(state: &Rc<RefCell<AppState>>) -> Box {
    let wrapper = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(10)
        .build();

    let title = Label::builder()
        .label("Nowości i aktualizacje")
        .halign(Align::Start)
        .css_classes(["section-title"])
        .build();
    wrapper.append(&title);

    let card = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(10)
        .css_classes(["whats-new-card"])
        .visible(false)
        .build();
    wrapper.append(&card);
    let card_weak = card.downgrade();

    let s_cl = state.clone();
    let card_for_load = card_weak.clone();

    let (sender, receiver) = async_channel::bounded::<Vec<PendingUpdate>>(1);
    glib::spawn_future_local(async move {
        if let Ok(updates) = receiver.recv().await {
            let Some(card) = card_for_load.upgrade() else { return };
            if updates.is_empty() {
                card.set_visible(true);
                let ok_row = Box::builder()
                    .orientation(Orientation::Horizontal)
                    .spacing(10)
                    .valign(Align::Center)
                    .build();
                ok_row.append(
                    &Image::builder()
                        .icon_name("emblem-ok-symbolic")
                        .pixel_size(16)
                        .build(),
                );
                ok_row.append(
                    &Label::builder()
                        .label("Wszystkie pakiety są aktualne")
                        .halign(Align::Start)
                        .css_classes(["app-card-dev"])
                        .build(),
                );
                card.append(&ok_row);
            } else {
                card.set_visible(true);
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

                let upd_all_btn = Button::builder()
                    .label("Aktualizuj wszystko")
                    .css_classes(["btn-get"])
                    .build();
                upd_all_btn.set_cursor_from_name(Some("pointer"));
                let s_all = s_cl.clone();
                upd_all_btn.connect_clicked(move |btn| {
                    btn.set_label("Aktualizowanie…");
                    btn.set_sensitive(false);
                    start_update_all(&s_all);
                });

                header_row.append(&header);
                header_row.append(&upd_all_btn);
                card.append(&header_row);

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
                    let s_one = s_cl.clone();
                    u_btn.connect_clicked(move |b| {
                        b.set_label("Aktualizowanie…");
                        b.set_sensitive(false);
                        start_update_one(&s_one, &id_c, &name_c);
                    });

                    u_row.append(&u_icon);
                    u_row.append(&u_lbl);
                    u_row.append(&u_btn);
                    card.append(&u_row);
                }
            }

        }
    });

    std::thread::spawn(move || {
        let updates = installer::list_available_updates();
        let _ = sender.send_blocking(updates);
    });

    wrapper
}

fn update_details_actions(state: &Rc<RefCell<AppState>>) {
    // Przyciski Instaluj/Otwórz są aktualizowane zdarzeniowo przez rejestr
    // w ui::mod (notify_install_started / notify_install_finished).
    let _ = state;
}

fn render_queue(state: &Rc<RefCell<AppState>>) {
    let (rows_weak, count_weak) = {
        let st = state.borrow();
        (st.queue_rows_container.clone(), st.queue_count_label.clone())
    };

    let Some(rows) = rows_weak.upgrade() else {
        return;
    };
    let count = state.borrow().queue.borrow().len();
    if let Some(label) = count_weak.upgrade() {
        let running = state.borrow().queue.borrow().iter().filter(|t| t.is_running()).count();
        label.set_label(&format!(
            "Kolejka instalacji ({})",
            if running > 0 { running } else { count }
        ));
    }

    while let Some(child) = rows.first_child() {
        rows.remove(&child);
    }

    let tasks: Vec<QueueTask> = state.borrow().queue.borrow().clone();
    for task in &tasks {
        let row = Box::builder()
            .orientation(Orientation::Horizontal)
            .spacing(12)
            .valign(Align::Center)
            .css_classes(["queue-row"])
            .build();

        // Ikona statusu
        let status_icon = match &task.status {
            TaskStatus::Running { .. } | TaskStatus::Queued => {
                let sp = Spinner::builder().spinning(true).build();
                Some(sp.upcast::<gtk4::Widget>())
            }
            TaskStatus::Done => Some(
                Image::builder()
                    .icon_name("emblem-ok-symbolic")
                    .pixel_size(16)
                    .css_classes(["queue-status-ok"])
                    .build()
                    .upcast(),
            ),
            TaskStatus::Failed(_) => Some(
                Image::builder()
                    .icon_name("dialog-error-symbolic")
                    .pixel_size(16)
                    .css_classes(["queue-status-fail"])
                    .build()
                    .upcast(),
            ),
            TaskStatus::Cancelled => Some(
                Image::builder()
                    .icon_name("process-stop-symbolic")
                    .pixel_size(16)
                    .css_classes(["app-card-dev"])
                    .build()
                    .upcast(),
            ),
        };
        if let Some(ic) = status_icon {
            ic.set_valign(Align::Center);
            row.append(&ic);
        }

        let text_col = Box::builder()
            .orientation(Orientation::Vertical)
            .spacing(2)
            .hexpand(true)
            .valign(Align::Center)
            .build();

        let name_lbl = Label::builder()
            .label(&task.name)
            .halign(Align::Start)
            .css_classes(["app-card-title"])
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .build();
        let status_lbl = Label::builder()
            .label(task.status_text())
            .halign(Align::Start)
            .wrap(true)
            .css_classes(["app-card-dev"])
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .max_width_chars(60)
            .build();
        text_col.append(&name_lbl);
        text_col.append(&status_lbl);

        if let TaskStatus::Running { fraction, .. } = &task.status {
            let bar = ProgressBar::builder()
                .fraction(fraction.clamp(0.0, 1.0))
                .css_classes(["shelf-progressbar"])
                .hexpand(true)
                .valign(Align::Center)
                .build();
            text_col.append(&bar);
        }

        row.append(&text_col);

        // Przycisk Anuluj dla aktywnych zadań
        if task.is_running() {
            let cancel_btn = Button::builder()
                .icon_name("process-stop-symbolic")
                .css_classes(["queue-icon-btn"])
                .tooltip_text("Anuluj zadanie")
                .valign(Align::Center)
                .build();
            cancel_btn.set_cursor_from_name(Some("pointer"));
            let s_cl = state.clone();
            let tid = task.id;
            cancel_btn.connect_clicked(move |_| {
                cancel_task_ui(&s_cl, tid);
            });
            row.append(&cancel_btn);
        }

        // Ponów po błędzie / anulowaniu
        if matches!(task.status, TaskStatus::Failed(_) | TaskStatus::Cancelled) {
            let retry_btn = Button::builder()
                .icon_name("view-refresh-symbolic")
                .css_classes(["queue-icon-btn"])
                .tooltip_text("Ponów zadanie")
                .valign(Align::Center)
                .build();
            retry_btn.set_cursor_from_name(Some("pointer"));
            let s_cl = state.clone();
            let tid = task.id;
            retry_btn.connect_clicked(move |_| {
                retry_task(&s_cl, tid);
            });
            row.append(&retry_btn);
        }

        // Zamknij zakończone zadania z listy
        if matches!(
            task.status,
            TaskStatus::Done | TaskStatus::Failed(_) | TaskStatus::Cancelled
        ) {
            let dismiss_btn = Button::builder()
                .icon_name("window-close-symbolic")
                .css_classes(["queue-icon-btn"])
                .tooltip_text("Usuń z listy")
                .valign(Align::Center)
                .build();
            dismiss_btn.set_cursor_from_name(Some("pointer"));
            let s_cl = state.clone();
            let tid = task.id;
            dismiss_btn.connect_clicked(move |_| {
                s_cl.borrow_mut().queue.borrow_mut().retain(|t| t.id != tid);
                render_queue(&s_cl);
            });
            row.append(&dismiss_btn);
        }

        rows.append(&row);
    }

    // Karta widoczna tylko gdy coś się dzieje
    let card = rows.parent();
    if let Some(card_widget) = card {
        card_widget.set_visible(count > 0);
    }

    update_details_actions(state);
}

fn queue_push(
    state: &Rc<RefCell<AppState>>,
    task_id: u64,
    app_id: String,
    name: String,
    icon_url: Option<String>,
    kind: TaskKind,
) {
    state.borrow_mut().queue.borrow_mut().push(QueueTask {
        id: task_id,
        app_id,
        name,
        icon_url,
        kind,
        status: TaskStatus::Queued,
    });
    render_queue(state);
}

fn start_install(state: &Rc<RefCell<AppState>>, app: &AppSummary) {
    let task_id = installer::next_task_id();
    let tx = state.borrow().progress_tx.clone();
    queue_push(
        state,
        task_id,
        app.id.clone(),
        app.name.clone(),
        Some(app.icon_url.clone()),
        TaskKind::Install,
    );
    ui::notify_install_started(&app.id);
    installer::install_flatpak_with_progress(
        task_id,
        &app.id,
        &app.name,
        Some(app.icon_url.clone()),
        tx,
    );
}

fn start_update_all(state: &Rc<RefCell<AppState>>) {
    let task_id = installer::next_task_id();
    let tx = state.borrow().progress_tx.clone();
    queue_push(
        state,
        task_id,
        String::new(),
        "Aktualizacja pakietów Flatpak".to_string(),
        None,
        TaskKind::UpdateAll,
    );
    ui::show_toast("Sprawdzanie i instalowanie aktualizacji Flatpak…");
    installer::update_all_flatpaks_with_progress(task_id, tx);
}

fn start_update_one(state: &Rc<RefCell<AppState>>, app_id: &str, app_name: &str) {
    let task_id = installer::next_task_id();
    let tx = state.borrow().progress_tx.clone();
    queue_push(
        state,
        task_id,
        app_id.to_string(),
        app_name.to_string(),
        None,
        TaskKind::Update,
    );
    installer::update_single_flatpak_with_progress(task_id, app_id, app_name, tx);
}

fn start_local_file(state: &Rc<RefCell<AppState>>, path: PathBuf) {
    let task_id = installer::next_task_id();
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("Pakiet lokalny")
        .to_string();
    let tx = state.borrow().progress_tx.clone();
    queue_push(state, task_id, String::new(), name.clone(), None, TaskKind::LocalFile(path.clone()));
    ui::show_toast(&format!("Rozpoczęto instalację pliku: {}", name));
    installer::install_local_package_with_progress(task_id, path, tx);
}

fn cancel_task_ui(state: &Rc<RefCell<AppState>>, task_id: u64) {
    state.borrow_mut().cancelled.borrow_mut().insert(task_id);
    installer::cancel_task(task_id);
    if let Some(task) = state.borrow_mut().queue.borrow_mut().iter_mut().find(|t| t.id == task_id) {
        task.status = TaskStatus::Cancelled;
    }
    render_queue(state);
    ui::show_toast("Anulowano zadanie");
}

fn retry_task(state: &Rc<RefCell<AppState>>, task_id: u64) {
    let task = state
        .borrow()
        .queue
        .borrow()
        .iter()
        .find(|t| t.id == task_id)
        .cloned();
    let Some(task) = task else { return };

    // Usuń stare zadanie i uruchom ponownie z nowym id
    state.borrow_mut().queue.borrow_mut().retain(|t| t.id != task_id);
    state.borrow_mut().cancelled.borrow_mut().remove(&task_id);
    render_queue(state);

    match &task.kind {
        TaskKind::Install => {
            let app = AppSummary {
                id: task.app_id.clone(),
                name: task.name.clone(),
                summary: String::new(),
                developer: String::new(),
                icon_url: task.icon_url.clone().unwrap_or_default(),
                platform: Platform::Flatpak,
                rating: None,
                rating_count: None,
                installs_display: None,
                supports_arm64: true,
                category: None,
                verified: false,
            };
            start_install(state, &app);
        }
        TaskKind::Update => start_update_one(state, &task.app_id, &task.name),
        TaskKind::UpdateAll => start_update_all(state),
        TaskKind::LocalFile(path) => start_local_file(state, path.clone()),
    }
}

/// Obsługa jednego zdarzenia postępu: kolejka, szafka, szczegóły, toasty.
fn handle_install_progress(
    state: &Rc<RefCell<AppState>>,
    shelf: &Rc<BottomShelfWidget>,
    progress: InstallProgress,
) {
    send_crystalde_progress(&progress);

    // 1. Kolejka
    let task_id = progress.task_id;
    let app_id = progress.app_id.clone();
    let is_finished = progress.is_finished;
    let error = progress.error.clone();

    {
        let queue_rc = state.borrow().queue.clone();
        let mut queue = queue_rc.borrow_mut();
        if let Some(task) = queue.iter_mut().find(|t| t.id == task_id) {
            if !is_finished {
                task.status = TaskStatus::Running {
                    fraction: progress.fraction,
                    text: progress.status_text.clone(),
                };
            }
        }
    }

    if !is_finished {
        render_queue(state);
    }

    // 2. Pływająca szafka
    update_bottom_shelf(shelf, &progress);

    // 3. Zakończenie zadania
    if is_finished {
        let cancelled = state.borrow().cancelled.borrow().contains(&task_id);
        let status = if cancelled {
            TaskStatus::Cancelled
        } else if let Some(err) = &error {
            TaskStatus::Failed(err.clone())
        } else {
            TaskStatus::Done
        };
        {
            let queue_rc = state.borrow().queue.clone();
            let mut q = queue_rc.borrow_mut();
            if let Some(task) = q.iter_mut().find(|t| t.id == task_id) {
                task.status = status;
            }
        }
        state.borrow().cancelled.borrow_mut().remove(&task_id);

        if !cancelled {
            if error.is_none() {
                if !app_id.is_empty() {
                    ui::notify_install_finished(&app_id, true);
                }
                ui::show_toast(&format!("Zainstalowano: {}", progress.app_name));
                let _ = std::process::Command::new("notify-send")
                    .args([
                        "-a",
                        "LStore",
                        &format!("Zainstalowano {}", progress.app_name),
                        &progress.status_text,
                    ])
                    .spawn();
            } else {
                if !app_id.is_empty() {
                    ui::notify_install_finished(&app_id, false);
                }
                ui::show_toast(&format!("Błąd instalacji {}: sprawdź kolejkę", progress.app_name));
            }
        }

        render_queue(state);

        // Odśwież badge aktualizacji po zakończeniu aktualizacji
        if !cancelled && error.is_none() {
            refresh_updates_badge(state);
        }

        // Jeśli był otwarty widok Zainstalowanych — odśwież listę
        let active = state.borrow().active_view;
        if active == View::Installed {
            load_view(state.clone(), View::Installed);
        }
    }

    // 4. Pasek postępu w widoku szczegółów bieżącej aplikacji
    update_details_progress(state, &progress);
}

fn refresh_updates_badge(state: &Rc<RefCell<AppState>>) {
    let badge_weak = state.borrow().installed_updates_badge.clone();
    let (tx, rx) = async_channel::bounded::<usize>(1);
    glib::spawn_future_local(async move {
        if let Ok(count) = rx.recv().await {
            if let Some(b) = badge_weak.upgrade() {
                b.set_visible(count > 0);
                if count > 0 {
                    b.set_label(&count.to_string());
                }
            }
        }
    });
    std::thread::spawn(move || {
        let count = installer::list_available_updates().len();
        let _ = tx.send_blocking(count);
    });
}

// ============================================================================
// PŁYWAJĄCA SZAFKA (podsąd postępu u dołu okna)
// ============================================================================
fn build_bottom_shelf() -> Rc<BottomShelfWidget> {
    let revealer = Revealer::builder()
        .transition_type(RevealerTransitionType::SlideUp)
        .transition_duration(280)
        .reveal_child(false)
        .valign(Align::End)
        .halign(Align::Center)
        .build();

    let shelf_box = Box::builder()
        .orientation(Orientation::Horizontal)
        .spacing(16)
        .css_classes(["bottom-shelf-dock"])
        .valign(Align::Center)
        .build();

    let icon_overlay = Overlay::builder()
        .width_request(44)
        .height_request(44)
        .valign(Align::Center)
        .css_classes(["icon-squircle"])
        .build();

    let icon_monogram = Label::builder()
        .label("L")
        .css_classes(["icon-monogram"])
        .halign(Align::Center)
        .valign(Align::Center)
        .build();

    let icon_pic = Picture::builder()
        .can_shrink(true)
        .content_fit(gtk4::ContentFit::Cover)
        .width_request(44)
        .height_request(44)
        .css_classes(["icon-squircle"])
        .build();

    icon_overlay.set_child(Some(&icon_monogram));
    icon_overlay.add_overlay(&icon_pic);

    let text_col = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(2)
        .hexpand(true)
        .build();

    let title_row = Box::builder()
        .orientation(Orientation::Horizontal)
        .spacing(8)
        .valign(Align::Center)
        .build();

    let title_label = Label::builder()
        .label("Instalator LStore")
        .halign(Align::Start)
        .css_classes(["shelf-title"])
        .build();

    let queue_badge = Label::builder()
        .label("W kolejce: 2")
        .css_classes(["queue-count-badge"])
        .visible(false)
        .valign(Align::Center)
        .build();

    title_row.append(&title_label);
    title_row.append(&queue_badge);

    let status_label = Label::builder()
        .label("Gotowe")
        .halign(Align::Start)
        .css_classes(["shelf-subtitle"])
        .ellipsize(gtk4::pango::EllipsizeMode::End)
        .max_width_chars(46)
        .build();

    let progress_bar = ProgressBar::builder()
        .fraction(0.0)
        .css_classes(["shelf-progressbar"])
        .build();

    text_col.append(&title_row);
    text_col.append(&status_label);
    text_col.append(&progress_bar);

    let action_btn = Button::builder()
        .label("Otwórz")
        .css_classes(["btn-open"])
        .visible(false)
        .valign(Align::Center)
        .build();
    action_btn.set_cursor_from_name(Some("pointer"));

    let close_btn = Button::builder()
        .label("✕")
        .css_classes(["btn-back"])
        .valign(Align::Center)
        .build();
    close_btn.set_cursor_from_name(Some("pointer"));

    shelf_box.append(&icon_overlay);
    shelf_box.append(&text_col);
    shelf_box.append(&action_btn);
    shelf_box.append(&close_btn);

    revealer.set_child(Some(&shelf_box));

    let rev_weak = revealer.downgrade();
    close_btn.connect_clicked(move |_| {
        if let Some(r) = rev_weak.upgrade() {
            r.set_reveal_child(false);
        }
    });

    let widget = Rc::new(BottomShelfWidget {
        revealer,
        icon_monogram,
        icon_pic,
        title_label,
        queue_badge,
        status_label,
        progress_bar,
        action_btn,
        active_downloads: RefCell::new(HashSet::new()),
        last_finished_app_id: RefCell::new(String::new()),
    });

    let w_cl = widget.clone();
    widget.action_btn.connect_clicked(move |_| {
        let app_id = w_cl.last_finished_app_id.borrow().clone();
        if !app_id.is_empty() {
            let _ = installer::run_flatpak(&app_id);
        }
    });

    widget
}

fn update_bottom_shelf(shelf: &Rc<BottomShelfWidget>, progress: &InstallProgress) {
    shelf.revealer.set_reveal_child(true);
    let first_c = progress
        .app_name
        .chars()
        .next()
        .unwrap_or('L')
        .to_uppercase()
        .to_string();
    shelf.icon_monogram.set_label(&first_c);
    shelf.title_label.set_label(&progress.app_name);
    shelf.status_label.set_label(&progress.status_text);
    shelf.progress_bar.set_fraction(progress.fraction.clamp(0.0, 1.0));

    if !progress.is_finished {
        shelf.action_btn.set_visible(false);
        if !progress.app_id.is_empty() {
            shelf
                .active_downloads
                .borrow_mut()
                .insert(progress.app_id.clone());
        }
    } else if !progress.app_id.is_empty() {
        shelf.active_downloads.borrow_mut().remove(&progress.app_id);
        if progress.error.is_none() {
            *shelf.last_finished_app_id.borrow_mut() = progress.app_id.clone();
            shelf.action_btn.set_visible(true);
            shelf.action_btn.set_label("Otwórz");
        }
    }

    let active_count = shelf.active_downloads.borrow().len();
    if active_count > 1 {
        shelf.queue_badge.set_label(&format!("W kolejce: {}", active_count));
        shelf.queue_badge.set_visible(true);
    } else {
        shelf.queue_badge.set_visible(false);
    }

    // Ikona z cache, jeśli znamy URL
    let resolved_icon = progress
        .icon_url
        .clone()
        .or_else(|| get_global_image_cache().get_app_icon_url(&progress.app_id));

    if let Some(url) = resolved_icon {
        let pic_weak = shelf.icon_pic.downgrade();
        let mono_weak = shelf.icon_monogram.downgrade();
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
    } else {
        shelf.icon_pic.set_paintable(None::<&gdk4::Texture>);
        shelf.icon_monogram.set_visible(true);
    }
}

// ============================================================================
// KATALOG (chipy kategorii + sortowanie + siatka)
// ============================================================================
fn render_catalog(
    state: Rc<RefCell<AppState>>,
    gen: u64,
    active_cat: &str,
    active_sort: SortOrder,
    arm64_only: bool,
) {
    let container = state.borrow().content_container.clone();

    // Chipy kategorii
    let cat_scroll = ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Automatic)
        .vscrollbar_policy(gtk4::PolicyType::Never)
        .propagate_natural_width(false)
        .propagate_natural_height(true)
        .hexpand(true)
        .build();

    let bar = Box::builder().orientation(Orientation::Horizontal).spacing(8).build();
    for &cat in api::curated::CATEGORIES {
        let is_active = cat == active_cat;
        let pill = Button::builder()
            .label(cat)
            .css_classes(if is_active {
                vec!["category-pill", "active"]
            } else {
                vec!["category-pill"]
            })
            .build();
        pill.set_cursor_from_name(Some("pointer"));

        let s_cl = state.clone();
        let cat_str = cat.to_string();
        pill.connect_clicked(move |_| {
            s_cl.borrow_mut().selected_category = cat_str.clone();
            load_view(s_cl.clone(), View::Catalog);
        });
        bar.append(&pill);
    }
    cat_scroll.set_child(Some(&bar));
    container.append(&cat_scroll);

    // Sortowanie
    let sort_box = Box::builder()
        .orientation(Orientation::Horizontal)
        .spacing(4)
        .css_classes(["filter-bar-container"])
        .halign(Align::Start)
        .build();
    let sort_options = [
        ("Popularne", SortOrder::Popular),
        ("Ocena", SortOrder::Rating),
        ("A–Z", SortOrder::NameAsc),
    ];
    for (lbl, ord) in sort_options {
        let s_btn = Button::builder()
            .label(lbl)
            .css_classes(if active_sort == ord {
                vec!["sort-pill", "active"]
            } else {
                vec!["sort-pill"]
            })
            .build();
        s_btn.set_cursor_from_name(Some("pointer"));

        let s_cl = state.clone();
        s_btn.connect_clicked(move |_| {
            s_cl.borrow_mut().sort_order = ord;
            load_view(s_cl.clone(), View::Catalog);
        });
        sort_box.append(&s_btn);
    }
    container.append(&sort_box);

    // Szkielet
    let skel = create_skeleton_grid();
    container.append(&skel);
    let skel_weak = skel.downgrade();

    let (sender, receiver) = async_channel::bounded::<Vec<AppSummary>>(1);
    let s_clone = state.clone();
    let cat_for_thread = active_cat.to_string();

    glib::spawn_future_local(async move {
        if let Ok(mut items) = receiver.recv().await {
            if s_clone.borrow().load_generation != gen {
                return;
            }
            if let Some(s) = skel_weak.upgrade() {
                s.set_visible(false);
            }
            sort_apps(&mut items, active_sort);
            if items.is_empty() {
                render_empty_state(&s_clone, "Nie znaleziono aplikacji w tej kategorii.");
            } else {
                append_flowbox_grid(&s_clone, items);
            }
        }
    });

    std::thread::spawn(move || {
        let live_res = if cat_for_thread == "Wszystkie" {
            api::flathub::fetch_popular_flathub()
        } else {
            api::flathub::fetch_flathub_by_category(&cat_for_thread)
        };

        let mut items = live_res.unwrap_or_else(|_| api::curated::get_curated_linux());
        if arm64_only {
            items.retain(|a| a.supports_arm64);
        }
        if cat_for_thread != "Wszystkie" {
            items.retain(|a| a.category.as_deref() == Some(cat_for_thread.as_str()));
            if items.is_empty() {
                // Offline: filtruj curated po kategorii
                items = api::curated::get_curated_linux()
                    .into_iter()
                    .filter(|a| a.category.as_deref() == Some(cat_for_thread.as_str()))
                    .collect();
            }
        }
        let _ = sender.send_blocking(items);
    });
}

fn sort_apps(apps: &mut [AppSummary], order: SortOrder) {
    match order {
        SortOrder::Popular => {}
        SortOrder::Rating => {
            apps.sort_by(|a, b| {
                let ra = a.rating.unwrap_or(0.0);
                let rb = b.rating.unwrap_or(0.0);
                rb.partial_cmp(&ra).unwrap_or(std::cmp::Ordering::Equal)
            });
        }
        SortOrder::NameAsc => {
            apps.sort_by_key(|a| a.name.to_lowercase());
        }
    }
}

// ============================================================================
// WYSZUKIWANIE
// ============================================================================
fn render_search(state: Rc<RefCell<AppState>>, gen: u64, query: &str, arm64_only: bool) {
    let container = state.borrow().content_container.clone();

    let trimmed = query.trim();
    if trimmed.is_empty() {
        // Odkrywanie: szybkie tagi + historia + propozycje
        let wrapper = Box::builder().orientation(Orientation::Vertical).spacing(10).build();

        let tags_row = Box::builder()
            .orientation(Orientation::Horizontal)
            .spacing(8)
            .valign(Align::Center)
            .build();

        let tags_lbl = Label::builder()
            .label("Popularne tagi:")
            .css_classes(["app-card-dev"])
            .build();
        tags_row.append(&tags_lbl);

        let quick_tags = [
            ("Gry", "game"),
            ("Przeglądarki", "browser"),
            ("Odtwarzacze", "vlc"),
            ("Komunikatory", "telegram"),
            ("Grafika", "blender"),
            ("Narzędzia", "flatseal"),
        ];

        for (display, q_val) in quick_tags {
            let btn = Button::builder()
                .label(display)
                .css_classes(["search-tag-pill"])
                .build();
            btn.set_cursor_from_name(Some("pointer"));
            let s_cl = state.clone();
            let q_str = q_val.to_string();
            btn.connect_clicked(move |_| {
                let entry = s_cl.borrow().search_entry.clone();
                entry.set_text(&q_str);
            });
            tags_row.append(&btn);
        }
        wrapper.append(&tags_row);

        let history = models::get_search_history();
        if !history.is_empty() {
            let hist_row = Box::builder()
                .orientation(Orientation::Horizontal)
                .spacing(8)
                .valign(Align::Center)
                .build();

            let hist_lbl = Label::builder()
                .label("Ostatnie wyszukiwania:")
                .css_classes(["app-card-dev"])
                .build();
            hist_row.append(&hist_lbl);

            for item in history.into_iter().take(6) {
                let pill = Button::builder()
                    .label(&item)
                    .css_classes(["search-tag-pill"])
                    .build();
                pill.set_cursor_from_name(Some("pointer"));
                let s_cl = state.clone();
                let q_str = item.clone();
                pill.connect_clicked(move |_| {
                    let entry = s_cl.borrow().search_entry.clone();
                    entry.set_text(&q_str);
                });
                hist_row.append(&pill);
            }

            let clear_btn = Button::builder()
                .label("Wyczyść")
                .css_classes(["search-tag-pill"])
                .build();
            clear_btn.set_cursor_from_name(Some("pointer"));
            let s_clear = state.clone();
            clear_btn.connect_clicked(move |_| {
                models::clear_search_history();
                ui::show_toast("Wyczyszczono historię wyszukiwania");
                load_view(s_clear.clone(), View::Search);
            });
            hist_row.append(&clear_btn);

            wrapper.append(&hist_row);
        }

        container.append(&wrapper);

        let suggestions_title = Label::builder()
            .label("Propozycje na start")
            .halign(Align::Start)
            .css_classes(["section-title"])
            .margin_top(10)
            .build();
        container.append(&suggestions_title);

        let suggestions: Vec<AppSummary> = api::curated::get_curated_today();
        let filtered: Vec<AppSummary> = if arm64_only {
            suggestions.into_iter().filter(|a| a.supports_arm64).collect()
        } else {
            suggestions
        };
        append_flowbox_grid(&state, filtered);
        return;
    }

    models::record_search_query(trimmed);

    let status_lbl = Label::builder()
        .label(format!("Wyniki wyszukiwania dla „{}”:", trimmed))
        .halign(Align::Start)
        .css_classes(["section-title"])
        .build();
    container.append(&status_lbl);

    let skel = create_skeleton_grid();
    container.append(&skel);
    let skel_weak = skel.downgrade();

    let (sender, receiver) = async_channel::bounded::<Vec<AppSummary>>(1);
    let s_clone = state.clone();
    let q = trimmed.to_string();

    glib::spawn_future_local(async move {
        if let Ok(mut results) = receiver.recv().await {
            if s_clone.borrow().load_generation != gen {
                return;
            }
            if let Some(s) = skel_weak.upgrade() {
                s.set_visible(false);
            }
            sort_apps(&mut results, SortOrder::Popular);
            if results.is_empty() {
                render_empty_state(&s_clone, "Nie znaleziono aplikacji spełniających kryteria.");
            } else {
                append_flowbox_grid(&s_clone, results);
            }
        }
    });

    std::thread::spawn(move || {
        let results = api::search_unified(&q, arm64_only).unwrap_or_default();
        let _ = sender.send_blocking(results);
    });
}

// ============================================================================
// SIATKA APLIKACJI (FlowBox — równe wysokości)
// ============================================================================
fn append_flowbox_grid(state: &Rc<RefCell<AppState>>, items: Vec<AppSummary>) {
    let container = state.borrow().content_container.clone();

    let flow = gtk4::FlowBox::builder()
        .column_spacing(14)
        .row_spacing(12)
        .homogeneous(true)
        .min_children_per_line(2)
        .max_children_per_line(4)
        .selection_mode(gtk4::SelectionMode::None)
        .activate_on_single_click(false)
        .hexpand(true)
        .valign(Align::Start)
        .css_classes(["app-flowbox"])
        .build();

    for app in items {
        let s_for_card = state.clone();
        let card = ui::app_card::create_app_card(
            app,
            move |selected| {
                open_details(s_for_card.clone(), selected);
            },
            {
                let s2 = state.clone();
                move |app_ref| start_install(&s2, app_ref)
            },
        );
        let child = gtk4::FlowBoxChild::builder()
            .css_classes(["flow-card-child"])
            .build();
        child.set_child(Some(&card));
        flow.append(&child);
    }

    container.append(&flow);
}

fn create_skeleton_grid() -> Box {
    let flow = gtk4::FlowBox::builder()
        .column_spacing(14)
        .row_spacing(12)
        .homogeneous(true)
        .min_children_per_line(2)
        .max_children_per_line(4)
        .selection_mode(gtk4::SelectionMode::None)
        .hexpand(true)
        .build();

    for _ in 0..6 {
        let card = Box::builder()
            .orientation(Orientation::Horizontal)
            .spacing(14)
            .css_classes(["skeleton-card"])
            .hexpand(true)
            .build();

        let icon = Box::builder()
            .css_classes(["skeleton-icon"])
            .valign(Align::Center)
            .build();

        let lines = Box::builder()
            .orientation(Orientation::Vertical)
            .spacing(8)
            .valign(Align::Center)
            .hexpand(true)
            .build();

        let l1 = Box::builder()
            .css_classes(["skeleton-line-title"])
            .halign(Align::Start)
            .build();

        let l2 = Box::builder()
            .css_classes(["skeleton-line-sub"])
            .halign(Align::Start)
            .build();

        lines.append(&l1);
        lines.append(&l2);

        let pill = Box::builder()
            .css_classes(["skeleton-pill"])
            .valign(Align::Center)
            .build();

        card.append(&icon);
        card.append(&lines);
        card.append(&pill);

        let child = gtk4::FlowBoxChild::builder()
            .css_classes(["flow-card-child"])
            .build();
        child.set_child(Some(&card));
        flow.append(&child);
    }

    let wrapper = Box::builder().orientation(Orientation::Vertical).build();
    wrapper.append(&flow);
    wrapper
}

fn render_simple_empty(text: &str) -> Box {
    let empty_box = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(12)
        .halign(Align::Center)
        .margin_top(40)
        .build();
    empty_box.append(
        &Label::builder()
            .label(text)
            .css_classes(["app-card-dev"])
            .build(),
    );
    empty_box
}

fn render_empty_state(state: &Rc<RefCell<AppState>>, text: &str) {
    let container = state.borrow().content_container.clone();
    let empty_box = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(12)
        .halign(Align::Center)
        .margin_top(60)
        .build();

    let icon = Image::builder()
        .icon_name("system-search-symbolic")
        .pixel_size(48)
        .opacity(0.4)
        .build();

    let empty_lbl = Label::builder()
        .label(text)
        .css_classes(["app-card-dev"])
        .build();

    empty_box.append(&icon);
    empty_box.append(&empty_lbl);
    container.append(&empty_box);
}

// ============================================================================
// SZCZEGÓŁY (widok + akcje w HeaderBarze)
// ============================================================================
fn open_details(state: Rc<RefCell<AppState>>, summary: AppSummary) {
    let s_back = state.clone();
    let s_switch = state.clone();
    let s_dev = state.clone();
    let s_install = state.clone();

    let on_install: Rc<dyn Fn(&AppSummary)> = Rc::new(move |app_ref| {
        start_install(&s_install, app_ref);
    });
    let on_select: Rc<dyn Fn(AppSummary)> = Rc::new(move |app| {
        open_details(s_switch.clone(), app);
    });

    let details_handle = ui::details_view::create_details_view(
        summary.clone(),
        move || {
            return_from_details(&s_back);
        },
        move |dev_query| {
            let entry = s_dev.borrow().search_entry.clone();
            entry.set_text(&dev_query);
            load_view(s_dev.clone(), View::Search);
        },
        on_install,
        on_select,
    );

    // Akcje w headerbarze: Instaluj/Otwórz + Odinstaluj
    let actions_box = build_details_actions(&state, &summary);
    state.borrow().header.pack_end(&actions_box);

    {
        let mut st = state.borrow_mut();
        if st.stack.visible_child_name().as_deref() == Some("browse") {
            st.saved_scroll_pos = st.content_scroll.vadjustment().value();
        }
        st.nav_back_btn.set_visible(true);
        st.details_handle = Some(details_handle.clone());
        st.details_actions = Some(actions_box);
        if let Some(old_child) = st.stack.child_by_name("details") {
            st.stack.remove(&old_child);
        }
        st.stack.add_named(&details_handle.root_widget, Some("details"));
        st.stack.set_visible_child_name("details");
    }

    // Pasek postępu w hero, jeśli zadanie dla tej aplikacji już trwa
    sync_details_progress_with_queue(&state, &details_handle, &summary.id);

    let summary_for_fetch = summary;
    let (sender, receiver) = async_channel::bounded::<Option<crate::models::AppDetails>>(1);
    let handle_for_async = details_handle;

    glib::spawn_future_local(async move {
        if let Ok(Some(details)) = receiver.recv().await {
            handle_for_async.populate_details(details);
        }
    });

    std::thread::spawn(move || {
        let details_res = api::fetch_details(&summary_for_fetch).ok();
        let _ = sender.send_blocking(details_res);
    });
}

fn build_details_actions(state: &Rc<RefCell<AppState>>, summary: &AppSummary) -> Box {
    let actions_box = Box::builder()
        .orientation(Orientation::Horizontal)
        .spacing(8)
        .valign(Align::Center)
        .build();

    let is_installed = installer::is_app_installed(&summary.id, summary.platform);

    let install_btn = Button::builder()
        .label(if is_installed { "Otwórz" } else { "Instaluj" })
        .css_classes(if is_installed {
            vec!["btn-open"]
        } else {
            vec!["btn-get-hero"]
        })
        .valign(Align::Center)
        .build();
    install_btn.set_cursor_from_name(Some("pointer"));
    crate::ui::register_install_button(&summary.id, &install_btn);

    let app_for_btn = summary.clone();
    let s_for_install = state.clone();
    install_btn.connect_clicked(move |btn| {
        if installer::is_app_installed(&app_for_btn.id, app_for_btn.platform) {
            let _ = installer::run_flatpak(&app_for_btn.id);
        } else {
            btn.set_label("Instalowanie…");
            btn.set_sensitive(false);
            start_install(&s_for_install, &app_for_btn);
        }
    });

    let remove_btn = Button::builder()
        .label("Odinstaluj")
        .css_classes(["btn-uninstall"])
        .valign(Align::Center)
        .visible(is_installed)
        .build();
    remove_btn.set_cursor_from_name(Some("pointer"));
    crate::ui::register_uninstall_button(&summary.id, &remove_btn);

    let app_id = summary.id.clone();
    let app_name = summary.name.clone();
    remove_btn.connect_clicked(move |btn| {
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

                    let id_ui = id_cl.clone();
                    let btn_inner = btn_clone.clone();
                    glib::spawn_future_local(async move {
                        if let Ok(r) = receiver.recv().await {
                            if r.is_ok() {
                                crate::ui::notify_uninstall_finished(&id_ui);
                                crate::ui::show_toast("Odinstalowano pakiet");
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

    actions_box.append(&install_btn);
    actions_box.append(&remove_btn);
    actions_box
}

fn return_from_details(state: &Rc<RefCell<AppState>>) {
    {
        let mut st = state.borrow_mut();
        st.nav_back_btn.set_visible(false);

        // Usuń akcje szczegółów z headerbara
        if let Some(actions) = st.details_actions.take() {
            actions.unparent();
        }

        if let Some(handle) = st.details_handle.take() {
            handle.set_task_progress(None, "");
        }

        st.stack.set_visible_child_name("browse");
    }

    // Wróć do poprzedniego widoku katalogu (przywróć pozycję przewijania)
    let (active_tab, scroll, saved_pos) = {
        let st = state.borrow();
        (st.active_view, st.content_scroll.clone(), st.saved_scroll_pos)
    };

    if active_tab == View::Favorites {
        load_view(state.clone(), View::Favorites);
    }

    let scroll_weak = scroll.downgrade();
    glib::idle_add_local_once(move || {
        if let Some(sc) = scroll_weak.upgrade() {
            sc.vadjustment().set_value(saved_pos);
        }
    });
}

fn update_details_progress(state: &Rc<RefCell<AppState>>, progress: &InstallProgress) {
    let handle = state.borrow().details_handle.clone();
    let Some(handle) = handle else { return };
    let current_id = handle.summary().id.clone();

    if !current_id.is_empty() && current_id == progress.app_id {
        if progress.is_finished {
            handle.set_task_progress(None, "");
        } else {
            handle.set_task_progress(Some(progress.fraction), &progress.status_text);
        }
    }
}

/// Gdy otwieramy szczegóły, a zadanie dla tej aplikacji już trwa — pokaż pasek.
fn sync_details_progress_with_queue(
    state: &Rc<RefCell<AppState>>,
    handle: &Rc<DetailsViewHandle>,
    app_id: &str,
) {
    let active_task = state
        .borrow()
        .queue
        .borrow()
        .iter()
        .find(|t| t.app_id == app_id && t.is_running())
        .cloned();

    if let Some(task) = active_task {
        if let TaskStatus::Running { fraction, text } = task.status {
            handle.set_task_progress(Some(fraction), &text);
        } else {
            handle.set_task_progress(Some(0.05), &task.status_text());
        }
    }
}

// ============================================================================
// IPC CRYSTALDE (Dynamic Island)
// ============================================================================
fn format_crystalde_progress_jsonl(progress: &InstallProgress) -> String {
    let id = if progress.app_id.is_empty() {
        "unknown"
    } else {
        progress.app_id.as_str()
    };
    let island_id = format!("lstore-install-{id}");
    if progress.is_finished {
        let (title, subtitle) = if let Some(err) = &progress.error {
            (format!("Błąd instalacji {}", progress.app_name), err.clone())
        } else {
            (
                format!("Zainstalowano {}", progress.app_name),
                "Gotowe do uruchomienia".to_string(),
            )
        };
        serde_json::json!({
            "op": "progress_done",
            "id": island_id,
            "title": title,
            "subtitle": subtitle,
        })
        .to_string()
    } else {
        let subtitle = if progress.status_text.trim().is_empty() {
            "Pobieranie paczki...".to_string()
        } else {
            progress.status_text.clone()
        };
        serde_json::json!({
            "op": "progress",
            "id": island_id,
            "title": format!("Instalacja {}", progress.app_name),
            "subtitle": subtitle,
            "fraction": progress.fraction.clamp(0.0, 1.0),
            "icon": "system-software-install-symbolic",
        })
        .to_string()
    }
}

fn send_crystalde_jsonl_to(sock_path: &std::path::Path, jsonl_line: &str) {
    use std::io::Write;
    if let Ok(mut stream) = std::os::unix::net::UnixStream::connect(sock_path) {
        let _ = stream.set_write_timeout(Some(std::time::Duration::from_millis(100)));
        let _ = writeln!(stream, "{jsonl_line}");
    }
}

fn send_crystalde_progress(progress: &InstallProgress) {
    static TX: std::sync::OnceLock<std::sync::mpsc::SyncSender<String>> = std::sync::OnceLock::new();
    let tx = TX.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::sync_channel::<String>(64);
        std::thread::Builder::new()
            .name("lstore-crystalde".into())
            .spawn(move || {
                while let Ok(line) = rx.recv() {
                    if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR") {
                        let sock = std::path::PathBuf::from(dir).join("crystalde.sock");
                        if sock.exists() {
                            send_crystalde_jsonl_to(&sock, &line);
                        }
                    }
                }
            })
            .expect("spawn crystalde ipc thread");
        tx
    });
    let _ = tx.try_send(format_crystalde_progress_jsonl(progress));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_search_cli_flags() {
        assert_eq!(parse_search_arg(["lstore"]), None);
        assert_eq!(
            parse_search_arg(["lstore", "--search", "firefox"]),
            Some("firefox".to_string())
        );
        assert_eq!(
            parse_search_arg(["lstore", "--search=obs studio"]),
            Some("obs studio".to_string())
        );
        assert_eq!(parse_search_arg(["lstore", "--search", "   "]), None);
        assert_eq!(parse_search_arg(["lstore", "--search="]), None);
    }

    #[test]
    fn formats_and_sends_crystalde_progress_jsonl() {
        let dir = std::env::temp_dir().join(format!("lstore-cd-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let sock = dir.join("crystalde.sock");
        let listener = std::os::unix::net::UnixListener::bind(&sock).unwrap();

        let p1 = InstallProgress {
            task_id: 1,
            app_id: "org.mozilla.firefox".into(),
            app_name: "Firefox".into(),
            platform: Platform::Flatpak,
            icon_url: None,
            fraction: 0.42,
            status_text: "Pobieranie paczki...".into(),
            is_finished: false,
            error: None,
        };
        let p2 = InstallProgress {
            task_id: 1,
            app_id: "org.mozilla.firefox".into(),
            app_name: "Firefox".into(),
            platform: Platform::Flatpak,
            icon_url: None,
            fraction: 1.0,
            status_text: "Zainstalowano!".into(),
            is_finished: true,
            error: None,
        };

        let l1 = format_crystalde_progress_jsonl(&p1);
        let l2 = format_crystalde_progress_jsonl(&p2);
        send_crystalde_jsonl_to(&sock, &l1);
        send_crystalde_jsonl_to(&sock, &l2);

        use std::io::BufRead;
        let (conn1, _) = listener.accept().unwrap();
        let mut s1 = String::new();
        std::io::BufReader::new(conn1).read_line(&mut s1).unwrap();
        let v1: serde_json::Value = serde_json::from_str(s1.trim()).unwrap();
        assert_eq!(v1["op"], "progress");
        assert_eq!(v1["id"], "lstore-install-org.mozilla.firefox");
        assert_eq!(v1["title"], "Instalacja Firefox");
        assert_eq!(v1["subtitle"], "Pobieranie paczki...");
        assert_eq!(v1["icon"], "system-software-install-symbolic");
        assert!((v1["fraction"].as_f64().unwrap() - 0.42).abs() < 1e-6);

        let (conn2, _) = listener.accept().unwrap();
        let mut s2 = String::new();
        std::io::BufReader::new(conn2).read_line(&mut s2).unwrap();
        let v2: serde_json::Value = serde_json::from_str(s2.trim()).unwrap();
        assert_eq!(v2["op"], "progress_done");
        assert_eq!(v2["id"], "lstore-install-org.mozilla.firefox");
        assert_eq!(v2["title"], "Zainstalowano Firefox");
        assert_eq!(v2["subtitle"], "Gotowe do uruchomienia");

        // Missing socket must be silently ignored without panic.
        send_crystalde_jsonl_to(&dir.join("missing.sock"), &l1);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
