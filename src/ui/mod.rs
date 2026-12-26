//! Okno, nawigacja i stan: co jest zainstalowane i co właśnie się dzieje.

mod files;
mod packages;
mod pages;
mod widgets;

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::{Rc, Weak};
use std::sync::mpsc::Sender;

use calcite::indicator::IndicatorBox;
use gtk4::prelude::*;
use gtk4::{gdk, gio, glib};

use crate::catalog::Catalog;
use crate::flatpak::{self, Action, Event, Installed, Job};
use crate::{amethyst, island, lpm, online};

pub fn setup_style() {
    if let Some(settings) = gtk4::Settings::default() {
        #[allow(deprecated)] // bez libadwaity to nadal jedyny przełącznik ciemnego motywu
        settings.set_gtk_application_prefer_dark_theme(true);
    }
    let Some(display) = gdk::Display::default() else { return };
    calcite::style::install(&display);
    let css = gtk4::CssProvider::new();
    css.load_from_string(include_str!("style.css"));
    gtk4::style_context_add_provider_for_display(&display, &css, gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION);
}

/// Uruchamia blokującą pracę w tle i oddaje wynik w wątku interfejsu.
pub fn background<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
    done: impl FnOnce(T) + 'static,
) {
    let (tx, rx) = async_channel::bounded(1);
    std::thread::spawn(move || {
        let _ = tx.send_blocking(work());
    });
    glib::spawn_future_local(async move {
        if let Ok(value) = rx.recv().await {
            done(value);
        }
    });
}

#[derive(Debug, Clone, PartialEq)]
pub enum Page {
    Home,
    Categories,
    Category(&'static str, &'static str),
    Search(String),
    /// Wszystkie flatpaki pasujące do zapytania.
    All(String),
    /// Pakiety z `lpm`; puste zapytanie to strona startowa działu.
    Packages(String),
    Package(String),
    /// Instalacja z pliku (Amethyst).
    Files,
    Favorites,
    Installed,
    Updates,
    Details(String),
}

impl Page {
    /// Pozycja w menu bocznym, pod którą leży strona.
    fn nav(&self) -> Option<usize> {
        match self {
            Page::Home => Some(0),
            Page::Categories | Page::Category(..) => Some(1),
            Page::Packages(_) | Page::Package(_) => Some(2),
            Page::Files => Some(3),
            Page::Favorites => Some(4),
            Page::Installed => Some(5),
            Page::Updates => Some(6),
            Page::Search(_) | Page::All(_) | Page::Details(_) => None,
        }
    }
}

const NAV: [(&str, &str, Page); 7] = [
    ("user-home-symbolic", "Odkrywaj", Page::Home),
    ("view-app-grid-symbolic", "Kategorie", Page::Categories),
    ("package-x-generic-symbolic", "Pakiety", Page::Packages(String::new())),
    ("document-open-symbolic", "Pliki", Page::Files),
    ("starred-symbolic", "Ulubione", Page::Favorites),
    ("folder-download-symbolic", "Zainstalowane", Page::Installed),
    ("software-update-available-symbolic", "Aktualizacje", Page::Updates),
];

pub struct Task {
    pub title: String,
    /// Aplikacje, których dotyczy zadanie.
    pub ids: Vec<String>,
    pub fraction: f64,
    pub status: String,
    cancel: libflatpak::gio::Cancellable,
}

/// Instalowanie albo usuwanie przez `lpm`; jedno naraz.
pub struct PackageJob {
    /// Nazwa pakietu.
    pub key: String,
    pub title: String,
    pub lines: Vec<String>,
    pub running: bool,
    cancel: lpm::Cancel,
}

/// Co pokazuje przycisk przy aplikacji.
#[derive(Debug, PartialEq)]
pub enum ButtonState {
    Get,
    Open,
    Update,
    Busy(Option<u32>),
}

/// Odświeżenie widżetu; `false`, gdy widżetu już nie ma.
pub type Watcher = Box<dyn Fn(&Store) -> bool>;

pub struct Store {
    /// Dla widżetów, które budują się od nowa przy zmianie stanu.
    pub this: Weak<Store>,
    /// Rośnie, gdy `lpm` przyniesie coś nowego.
    pub lpm_revision: Cell<u64>,
    /// `None`: zapytanie jest w drodze.
    package_results: RefCell<HashMap<String, Option<Result<lpm::Results, String>>>>,
    pub packages_installed: RefCell<Vec<lpm::Entry>>,
    pub package_job: RefCell<Option<PackageJob>>,
    package_wait: Cell<u64>,
    pub window: gtk4::ApplicationWindow,
    app: gtk4::Application,
    content: gtk4::Stack,
    nav: IndicatorBox,
    nav_buttons: Vec<gtk4::Button>,
    updates_badge: gtk4::Label,
    search_entry: gtk4::SearchEntry,
    queue_card: gtk4::Box,
    queue_label: gtk4::Label,
    queue_bar: gtk4::ProgressBar,
    toast_box: gtk4::Revealer,
    toast_label: gtk4::Label,
    /// Numer ostatniego powiadomienia: tylko jego licznik je chowa.
    toast_seq: Rc<Cell<u64>>,

    pub catalog: RefCell<Rc<Catalog>>,
    pub loading: Cell<bool>,
    popular: RefCell<HashMap<String, usize>>,
    pub installed: RefCell<HashMap<String, Installed>>,
    pub favorites: RefCell<HashSet<String>>,
    pub tasks: RefCell<Vec<(u64, Task)>>,
    jobs: Sender<Job>,
    next_job: Cell<u64>,
    history: RefCell<Vec<Page>>,
    page: RefCell<Page>,
    /// Przyciski i paski widoczne na ekranie; odświeżane przy każdej zmianie stanu.
    pub watchers: RefCell<Vec<Watcher>>,
}

fn favorites_path() -> PathBuf {
    glib::user_config_dir().join("lstore").join("favorites.json")
}

fn load_favorites() -> HashSet<String> {
    std::fs::read_to_string(favorites_path())
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.as_array().cloned())
        .into_iter()
        .flatten()
        // Starsza wersja zapisywała całe obiekty, nowa same identyfikatory.
        .filter_map(|v| v.as_str().or_else(|| v["id"].as_str()).map(str::to_string))
        .collect()
}

impl Store {
    pub fn new(app: &gtk4::Application) -> Rc<Store> {
        let window = gtk4::ApplicationWindow::builder()
            .application(app)
            .title("LStore")
            .default_width(1180)
            .default_height(760)
            .css_classes(["lstore"])
            .build();
        // Własna, niewidoczna belka: przyciski okna siedzą w menu bocznym.
        window.set_titlebar(Some(&gtk4::Box::builder().visible(false).build()));

        let sidebar = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(10)
            .width_request(232)
            .css_classes(["sidebar"])
            .build();
        let controls = gtk4::Box::builder().spacing(8).css_classes(["window-row"]).build();
        controls.append(&gtk4::WindowControls::new(gtk4::PackType::Start));
        controls.append(&gtk4::Box::builder().hexpand(true).build());
        controls.append(&gtk4::WindowControls::new(gtk4::PackType::End));
        let handle = gtk4::WindowHandle::new();
        handle.set_child(Some(&controls));
        sidebar.append(&handle);
        let brand = gtk4::Box::builder().spacing(10).css_classes(["brand"]).build();
        brand.append(&gtk4::Label::builder().label("◆").css_classes(["brand-mark"]).build());
        brand.append(&gtk4::Label::builder().label("LStore").css_classes(["brand-name"]).build());
        brand.append(&gtk4::Label::builder().label("+ lpm").css_classes(["brand-lpm"]).build());
        sidebar.append(&brand);

        let search_entry = gtk4::SearchEntry::builder()
            .placeholder_text("Szukaj programów")
            .search_delay(120)
            .css_classes(["store-search"])
            .build();
        sidebar.append(&search_entry);

        let nav = IndicatorBox::new();
        nav.set_radius(11.0);
        let updates_badge = gtk4::Label::builder()
            .css_classes(["badge"])
            .valign(gtk4::Align::Center)
            .visible(false)
            .build();
        let nav_buttons: Vec<gtk4::Button> = NAV
            .iter()
            .enumerate()
            .map(|(i, (icon, label, _))| {
                let row = gtk4::Box::builder().spacing(12).build();
                row.append(&gtk4::Image::from_icon_name(icon));
                row.append(&gtk4::Label::builder().label(*label).xalign(0.0).hexpand(true).build());
                if i == 6 {
                    row.append(&updates_badge);
                }
                let button = gtk4::Button::builder().child(&row).css_classes(["nav"]).build();
                nav.append(&button);
                button
            })
            .collect();
        sidebar.append(&nav);
        sidebar.append(&gtk4::Box::builder().vexpand(true).build());

        let queue_label = gtk4::Label::builder().xalign(0.0).ellipsize(gtk4::pango::EllipsizeMode::End).build();
        let queue_bar = gtk4::ProgressBar::new();
        let queue_card = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(8)
            .css_classes(["queue-card"])
            .visible(false)
            .build();
        queue_card.append(&queue_label);
        queue_card.append(&queue_bar);
        sidebar.append(&queue_card);

        let content = gtk4::Stack::builder()
            .hexpand(true)
            .vexpand(true)
            .transition_duration(220)
            .build();

        let toast_label = gtk4::Label::builder().wrap(true).max_width_chars(60).build();
        let toast_inner = gtk4::Box::builder().css_classes(["toast"]).build();
        toast_inner.append(&toast_label);
        let toast_box = gtk4::Revealer::builder()
            .transition_type(gtk4::RevealerTransitionType::SlideUp)
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::End)
            .can_target(false)
            .child(&toast_inner)
            .build();
        let overlay = gtk4::Overlay::new();
        overlay.set_child(Some(&content));
        overlay.add_overlay(&toast_box);

        let root = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        root.append(&sidebar);
        root.append(&overlay);
        window.set_child(Some(&root));

        let (event_tx, event_rx) = async_channel::unbounded();
        let store = Rc::new_cyclic(|this| Store {
            this: this.clone(),
            lpm_revision: Cell::new(0),
            package_results: RefCell::default(),
            packages_installed: RefCell::default(),
            package_job: RefCell::default(),
            package_wait: Cell::new(0),
            window,
            app: app.clone(),
            content,
            nav,
            nav_buttons,
            updates_badge,
            search_entry,
            queue_card,
            queue_label,
            queue_bar,
            toast_box,
            toast_label,
            toast_seq: Rc::default(),
            catalog: RefCell::default(),
            loading: Cell::new(true),
            popular: RefCell::default(),
            installed: RefCell::default(),
            favorites: RefCell::new(load_favorites()),
            tasks: RefCell::default(),
            jobs: flatpak::start_worker(event_tx),
            next_job: Cell::new(1),
            history: RefCell::default(),
            page: RefCell::new(Page::Home),
            watchers: RefCell::default(),
        });
        store.wire(event_rx);
        store.render(gtk4::StackTransitionType::None);
        store.load();
        store.refresh_packages();
        store
    }

    fn wire(self: &Rc<Self>, events: async_channel::Receiver<Event>) {
        for (button, (.., page)) in self.nav_buttons.iter().zip(NAV) {
            let this = self.clone();
            button.connect_clicked(move |_| this.open_root(page.clone()));
        }

        let this = self.clone();
        self.search_entry.connect_search_changed(move |e| {
            let query = e.text().trim().to_string();
            let current = this.page.borrow().clone();
            match (query.is_empty(), current) {
                (false, Page::Search(_)) => this.replace(Page::Search(query)),
                (false, Page::Packages(old)) if !old.is_empty() => this.replace(Page::Packages(query)),
                (false, Page::Packages(_) | Page::Package(_)) => this.open(Page::Packages(query)),
                (false, _) => this.open(Page::Search(query)),
                (true, Page::Search(_)) => this.back(),
                (true, Page::Packages(old)) if !old.is_empty() => this.back(),
                _ => {}
            }
        });
        self.search_entry.connect_stop_search(|e| e.set_text(""));

        let keys = gtk4::EventControllerKey::new();
        keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let this = self.clone();
        keys.connect_key_pressed(move |_, key, _, state| {
            let ctrl = state.contains(gdk::ModifierType::CONTROL_MASK);
            let alt = state.contains(gdk::ModifierType::ALT_MASK);
            if ctrl && matches!(key, gdk::Key::k | gdk::Key::f) {
                this.search_entry.grab_focus();
            } else if alt && key == gdk::Key::Left {
                this.back();
            } else if ctrl && key == gdk::Key::q {
                this.window.close();
            } else {
                return glib::Propagation::Proceed;
            }
            glib::Propagation::Stop
        });
        self.window.add_controller(keys);

        let drop = gtk4::DropTarget::new(gio::File::static_type(), gdk::DragAction::COPY);
        let this = self.clone();
        drop.connect_drop(move |_, value, _, _| {
            let path = value.get::<gio::File>().ok().and_then(|f| f.path());
            match path {
                Some(path) => {
                    this.open_file(path);
                    true
                }
                None => false,
            }
        });
        self.window.add_controller(drop);

        // Zamknięcie w trakcie instalacji chowa okno; program kończy się po pracy.
        let this = self.clone();
        self.window.connect_close_request(move |window| {
            if this.tasks.borrow().is_empty() && !this.package_busy() {
                return glib::Propagation::Proceed;
            }
            window.set_visible(false);
            glib::Propagation::Stop
        });

        let this = self.clone();
        glib::spawn_future_local(async move {
            while let Ok(event) = events.recv().await {
                this.handle(event);
            }
        });
    }

    fn load(self: &Rc<Self>) {
        let this = self.clone();
        background(
            || (Catalog::load(&flatpak::sources()), flatpak::installed(false)),
            move |(catalog, installed)| {
                *this.catalog.borrow_mut() = Rc::new(catalog);
                *this.installed.borrow_mut() = installed;
                this.loading.set(false);
                this.render(gtk4::StackTransitionType::Crossfade);
                this.refresh_online();
            },
        );
    }

    /// Rzeczy z sieci dochodzą po pokazaniu katalogu z dysku.
    fn refresh_online(self: &Rc<Self>) {
        let this = self.clone();
        background(online::popular, move |ids| {
            *this.popular.borrow_mut() = ids.into_iter().enumerate().map(|(i, id)| (id, i)).collect();
            if *this.page.borrow() == Page::Home {
                this.render(gtk4::StackTransitionType::Crossfade);
            }
        });
        let this = self.clone();
        background(
            || flatpak::refresh_catalogs(false).then(|| Catalog::load(&flatpak::sources())),
            move |catalog| {
                if let Some(catalog) = catalog {
                    *this.catalog.borrow_mut() = Rc::new(catalog);
                }
                this.refresh_installed(true);
            },
        );
    }

    pub fn refresh_installed(self: &Rc<Self>, check_updates: bool) {
        let this = self.clone();
        background(
            move || flatpak::installed(check_updates),
            move |mut installed| {
                // Bez sprawdzania (brak sieci) zostają wcześniejsze wyniki.
                if !check_updates {
                    for (id, old) in this.installed.borrow().iter() {
                        if let Some(new) = installed.get_mut(id) {
                            new.has_update = old.has_update;
                        }
                    }
                }
                *this.installed.borrow_mut() = installed;
                this.changed();
                if matches!(*this.page.borrow(), Page::Installed | Page::Updates) {
                    this.render(gtk4::StackTransitionType::None);
                }
            },
        );
    }

    pub fn rank(&self) -> impl Fn(&str) -> usize + '_ {
        let popular = self.popular.borrow();
        move |id| popular.get(id).copied().unwrap_or(usize::MAX)
    }

    pub fn present(&self) {
        self.window.present();
    }

    // --- Nawigacja ---------------------------------------------------------

    pub fn open(self: &Rc<Self>, page: Page) {
        if *self.page.borrow() == page {
            return;
        }
        let previous = self.page.replace(page);
        self.history.borrow_mut().push(previous);
        self.render(gtk4::StackTransitionType::SlideLeft);
    }

    fn open_root(self: &Rc<Self>, page: Page) {
        self.history.borrow_mut().clear();
        *self.page.borrow_mut() = page;
        if !self.search_entry.text().is_empty() {
            self.search_entry.set_text("");
        }
        self.render(gtk4::StackTransitionType::Crossfade);
    }

    /// Zmiana strony bez wpisu w historii (kolejne litery wyszukiwania).
    fn replace(self: &Rc<Self>, page: Page) {
        *self.page.borrow_mut() = page;
        self.render(gtk4::StackTransitionType::None);
    }

    pub fn back(self: &Rc<Self>) {
        let previous = self.history.borrow_mut().pop();
        if let Some(page) = previous {
            *self.page.borrow_mut() = page;
            let keeps_query = matches!(&*self.page.borrow(), Page::Search(_))
                || matches!(&*self.page.borrow(), Page::Packages(q) if !q.is_empty());
            if !keeps_query && !self.search_entry.text().is_empty() {
                self.search_entry.set_text("");
            }
            self.render(gtk4::StackTransitionType::SlideRight);
        }
    }

    pub fn search(self: &Rc<Self>, query: &str) {
        self.search_entry.set_text(query);
        self.search_entry.grab_focus();
    }

    pub fn render(self: &Rc<Self>, transition: gtk4::StackTransitionType) {
        let page = self.page.borrow().clone();
        self.watchers.borrow_mut().clear();
        let widget = pages::build(self, &page);
        let old = self.content.visible_child();
        self.content.add_child(&widget);
        self.content.set_transition_type(transition);
        self.content.set_visible_child(&widget);
        if let Some(old) = old {
            let content = self.content.clone();
            // Stara strona znika dopiero po przejściu.
            glib::timeout_add_local_once(std::time::Duration::from_millis(260), move || {
                if old.parent().is_some() && content.visible_child().as_ref() != Some(&old) {
                    content.remove(&old);
                }
            });
        }
        let selected = page.nav();
        for (i, button) in self.nav_buttons.iter().enumerate() {
            if selected == Some(i) {
                button.add_css_class("current");
            } else {
                button.remove_css_class("current");
            }
        }
        self.nav.select(selected.map(|i| self.nav_buttons[i].upcast_ref()));
        self.changed();
    }

    // --- Pakiety z lpm -------------------------------------------------------

    fn bump(&self) {
        self.lpm_revision.set(self.lpm_revision.get() + 1);
        self.changed();
    }

    pub fn refresh_packages(self: &Rc<Self>) {
        let this = self.clone();
        background(lpm::installed, move |entries| {
            *this.packages_installed.borrow_mut() = entries;
            this.bump();
        });
    }

    /// Pyta `lpm` dopiero, gdy ktoś przestanie pisać.
    pub fn find_packages(&self, query: &str) {
        let wait = self.package_wait.get() + 1;
        self.package_wait.set(wait);
        if self.package_results.borrow().contains_key(query) {
            return;
        }
        let Some(this) = self.this.upgrade() else { return };
        let query = query.to_string();
        glib::timeout_add_local_once(std::time::Duration::from_millis(400), move || {
            if this.package_wait.get() != wait {
                return;
            }
            this.package_results.borrow_mut().insert(query.clone(), None);
            let (store, asked) = (this.clone(), query.clone());
            background(
                move || lpm::search(&query),
                move |result| {
                    store.package_results.borrow_mut().insert(asked, Some(result));
                    store.bump();
                },
            );
        });
    }

    pub fn packages_for(&self, query: &str) -> Option<Result<lpm::Results, String>> {
        self.package_results.borrow().get(query).cloned().flatten()
    }

    pub fn package(&self, name: &str) -> Option<lpm::Package> {
        self.package_results
            .borrow()
            .values()
            .filter_map(|r| r.as_ref()?.as_ref().ok())
            .find_map(|r| r.packages.iter().find(|p| p.name == name).cloned())
    }

    pub fn package_busy(&self) -> bool {
        self.package_job.borrow().as_ref().is_some_and(|j| j.running)
    }

    /// Najpierw pokazuje polecenie i pyta.
    pub fn change_package(self: &Rc<Self>, remove: bool, source: &str, id: &str, name: &str) {
        if self.package_busy() {
            self.toast("Poczekaj, aż skończy się poprzednia instalacja");
            return;
        }
        let (source, id, name) = (source.to_string(), id.to_string(), name.to_string());
        let this = self.clone();
        let (asked_source, asked_id) = (source.clone(), id.clone());
        background(
            move || lpm::plan(remove, &asked_source, &asked_id),
            move |plan| {
                let plan = match plan {
                    Ok(plan) => plan,
                    Err(e) => return this.toast(&e),
                };
                let (question, button) = if remove {
                    (format!("Usunąć {name}?"), "Usuń")
                } else {
                    (format!("Zainstalować {name} ({source})?"), "Zainstaluj")
                };
                let mut detail = plan.commands.join("\n");
                if let Some(warning) = &plan.warning {
                    detail = format!("{warning}\n\n{detail}");
                }
                let store = this.clone();
                this.confirm(&question, &detail, button, move || {
                    store.start_package(remove, source.clone(), id.clone(), name.clone());
                });
            },
        );
    }

    fn start_package(self: &Rc<Self>, remove: bool, source: String, id: String, name: String) {
        if self.package_busy() {
            return;
        }
        let verb = if remove { "Usuwanie" } else { "Instalacja" };
        let title = format!("{verb}: {name} ({source})");
        let key = name.clone();
        self.start_job(key, title, move |lines, cancel| lpm::change(remove, &source, &id, &name, lines, cancel));
    }

    /// Jedna praca `lpm` albo Amethysta naraz, z dziennikiem i możliwością przerwania.
    fn start_job(
        self: &Rc<Self>,
        key: String,
        title: String,
        work: impl FnOnce(async_channel::Sender<String>, &lpm::Cancel) -> Result<(), String> + Send + 'static,
    ) {
        if self.package_busy() {
            self.toast("Poczekaj, aż skończy się poprzednia praca");
            return;
        }
        let cancel = lpm::Cancel::default();
        *self.package_job.borrow_mut() = Some(PackageJob {
            key,
            title: title.clone(),
            lines: Vec::new(),
            running: true,
            cancel: cancel.clone(),
        });
        self.changed();
        self.toast(&title);

        let (tx, rx) = async_channel::unbounded::<String>();
        let this = self.clone();
        glib::spawn_future_local(async move {
            while let Ok(line) = rx.recv().await {
                if let Some(job) = this.package_job.borrow_mut().as_mut() {
                    job.lines.push(line);
                    if job.lines.len() > 8 {
                        job.lines.remove(0);
                    }
                }
                this.changed();
            }
        });
        let this = self.clone();
        background(
            move || work(tx, &cancel),
            move |result| {
                let message = match &result {
                    Ok(()) => format!("{title} — gotowe"),
                    Err(e) => format!("{title} — {e}"),
                };
                if let Some(job) = this.package_job.borrow_mut().as_mut() {
                    job.running = false;
                    job.title = message.clone();
                }
                this.toast(&message);
                // stan „zainstalowany” w wynikach jest już nieaktualny
                this.package_results.borrow_mut().clear();
                this.refresh_packages();
                let page = this.page.borrow().clone();
                if matches!(page, Page::Search(_) | Page::Packages(_) | Page::Installed) {
                    this.render(gtk4::StackTransitionType::None);
                }
                if this.tasks.borrow().is_empty() && !this.window.is_visible() {
                    this.app.quit();
                }
            },
        );
    }

    // --- Amethyst ------------------------------------------------------------

    fn install_file(self: &Rc<Self>, path: PathBuf, name: String, kind: amethyst::Kind) {
        if let Some(why) = amethyst::missing(kind) {
            self.toast(&format!("Nie mogę zainstalować {name}: {why}"));
            return;
        }
        let this = self.clone();
        self.confirm(
            &format!("Zainstalować {name}?"),
            &format!(
                "{}: {}.\nInstalacja uruchamia zawartość pliku. Instaluj tylko pliki, którym ufasz.",
                kind.title(),
                kind.how()
            ),
            "Zainstaluj",
            move || {
                let (path, title) = (path.clone(), format!("Instalacja: {name}"));
                this.open_root(Page::Files);
                this.start_job(files::JOB.into(), title, move |lines, cancel| {
                    amethyst::install_file(&path, lines, cancel)
                });
            },
        );
    }

    pub fn install_aur(self: &Rc<Self>, id: &str, name: &str) {
        let (this, id, name) = (self.clone(), id.to_string(), name.to_string());
        self.confirm(
            &format!("Zainstalować {name} z AUR?"),
            "To skrypt od użytkowników, który zostanie zbudowany i uruchomiony w kontenerze Archa bez przeglądania.",
            "Zainstaluj",
            move || {
                let id = id.clone();
                this.start_job(name.clone(), format!("Instalacja: {name} (AUR)"), move |lines, cancel| {
                    amethyst::install_aur(&id, lines, cancel)
                });
            },
        );
    }

    pub fn remove_file_app(self: &Rc<Self>, record: &amethyst::Record) {
        let (this, record) = (self.clone(), record.clone());
        self.confirm(
            &format!("Odinstalować {}?", record.name),
            "Amethyst usunie program i jego wpis w menu.",
            "Odinstaluj",
            move || {
                let id = record.id.clone();
                this.start_job(files::JOB.into(), format!("Usuwanie: {}", record.name), move |lines, cancel| {
                    amethyst::remove(&id, lines, cancel)
                });
            },
        );
    }

    pub fn setup_amethyst(self: &Rc<Self>, kind: &'static str) {
        self.start_job(files::JOB.into(), format!("Przygotowanie: {kind}"), move |lines, cancel| {
            amethyst::setup(kind, lines, cancel)
        });
    }

    pub fn update_amethyst(self: &Rc<Self>) {
        self.start_job(files::JOB.into(), "Aktualizacja programów Amethysta".into(), amethyst::update);
    }

    pub fn cancel_package(&self) {
        if let Some(job) = self.package_job.borrow().as_ref() {
            job.cancel.cancel();
        }
    }

    pub fn launch_package(&self, entry: &lpm::Entry) {
        match lpm::launch(entry) {
            Ok(()) => self.toast(&format!("Uruchamiam: {}", entry.name)),
            Err(e) => self.toast(&e),
        }
    }

    // --- Stan ----------------------------------------------------------------

    pub fn button_state(&self, id: &str) -> ButtonState {
        let tasks = self.tasks.borrow();
        if let Some(i) = tasks.iter().position(|(_, t)| t.ids.iter().any(|x| x == id)) {
            // Tylko pierwsze zadanie w kolejce ma postęp; pozostałe czekają.
            return ButtonState::Busy((i == 0).then(|| (tasks[i].1.fraction * 100.0) as u32));
        }
        match self.installed.borrow().get(id) {
            Some(i) if i.has_update => ButtonState::Update,
            Some(_) => ButtonState::Open,
            None => ButtonState::Get,
        }
    }

    pub fn activate(self: &Rc<Self>, id: &str) {
        match self.button_state(id) {
            ButtonState::Get => self.install(id),
            ButtonState::Open => {
                if let Err(e) = flatpak::launch(id) {
                    self.toast(&format!("Nie udało się uruchomić: {e}"));
                }
            }
            ButtonState::Update => self.update(&[id.to_string()]),
            ButtonState::Busy(_) => {}
        }
    }

    fn install(self: &Rc<Self>, id: &str) {
        let catalog = self.catalog.borrow().clone();
        let Some(app) = catalog.get(id) else { return };
        self.push(
            format!("Instalacja: {}", app.name),
            vec![id.to_string()],
            Action::Install {
                system: app.system,
                remote: app.remote.clone(),
                flatpak_ref: app.flatpak_ref.clone(),
            },
        );
    }

    pub fn update(self: &Rc<Self>, ids: &[String]) {
        let (names, refs): (Vec<String>, Vec<(bool, String)>) = {
            let installed = self.installed.borrow();
            ids.iter()
                .filter_map(|id| installed.get(id))
                .map(|i| (i.name.clone(), (i.system, i.flatpak_ref.clone())))
                .unzip()
        };
        if refs.is_empty() {
            return;
        }
        let title = match names.as_slice() {
            [one] => format!("Aktualizacja: {one}"),
            many => format!("Aktualizacja aplikacji ({})", many.len()),
        };
        self.push(title, ids.to_vec(), Action::Update { refs });
    }

    pub fn uninstall(self: &Rc<Self>, id: &str) {
        let Some(app) = self.installed.borrow().get(id).cloned() else { return };
        let this = self.clone();
        self.confirm(
            &format!("Odinstalować {}?", app.name),
            "Ustawienia i dane aplikacji zostaną na dysku.",
            "Odinstaluj",
            move || {
                this.push(
                    format!("Usuwanie: {}", app.name),
                    vec![app.id.clone()],
                    Action::Uninstall { system: app.system, flatpak_ref: app.flatpak_ref.clone() },
                );
            },
        );
    }

    pub fn open_file(self: &Rc<Self>, path: PathBuf) {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if let Some(kind) = amethyst::Kind::from_path(&name) {
            self.install_file(path, name, kind);
            return;
        }
        if !name.ends_with(".flatpak") && !name.ends_with(".flatpakref") {
            self.toast("Tego rodzaju pliku sklep nie instaluje");
            return;
        }
        let this = self.clone();
        self.confirm(
            &format!("Zainstalować z pliku {name}?"),
            "Plik może dodać nowe źródło aplikacji. Instaluj tylko pliki, którym ufasz.",
            "Zainstaluj",
            move || this.push(format!("Instalacja: {name}"), Vec::new(), Action::File(path.clone())),
        );
    }

    fn confirm(&self, message: &str, detail: &str, action: &str, then: impl Fn() + 'static) {
        let dialog = gtk4::AlertDialog::builder()
            .modal(true)
            .message(message)
            .detail(detail)
            .buttons(["Anuluj", action])
            .cancel_button(0)
            .default_button(0)
            .build();
        dialog.choose(Some(&self.window), gio::Cancellable::NONE, move |answer| {
            if answer == Ok(1) {
                then();
            }
        });
    }

    fn push(self: &Rc<Self>, title: String, ids: Vec<String>, action: Action) {
        let job = self.next_job.get();
        self.next_job.set(job + 1);
        let cancel = libflatpak::gio::Cancellable::new();
        self.tasks.borrow_mut().push((
            job,
            Task { title, ids, fraction: 0.0, status: "W kolejce".into(), cancel: cancel.clone() },
        ));
        let _ = self.jobs.send(Job { id: job, action, cancel });
        self.changed();
    }

    pub fn cancel(&self, id: &str) {
        use libflatpak::prelude::CancellableExt;
        for (_, task) in self.tasks.borrow().iter() {
            if task.ids.iter().any(|x| x == id) {
                task.cancel.cancel();
            }
        }
    }

    pub fn toggle_favorite(&self, id: &str) -> bool {
        let mut list: Vec<String>;
        let now = {
            let mut fav = self.favorites.borrow_mut();
            let now = fav.insert(id.to_string());
            if !now {
                fav.remove(id);
            }
            list = fav.iter().cloned().collect();
            now
        };
        list.sort();
        let path = favorites_path();
        let saved = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&path, serde_json::to_string(&list).unwrap_or_default()));
        if saved.is_err() {
            self.toast("Nie udało się zapisać ulubionych");
        }
        now
    }

    fn handle(self: &Rc<Self>, event: Event) {
        match event {
            Event::Progress { job, fraction, status } => {
                let title = {
                    let mut tasks = self.tasks.borrow_mut();
                    let Some((_, task)) = tasks.iter_mut().find(|(j, _)| *j == job) else { return };
                    task.fraction = fraction.clamp(0.0, 1.0);
                    task.status = status.clone();
                    task.title.clone()
                };
                island::send(&island::line(job, &title, island::State::Running { fraction, status: &status }));
                self.changed();
            }
            Event::Done { job, result, cancelled } => {
                let task = {
                    let mut tasks = self.tasks.borrow_mut();
                    let Some(i) = tasks.iter().position(|(j, _)| *j == job) else { return };
                    tasks.remove(i).1
                };
                let shown = result.as_ref().map(|_| ()).map_err(String::as_str);
                island::send(&island::line(job, &task.title, island::State::Finished(shown)));
                match &result {
                    Err(_) if cancelled => self.toast("Anulowano"),
                    Err(e) => self.toast(&format!("{} — błąd: {e}", task.title)),
                    Ok(()) => {
                        self.toast(&format!("{} — gotowe", task.title));
                        // Zaktualizowane przestają czekać od razu, nie po sprawdzeniu w sieci.
                        for id in &task.ids {
                            if let Some(app) = self.installed.borrow_mut().get_mut(id) {
                                app.has_update = false;
                            }
                        }
                    }
                }
                self.changed();
                self.refresh_installed(false);
                if self.tasks.borrow().is_empty() && !self.package_busy() && !self.window.is_visible() {
                    self.app.quit();
                }
            }
        }
    }

    /// Odświeża wszystko, co zależy od stanu instalacji.
    pub fn changed(&self) {
        let updates = self.installed.borrow().values().filter(|i| i.has_update).count();
        self.updates_badge.set_visible(updates > 0);
        self.updates_badge.set_text(&updates.to_string());
        {
            let tasks = self.tasks.borrow();
            self.queue_card.set_visible(!tasks.is_empty());
            if let Some((_, first)) = tasks.first() {
                let waiting = tasks.len() - 1;
                let extra = if waiting > 0 { format!("  (+{waiting})") } else { String::new() };
                self.queue_label.set_text(&format!("{}{extra}", first.title));
                self.queue_bar.set_fraction(first.fraction);
            }
        }
        // Widżety zniszczonych stron zgłaszają `false` i wypadają z listy.
        let mut watchers = std::mem::take(&mut *self.watchers.borrow_mut());
        watchers.retain(|w| w(self));
        self.watchers.borrow_mut().append(&mut watchers);
    }

    pub fn toast(&self, message: &str) {
        self.toast_label.set_text(message);
        self.toast_box.set_reveal_child(true);
        let seq = self.toast_seq.get() + 1;
        self.toast_seq.set(seq);
        let (current, toast) = (self.toast_seq.clone(), self.toast_box.clone());
        glib::timeout_add_local_once(std::time::Duration::from_secs(4), move || {
            if current.get() == seq {
                toast.set_reveal_child(false);
            }
        });
    }
}
