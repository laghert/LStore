//! Kategorie (grupy z paska bocznego), Ulubione i wirtualizowana siatka aplikacji.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

use calcite::segmented::{Item as Segment, Segmented};
use gtk4::prelude::*;
use gtk4::{gio, glib};

use super::state::{CATEGORIES, GROUPS};
use super::widgets::{
    action_button, apply_state, clear, clickable_card, column, icon, label, line, ranked_row, scrolled,
    set_icon, status_view,
};
use super::{Page, Store};
use crate::catalog::{App, Catalog};

pub fn indices_to_ids(catalog: &Catalog, indices: Vec<usize>) -> Vec<String> {
    indices.into_iter().map(|i| catalog.apps[i].id.clone()).collect()
}

fn collect_group_apps<'a>(store: &Store, catalog: &'a Catalog, keys: &[&str]) -> Vec<&'a App> {
    let rank = store.rank();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for key in keys {
        for idx in catalog.in_category(key, &rank) {
            let app = &catalog.apps[idx];
            if seen.insert(app.id.as_str()) {
                out.push(app);
            }
        }
    }
    out.sort_by_cached_key(|a| (rank(&a.id), a.name.to_lowercase()));
    out
}

fn featured_banner(store: &Rc<Store>, app: &App) -> gtk4::Box {
    let row = gtk4::Box::builder()
        .spacing(20)
        .css_classes(["cat-featured"])
        .valign(gtk4::Align::Center)
        .build();
    row.append(&icon(Some(app), 76));

    let text = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(4)
        .hexpand(true)
        .valign(gtk4::Align::Center)
        .build();
    text.append(&label("Polecane w kategorii", "hero-kicker"));
    text.append(&line(&app.name, "hero-title"));
    text.append(&line(&app.summary, "hero-kicker"));
    row.append(&text);

    let btn = action_button(store, &app.id);
    btn.add_css_class("on-hero");
    btn.add_css_class("big");
    btn.remove_css_class("primary");
    row.append(&btn);

    clickable_card(&row, store, &app.id);
    row
}

pub fn build_group(store: &Rc<Store>, catalog: Rc<Catalog>, group_id: &str) -> gtk4::Widget {
    let Some(group) = GROUPS.iter().find(|g| g.id == group_id) else {
        return build_all_categories(store, &catalog);
    };

    let page = column();
    let selected = Rc::new(Cell::new(0usize));

    let header = gtk4::Box::builder().spacing(16).build();
    let titles = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(4)
        .hexpand(true)
        .build();
    titles.append(&label(group.title, "page-title"));
    let count_label = label("", "dim");
    titles.append(&count_label);
    header.append(&titles);

    let filters = gtk4::Box::builder()
        .spacing(8)
        .valign(gtk4::Align::End)
        .build();
    let mut filter_buttons = Vec::new();
    let mut labels = vec!["Wszystkie"];
    for (_, title) in group.keys {
        labels.push(title);
    }
    for (i, text) in labels.iter().enumerate() {
        let btn = gtk4::Button::builder()
            .label(*text)
            .css_classes(["chip"])
            .build();
        if i == 0 {
            btn.add_css_class("active");
        }
        filters.append(&btn);
        filter_buttons.push(btn);
    }
    if group.keys.len() > 1 {
        header.append(&filters);
    }
    page.append(&header);

    let body = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(18)
        .build();
    page.append(&body);

    let render_body: Rc<dyn Fn()> = {
        let store = store.clone();
        let catalog = catalog.clone();
        let body = body.clone();
        let count_label = count_label.clone();
        let selected = selected.clone();
        let keys: Vec<&'static str> = group.keys.iter().map(|(k, _)| *k).collect();
        let subtitle = group.subtitle;
        let group_title = group.title;
        Rc::new(move || {
            clear(&body);
            let idx = selected.get();
            let active_keys: Vec<&str> = if idx == 0 {
                keys.clone()
            } else {
                vec![keys[idx - 1]]
            };
            let apps = collect_group_apps(&store, &catalog, &active_keys);
            count_label.set_text(&format!("{subtitle} · {} aplikacji", apps.len()));

            if apps.is_empty() {
                body.append(&status_view(
                    "view-app-grid-symbolic",
                    "Brak aplikacji w tej kategorii",
                    "Spróbuj wybrać inną podkategorię.",
                ));
                return;
            }

            body.append(&featured_banner(&store, apps[0]));

            let sec_head = gtk4::Box::builder().spacing(12).build();
            sec_head.append(&line(&format!("Popularne w: {group_title}"), "heading"));
            if apps.len() > 13 {
                let see_all = gtk4::Button::builder()
                    .label("Zobacz wszystkie")
                    .css_classes(["link"])
                    .build();
                let this = store.clone();
                let cat_key = if idx == 0 { keys[0] } else { keys[idx - 1] };
                see_all.connect_clicked(move |_| {
                    this.open(Page::Category(cat_key, group_title));
                });
                sec_head.append(&see_all);
            }
            body.append(&sec_head);

            let grid = gtk4::Grid::builder()
                .column_spacing(28)
                .column_homogeneous(true)
                .build();
            for (i, app) in apps.iter().skip(1).take(12).enumerate() {
                grid.attach(&ranked_row(&store, app, None), (i % 2) as i32, (i / 2) as i32, 1, 1);
            }
            body.append(&grid);
        })
    };

    render_body();
    let buttons_rc = Rc::new(filter_buttons);
    for (i, btn) in buttons_rc.iter().enumerate() {
        let selected = selected.clone();
        let buttons_rc = buttons_rc.clone();
        let render_body = render_body.clone();
        btn.connect_clicked(move |_| {
            selected.set(i);
            for (j, b) in buttons_rc.iter().enumerate() {
                if i == j {
                    b.add_css_class("active");
                } else {
                    b.remove_css_class("active");
                }
            }
            render_body();
        });
    }

    let others_wrap = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(10)
        .margin_top(6)
        .build();
    others_wrap.append(&label("Pozostałe kategorie", "dim"));
    let chips = gtk4::FlowBox::builder()
        .selection_mode(gtk4::SelectionMode::None)
        .column_spacing(10)
        .row_spacing(10)
        .build();
    for (key, title) in CATEGORIES {
        if group.keys.iter().any(|(k, _)| *k == key) {
            continue;
        }
        let chip = gtk4::Button::builder()
            .label(title)
            .css_classes(["shortcut-chip"])
            .build();
        let this = store.clone();
        chip.connect_clicked(move |_| this.open(Page::Category(key, title)));
        chips.insert(&chip, -1);
    }
    let fav_chip = gtk4::Button::builder()
        .label("Ulubione")
        .css_classes(["shortcut-chip"])
        .build();
    let this = store.clone();
    fav_chip.connect_clicked(move |_| this.open(Page::Favorites));
    chips.insert(&fav_chip, -1);
    others_wrap.append(&chips);
    page.append(&others_wrap);

    scrolled(&page).upcast()
}

pub fn build_all_categories(store: &Rc<Store>, catalog: &Catalog) -> gtk4::Widget {
    let page = column();
    let head = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(2)
        .build();
    head.append(&super::widgets::label("PRZEGLĄDAJ CAŁY KATALOG", "eyebrow"));
    head.append(&label("Kategorie", "page-title"));
    page.append(&head);

    let grid = gtk4::Grid::builder()
        .row_spacing(14)
        .column_spacing(14)
        .column_homogeneous(true)
        .build();
    for (i, (key, title)) in CATEGORIES.iter().enumerate() {
        let count = catalog.in_category(key, &store.rank()).len();
        let inner = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(6)
            .valign(gtk4::Align::End)
            .build();
        inner.append(&label(&format!("{count} aplikacji"), "cat-bento-sub"));
        inner.append(&line(title, "cat-bento-title"));
        let cls = format!("cat-bento-{}", i % 8);
        let card = gtk4::Button::builder()
            .child(&inner)
            .css_classes(["cat-bento", cls.as_str()])
            .hexpand(true)
            .build();
        let this = store.clone();
        card.connect_clicked(move |_| this.open(Page::Category(key, title)));
        grid.attach(&card, (i % 4) as i32, (i / 4) as i32, 1, 1);
    }
    page.append(&grid);
    scrolled(&page).upcast()
}

pub fn build_favorites(store: &Rc<Store>, catalog: &Catalog) -> gtk4::Widget {
    let mut ids: Vec<String> = store
        .favorites
        .borrow()
        .iter()
        .filter(|id| catalog.get(id).is_some())
        .cloned()
        .collect();
    ids.sort();
    if ids.is_empty() {
        return status_view(
            "starred-symbolic",
            "Nie masz ulubionych",
            "Przycisk „Dodaj do ulubionych” na stronie aplikacji zapisuje ją tutaj.",
        )
        .upcast();
    }
    app_grid(store, "Ulubione", ids, true)
}

/// Wirtualizowana lista dowolnej długości: powstają tylko widoczne wiersze.
pub fn app_grid(store: &Rc<Store>, title: &str, ids: Vec<String>, sortable: bool) -> gtk4::Widget {
    let model = gio::ListStore::new::<glib::BoxedAnyObject>();
    let fill = {
        let model = model.clone();
        move |ids: &[String]| {
            let items: Vec<glib::BoxedAnyObject> =
                ids.iter().map(|id| glib::BoxedAnyObject::new(id.clone())).collect();
            model.splice(0, model.n_items(), &items);
        }
    };
    fill(&ids);

    let buttons: Rc<RefCell<Vec<glib::WeakRef<gtk4::Button>>>> = Rc::default();
    let factory = gtk4::SignalListItemFactory::new();
    let (this, made) = (store.clone(), buttons.clone());
    factory.connect_setup(move |_, item| {
        let Some(item) = item.downcast_ref::<gtk4::ListItem>() else { return };
        let row = gtk4::Box::builder().spacing(14).css_classes(["grid-row"]).build();
        row.append(&gtk4::Image::builder().pixel_size(48).build());
        let text = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(2)
            .valign(gtk4::Align::Center)
            .hexpand(true)
            .build();
        text.append(&line("", "name"));
        text.append(&line("", "dim"));
        row.append(&text);
        let button = gtk4::Button::builder()
            .css_classes(["pill"])
            .valign(gtk4::Align::Center)
            .build();
        let this = this.clone();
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
    header.append(&line(title, "page-title"));
    header.append(&label(&format!("{}", ids.len()), "dim"));
    if sortable {
        let sort = Segmented::new(34, 12.0);
        sort.set_items(
            ["Popularne", "A–Z"]
                .map(|t| Segment { label: t.into(), tooltip: String::new() })
                .to_vec(),
            0,
        );
        sort.set_size_request(200, -1);
        sort.set_valign(gtk4::Align::Center);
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
    out.append(&scrolled(&view));
    out.upcast()
}
