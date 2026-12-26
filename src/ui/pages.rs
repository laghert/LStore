//! Zawartość poszczególnych stron.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use calcite::segmented::{Item as Segment, Segmented};
use gtk4::prelude::*;
use gtk4::{gio, glib};

use super::widgets::{action_button, app_row, apply_state, icon, label, line, paragraph, remote_picture, set_icon};
use super::{ButtonState, Page, Store, background, files, packages};
use crate::catalog::{App, Catalog};
use crate::{flatpak, online};

const CATEGORIES: [(&str, &str, &str); 8] = [
    ("Office", "Praca", "cat-work"),
    ("Graphics", "Grafika", "cat-graphics"),
    ("Game", "Gry", "cat-games"),
    ("AudioVideo", "Muzyka i wideo", "cat-media"),
    ("Development", "Programowanie", "cat-dev"),
    ("Network", "Internet", "cat-net"),
    ("Education", "Nauka", "cat-edu"),
    ("Utility", "Narzędzia", "cat-tools"),
];

/// Z tej puli co tydzień zmienia się zestaw aplikacji tygodnia.
const PICKS: [&str; 28] = [
    "org.kde.krita",
    "org.blender.Blender",
    "com.obsproject.Studio",
    "org.godotengine.Godot",
    "org.kde.kdenlive",
    "org.inkscape.Inkscape",
    "com.heroicgameslauncher.hgl",
    "org.prismlauncher.PrismLauncher",
    "md.obsidian.Obsidian",
    "org.gimp.GIMP",
    "org.videolan.VLC",
    "org.libreoffice.LibreOffice",
    "org.audacityteam.Audacity",
    "org.darktable.Darktable",
    "fr.handbrake.ghb",
    "net.lutris.Lutris",
    "org.freecad.FreeCAD",
    "org.musescore.MuseScore",
    "com.visualstudio.code",
    "org.shotcut.Shotcut",
    "org.kde.okular",
    "com.usebottles.bottles",
    "io.mrarm.mcpelauncher",
    "org.ardour.Ardour",
    "org.mozilla.Thunderbird",
    "org.telegram.desktop",
    "net.supertuxkart.SuperTuxKart",
    "org.openttd.OpenTTD",
];

const HERO_COLORS: [&str; 6] = ["hero-violet", "hero-amber", "hero-teal", "hero-rose", "hero-blue", "hero-green"];

const HEROES: usize = 8;
const CARDS: usize = 6;

/// Aplikacje tego tygodnia: kolejny wycinek puli, zawijany po końcu.
fn weekly<'a>(catalog: &'a Catalog, week: usize) -> Vec<&'a App> {
    let available: Vec<&App> = PICKS.iter().filter_map(|id| catalog.get(id)).collect();
    if available.is_empty() {
        return available;
    }
    let start = week * HEROES % available.len();
    available.iter().cycle().skip(start).take(available.len().min(HEROES + CARDS)).copied().collect()
}

/// Gdy nie ma listy popularności (pierwsze uruchomienie bez sieci).
const STAPLES: [&str; 12] = [
    "org.mozilla.firefox",
    "com.discordapp.Discord",
    "com.obsproject.Studio",
    "org.gimp.GIMP",
    "com.valvesoftware.Steam",
    "org.inkscape.Inkscape",
    "org.videolan.VLC",
    "org.libreoffice.LibreOffice",
    "com.spotify.Client",
    "org.blender.Blender",
    "org.kde.kdenlive",
    "org.telegram.desktop",
];

fn column() -> gtk4::Box {
    gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(20)
        .css_classes(["page"])
        .build()
}

fn scrolled(child: &impl IsA<gtk4::Widget>) -> gtk4::ScrolledWindow {
    gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .child(child)
        .build()
}

fn status(icon_name: &str, title: &str, hint: &str) -> gtk4::Box {
    let out = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(10)
        .valign(gtk4::Align::Center)
        .halign(gtk4::Align::Center)
        .vexpand(true)
        .build();
    let image = gtk4::Image::builder().icon_name(icon_name).pixel_size(64).css_classes(["dim"]).build();
    out.append(&image);
    let title_label = label(title, "title");
    title_label.set_xalign(0.5);
    out.append(&title_label);
    let hint_label = paragraph(hint, "dim");
    hint_label.set_selectable(false);
    hint_label.set_xalign(0.5);
    hint_label.set_justify(gtk4::Justification::Center);
    hint_label.set_max_width_chars(50);
    out.append(&hint_label);
    out
}

pub fn build(store: &Rc<Store>, page: &Page) -> gtk4::Widget {
    // dział pakietów nie czeka na katalog Flathuba
    match page {
        Page::Packages(query) => return packages::browse(store, query),
        Page::Package(name) => return packages::details(store, name),
        Page::Files => return files::page(store),
        _ => {}
    }
    if store.loading.get() {
        let spinner = gtk4::Spinner::builder()
            .spinning(true)
            .width_request(32)
            .height_request(32)
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::Center)
            .build();
        return spinner.upcast();
    }
    let catalog = store.catalog.borrow().clone();
    if catalog.apps.is_empty() && !matches!(page, Page::Installed | Page::Updates | Page::Search(_)) {
        return status(
            "software-update-available-symbolic",
            "Brak katalogu aplikacji",
            "Dodaj Flathub i uruchom sklep ponownie:\nflatpak remote-add --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo",
        )
        .upcast();
    }
    match page {
        Page::Home => home(store, &catalog),
        Page::Categories => categories(store),
        Page::Category(key, title) => {
            let ids = indices_to_ids(&catalog, catalog.in_category(key, &store.rank()));
            app_grid(store, title, ids, true)
        }
        Page::Search(query) => search(store, &catalog, query),
        Page::All(query) => {
            let ids = indices_to_ids(&catalog, catalog.search(query, &store.rank()));
            app_grid(store, &format!("Aplikacje dla „{query}”"), ids, false)
        }
        // obsłużone wyżej
        Page::Packages(_) | Page::Package(_) | Page::Files => gtk4::Box::default().upcast(),
        Page::Favorites => {
            let mut ids: Vec<String> = store
                .favorites
                .borrow()
                .iter()
                .filter(|id| catalog.get(id).is_some())
                .cloned()
                .collect();
            ids.sort();
            if ids.is_empty() {
                status("starred-symbolic", "Nie masz ulubionych", "Gwiazdka na stronie aplikacji dodaje ją tutaj.").upcast()
            } else {
                app_grid(store, "Ulubione", ids, false)
            }
        }
        Page::Installed => installed(store, &catalog, false),
        Page::Updates => installed(store, &catalog, true),
        Page::Details(id) => match catalog.get(id) {
            Some(app) => details(store, &catalog, app),
            None => status("dialog-question-symbolic", "Nie ma takiej aplikacji", id).upcast(),
        },
    }
}

/// Aplikacje z katalogu od razu, pod nimi pakiety z pozostałych źródeł.
fn search(store: &Rc<Store>, catalog: &Catalog, query: &str) -> gtk4::Widget {
    let page = column();
    let found = indices_to_ids(catalog, catalog.search(query, &store.rank()));
    let apps: Vec<&App> = found.iter().take(8).filter_map(|id| catalog.get(id)).collect();
    if apps.is_empty() {
        page.append(&label(&format!("Brak aplikacji Flatpak dla „{query}”."), "dim"));
    } else {
        let more = (found.len() > apps.len()).then(|| Page::All(query.to_string()));
        section(store, &page, "Aplikacje", &apps, more);
    }
    page.append(&label("Z innych źródeł", "heading"));
    page.append(&packages::results(store, query, 8, Rc::default()));
    scrolled(&page).upcast()
}

fn indices_to_ids(catalog: &Catalog, indices: Vec<usize>) -> Vec<String> {
    indices.into_iter().map(|i| catalog.apps[i].id.clone()).collect()
}

fn category_tiles(store: &Rc<Store>, catalog: &Catalog) -> gtk4::Grid {
    let grid = gtk4::Grid::builder().row_spacing(14).column_spacing(14).column_homogeneous(true).build();
    // Aplikacja należy często do kilku kategorii, a na kafelkach ma się pojawić raz.
    let mut shown = std::collections::HashSet::new();
    for (i, (key, title, class)) in CATEGORIES.iter().enumerate() {
        // Ikony najpopularniejszych aplikacji mówią o kategorii więcej niż sam kolor.
        let icons = gtk4::Box::builder().spacing(8).build();
        let fresh = catalog.in_category(key, &store.rank()).into_iter().filter(|i| !shown.contains(i));
        for index in fresh.take(3).collect::<Vec<_>>() {
            shown.insert(index);
            icons.append(&icon(Some(&catalog.apps[index]), 46));
        }
        let content = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).spacing(16).build();
        content.append(&icons);
        content.append(&line(title, "category-title"));
        let tile = gtk4::Button::builder().child(&content).css_classes(["category", class]).hexpand(true).build();
        let this = store.clone();
        tile.connect_clicked(move |_| this.open(Page::Category(key, title)));
        grid.attach(&tile, (i % 4) as i32, (i / 4) as i32, 1, 1);
    }
    grid
}

fn categories(store: &Rc<Store>) -> gtk4::Widget {
    let page = column();
    page.append(&label("Kategorie", "heading"));
    page.append(&category_tiles(store, &store.catalog.borrow()));
    scrolled(&page).upcast()
}

/// Całe pole otwiera stronę aplikacji; przyciski w środku działają po swojemu.
fn clickable(widget: &impl IsA<gtk4::Widget>, store: &Rc<Store>, id: &str) {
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

fn hero(store: &Rc<Store>, app: &App, class: &str) -> gtk4::Widget {
    let text = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(10)
        .valign(gtk4::Align::Center)
        .hexpand(true)
        .build();
    let image = icon(Some(app), 96);
    image.set_halign(gtk4::Align::Start);
    text.append(&image);
    text.append(&line(&app.name, "hero-title"));
    text.append(&line(&app.summary, "hero-summary"));
    let button = action_button(store, &app.id);
    button.set_halign(gtk4::Align::Start);
    button.set_margin_top(6);
    button.add_css_class("primary");
    button.add_css_class("big");
    text.append(&button);

    let row = gtk4::Box::builder().spacing(24).css_classes(["hero", class]).build();
    row.append(&text);
    if let Some(url) = app.screenshots.first() {
        let shot = remote_picture(url, 460, 270);
        shot.set_valign(gtk4::Align::Center);
        row.append(&shot);
    }
    clickable(&row, store, &app.id);
    row.upcast()
}

/// Karta z dużym zrzutem ekranu.
fn card(store: &Rc<Store>, app: &App) -> gtk4::Widget {
    let out = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).css_classes(["card"]).build();
    match app.screenshots.first() {
        Some(url) => out.append(&remote_picture(url, 320, 220)),
        None => {
            let big = icon(Some(app), 96);
            big.set_height_request(220);
            out.append(&big);
        }
    }
    let text = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(2)
        .valign(gtk4::Align::Center)
        .hexpand(true)
        .build();
    text.append(&line(&app.name, "name"));
    text.append(&line(&app.summary, "dim"));
    let row = gtk4::Box::builder().spacing(10).css_classes(["card-row"]).build();
    row.append(&icon(Some(app), 48));
    row.append(&text);
    row.append(&action_button(store, &app.id));
    out.append(&row);
    clickable(&out, store, &app.id);
    out.upcast()
}

/// Nagłówek działu i siatka wierszy w dwóch kolumnach.
fn section(store: &Rc<Store>, page: &gtk4::Box, title: &str, apps: &[&App], more: Option<Page>) {
    if apps.is_empty() {
        return;
    }
    let header = gtk4::Box::builder().spacing(12).build();
    header.append(&line(title, "heading"));
    if let Some(target) = more {
        let all = gtk4::Button::builder().label("Zobacz wszystkie").css_classes(["link"]).build();
        let this = store.clone();
        all.connect_clicked(move |_| this.open(target.clone()));
        header.append(&all);
    }
    page.append(&header);
    let grid = gtk4::Grid::builder().row_spacing(8).column_spacing(24).column_homogeneous(true).build();
    for (i, app) in apps.iter().enumerate() {
        grid.attach(&app_row(store, app), (i % 2) as i32, (i / 2) as i32, 1, 1);
    }
    page.append(&grid);
}

/// Baner z kilkoma aplikacjami, zmieniający się sam, dopóki nie ma nad nim kursora.
fn carousel(store: &Rc<Store>, apps: &[&App]) -> Option<gtk4::Widget> {
    let featured: Vec<(&App, &str)> = apps
        .iter()
        .take(HEROES)
        .enumerate()
        .map(|(i, app)| (*app, HERO_COLORS[i % HERO_COLORS.len()]))
        .collect();
    if featured.is_empty() {
        return None;
    }
    let stack = gtk4::Stack::builder()
        .transition_type(gtk4::StackTransitionType::Crossfade)
        .transition_duration(450)
        .build();
    let dots = gtk4::Box::builder().spacing(7).halign(gtk4::Align::Center).build();
    let mut buttons: Vec<gtk4::Button> = Vec::new();
    for (i, (app, class)) in featured.iter().enumerate() {
        stack.add_named(&hero(store, app, class), Some(&i.to_string()));
        let dot = gtk4::Button::builder()
            .css_classes(["dot"])
            .tooltip_text(&app.name)
            .valign(gtk4::Align::Center)
            .build();
        dots.append(&dot);
        buttons.push(dot);
    }
    let count = featured.len();
    let buttons = Rc::new(buttons);
    let current = Rc::new(std::cell::Cell::new(0usize));
    let show: Rc<dyn Fn(usize)> = {
        let (stack, buttons, current) = (stack.clone(), buttons.clone(), current.clone());
        Rc::new(move |i: usize| {
            current.set(i);
            stack.set_visible_child_name(&i.to_string());
            for (j, b) in buttons.iter().enumerate() {
                if i == j {
                    b.add_css_class("current");
                } else {
                    b.remove_css_class("current");
                }
            }
        })
    };
    show(0);
    for (i, b) in buttons.iter().enumerate() {
        let show = show.clone();
        b.connect_clicked(move |_| show(i));
    }
    let hover = gtk4::EventControllerMotion::new();
    stack.add_controller(hover.clone());
    let weak = stack.downgrade();
    if !crystal_reduce_motion() {
        let show = show.clone();
        glib::timeout_add_local(Duration::from_secs(7), move || {
            let Some(stack) = weak.upgrade() else { return glib::ControlFlow::Break };
            if stack.is_mapped() && !hover.contains_pointer() {
                show((current.get() + 1) % count);
            }
            glib::ControlFlow::Continue
        });
    }
    let nav = gtk4::Box::builder().spacing(14).halign(gtk4::Align::Center).build();
    let arrow = |icon_name: &str, tip: &str, step: usize| {
        let button = gtk4::Button::builder()
            .icon_name(icon_name)
            .tooltip_text(tip)
            .css_classes(["icon-button"])
            .build();
        let (show, stack) = (show.clone(), stack.clone());
        button.connect_clicked(move |_| {
            let now = stack.visible_child_name().and_then(|n| n.parse::<usize>().ok()).unwrap_or(0);
            show((now + step) % count);
        });
        button
    };
    nav.append(&arrow("go-previous-symbolic", "Poprzednia", count - 1));
    nav.append(&dots);
    nav.append(&arrow("go-next-symbolic", "Następna", 1));
    let out = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).spacing(10).build();
    out.append(&stack);
    out.append(&nav);
    Some(out.upcast())
}

fn crystal_reduce_motion() -> bool {
    gtk4::Settings::default().is_some_and(|s| !s.is_gtk_enable_animations())
}

fn home(store: &Rc<Store>, catalog: &Catalog) -> gtk4::Widget {
    let page = column();
    let banner = gtk4::Box::builder().spacing(18).css_classes(["banner"]).build();
    let words = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(6)
        .hexpand(true)
        .build();
    words.append(&label("Jeden sklep, wszystkie źródła", "banner-title"));
    words.append(&line("Flathub oraz system, pacman, Ubuntu, Snap i AUR przez lpm", "banner-text"));
    banner.append(&words);
    let open = gtk4::Button::builder()
        .label("Przeglądaj pakiety")
        .css_classes(["pill", "primary"])
        .valign(gtk4::Align::Center)
        .build();
    let this = store.clone();
    open.connect_clicked(move |_| this.open(Page::Packages(String::new())));
    banner.append(&open);
    page.append(&banner);
    let week = (glib::real_time() / 1_000_000 / (7 * 24 * 3600)) as usize;
    let picks = weekly(catalog, week);
    if let Some(hero) = carousel(store, &picks) {
        page.append(&label("Aplikacje tygodnia", "heading"));
        page.append(&hero);
    }

    let cards: Vec<&App> = picks.iter().skip(HEROES).take(CARDS).copied().collect();
    if !cards.is_empty() {
        page.append(&label("Wyróżnione", "heading"));
        let grid = gtk4::Grid::builder().row_spacing(16).column_spacing(16).column_homogeneous(true).build();
        for (i, app) in cards.iter().enumerate() {
            let widget = card(store, app);
            grid.attach(&widget, (i % 2) as i32, (i / 2) as i32, 1, 1);
            calcite::motion::fade_in_after(&widget, i as f64 * 0.04);
        }
        page.append(&grid);
    }

    let rank = store.rank();
    let mut popular: Vec<(usize, &App)> = catalog
        .apps
        .iter()
        .map(|a| (rank(&a.id), a))
        .filter(|(r, _)| *r != usize::MAX)
        .collect();
    let title = if popular.is_empty() {
        popular = STAPLES.iter().filter_map(|id| catalog.get(id)).enumerate().collect();
        "Na dobry początek"
    } else {
        popular.sort_by_key(|p| p.0);
        "Popularne"
    };
    let top: Vec<&App> = popular.iter().take(16).map(|p| p.1).collect();
    section(store, &page, title, &top, None);

    // Świeże wydania tylko wśród znanych aplikacji, inaczej lista to przypadkowe drobiazgi.
    let mut fresh: Vec<&App> = popular.iter().skip(16).map(|p| p.1).filter(|a| a.updated > 0).collect();
    fresh.sort_by_key(|a| std::cmp::Reverse(a.updated));
    fresh.truncate(8);
    section(store, &page, "Ostatnio zaktualizowane", &fresh, None);

    for (key, title, _) in CATEGORIES.iter().take(5) {
        let apps: Vec<&App> = catalog
            .in_category(key, &rank)
            .into_iter()
            .map(|i| &catalog.apps[i])
            .filter(|a| !top.iter().any(|t| t.id == a.id))
            .take(6)
            .collect();
        section(store, &page, title, &apps, Some(Page::Category(key, title)));
    }
    drop(rank);
    page.append(&label("Kategorie", "heading"));
    page.append(&category_tiles(store, catalog));
    scrolled(&page).upcast()
}

/// Lista dowolnej długości: powstają tylko widoczne wiersze.
fn app_grid(store: &Rc<Store>, title: &str, ids: Vec<String>, sortable: bool) -> gtk4::Widget {
    let model = gio::ListStore::new::<glib::BoxedAnyObject>();
    let fill = {
        let model = model.clone();
        move |ids: &[String]| {
            let items: Vec<glib::BoxedAnyObject> = ids.iter().map(|id| glib::BoxedAnyObject::new(id.clone())).collect();
            model.splice(0, model.n_items(), &items);
        }
    };
    fill(&ids);

    let buttons: Rc<RefCell<Vec<glib::WeakRef<gtk4::Button>>>> = Rc::default();
    let factory = gtk4::SignalListItemFactory::new();
    let (this, made) = (store.clone(), buttons.clone());
    factory.connect_setup(move |_, item| {
        let Some(item) = item.downcast_ref::<gtk4::ListItem>() else { return };
        let row = gtk4::Box::builder().spacing(13).css_classes(["grid-row"]).build();
        row.append(&gtk4::Image::builder().pixel_size(52).build());
        let text = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(3)
            .valign(gtk4::Align::Center)
            .hexpand(true)
            .build();
        text.append(&line("", "name"));
        text.append(&line("", "dim"));
        row.append(&text);
        let button = gtk4::Button::builder().css_classes(["pill"]).valign(gtk4::Align::Center).build();
        let this = this.clone();
        // Wiersze są używane wielokrotnie, więc przycisk pamięta aplikację w nazwie.
        button.connect_clicked(move |b| this.activate(&b.widget_name()));
        row.append(&button);
        made.borrow_mut().push(button.downgrade());
        item.set_child(Some(&row));
    });
    let this = store.clone();
    factory.connect_bind(move |_, item| {
        let Some(item) = item.downcast_ref::<gtk4::ListItem>() else { return };
        let (Some(row), Some(obj)) = (
            item.child().and_downcast::<gtk4::Box>(),
            item.item().and_downcast::<glib::BoxedAnyObject>(),
        ) else {
            return;
        };
        let id = obj.borrow::<String>().clone();
        let catalog = this.catalog.borrow().clone();
        let Some(app) = catalog.get(&id) else { return };
        let Some(image) = row.first_child().and_downcast::<gtk4::Image>() else { return };
        set_icon(&image, Some(app));
        let Some(text) = image.next_sibling().and_downcast::<gtk4::Box>() else { return };
        if let Some(name) = text.first_child().and_downcast::<gtk4::Label>() {
            name.set_text(&app.name);
        }
        if let Some(summary) = text.last_child().and_downcast::<gtk4::Label>() {
            summary.set_text(&app.summary);
        }
        if let Some(button) = row.last_child().and_downcast::<gtk4::Button>() {
            button.set_widget_name(&id);
            apply_state(&button, &this.button_state(&id));
        }
    });
    let weak_model = model.downgrade();
    store.watchers.borrow_mut().push(Box::new(move |s| {
        for button in buttons.borrow().iter().filter_map(|w| w.upgrade()) {
            let id = button.widget_name();
            if id.contains('.') {
                apply_state(&button, &s.button_state(&id));
            }
        }
        weak_model.upgrade().is_some()
    }));

    let view = gtk4::GridView::builder()
        .model(&gtk4::NoSelection::new(Some(model.clone())))
        .factory(&factory)
        .min_columns(1)
        .max_columns(2)
        .single_click_activate(true)
        .css_classes(["apps"])
        .build();
    let this = store.clone();
    view.connect_activate(move |view, pos| {
        let id = view
            .model()
            .and_then(|m| m.item(pos))
            .and_downcast::<glib::BoxedAnyObject>()
            .map(|o| o.borrow::<String>().clone());
        if let Some(id) = id {
            this.open(Page::Details(id));
        }
    });

    let header = gtk4::Box::builder().spacing(12).css_classes(["grid-header"]).build();
    let title_label = line(title, "heading");
    header.append(&title_label);
    header.append(&label(&format!("{}", ids.len()), "dim"));
    if sortable {
        let sort = Segmented::new(30, 12.0);
        sort.set_items(
            ["Popularne", "A–Z"].map(|t| Segment { label: t.into(), tooltip: String::new() }).to_vec(),
            0,
        );
        sort.set_size_request(200, -1);
        let (this, bar) = (store.clone(), sort.downgrade());
        sort.connect_picked(move |i| {
            if let Some(bar) = bar.upgrade() {
                bar.select(i);
            }
            let mut sorted = ids.clone();
            if i == 1 {
                let catalog = this.catalog.borrow().clone();
                sorted.sort_by_cached_key(|id| catalog.get(id).map(|a| a.name.to_lowercase()));
            }
            fill(&sorted);
        });
        header.append(&sort);
    }
    let out = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).build();
    out.append(&header);
    let scroll = scrolled(&view);
    scroll.set_vexpand(true);
    out.append(&scroll);
    out.upcast()
}

fn size_text(bytes: u64) -> String {
    if bytes == 0 {
        "—".into()
    } else {
        glib::format_size(bytes).to_string()
    }
}

fn installed(store: &Rc<Store>, catalog: &Catalog, updates_only: bool) -> gtk4::Widget {
    let mut apps: Vec<flatpak::Installed> = store
        .installed
        .borrow()
        .values()
        .filter(|i| !updates_only || i.has_update)
        .cloned()
        .collect();
    apps.sort_by_cached_key(|a| a.name.to_lowercase());
    let others = !updates_only
        && (!store.packages_installed.borrow().is_empty() || !crate::amethyst::installed().is_empty());
    if apps.is_empty() && !others {
        return if updates_only {
            status("emblem-ok-symbolic", "Wszystko aktualne", "Nowe wersje pojawią się tutaj.").upcast()
        } else {
            status("folder-download-symbolic", "Nic nie zainstalowano", "Zajrzyj do działu Odkrywaj.").upcast()
        };
    }
    let page = column();
    page.set_spacing(10);
    let header = gtk4::Box::builder().spacing(12).build();
    header.append(&line(if updates_only { "Aktualizacje" } else { "Zainstalowane" }, "heading"));
    if updates_only {
        let ids: Vec<String> = apps.iter().map(|a| a.id.clone()).collect();
        let all = gtk4::Button::builder().label("Aktualizuj wszystko").css_classes(["pill", "primary"]).build();
        let this = store.clone();
        all.connect_clicked(move |b| {
            b.set_sensitive(false);
            // Te, które już są w kolejce, nie idą drugi raz.
            let waiting: Vec<String> = ids
                .iter()
                .filter(|id| this.button_state(id) == ButtonState::Update)
                .cloned()
                .collect();
            this.update(&waiting);
        });
        header.append(&all);
    }
    page.append(&header);
    // na górze, bo lista flatpaków bywa długa
    if !updates_only {
        page.append(&packages::installed_section(store));
        page.append(&files::installed_section(store));
    }

    for app in apps {
        let entry = catalog.get(&app.id);
        let text = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(3)
            .valign(gtk4::Align::Center)
            .hexpand(true)
            .build();
        text.append(&line(entry.map_or(&app.name, |a| &a.name), "name"));
        let mut facts: Vec<String> = Vec::new();
        if !app.version.is_empty() {
            facts.push(app.version.clone());
        }
        facts.push(size_text(app.size));
        facts.push(if app.system { "dla wszystkich".into() } else { "tylko dla Ciebie".into() });
        text.append(&line(&facts.join(" · "), "dim"));
        let inner = gtk4::Box::builder().spacing(13).build();
        inner.append(&icon(entry, 44));
        inner.append(&text);
        let open = gtk4::Button::builder().child(&inner).hexpand(true).css_classes(["row-open"]).build();
        if entry.is_some() {
            let (this, id) = (store.clone(), app.id.clone());
            open.connect_clicked(move |_| this.open(Page::Details(id.clone())));
        }
        let remove = gtk4::Button::builder()
            .icon_name("user-trash-symbolic")
            .tooltip_text("Odinstaluj")
            .valign(gtk4::Align::Center)
            .css_classes(["icon-button"])
            .build();
        let (this, id) = (store.clone(), app.id.clone());
        remove.connect_clicked(move |_| this.uninstall(&id));
        let row = gtk4::Box::builder().spacing(8).css_classes(["list-row"]).build();
        row.append(&open);
        row.append(&remove);
        row.append(&action_button(store, &app.id));
        page.append(&row);
    }
    scrolled(&page).upcast()
}

fn info_card(title: &str, value: &str) -> (gtk4::Box, gtk4::Label) {
    let card = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(5)
        .hexpand(true)
        .css_classes(["info-card"])
        .build();
    card.append(&label(title, "dim"));
    let value_label = label(value, "name");
    value_label.set_wrap(true);
    value_label.set_max_width_chars(18);
    card.append(&value_label);
    (card, value_label)
}

/// Pasek postępu z anulowaniem, widoczny tylko w trakcie pracy nad tą aplikacją.
fn progress_panel(store: &Rc<Store>, id: &str) -> gtk4::Box {
    let status_label = line("", "dim");
    let cancel = gtk4::Button::builder().label("Anuluj").css_classes(["link"]).build();
    let (this, owned) = (store.clone(), id.to_string());
    cancel.connect_clicked(move |_| this.cancel(&owned));
    let top = gtk4::Box::builder().spacing(10).build();
    top.append(&status_label);
    top.append(&cancel);
    let bar = gtk4::ProgressBar::new();
    let panel = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(6)
        .width_request(240)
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

fn details(store: &Rc<Store>, catalog: &Catalog, app: &App) -> gtk4::Widget {
    let page = column();

    let back = gtk4::Button::builder()
        .css_classes(["link"])
        .halign(gtk4::Align::Start)
        .build();
    let content = gtk4::Box::builder().spacing(6).build();
    content.append(&gtk4::Image::from_icon_name("go-previous-symbolic"));
    content.append(&gtk4::Label::new(Some("Wstecz")));
    back.set_child(Some(&content));
    let this = store.clone();
    back.connect_clicked(move |_| this.back());
    page.append(&back);

    let header = gtk4::Box::builder().spacing(22).build();
    header.append(&icon(Some(app), 112));
    let text = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(6)
        .valign(gtk4::Align::Center)
        .hexpand(true)
        .build();
    text.append(&line(&app.name, "app-title"));
    text.append(&line(&app.summary, "dim"));
    let by = match (app.developer.is_empty(), app.verified) {
        (false, true) => format!("{} · Zweryfikowany wydawca", app.developer),
        (false, false) => app.developer.clone(),
        (true, true) => "Zweryfikowany wydawca".into(),
        (true, false) => app.remote.clone(),
    };
    text.append(&line(&by, "accent"));
    header.append(&text);

    let star = gtk4::Button::builder().valign(gtk4::Align::Center).css_classes(["icon-button"]).build();
    let paint_star = |b: &gtk4::Button, on: bool| {
        b.set_icon_name(if on { "starred-symbolic" } else { "non-starred-symbolic" });
        b.set_tooltip_text(Some(if on { "Usuń z ulubionych" } else { "Dodaj do ulubionych" }));
    };
    paint_star(&star, store.favorites.borrow().contains(&app.id));
    let (this, id) = (store.clone(), app.id.clone());
    star.connect_clicked(move |b| paint_star(b, this.toggle_favorite(&id)));
    let remove = gtk4::Button::builder()
        .icon_name("user-trash-symbolic")
        .tooltip_text("Odinstaluj")
        .valign(gtk4::Align::Center)
        .css_classes(["icon-button"])
        .build();
    let (this, id) = (store.clone(), app.id.clone());
    remove.connect_clicked(move |_| this.uninstall(&id));
    let (weak, id) = (remove.downgrade(), app.id.clone());
    let show_remove = move |s: &Store| {
        let Some(remove) = weak.upgrade() else { return false };
        let busy = matches!(s.button_state(&id), ButtonState::Busy(_));
        remove.set_visible(!busy && s.installed.borrow().contains_key(&id));
        true
    };
    show_remove(store);
    store.watchers.borrow_mut().push(Box::new(show_remove));

    let actions = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(10)
        .valign(gtk4::Align::Center)
        .build();
    let buttons = gtk4::Box::builder().spacing(8).halign(gtk4::Align::End).build();
    buttons.append(&star);
    buttons.append(&remove);
    let main = action_button(store, &app.id);
    main.add_css_class("primary");
    main.add_css_class("big");
    buttons.append(&main);
    actions.append(&buttons);
    actions.append(&progress_panel(store, &app.id));
    header.append(&actions);
    page.append(&header);

    if !app.screenshots.is_empty() {
        let strip = gtk4::Box::builder().spacing(14).build();
        for url in &app.screenshots {
            strip.append(&remote_picture(url, 440, 260));
        }
        let scroll = gtk4::ScrolledWindow::builder()
            .vscrollbar_policy(gtk4::PolicyType::Never)
            .min_content_height(272)
            .child(&strip)
            .build();
        page.append(&scroll);
    }

    let cards = gtk4::Box::builder().spacing(12).homogeneous(true).build();
    let (download_card, download) = info_card("Rozmiar pobierania", "…");
    let (installed_card, on_disk) = info_card("Po instalacji", "…");
    let (license_card, _) = info_card(
        "Licencja",
        if app.license.is_empty() { "—" } else if app.license.starts_with("LicenseRef") { "Własnościowa" } else { &app.license },
    );
    let (access_card, access) = info_card("Dostęp", "…");
    for card in [download_card, installed_card, license_card, access_card] {
        cards.append(&card);
    }
    page.append(&cards);
    let (system, remote, full) = (app.system, app.remote.clone(), app.flatpak_ref.clone());
    background(
        move || flatpak::details(system, &remote, &full),
        move |d| {
            download.set_text(&size_text(d.download_size));
            on_disk.set_text(&size_text(d.installed_size));
            access.set_text(&if d.download_size == 0 {
                "—".to_string()
            } else if d.permissions.is_empty() {
                "Tylko własne dane".to_string()
            } else {
                d.permissions.join(", ")
            });
        },
    );

    if !app.description.is_empty() {
        page.append(&paragraph(&app.description, "body"));
    }
    if !app.release_notes.is_empty() {
        let title = if app.release_version.is_empty() {
            "Co nowego".to_string()
        } else {
            format!("Co nowego w {}", app.release_version)
        };
        page.append(&label(&title, "heading"));
        page.append(&paragraph(&app.release_notes, "body"));
    }
    if app.homepage.starts_with("https://") || app.homepage.starts_with("http://") {
        let link = gtk4::LinkButton::with_label(&app.homepage, "Strona projektu");
        link.set_halign(gtk4::Align::Start);
        page.append(&link);
    }

    let similar = catalog.similar(&app.id, &store.rank(), 3);
    if !similar.is_empty() {
        page.append(&label("Podobne aplikacje", "heading"));
        let row = gtk4::Box::builder().spacing(24).homogeneous(true).build();
        for i in similar {
            row.append(&app_row(store, &catalog.apps[i]));
        }
        page.append(&row);
    }

    let reviews = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).spacing(10).build();
    page.append(&reviews);
    let id = app.id.clone();
    let weak = reviews.downgrade();
    background(
        move || online::reviews(&id),
        move |list| {
            let Some(reviews) = weak.upgrade() else { return };
            if list.is_empty() {
                return;
            }
            reviews.append(&label("Opinie", "heading"));
            for r in list {
                let card = gtk4::Box::builder()
                    .orientation(gtk4::Orientation::Vertical)
                    .spacing(4)
                    .css_classes(["info-card"])
                    .build();
                let stars = format!("{}{}", "★".repeat(r.stars.into()), "☆".repeat(5 - usize::from(r.stars)));
                card.append(&line(&format!("{stars}  {}", r.title), "name"));
                card.append(&paragraph(&r.text, ""));
                card.append(&label(&r.author, "dim"));
                reviews.append(&card);
            }
        },
    );
    scrolled(&page).upcast()
}
