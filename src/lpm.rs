//! Pakiety spoza Flatpaka przez `lpm`: wyszukiwanie, lista, instalowanie i usuwanie.
//! Funkcje blokujące; wywoływane w wątkach tła.

use std::io::{BufRead, BufReader, Read};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub struct Variant {
    pub source: String,
    pub id: String,
    pub version: String,
    pub size_mb: u64,
    pub installed: bool,
    /// Dlaczego nie da się zainstalować z okna.
    pub why_not: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Package {
    pub name: String,
    pub summary: String,
    pub variants: Vec<Variant>,
}

impl Package {
    /// Zainstalowane źródło, potem najbezpieczniejsze, z którego da się instalować (Flatpak przed
    /// pakietem systemowym), potem pierwsze.
    pub fn preferred(&self) -> usize {
        self.variants
            .iter()
            .position(|v| v.installed)
            .or_else(|| (0..self.variants.len()).filter(|&i| self.variants[i].why_not.is_none()).min_by_key(|&i| rank(&self.variants[i].source)))
            .unwrap_or(0)
    }
}

/// Im niżej, tym mniejsze ryzyko dla systemu. Pakiet systemowy może kiedyś zablokować aktualizację,
/// a AUR to skrypty od użytkowników.
fn rank(source: &str) -> u8 {
    match source {
        "flatpak" => 0,
        "snap" => 1,
        "system" => 3,
        "aur" => 4,
        _ => 2,
    }
}

#[derive(Debug, Clone, Default)]
pub struct Results {
    pub packages: Vec<Package>,
    pub errors: Vec<String>,
}

/// Wpis z pamięci `lpm`.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub name: String,
    pub source: String,
    pub id: String,
}

pub struct Plan {
    pub commands: Vec<String>,
    pub warning: Option<String>,
}

/// `lpm` z `PATH`, a gdy sesja go tam nie ma, ze zwykłych miejsc w katalogu domowym.
pub(crate) fn program() -> std::path::PathBuf {
    let in_path = std::env::var_os("PATH")
        .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join("lpm").is_file()));
    if !in_path {
        if let Some(home) = std::env::var_os("HOME") {
            for dir in [".local/bin", ".cargo/bin"] {
                let path = std::path::Path::new(&home).join(dir).join("lpm");
                if path.is_file() {
                    return path;
                }
            }
        }
    }
    "lpm".into()
}

pub(crate) fn json(args: &[&str]) -> Result<Value, String> {
    let out = Command::new(program())
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => "Nie znaleziono programu lpm".to_string(),
            _ => e.to_string(),
        })?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    serde_json::from_slice(&out.stdout).map_err(|_| "lpm odpowiedział w nieznanym formacie".into())
}

fn text(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or("").to_string()
}

fn parse_results(value: &Value) -> Results {
    let packages = value["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| Package {
            name: text(p, "name"),
            summary: text(p, "summary"),
            variants: p["variants"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|v| Variant {
                    source: text(v, "source"),
                    id: text(v, "id"),
                    version: text(v, "version"),
                    size_mb: v["size_mb"].as_u64().unwrap_or(0),
                    installed: v["installed"].as_bool().unwrap_or(false),
                    why_not: v["why_not"].as_str().map(str::to_string),
                })
                .collect(),
        })
        .filter(|p| !p.variants.is_empty())
        .collect();
    let errors = value["errors"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| e.as_str().map(str::to_string))
        .collect();
    Results { packages, errors }
}

/// Flatpaki sklep ma własne, więc `lpm` je pomija.
pub fn search(query: &str) -> Result<Results, String> {
    // zapytanie zaczynające się od „-” byłoby dla lpm przełącznikiem
    let query = query.trim_start_matches('-');
    json(&["search", "--json", "--no-flatpak", query]).map(|v| parse_results(&v))
}

/// Flatpaki pokazuje już lista sklepu, a programy z plików i AUR moduł `external`.
pub fn installed() -> Vec<Entry> {
    json(&["list", "--json"])
        .map(|v| {
            v["packages"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|e| !matches!(e["kind"].as_str(), Some("deb" | "rpm" | "arch" | "aur" | "appimage" | "windows")))
                .map(|e| Entry { name: text(e, "name"), source: text(e, "source"), id: text(e, "id") })
                .filter(|e| e.source != "flatpak" && !e.id.starts_with('-'))
                .collect()
        })
        .unwrap_or_default()
}

pub fn plan(remove: bool, source: &str, id: &str) -> Result<Plan, String> {
    let what = if remove { "remove" } else { "install" };
    let value = json(&["plan", what, id, "--from", source])?;
    Ok(Plan {
        commands: value["commands"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| c.as_str().map(str::to_string))
            .collect(),
        warning: value["warning"].as_str().map(str::to_string),
    })
}

/// Uchwyt do przerwania trwającej pracy.
#[derive(Clone, Default)]
pub struct Cancel(Arc<Mutex<Option<Child>>>);

impl Cancel {
    pub fn cancel(&self) {
        if let Ok(mut child) = self.0.lock() {
            if let Some(child) = child.as_mut() {
                // cała grupa, żeby nie zostały dzieci: pacman, podman, apt
                let _ = Command::new("kill").args(["-TERM", "--", &format!("-{}", child.id())]).status();
                let _ = child.kill();
            }
        }
    }
}

fn forward(source: impl Read + Send + 'static, tx: async_channel::Sender<String>) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        for line in BufReader::new(source).lines().map_while(Result::ok) {
            // znaki sterujące i kolory nie mają sensu w polu tekstowym
            let mut escape = false;
            let clean: String = line
                .chars()
                .filter(|&c| {
                    if c == '\x1b' {
                        escape = true;
                    } else if escape {
                        escape = !c.is_ascii_alphabetic();
                        return false;
                    }
                    !c.is_control()
                })
                .collect();
            if !clean.trim().is_empty() && tx.send_blocking(clean).is_err() {
                break;
            }
        }
    })
}

/// Instaluje albo usuwa; hasło przyjmuje okienko systemowe (`pkexec`).
pub fn change(
    remove: bool,
    source: &str,
    id: &str,
    name: &str,
    lines: async_channel::Sender<String>,
    cancel: &Cancel,
) -> Result<(), String> {
    let verb = if remove { "remove" } else { "install" };
    let mut command = Command::new(program());
    command.args([verb, id, "--from", source, "--gui"]);
    if !remove {
        command.args(["--as", name]);
    }
    stream(command, lines, cancel)
}

/// Uruchamia polecenie, oddaje jego wiersze na bieżąco i pozwala je przerwać.
pub fn stream(mut command: Command, lines: async_channel::Sender<String>, cancel: &Cancel) -> Result<(), String> {
    use std::os::unix::process::CommandExt;
    let mut child = command
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let readers = [
        child.stdout.take().map(|o| forward(o, lines.clone())),
        child.stderr.take().map(|e| forward(e, lines)),
    ];
    if let Ok(mut slot) = cancel.0.lock() {
        *slot = Some(child);
    }
    // czekamy bez trzymania blokady, żeby dało się przerwać
    let status = loop {
        let done = cancel.0.lock().map_err(|_| "błąd blokady")?.as_mut().map(Child::try_wait);
        match done {
            Some(Ok(Some(status))) => break status,
            Some(Err(e)) => return Err(e.to_string()),
            _ => std::thread::sleep(std::time::Duration::from_millis(150)),
        }
    };
    for reader in readers.into_iter().flatten() {
        let _ = reader.join();
    }
    status.success().then_some(()).ok_or_else(|| "nie udało się; szczegóły w dzienniku".into())
}

/// Uruchamia zainstalowany program. Programy bez okna dostają LTerm.
pub fn launch(entry: &Entry) -> Result<(), String> {
    let mut command = if entry.source == "snap" {
        let mut c = Command::new(program());
        c.args(["run", &entry.id, "--from", &entry.source]);
        c
    } else {
        let mut c = Command::new("lterm");
        c.arg("-e").arg(program()).args(["run", &entry.id, "--from", &entry.source]);
        c
    };
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| format!("Uruchom w terminalu: lpm run {}", entry.name))?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_search_results() {
        let value: Value = serde_json::from_str(
            r#"{"errors":["aur: x"],"packages":[{"name":"htop","summary":"v","variants":[
                {"source":"system","id":"htop","version":"3","size_mb":1,"installed":false,"why_not":"nie"},
                {"source":"pacman","id":"htop","version":"3","size_mb":0,"installed":false,"why_not":null}]},
                {"name":"empty","variants":[]}]}"#,
        )
        .unwrap();
        let results = parse_results(&value);
        assert_eq!(results.packages.len(), 1);
        assert_eq!(results.packages[0].preferred(), 1);
        assert_eq!(results.errors, ["aur: x"]);
    }

    #[test]
    fn flatpak_wins_over_a_system_package() {
        let variant = |source: &str, installed| Variant { source: source.into(), id: "x".into(), version: "1".into(), size_mb: 0, installed, why_not: None };
        let mut package = Package { name: "x".into(), summary: String::new(), variants: vec![variant("system", false), variant("aur", false), variant("flatpak", false)] };
        assert_eq!(package.preferred(), 2);
        package.variants[0].installed = true;
        assert_eq!(package.preferred(), 0);
    }
}
