//! Dyspozytor stron aplikacji LStore.

use std::rc::Rc;

use gtk4::prelude::*;

use super::widgets::status_view;
use super::{Page, Store, categories, davinci, details, files, home, installed, packages, search};

pub fn build(store: &Rc<Store>, page: &Page) -> gtk4::Widget {
    // Strony niezależne od katalogu Flathuba.
    match page {
        Page::Package(name) => return packages::details(store, name),
        Page::Files => return files::page(store),
        Page::DaVinci => return davinci::build(store),
        _ => {}
    }

    if store.loading.get() {
        return home::loading_skeleton();
    }

    let catalog = store.catalog.borrow().clone();
    if catalog.apps.is_empty() && !matches!(page, Page::Installed | Page::Updates | Page::Search(_)) {
        return status_view(
            "software-update-available-symbolic",
            "Brak katalogu aplikacji",
            "Dodaj Flathub i uruchom sklep ponownie:\nflatpak remote-add --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo",
        )
        .upcast();
    }

    match page {
        Page::Home => home::build(store, &catalog),
        Page::Group(group_id) => categories::build_group(store, catalog, group_id),
        Page::Categories => categories::build_all_categories(store, &catalog),
        Page::Category(key, title) => {
            let ids = categories::indices_to_ids(&catalog, catalog.in_category(key, &store.rank()));
            if ids.is_empty() {
                status_view(
                    "view-app-grid-symbolic",
                    "Brak aplikacji",
                    "Ta kategoria jest obecnie pusta.",
                )
                .upcast()
            } else {
                categories::app_grid(store, title, ids, true)
            }
        }
        Page::Search(query) => search::build(store, catalog, query),
        Page::All(query) => {
            let ids = categories::indices_to_ids(&catalog, catalog.search(query, &store.rank()));
            categories::app_grid(store, &format!("Aplikacje dla „{query}”"), ids, false)
        }
        Page::Favorites => categories::build_favorites(store, &catalog),
        Page::Installed => installed::build_installed(store, catalog),
        Page::Updates => installed::build_updates(store, &catalog),
        Page::Details(id) => match catalog.get(id) {
            Some(app) => details::build(store, &catalog, app),
            None => status_view("dialog-question-symbolic", "Nie ma takiej aplikacji", id).upcast(),
        },
        Page::Package(_) | Page::Files | Page::DaVinci => gtk4::Box::default().upcast(),
    }
}
