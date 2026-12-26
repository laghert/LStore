//! Pliki z innych światów (.deb, .rpm, pakiety Archa, AppImage, .exe/.msi) i AUR przez Amethyst.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use crate::lpm::{self, Cancel};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Deb,
    Rpm,
    Arch,
    AppImage,
    Windows,
    Aur,
}

/// Rodzaje w kolejności pokazywanej w sklepie.
pub const KINDS: [Kind; 6] = [Kind::AppImage, Kind::Deb, Kind::Rpm, Kind::Arch, Kind::Windows, Kind::Aur];

impl Kind {
    /// Te same rozszerzenia co w Amethyście; `.flatpakref` sklep obsługuje sam.
    pub fn from_path(path: &str) -> Option<Kind> {
        let lower = path.to_lowercase();
        if lower.ends_with(".pkg.tar.zst") || lower.ends_with(".pkg.tar.xz") {
            return Some(Kind::Arch);
        }
        Some(match lower.rsplit_once('.')?.1 {
            "deb" => Kind::Deb,
            "rpm" => Kind::Rpm,
            "appimage" => Kind::AppImage,
            "exe" | "msi" => Kind::Windows,
            _ => return None,
        })
    }

    pub fn title(self) -> &'static str {
        match self {
            Kind::Deb => "Debian i Ubuntu (.deb)",
            Kind::Rpm => "Fedora (.rpm)",
            Kind::Arch => "Arch (.pkg.tar.zst)",
            Kind::AppImage => "AppImage",
            Kind::Windows => "Windows (.exe, .msi)",
            Kind::Aur => "AUR",
        }
    }

    pub fn how(self) -> &'static str {
        match self {
            Kind::Deb => "w kontenerze Debiana",
            Kind::Rpm => "w kontenerze Fedory",
            Kind::Arch | Kind::Aur => "w kontenerze Archa",
            Kind::AppImage => "uruchamiany bezpośrednio, z ikoną w menu",
            Kind::Windows => "przez Bottles (Wine)",
        }
    }

    /// Argument `amethyst setup`; AppImage nie wymaga przygotowania.
    pub fn setup_name(self) -> Option<&'static str> {
        match self {
            Kind::Deb => Some("deb"),
            Kind::Rpm => Some("rpm"),
            Kind::Arch | Kind::Aur => Some("aur"),
            Kind::Windows => Some("windows"),
            Kind::AppImage => None,
        }
    }
}

/// Czy program jest w `PATH` albo w `~/.local/bin`.
fn find(program: &str) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> =
        std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(Path::new(&home).join(".local/bin"));
    }
    dirs.into_iter().map(|d| d.join(program)).find(|p| p.is_file())
}

/// Czego brakuje, żeby Amethyst obsłużył ten rodzaj.
pub fn missing(kind: Kind) -> Option<&'static str> {
    if find("amethyst").is_none() {
        return Some("nie ma programu amethyst");
    }
    match kind {
        Kind::Deb | Kind::Rpm | Kind::Arch | Kind::Aur if find("distrobox").is_none() || find("podman").is_none() => {
            Some("potrzebny distrobox i podman")
        }
        Kind::Windows if find("flatpak").is_none() => Some("potrzebny Flatpak"),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub desktop: Option<String>,
}

fn parse_registry(json: &str) -> Vec<Record> {
    let value: Value = serde_json::from_str(json).unwrap_or_default();
    value["apps"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| {
            Some(Record {
                id: a["id"].as_str()?.to_string(),
                name: a["name"].as_str()?.to_string(),
                kind: a["kind"].as_str().unwrap_or("").to_string(),
                desktop: a["desktop_files"][0].as_str().map(str::to_string),
            })
        })
        .filter(|r| !r.id.starts_with('-'))
        .collect()
}

/// Rejestr Amethysta; pusty, gdy nic jeszcze nie instalował.
pub fn installed() -> Vec<Record> {
    let path = gtk4::glib::user_data_dir().join("amethyst").join("apps.json");
    std::fs::read_to_string(path).map(|s| parse_registry(&s)).unwrap_or_default()
}

fn run(args: &[&str], lines: async_channel::Sender<String>, cancel: &Cancel) -> Result<(), String> {
    let program = find("amethyst").ok_or("Nie ma programu amethyst")?;
    let mut command = Command::new(program);
    command.args(args);
    lpm::stream(command, lines, cancel)
}

pub fn install_file(path: &Path, lines: async_channel::Sender<String>, cancel: &Cancel) -> Result<(), String> {
    let path = path.to_str().ok_or("Ścieżka ma nieczytelne znaki")?;
    run(&["install", path], lines, cancel)
}

pub fn install_aur(name: &str, lines: async_channel::Sender<String>, cancel: &Cancel) -> Result<(), String> {
    if name.starts_with('-') {
        return Err("Zła nazwa pakietu".into());
    }
    run(&["aur", name], lines, cancel)
}

pub fn remove(id: &str, lines: async_channel::Sender<String>, cancel: &Cancel) -> Result<(), String> {
    run(&["remove", id], lines, cancel)
}

pub fn update(lines: async_channel::Sender<String>, cancel: &Cancel) -> Result<(), String> {
    run(&["update"], lines, cancel)
}

pub fn setup(kind: &str, lines: async_channel::Sender<String>, cancel: &Cancel) -> Result<(), String> {
    run(&["setup", kind], lines, cancel)
}

/// Wpis w menu programu. AppImage ma go wprost; eksport z kontenera dostaje przedrostek
/// z nazwą kontenera w katalogu programów użytkownika.
fn menu_file(desktop: &str, applications: &Path) -> Option<PathBuf> {
    let direct = PathBuf::from(desktop);
    if direct.starts_with(applications) && direct.is_file() {
        return Some(direct);
    }
    let name = direct.file_name()?.to_str()?.to_string();
    std::fs::read_dir(applications)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("amethyst-") && n.ends_with(&format!("-{name}")))
        })
}

pub fn launch(record: &Record) -> Result<(), String> {
    let file = record
        .desktop
        .as_deref()
        .and_then(|d| menu_file(d, &gtk4::glib::user_data_dir().join("applications")))
        .ok_or("Uruchom ten program z menu albo terminala")?;
    let mut child = Command::new("gio")
        .arg("launch")
        .arg(file)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_kinds() {
        assert_eq!(Kind::from_path("/x/a.AppImage"), Some(Kind::AppImage));
        assert_eq!(Kind::from_path("a.pkg.tar.zst"), Some(Kind::Arch));
        assert_eq!(Kind::from_path("setup.EXE"), Some(Kind::Windows));
        assert_eq!(Kind::from_path("a.flatpakref"), None);
        assert_eq!(Kind::from_path("notes.txt"), None);
    }

    #[test]
    fn finds_exported_menu_entries() {
        let dir = std::env::temp_dir().join(format!("lstore-menu-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("amethyst-deb-x.desktop"), "").unwrap();
        let found = menu_file("/usr/share/applications/x.desktop", &dir).unwrap();
        assert!(found.ends_with("amethyst-deb-x.desktop"));
        assert!(menu_file("/usr/share/applications/y.desktop", &dir).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn reads_the_registry() {
        let list = parse_registry(
            r#"{"apps":[{"id":"deb-x","name":"X","kind":"deb","package":"x","desktop_files":["/a.desktop"],"bins":[]},{"name":"bez id"}]}"#,
        );
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].desktop.as_deref(), Some("/a.desktop"));
        assert!(parse_registry("zepsute").is_empty());
    }
}
