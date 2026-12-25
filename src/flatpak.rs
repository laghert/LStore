//! Wszystko, co dotyka libflatpak. Funkcje są blokujące i działają w wątkach tła;
//! na zewnątrz wychodzą tylko zwykłe dane.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use libflatpak::prelude::*;
use libflatpak::{Installation, RefKind, Transaction, gio, glib};

use crate::catalog::Source;

const APPSTREAM_MAX_AGE: Duration = Duration::from_secs(24 * 60 * 60);

fn none() -> Option<&'static gio::Cancellable> {
    None
}

/// Instalacja systemowa i użytkownika, w tej kolejności.
fn installations() -> Vec<(Installation, bool)> {
    let mut out = Vec::new();
    if let Ok(i) = Installation::new_system(none()) {
        out.push((i, true));
    }
    if let Ok(i) = Installation::new_user(none()) {
        out.push((i, false));
    }
    out
}

fn installation(system: bool) -> Result<Installation, String> {
    if system {
        Installation::new_system(none())
    } else {
        Installation::new_user(none())
    }
    .map_err(|e| e.message().to_string())
}

pub fn sources() -> Vec<Source> {
    let mut out = Vec::new();
    for (inst, system) in installations() {
        for remote in inst.list_remotes(none()).unwrap_or_default() {
            if remote.is_disabled() || remote.is_noenumerate() {
                continue;
            }
            let (Some(name), Some(dir)) = (remote.name(), remote.appstream_dir(None).and_then(|d| d.path()))
            else {
                continue;
            };
            out.push(Source { dir, remote: name.to_string(), system });
        }
    }
    out
}

/// Odświeża przestarzałe katalogi (sieć). Zwraca `true`, gdy coś się zmieniło.
pub fn refresh_catalogs(force: bool) -> bool {
    let mut changed = false;
    for source in sources() {
        let fresh = std::fs::metadata(source.dir.join("appstream.xml.gz"))
            .and_then(|m| m.modified())
            .ok()
            // Flatpak zeruje czasy plików w repozytorium, więc patrzymy na katalog.
            .and_then(|_| std::fs::metadata(&source.dir).and_then(|m| m.modified()).ok())
            .and_then(|t| SystemTime::now().duration_since(t).ok())
            .is_some_and(|age| age < APPSTREAM_MAX_AGE);
        if fresh && !force {
            continue;
        }
        if let Ok(inst) = installation(source.system) {
            changed |= inst.update_appstream_sync(&source.remote, None, none()).is_ok();
        }
    }
    changed
}

#[derive(Debug, Clone)]
pub struct Installed {
    pub id: String,
    pub name: String,
    pub version: String,
    pub size: u64,
    pub flatpak_ref: String,
    pub system: bool,
    pub has_update: bool,
}

/// Zainstalowane aplikacje wraz z informacją, czy czeka na nie nowsza wersja.
pub fn installed(check_updates: bool) -> HashMap<String, Installed> {
    let mut out = HashMap::new();
    for (inst, system) in installations() {
        let updates: Vec<String> = if check_updates {
            inst.list_installed_refs_for_update(none())
                .unwrap_or_default()
                .iter()
                .filter_map(|r| r.format_ref().map(|s| s.to_string()))
                .collect()
        } else {
            Vec::new()
        };
        for r in inst.list_installed_refs_by_kind(RefKind::App, none()).unwrap_or_default() {
            let (Some(id), Some(full)) = (r.name(), r.format_ref()) else { continue };
            out.entry(id.to_string()).or_insert_with(|| Installed {
                id: id.to_string(),
                name: r.appdata_name().map(|s| s.to_string()).unwrap_or_else(|| id.to_string()),
                version: r.appdata_version().map(|s| s.to_string()).unwrap_or_default(),
                size: r.installed_size(),
                has_update: updates.iter().any(|u| u == full.as_str()),
                flatpak_ref: full.to_string(),
                system,
            });
        }
    }
    out
}

#[derive(Debug, Clone, Default)]
pub struct Details {
    pub download_size: u64,
    pub installed_size: u64,
    pub permissions: Vec<&'static str>,
}

/// Rozmiary i uprawnienia piaskownicy (sieć).
pub fn details(system: bool, remote: &str, flatpak_ref: &str) -> Details {
    let mut out = Details::default();
    let (Ok(inst), Ok(r)) = (installation(system), libflatpak::Ref::parse(flatpak_ref)) else {
        return out;
    };
    if let Ok((download, installed)) = inst.fetch_remote_size_sync(remote, &r, none()) {
        out.download_size = download;
        out.installed_size = installed;
    }
    if let Ok(bytes) = inst.fetch_remote_metadata_sync(remote, &r, none()) {
        out.permissions = permissions(&String::from_utf8_lossy(&bytes));
    }
    out
}

/// Najważniejsze uprawnienia z pliku metadanych, po ludzku.
pub fn permissions(metadata: &str) -> Vec<&'static str> {
    let file = glib::KeyFile::new();
    if file.load_from_data(metadata, glib::KeyFileFlags::NONE).is_err() {
        return Vec::new();
    }
    let list = |key: &str| {
        file.string_list("Context", key)
            .map(|l| l.iter().map(|s| s.to_string()).collect::<Vec<_>>())
            .unwrap_or_default()
    };
    let mut out = Vec::new();
    let files = list("filesystems");
    if files.iter().any(|f| f.starts_with("host") || f.starts_with("home")) {
        out.push("Wszystkie pliki");
    } else if files.iter().any(|f| !f.starts_with('!')) {
        out.push("Wybrane foldery");
    }
    if list("shared").iter().any(|s| s == "network") {
        out.push("Sieć");
    }
    if list("devices").iter().any(|d| d == "all") {
        out.push("Wszystkie urządzenia");
    } else if list("devices").iter().any(|d| d == "dri") {
        out.push("Karta graficzna");
    }
    if list("sockets").iter().any(|s| s == "x11") {
        out.push("Starsze okna X11");
    }
    out
}

pub fn launch(id: &str) -> Result<(), String> {
    std::process::Command::new("flatpak")
        .args(["run", id])
        .spawn()
        .map(|mut child| {
            std::thread::spawn(move || child.wait());
        })
        .map_err(|e| e.to_string())
}

// --- Kolejka operacji ------------------------------------------------------

#[derive(Debug, Clone)]
pub enum Action {
    Install { system: bool, remote: String, flatpak_ref: String },
    Uninstall { system: bool, flatpak_ref: String },
    /// Aktualizacja podanych aplikacji (razem z ich środowiskami).
    Update { refs: Vec<(bool, String)> },
    /// Plik `.flatpakref` albo `.flatpak` wskazany przez użytkownika.
    File(PathBuf),
}

pub struct Job {
    pub id: u64,
    pub action: Action,
    pub cancel: gio::Cancellable,
}

#[derive(Debug, Clone)]
pub enum Event {
    Progress { job: u64, fraction: f64, status: String },
    Done { job: u64, result: Result<(), String>, cancelled: bool },
}

/// Jeden wątek wykonuje zadania po kolei: równoległe transakcje blokują się nawzajem.
pub fn worker(jobs: Receiver<Job>, events: async_channel::Sender<Event>) {
    for job in jobs {
        let result = if job.cancel.is_cancelled() {
            Err("Anulowano".to_string())
        } else {
            run(&job, &events)
        };
        let cancelled = job.cancel.is_cancelled();
        let _ = events.send_blocking(Event::Done { job: job.id, result, cancelled });
    }
}

pub fn start_worker(events: async_channel::Sender<Event>) -> Sender<Job> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || worker(rx, events));
    tx
}

fn run(job: &Job, events: &async_channel::Sender<Event>) -> Result<(), String> {
    let err = |e: glib::Error| e.message().to_string();
    match &job.action {
        Action::Install { system, remote, flatpak_ref } => run_transaction(job, events, *system, |t| {
            t.add_install(remote, flatpak_ref, &[]).map_err(err)
        }),
        Action::Uninstall { system, flatpak_ref } => {
            run_transaction(job, events, *system, |t| t.add_uninstall(flatpak_ref).map_err(err))
        }
        Action::Update { refs } => {
            for system in [true, false] {
                let mine: Vec<&String> = refs.iter().filter(|r| r.0 == system).map(|r| &r.1).collect();
                if mine.is_empty() {
                    continue;
                }
                run_transaction(job, events, system, |t| {
                    mine.iter().try_for_each(|r| t.add_update(r, &[], None).map_err(err))
                })?;
            }
            Ok(())
        }
        Action::File(path) => run_transaction(job, events, false, |t| {
            if path.extension().is_some_and(|e| e == "flatpakref") {
                let data = std::fs::read(path).map_err(|e| e.to_string())?;
                t.add_install_flatpakref(&glib::Bytes::from_owned(data)).map_err(err)
            } else {
                t.add_install_bundle(&gio::File::for_path(path), None).map_err(err)
            }
        }),
    }
}

fn run_transaction(
    job: &Job,
    events: &async_channel::Sender<Event>,
    system: bool,
    fill: impl FnOnce(&Transaction) -> Result<(), String>,
) -> Result<(), String> {
    let inst = installation(system)?;
    let transaction = Transaction::for_installation(&inst, Some(&job.cancel))
        .map_err(|e| e.message().to_string())?;
    transaction.add_default_dependency_sources();
    // Użytkownik potwierdził otwarcie pliku, a ten może wymagać swojego źródła.
    let from_file = matches!(job.action, Action::File(_));
    transaction.connect_add_new_remote(move |_, _, _, _, _| from_file);

    // Postęp liczony bajtami: inaczej wielkie środowisko i mały dodatek ważyłyby tyle samo.
    let total: Arc<Mutex<(u64, u64)>> = Arc::default();
    let plan = total.clone();
    transaction.connect_ready(move |t| {
        let bytes = t.operations().iter().map(|op| op.download_size().max(1)).sum();
        *plan.lock().unwrap_or_else(|e| e.into_inner()) = (bytes, 0);
        true
    });
    let (job_id, tx, done) = (job.id, events.clone(), total.clone());
    transaction.connect_new_operation(move |_, op, progress| {
        let size = op.download_size().max(1);
        let (all, before) = {
            let mut t = done.lock().unwrap_or_else(|e| e.into_inner());
            let before = t.1;
            t.1 += size;
            (t.0.max(1), before)
        };
        let report = {
            let tx = tx.clone();
            move |p: &libflatpak::TransactionProgress| {
                let part = f64::from(p.progress()) / 100.0;
                let fraction = (before as f64 + part * size as f64) / all as f64;
                let status = p.status().map(|s| s.to_string()).unwrap_or_default();
                let _ = tx.try_send(Event::Progress { job: job_id, fraction, status });
            }
        };
        report(progress);
        progress.set_update_frequency(200);
        progress.connect_changed(report);
    });

    // Prawdziwa przyczyna błędu: `run` mówi potem tylko, że przerwano.
    let cause: Arc<Mutex<Option<String>>> = Arc::default();
    let seen = cause.clone();
    transaction.connect_operation_error(move |_, _, error, _| {
        *seen.lock().unwrap_or_else(|e| e.into_inner()) = Some(error.message().to_string());
        false
    });

    fill(&transaction)?;
    transaction.run(Some(&job.cancel)).map_err(|e| {
        cause.lock().unwrap_or_else(|e| e.into_inner()).take().unwrap_or_else(|| e.message().to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Uruchamiany przez `scripts/test-flatpak.sh`, który przygotowuje repozytorium.
    #[test]
    #[ignore]
    fn install_and_remove() {
        let flatpak_ref = std::env::var("LSTORE_TEST_REF").expect("uruchom przez scripts/test-flatpak.sh");
        assert!(std::env::var_os("FLATPAK_USER_DIR").is_some());
        let (tx, rx) = async_channel::unbounded();
        let jobs = start_worker(tx);
        let mut id = 0;
        let mut run = |action| {
            id += 1;
            jobs.send(Job { id, action, cancel: gio::Cancellable::new() }).unwrap();
            let mut progress = 0;
            loop {
                match rx.recv_blocking().unwrap() {
                    Event::Progress { fraction, .. } => {
                        assert!((0.0..=1.0).contains(&fraction), "{fraction}");
                        progress += 1;
                    }
                    Event::Done { result, .. } => return (result, progress),
                }
            }
        };

        let install = || Action::Install { system: false, remote: "test".into(), flatpak_ref: flatpak_ref.clone() };
        let (result, progress) = run(install());
        result.unwrap();
        assert!(progress > 0);
        assert!(installed(true).contains_key("org.example.Hello"));
        // Druga instalacja to błąd z czytelną przyczyną, nie zawieszenie.
        let again = run(install()).0.unwrap_err();
        println!("ponowna instalacja: {again}");
        run(Action::Uninstall { system: false, flatpak_ref: flatpak_ref.clone() }).0.unwrap();
        assert!(!installed(false).contains_key("org.example.Hello"));
    }

    #[test]
    fn permissions_are_summarised() {
        let meta = "[Context]\nshared=network;ipc;\nfilesystems=xdg-download;\ndevices=dri;\nsockets=wayland;\n";
        assert_eq!(permissions(meta), ["Wybrane foldery", "Sieć", "Karta graficzna"]);
        assert!(permissions("[Application]\nname=x\n").is_empty());
    }
}
