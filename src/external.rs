//! Pliki z innych światów (.deb, .rpm, pakiety Archa, AppImage, .exe/.msi) i AUR. Instaluje je `lpm`,
//! który prowadzi też jedyny rejestr takich programów.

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
    /// Te same rozszerzenia co w `lpm`; `.flatpakref` sklep obsługuje sam.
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

    /// Argument `lpm setup`; AppImage nie wymaga przygotowania.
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

/// Czy program jest w `PATH` albo w katalogu domowym.
fn found(program: &str) -> bool {
    let mut dirs: Vec<PathBuf> =
        std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(Path::new(&home).join(".local/bin"));
        dirs.push(Path::new(&home).join(".cargo/bin"));
    }
    dirs.into_iter().any(|d| d.join(program).is_file())
}

/// Czego brakuje, żeby `lpm` obsłużył ten rodzaj.
pub fn missing(kind: Kind) -> Option<&'static str> {
    if !found("lpm") {
        return Some("nie ma programu lpm");
    }
    match kind {
        Kind::Deb | Kind::Rpm | Kind::Arch | Kind::Aur if !found("distrobox") || !found("podman") => {
            Some("potrzebny distrobox i podman")
        }
        Kind::Windows if !found("flatpak") => Some("potrzebny Flatpak"),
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

/// Programy z plików i AUR z wyjścia `lpm list --json`. Pakiety systemowe i Flatpaki sklep
/// pokazuje osobno.
fn parse_list(value: &Value) -> Vec<Record> {
    value["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let kind = p["kind"].as_str()?;
            if !matches!(kind, "deb" | "rpm" | "arch" | "aur" | "appimage" | "windows") {
                return None;
            }
            Some(Record {
                id: p["registry_id"].as_str()?.to_string(),
                name: p["name"].as_str()?.to_string(),
                kind: kind.to_string(),
                desktop: p["desktop"].as_str().map(str::to_string),
            })
        })
        .filter(|r| !r.id.is_empty() && !r.id.starts_with('-'))
        .collect()
}

pub fn installed() -> Vec<Record> {
    lpm::json(&["list", "--json"]).map(|v| parse_list(&v)).unwrap_or_default()
}

fn run(args: &[&str], lines: async_channel::Sender<String>, cancel: &Cancel) -> Result<(), String> {
    let mut command = Command::new(lpm::program());
    // zgodę dał już sklep, a o hasło pyta okienko systemowe
    command.args(args).arg("--gui");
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
    run(&["update", "--containers"], lines, cancel)
}

pub fn setup(kind: &str, lines: async_channel::Sender<String>, cancel: &Cancel) -> Result<(), String> {
    run(&["setup", kind], lines, cancel)
}

/// `lpm` podaje nazwę wpisu w menu; szukamy go tam, gdzie leżą programy użytkownika.
fn menu_file(desktop: &str, applications: &Path) -> Option<PathBuf> {
    if desktop.contains('/') {
        return None;
    }
    let file = applications.join(desktop);
    file.is_file().then_some(file)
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
    fn finds_menu_entries() {
        let dir = std::env::temp_dir().join(format!("lstore-menu-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("amethyst-deb-x.desktop"), "").unwrap();
        assert!(menu_file("amethyst-deb-x.desktop", &dir).is_some());
        assert!(menu_file("y.desktop", &dir).is_none());
        assert!(menu_file("../amethyst-deb-x.desktop", &dir).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn reads_file_programs_from_lpm() {
        let value = serde_json::json!({"packages": [
            {"registry_id": "deb-x", "name": "X", "kind": "deb", "desktop": "amethyst-deb-x.desktop"},
            {"registry_id": "system-y", "name": "y", "kind": "system"},
            {"name": "bez id", "kind": "deb"},
        ]});
        let list = parse_list(&value);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].desktop.as_deref(), Some("amethyst-deb-x.desktop"));
    }
}
