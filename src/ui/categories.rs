//! Przeglądaj (grupy kategorii) i wirtualizowana siatka aplikacji.

use std::cell::RefCell;
use std::rc::Rc;

use calcite::segmented::{Item as Segment, Segmented};
use gtk4::prelude::*;
use gtk4::{gio, glib};

use super::state::GROUPS;
use super::widgets::{apply_state, column, label, line, scrolled, set_icon};
use super::{Page, Store};
use crate::catalog::Catalog;

pub fn indices_to_ids(catalog: &Catalog, indices: Vec<usize>) -> Vec<String> {
    indices.into_iter().map(|i| catalog.apps[i].id.clone()).collect()
}

pub fn build_all_categories(store: &Rc<Store>, catalog: &Catalog) -> gtk4::Widget {
    let page = column();
    page.append(&label("Przeglądaj", "cl-title"));
    for group in &GROUPS {
        page.append(&label(group.title, "cl-section"));
        page.append(&label(group.subtitle, "cl-dim"));
        let grid = gtk4::Grid::builder().column_spacing(12).row_spacing(12).column_homogeneous(true).build();
        for (i, &(key, title)) in group.keys.iter().enumerate() {
            let count = catalog.in_category(key, &store.rank()).len();
            let inner = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).spacing(4).build();
            inner.append(&line(title, "cl-name"));
            inner.append(&label(&format!("Aplikacje: {count}"), "cl-dim"));
            let card = gtk4::Button::builder().child(&inner).css_classes(["cl-card"]).hexpand(true).build();
            let this = store.clone();
            card.connect_clicked(move |_| this.open(Page::Category(key, title)));
            grid.attach(&card, (i % 3) as i32, (i / 3) as i32, 1, 1);
        }
        // Puste kolumny, żeby karty miały tę samą szerokość w każdej grupie.
        for i in group.keys.len()..3 {
            grid.attach(&gtk4::Box::default(), i as i32, 0, 1, 1);
        }
        page.append(&grid);
    }
    scrolled(&page).upcast()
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
        let row = gtk4::Box::builder().spacing(14).css_classes(["cl-row"]).build();
        row.append(&gtk4::Image::builder().pixel_size(48).build());
        let text = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(2)
            .valign(gtk4::Align::Center)
            .hexpand(true)
            .build();
        text.append(&line("", "cl-name"));
        text.append(&line("", "cl-dim"));
        row.append(&text);
        let button = gtk4::Button::builder()
            .css_classes(["cl-btn"])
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
        .margin_start(18)
        .margin_end(18)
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

    let header = gtk4::Box::builder().spacing(12).margin_start(24).margin_end(24).margin_top(12).build();
    header.append(&line(title, "cl-title"));
    header.append(&label(&format!("{}", ids.len()), "cl-dim"));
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
