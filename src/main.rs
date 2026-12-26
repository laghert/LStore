//! LStore: sklep CrystalDE. Flatpaki przez libflatpak, reszta przez lpm (GTK4 + Calcite).

mod external;
mod catalog;
mod flatpak;
mod island;
mod lpm;
mod online;
mod ui;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{gio, glib};

const APP_ID: &str = "dev.crystalde.LStore";

#[derive(Debug, Default, PartialEq)]
struct Args {
    search: Option<String>,
    page: Option<String>,
    file: Option<PathBuf>,
}

fn parse_args(args: impl IntoIterator<Item = String>) -> Args {
    let mut out = Args::default();
    let mut it = args.into_iter().skip(1);
    while let Some(a) = it.next() {
        if a == "--search" {
            out.search = it.next();
        } else if let Some(q) = a.strip_prefix("--search=") {
            out.search = Some(q.to_string());
        } else if a == "--page" {
            out.page = it.next();
        } else if let Some(p) = a.strip_prefix("--page=") {
            out.page = Some(p.to_string());
        } else if a.ends_with(".flatpakref") || a.ends_with(".flatpak") || external::Kind::from_path(&a).is_some() {
            out.file = Some(PathBuf::from(a));
        }
    }
    out
}

fn main() -> glib::ExitCode {
    let app = gtk4::Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();
    app.connect_startup(|_| ui::setup_style());

    let window: Rc<RefCell<Option<Rc<ui::Store>>>> = Rc::default();
    app.connect_command_line(move |app, line| {
        let args = parse_args(line.arguments().into_iter().map(|a| a.to_string_lossy().into_owned()));
        let existing = window.borrow().clone();
        let store = existing.unwrap_or_else(|| {
            let store = ui::Store::new(app);
            *window.borrow_mut() = Some(store.clone());
            store
        });
        store.present();
        if let Some(q) = args.search {
            store.search(&q);
        }
        if let Some(p) = args.page {
            store.open_initial_page(&p);
        }
        if let Some(file) = args.file {
            // Ścieżka względem katalogu, z którego uruchomiono drugą kopię.
            let base = line.cwd().unwrap_or_default();
            store.open_file(base.join(file));
        }
        glib::ExitCode::SUCCESS
    });
    app.run()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Args {
        parse_args(list.iter().map(|s| s.to_string()))
    }

    #[test]
    fn parses_search_and_files() {
        assert_eq!(args(&["lstore", "--search", "gimp"]).search.as_deref(), Some("gimp"));
        assert_eq!(args(&["lstore", "--search=vlc"]).search.as_deref(), Some("vlc"));
        assert_eq!(args(&["lstore", "a.flatpakref"]).file, Some(PathBuf::from("a.flatpakref")));
        assert_eq!(args(&["lstore"]), Args::default());
    }
}
