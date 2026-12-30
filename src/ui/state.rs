//! Typy nawigacji, zadań w kolejce i grup kategorii.

use std::collections::HashSet;
use std::path::PathBuf;

use gtk4::glib;

use crate::lpm;

#[derive(Debug, Clone, PartialEq)]
pub enum Page {
    Home,
    /// Grupa kategorii z paska bocznego (np. `creative`, `work`, `games`, `tools`).
    Group(&'static str),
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
    /// Pomocnik instalacji i naprawy DaVinci Resolve.
    DaVinci,
    Favorites,
    Installed,
    Updates,
    Details(String),
}

impl Page {
    /// Indeks pozycji w pasku bocznym.
    pub fn nav(&self) -> Option<usize> {
        match self {
            Page::Home => Some(0),
            Page::Group("creative") => Some(1),
            Page::Group("work") => Some(2),
            Page::Group("games") => Some(3),
            Page::Group("tools") => Some(4),
            Page::Category(key, _) => group_index_for_category(key),
            Page::Installed | Page::Files => Some(5),
            Page::Updates => Some(6),
            Page::Categories | Page::Search(_) | Page::All(_) | Page::Package(_) | Page::Details(_) | Page::Favorites | Page::Group(_) | Page::DaVinci => None,
        }
    }

    pub fn back_label(&self) -> &'static str {
        match self {
            Page::Home => "Odkrywaj",
            Page::Group("creative") => "Twórczość",
            Page::Group("work") => "Praca",
            Page::Group("games") => "Gry",
            Page::Group("tools") => "Narzędzia",
            Page::Category(_, title) => title,
            Page::Categories => "Kategorie",
            Page::Search(_) => "Wyniki szukania",
            Page::All(_) => "Wyniki szukania",
            Page::Favorites => "Ulubione",
            Page::Installed => "Zainstalowane",
            Page::Updates => "Aktualizacje",
            Page::Files => "Pliki",
            Page::DaVinci => "DaVinci Resolve",
            Page::Package(_) => "Pakiet",
            Page::Details(_) => "Wstecz",
            Page::Group(_) => "Wstecz",
        }
    }
}

pub fn group_index_for_category(key: &str) -> Option<usize> {
    match key {
        "Graphics" | "AudioVideo" => Some(1),
        "Office" | "Development" | "Education" => Some(2),
        "Game" => Some(3),
        "Utility" | "Network" => Some(4),
        _ => None,
    }
}

/// Pozycje paska bocznego w kolejności kierunku D.
pub const NAV_PRIMARY: [(&str, Page); 5] = [
    ("Odkrywaj", Page::Home),
    ("Twórczość", Page::Group("creative")),
    ("Praca", Page::Group("work")),
    ("Gry", Page::Group("games")),
    ("Narzędzia", Page::Group("tools")),
];

pub const NAV_SECONDARY: [(&str, Page); 2] = [
    ("Zainstalowane", Page::Installed),
    ("Aktualizacje", Page::Updates),
];

/// Definicja grupy kategorii w pasku bocznym.
pub struct CategoryGroup {
    pub id: &'static str,
    pub title: &'static str,
    pub subtitle: &'static str,
    /// `(klucz AppStream, etykieta pigułki)`
    pub keys: &'static [(&'static str, &'static str)],
}

pub const GROUPS: [CategoryGroup; 4] = [
    CategoryGroup {
        id: "creative",
        title: "Twórczość",
        subtitle: "Grafika, wideo, dźwięk i projektowanie",
        keys: &[("Graphics", "Grafika"), ("AudioVideo", "Wideo i dźwięk")],
    },
    CategoryGroup {
        id: "work",
        title: "Praca",
        subtitle: "Biuro, programowanie i nauka",
        keys: &[
            ("Office", "Biuro"),
            ("Development", "Programowanie"),
            ("Education", "Nauka"),
        ],
    },
    CategoryGroup {
        id: "games",
        title: "Gry",
        subtitle: "Gry, launchery i emulatory",
        keys: &[("Game", "Gry")],
    },
    CategoryGroup {
        id: "tools",
        title: "Narzędzia",
        subtitle: "System, sieć i codzienne narzędzia",
        keys: &[("Utility", "Narzędzia"), ("Network", "Internet")],
    },
];

pub const CATEGORIES: [(&str, &str); 8] = [
    ("Graphics", "Grafika"),
    ("AudioVideo", "Muzyka i wideo"),
    ("Office", "Praca"),
    ("Development", "Programowanie"),
    ("Education", "Nauka"),
    ("Game", "Gry"),
    ("Utility", "Narzędzia"),
    ("Network", "Internet"),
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
