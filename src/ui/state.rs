//! Typy nawigacji, zadań w kolejce i grup kategorii.

use std::collections::HashSet;
use std::path::PathBuf;

use gtk4::glib;

use crate::lpm;

#[derive(Debug, Clone, PartialEq)]
pub enum Page {
    Home,
    /// Konkretna kategoria AppStream (`key`, `title`).
    Category(&'static str, &'static str),
    /// Wszystkie kategorie AppStream.
    Categories,
    Search(String),
    /// Wszystkie flatpaki pasujące do zapytania.
    All(String),
    /// Szczegóły pakietu z `lpm`.
    Package(String),
    /// Instalacja z pliku.
    Files,
    Favorites,
    Installed,
    Updates,
    Details(String),
}

impl Page {
    /// Indeks pozycji w pasku bocznym: Odkrywaj, Przeglądaj, Biblioteka.
    pub fn nav(&self) -> Option<usize> {
        match self {
            Page::Home => Some(0),
            Page::Categories | Page::Category(..) => Some(1),
            Page::Installed | Page::Updates | Page::Favorites | Page::Files => Some(2),
            Page::Search(_) | Page::All(_) | Page::Package(_) | Page::Details(_) => None,
        }
    }
}

/// Definicja grupy kategorii w pasku bocznym.
pub struct CategoryGroup {
    pub title: &'static str,
    pub subtitle: &'static str,
    /// `(klucz AppStream, etykieta pigułki)`
    pub keys: &'static [(&'static str, &'static str)],
}

pub const GROUPS: [CategoryGroup; 4] = [
    CategoryGroup {
        title: "Twórczość",
        subtitle: "Grafika, wideo, dźwięk i projektowanie",
        keys: &[("Graphics", "Grafika"), ("AudioVideo", "Wideo i dźwięk")],
    },
    CategoryGroup {
        title: "Praca",
        subtitle: "Biuro, programowanie i nauka",
        keys: &[
            ("Office", "Biuro"),
            ("Development", "Programowanie"),
            ("Education", "Nauka"),
        ],
    },
    CategoryGroup {
        title: "Gry",
        subtitle: "Gry, launchery i emulatory",
        keys: &[("Game", "Gry")],
    },
    CategoryGroup {
        title: "Narzędzia",
        subtitle: "System, sieć i codzienne narzędzia",
        keys: &[("Utility", "Narzędzia"), ("Network", "Internet")],
    },
];

pub struct Task {
    pub title: String,
    pub ids: Vec<String>,
    pub fraction: f64,
    pub status: String,
    pub cancel: libflatpak::gio::Cancellable,
}

/// Instalowanie albo usuwanie przez `lpm`; jedno naraz.
pub struct PackageJob {
    pub key: String,
    pub title: String,
    pub lines: Vec<String>,
    pub running: bool,
    pub cancel: lpm::Cancel,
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
pub type Watcher = Box<dyn Fn(&super::Store) -> bool>;

pub fn favorites_path() -> PathBuf {
    glib::user_config_dir().join("lstore").join("favorites.json")
}

pub fn load_favorites() -> HashSet<String> {
    std::fs::read_to_string(favorites_path())
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.as_array().cloned())
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().or_else(|| v["id"].as_str()).map(str::to_string))
        .collect()
}

pub fn save_favorites(favorites: &HashSet<String>) -> std::io::Result<()> {
    let mut list: Vec<String> = favorites.iter().cloned().collect();
    list.sort();
    let path = favorites_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&path, serde_json::to_string(&list).unwrap_or_default())
}
