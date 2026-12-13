use crate::models::{InstallProgress, InstalledApp, PendingUpdate, Platform};
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};

// ============================================================================
// REJESTR ZADAŃ INSTALACJI (kolejka + anulowanie)
// ============================================================================
struct TaskHandle {
    pid: Arc<Mutex<Option<u32>>>,
    cancel: Arc<AtomicBool>,
}

static TASK_HANDLES: LazyLock<Mutex<HashMap<u64, TaskHandle>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static NEXT_TASK_ID: AtomicU64 = AtomicU64::new(1);

pub fn next_task_id() -> u64 {
    NEXT_TASK_ID.fetch_add(1, Ordering::SeqCst)
}

fn register_task(task_id: u64) -> (Arc<Mutex<Option<u32>>>, Arc<AtomicBool>) {
    let pid_slot = Arc::new(Mutex::new(None));
    let handle = TaskHandle {
        pid: pid_slot.clone(),
        cancel: Arc::new(AtomicBool::new(false)),
    };
    let cancel = handle.cancel.clone();
    if let Ok(mut map) = TASK_HANDLES.lock() {
        map.insert(task_id, handle);
    }
    (pid_slot, cancel)
}

fn remember_pid(pid_slot: &Arc<Mutex<Option<u32>>>, pid: u32) {
    if let Ok(mut guard) = pid_slot.lock() {
        *guard = Some(pid);
    }
}

fn unregister_task(task_id: u64) {
    if let Ok(mut map) = TASK_HANDLES.lock() {
        map.remove(&task_id);
    }
}

/// Anuluje zadanie: ustawia flagę i zabija proces potomny (kill pid).
pub fn cancel_task(task_id: u64) {
    let handle = TASK_HANDLES.lock().ok().and_then(|map| {
        map.get(&task_id).map(|h| (h.pid.lock().ok().and_then(|p| *p), h.cancel.clone()))
    });
    if let Some((pid, cancel)) = handle {
        cancel.store(true, Ordering::SeqCst);
        if let Some(pid) = pid {
            let _ = Command::new("kill")
                .args(["-9", &pid.to_string()])
                .status();
        }
    }
}

// ============================================================================
// PAMIĘĆ PODRĘCZNA ZAINSTALOWANYCH PAKIETÓW
// (uniknięcie uruchamiania `flatpak info` na wątku UI przy każdej karcie)
// ============================================================================
static INSTALLED_CACHE: LazyLock<Mutex<Option<HashSet<String>>>> =
    LazyLock::new(|| Mutex::new(None));

fn flatpak_installed_ids() -> HashSet<String> {
    let mut set = HashSet::new();
    let output = Command::new("flatpak")
        .args(["list", "--app", "--columns=application"])
        .output();
    if let Ok(out) = output {
        let stdout = String::from_utf8_lossy(&out.stdout);
        for line in stdout.lines() {
            let id = line.trim();
            if !id.is_empty() {
                set.insert(id.to_string());
            }
        }
    }
    set
}

/// Wypełnia cache w tle (wywoływane przy starcie i po zmianach instalacji).
pub fn refresh_installed_cache() {
    let set = flatpak_installed_ids();
    if let Ok(mut guard) = INSTALLED_CACHE.lock() {
        *guard = Some(set);
    }
}

pub fn is_flatpak_installed(app_id: &str) -> bool {
    let cached = INSTALLED_CACHE
        .lock()
        .ok()
        .and_then(|guard| guard.as_ref().map(|set| set.contains(app_id)));
    match cached {
        Some(hit) => hit,
        None => {
            // Cache nie jest jeszcze gotowy: odśwież w tle i sprawdź synchronicznie.
            std::thread::spawn(refresh_installed_cache);
            let output = Command::new("flatpak").args(["info", app_id]).output();
            matches!(output, Ok(out) if out.status.success())
        }
    }
}

pub fn is_app_installed(app_id: &str, platform: Platform) -> bool {
    match platform {
        Platform::Flatpak => is_flatpak_installed(app_id),
    }
}

// ============================================================================
// INSTALACJA FLATPAK Z POSTĘPEM
// ============================================================================
pub fn install_flatpak_with_progress(
    task_id: u64,
    app_id: &str,
    app_name: &str,
    icon_url: Option<String>,
    progress_tx: async_channel::Sender<InstallProgress>,
) {
    let id = app_id.to_string();
    let name = app_name.to_string();

    std::thread::spawn(move || {
        let (pid_slot, cancel) = register_task(task_id);
        let send = |fraction: f64, status: String, is_finished: bool, error: Option<String>| {
            let _ = progress_tx.send_blocking(InstallProgress {
                task_id,
                app_id: id.clone(),
                app_name: name.clone(),
                platform: Platform::Flatpak,
                icon_url: icon_url.clone(),
                fraction,
                status_text: status,
                is_finished,
                error,
            });
        };

        send(0.10, "Łączenie z Flathub...".to_string(), false, None);

        if cancel.load(Ordering::SeqCst) {
            send_cancelled(&send);
            unregister_task(task_id);
            return;
        }

        // Flagi --user --noninteractive --or-update eliminują pytania o wybór instalacji system vs user
        let child_res = Command::new("flatpak")
            .args(["install", "-y", "--user", "--noninteractive", "--or-update", "flathub", &id])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();

        match child_res {
            Ok(mut child) => {
                remember_pid(&pid_slot, child.id());
                let stdout = child.stdout.take();
                if let Some(out) = stdout {
                    let reader = BufReader::new(out);
                    let mut current_fraction: f64 = 0.20;

                    for line in reader.lines().map_while(Result::ok) {
                        if cancel.load(Ordering::SeqCst) {
                            let _ = child.kill();
                            break;
                        }
                        let text = line.trim();
                        if !text.is_empty() {
                            current_fraction = (current_fraction + 0.15f64).min(0.92f64);
                            send(
                                current_fraction,
                                format!("Instalowanie: {}", text),
                                false,
                                None,
                            );
                        }
                    }
                }

                let status = child.wait();
                let cancelled = cancel.load(Ordering::SeqCst);
                match status {
                    Ok(s) if s.success() => {
                        refresh_installed_cache();
                        send(1.0, "Zainstalowano pomyślnie!".to_string(), true, None);
                    }
                    _ if cancelled => send_cancelled(&send),
                    Ok(s) => {
                        send(
                            0.0,
                            "Błąd instalacji".to_string(),
                            true,
                            Some(format!("Flatpak zakończył z kodem {:?}", s.code())),
                        );
                    }
                    Err(e) => {
                        send(0.0, "Błąd procesu".to_string(), true, Some(e.to_string()));
                    }
                }
            }
            Err(e) => {
                send(
                    0.0,
                    "Błąd uruchomienia flatpak".to_string(),
                    true,
                    Some(e.to_string()),
                );
            }
        }
        unregister_task(task_id);
    });
}

fn send_cancelled(send: &dyn Fn(f64, String, bool, Option<String>)) {
    send(0.0, "Anulowano".to_string(), true, Some("Zadanie anulowane przez użytkownika.".to_string()));
}

// ============================================================================
// AKTUALIZACJE
// ============================================================================
pub fn update_all_flatpaks_with_progress(task_id: u64, progress_tx: async_channel::Sender<InstallProgress>) {
    std::thread::spawn(move || {
        let (pid_slot, cancel) = register_task(task_id);
        let send = |fraction: f64, status: String, is_finished: bool, error: Option<String>| {
            let _ = progress_tx.send_blocking(InstallProgress {
                task_id,
                app_id: String::new(),
                app_name: "Aktualizacja pakietów Flatpak".to_string(),
                platform: Platform::Flatpak,
                icon_url: None,
                fraction,
                status_text: status,
                is_finished,
                error,
            });
        };

        send(0.15, "Sprawdzanie dostępnych aktualizacji...".to_string(), false, None);

        let child_res = Command::new("flatpak")
            .args(["update", "-y", "--noninteractive"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();

        match child_res {
            Ok(mut child) => {
                remember_pid(&pid_slot, child.id());
                if let Some(out) = child.stdout.take() {
                    let reader = BufReader::new(out);
                    let mut current_fraction: f64 = 0.25;
                    for line in reader.lines().map_while(Result::ok) {
                        if cancel.load(Ordering::SeqCst) {
                            let _ = child.kill();
                            break;
                        }
                        let text = line.trim();
                        if !text.is_empty() {
                            current_fraction = (current_fraction + 0.12).min(0.92);
                            send(current_fraction, text.to_string(), false, None);
                        }
                    }
                }
                let _ = child.wait();
                if cancel.load(Ordering::SeqCst) {
                    send_cancelled(&send);
                } else {
                    send(1.0, "Wszystkie pakiety są aktualne!".to_string(), true, None);
                }
            }
            Err(e) => {
                send(0.0, "Błąd aktualizacji".to_string(), true, Some(e.to_string()));
            }
        }
        unregister_task(task_id);
    });
}

pub fn update_single_flatpak_with_progress(
    task_id: u64,
    app_id: &str,
    app_name: &str,
    progress_tx: async_channel::Sender<InstallProgress>,
) {
    let id = app_id.to_string();
    let name = app_name.to_string();

    std::thread::spawn(move || {
        let (pid_slot, cancel) = register_task(task_id);
        let send = |fraction: f64, status: String, is_finished: bool, error: Option<String>| {
            let _ = progress_tx.send_blocking(InstallProgress {
                task_id,
                app_id: id.clone(),
                app_name: name.clone(),
                platform: Platform::Flatpak,
                icon_url: None,
                fraction,
                status_text: status,
                is_finished,
                error,
            });
        };

        send(0.15, format!("Aktualizowanie pakietu {}...", name), false, None);

        let child_res = Command::new("flatpak")
            .args(["update", "-y", "--noninteractive", &id])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();

        match child_res {
            Ok(mut child) => {
                remember_pid(&pid_slot, child.id());
                if let Some(out) = child.stdout.take() {
                    let reader = BufReader::new(out);
                    let mut current_fraction: f64 = 0.25;
                    for line in reader.lines().map_while(Result::ok) {
                        if cancel.load(Ordering::SeqCst) {
                            let _ = child.kill();
                            break;
                        }
                        let text = line.trim();
                        if !text.is_empty() {
                            current_fraction = (current_fraction + 0.15).min(0.92);
                            send(current_fraction, format!("Aktualizacja: {}", text), false, None);
                        }
                    }
                }
                let _ = child.wait();
                if cancel.load(Ordering::SeqCst) {
                    send_cancelled(&send);
                } else {
                    send(1.0, "Zaktualizowano do najnowszej wersji!".to_string(), true, None);
                }
            }
            Err(e) => {
                send(0.0, "Błąd aktualizacji".to_string(), true, Some(e.to_string()));
            }
        }
        unregister_task(task_id);
    });
}

pub fn list_available_updates() -> Vec<PendingUpdate> {
    let mut updates = Vec::new();
    let mut seen = HashSet::new();

    for scope_flag in ["--user", "--system"] {
        let output = Command::new("flatpak")
            .args([
                "remote-ls",
                "--updates",
                "--app",
                scope_flag,
                "--columns=application,name,version,download-size",
            ])
            .output();
        let Ok(output) = output else { continue };
        let stdout = String::from_utf8_lossy(&output.stdout);
        for line in stdout.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() >= 2 {
                let id = parts[0].trim().to_string();
                if id.is_empty() || seen.contains(&id) {
                    continue;
                }
                seen.insert(id.clone());
                let name = parts[1].trim().to_string();
                let new_version = parts
                    .get(2)
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty())
                    .unwrap_or("Najnowsze wydanie")
                    .to_string();
                let download_size = parts
                    .get(3)
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty())
                    .unwrap_or("~25 MB")
                    .to_string();

                updates.push(PendingUpdate {
                    id,
                    name,
                    new_version,
                    download_size,
                    platform: Platform::Flatpak,
                });
            }
        }
    }

    updates
}

// ============================================================================
// INSTALACJA Z PLIKU LOKALNEGO (.flatpak / .flatpakref)
// ============================================================================
pub fn install_local_package_with_progress(
    task_id: u64,
    path: PathBuf,
    progress_tx: async_channel::Sender<InstallProgress>,
) {
    std::thread::spawn(move || {
        let (pid_slot, cancel) = register_task(task_id);
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("Pakiet lokalny")
            .to_string();
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("local.package")
            .to_string();
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();

        let send = |fraction: f64, status: String, is_finished: bool, error: Option<String>| {
            let _ = progress_tx.send_blocking(InstallProgress {
                task_id,
                app_id: stem.clone(),
                app_name: file_name.clone(),
                platform: Platform::Flatpak,
                icon_url: None,
                fraction,
                status_text: status,
                is_finished,
                error,
            });
        };

        if ext == "flatpakref" || ext == "flatpak" {
            send(0.25, format!("Instalowanie pakietu Flatpak: {}...", file_name), false, None);

            let child_res = Command::new("flatpak")
                .args(["install", "-y", "--user", "--noninteractive", path.to_str().unwrap_or_default()])
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn();

            match child_res {
                Ok(mut child) => {
                    remember_pid(&pid_slot, child.id());
                    if let Some(out) = child.stdout.take() {
                        let reader = BufReader::new(out);
                        for line in reader.lines().map_while(Result::ok) {
                            if cancel.load(Ordering::SeqCst) {
                                let _ = child.kill();
                                break;
                            }
                            let text = line.trim();
                            if !text.is_empty() {
                                send(0.6, format!("Instalowanie: {}", text), false, None);
                            }
                        }
                    }
                    let _ = child.wait();
                    if cancel.load(Ordering::SeqCst) {
                        send_cancelled(&send);
                    } else {
                        refresh_installed_cache();
                        send(1.0, "Zainstalowano lokalny pakiet Flatpak!".to_string(), true, None);
                    }
                }
                Err(e) => {
                    send(0.0, "Błąd instalacji pakietu lokalnego".to_string(), true, Some(e.to_string()));
                }
            }
        } else {
            send(
                0.0,
                "Nieobsługiwany format pliku".to_string(),
                true,
                Some("Wybierz plik o rozszerzeniu .flatpak lub .flatpakref.".to_string()),
            );
        }
        unregister_task(task_id);
    });
}

// ============================================================================
// DEINSTALACJA I URUCHAMIANIE
// ============================================================================
pub fn uninstall_flatpak(app_id: &str) -> Result<(), String> {
    let status = Command::new("flatpak")
        .args(["uninstall", "-y", "--user", app_id])
        .status()
        .map_err(|e| format!("Błąd deinstalacji flatpak: {}", e))?;

    if status.success() {
        refresh_installed_cache();
        Ok(())
    } else {
        let sys_status = Command::new("flatpak")
            .args(["uninstall", "-y", app_id])
            .status()
            .map_err(|e| format!("Błąd deinstalacji flatpak: {}", e))?;
        if sys_status.success() {
            refresh_installed_cache();
            Ok(())
        } else {
            Err(format!(
                "Deinstalacja Flatpak zakończyła się kodem błędu: {:?}",
                status.code()
            ))
        }
    }
}

pub fn run_flatpak(app_id: &str) -> Result<(), String> {
    Command::new("flatpak")
        .args(["run", app_id])
        .spawn()
        .map_err(|e| format!("Nie udało się uruchomić aplikacji Flatpak: {}", e))?;
    Ok(())
}

pub fn list_installed_apps() -> Vec<InstalledApp> {
    let mut list = Vec::new();

    let output = Command::new("flatpak")
        .args(["list", "--app", "--columns=application,name,version,size"])
        .output();
    if let Ok(output) = output {
        let stdout = String::from_utf8_lossy(&output.stdout);
        for line in stdout.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() >= 2 {
                let id = parts[0].trim().to_string();
                let name = parts[1].trim().to_string();
                let version = parts
                    .get(2)
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "1.0".to_string());
                let size = parts
                    .get(3)
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "Brak danych".to_string());

                list.push(InstalledApp {
                    id,
                    name,
                    version,
                    size,
                    platform: Platform::Flatpak,
                });
            }
        }
    }

    list
}
