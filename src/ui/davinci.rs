//! Strona „DaVinci Resolve” w LStore:
//! uruchamia wbudowany skrypt `install-davinci-resolve.sh` z naprawami klawiatury/Wayland/appmenu,
//! konfliktujących bibliotek, bezpiecznej instalacji pluginów (.fuse / .drfx) i diagnostyki logów.

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;

use gtk4::glib;
use gtk4::prelude::*;

use super::widgets::{column, label, line, paragraph, scrolled};
use super::{Store, background};

const EMBEDDED_SCRIPT: &str = include_str!("../../assets/install-davinci-resolve.sh");

fn ensure_script() -> Result<PathBuf, String> {
    let dir = glib::user_data_dir().join("lstore");
    std::fs::create_dir_all(&dir).map_err(|e| format!("Nie udało się utworzyć {}: {e}", dir.display()))?;
    let path = dir.join("install-davinci-resolve.sh");
    std::fs::write(&path, EMBEDDED_SCRIPT)
        .map_err(|e| format!("Nie udało się zapisać skryptu: {e}"))?;
    let mut perms = std::fs::metadata(&path)
        .map_err(|e| e.to_string())?
        .permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&path, perms).map_err(|e| e.to_string())?;
    Ok(path)
}

fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for c in chars.by_ref() {
                if c.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn run_in_terminal(script: &PathBuf, args: &[String]) -> Result<(), String> {
    let quoted_args: Vec<String> = args
        .iter()
        .map(|a| format!("'{}'", a.replace('\'', "'\"'\"'")))
        .collect();
    let cmd = format!(
        "'{}' {}; echo; read -r -p 'Naciśnij Enter, aby zamknąć...' _",
        script.display().to_string().replace('\'', "'\"'\"'"),
        quoted_args.join(" ")
    );
    for (bin, prefix) in [
        ("lterm", vec!["-e", "bash", "-c"]),
        ("foot", vec!["bash", "-c"]),
        ("konsole", vec!["-e", "bash", "-c"]),
        ("kitty", vec!["bash", "-c"]),
        ("gnome-terminal", vec!["--", "bash", "-c"]),
        ("xterm", vec!["-e", "bash", "-c"]),
    ] {
        let ok = Command::new("which")
            .arg(bin)
            .output()
            .is_ok_and(|o| o.status.success());
        if ok {
            Command::new(bin)
                .args(&prefix)
                .arg(&cmd)
                .spawn()
                .map_err(|e| format!("Nie udało się uruchomić terminala {bin}: {e}"))?;
            return Ok(());
        }
    }
    Err("Nie znaleziono terminala (lterm/foot/konsole/kitty). Uruchom skrypt ręcznie.".into())
}

fn action_card(title: &str, desc: &str, button_label: &str, primary: bool) -> (gtk4::Box, gtk4::Button) {
    let card = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(10)
        .css_classes(["davinci-card"])
        .hexpand(true)
        .build();
    card.append(&label(title, "section-title"));
    let p = paragraph(desc, "dim");
    p.set_selectable(false);
    p.set_vexpand(true);
    card.append(&p);

    let btn = gtk4::Button::builder()
        .label(button_label)
        .css_classes(if primary {
            vec!["pill", "primary"]
        } else {
            vec!["pill", "ghost"]
        })
        .halign(gtk4::Align::Start)
        .build();
    card.append(&btn);
    (card, btn)
}

pub fn build(store: &Rc<Store>) -> gtk4::Widget {
    let page = column();
    page.set_spacing(20);

    // Przycisk powrotu
    let back_text = store.back_label();
    let back = gtk4::Button::builder()
        .css_classes(["link"])
        .halign(gtk4::Align::Start)
        .build();
    let back_inner = gtk4::Box::builder().spacing(6).build();
    back_inner.append(&gtk4::Image::from_icon_name("go-previous-symbolic"));
    back_inner.append(&gtk4::Label::new(Some(&back_text)));
    back.set_child(Some(&back_inner));
    let this = store.clone();
    back.connect_clicked(move |_| this.back());
    page.append(&back);

    // Nagłówek Hero DaVinci Resolve
    let hero = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(8)
        .css_classes(["davinci-hero"])
        .build();
    hero.append(&label("NARZĘDZIE SYSTEMOWE · LINUX / WAYLAND", "hero-kicker"));
    hero.append(&label("DaVinci Resolve Helper", "app-title"));
    let sub = paragraph(
        "Instalacja, naprawa skrótów klawiaturowych (Qt XCB + KDE appmenu), konfliktujących bibliotek, bezpieczny import pluginów (.fuse / .drfx) i diagnostyka logów.",
        "hero-app-sub",
    );
    sub.set_selectable(false);
    hero.append(&sub);
    page.append(&hero);

    // Log operacji (wspólny dla wszystkich przycisków)
    let log_buf = gtk4::TextBuffer::new(None);
    log_buf.set_text("Wybierz akcję powyżej, aby zobaczyć wynik na żywo.\n");
    let log_view = gtk4::TextView::builder()
        .buffer(&log_buf)
        .editable(false)
        .cursor_visible(false)
        .wrap_mode(gtk4::WrapMode::WordChar)
        .css_classes(["log", "davinci-log"])
        .build();
    let log_scroll = gtk4::ScrolledWindow::builder()
        .child(&log_view)
        .min_content_height(150)
        .max_content_height(260)
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .build();

    let run_inline = {
        let log_buf = log_buf.clone();
        Rc::new(move |args: Vec<String>, title: &'static str| {
            log_buf.set_text(&format!("▶ {title}...\n"));
            let buf = log_buf.clone();
            background(
                move || {
                    let script = ensure_script()?;
                    let out = Command::new(&script)
                        .args(&args)
                        .output()
                        .map_err(|e| format!("Błąd uruchamiania: {e}"))?;
                    let mut text = String::new();
                    text.push_str(&strip_ansi(&String::from_utf8_lossy(&out.stdout)));
                    let stderr = strip_ansi(&String::from_utf8_lossy(&out.stderr));
                    if !stderr.trim().is_empty() {
                        text.push('\n');
                        text.push_str(&stderr);
                    }
                    if text.trim().is_empty() {
                        text.push_str("Zakończono bez dodatkowych komunikatów.\n");
                    }
                    Ok::<String, String>(text)
                },
                move |res| match res {
                    Ok(txt) => buf.set_text(&txt),
                    Err(e) => buf.set_text(&format!("BŁĄD: {e}\n")),
                },
            );
        })
    };

    // Siatka 2x2 akcji
    let grid = gtk4::Grid::builder()
        .row_spacing(14)
        .column_spacing(14)
        .column_homogeneous(true)
        .build();

    // 1. Instalacja z pliku (.zip / .run) — otwiera terminal dla sudo
    let (c_install, btn_install) = action_card(
        "1. Zainstaluj DaVinci Resolve",
        "Wybierz pobrany plik .zip lub .run. Uruchamia instalator z SKIP_PACKAGE_CHECK=1 oraz stosuje poprawki launchera i bibliotek.",
        "Wybierz plik i zainstaluj…",
        true,
    );
    {
        let this = store.clone();
        let buf = log_buf.clone();
        btn_install.connect_clicked(move |_| {
            let filter = gtk4::FileFilter::new();
            filter.set_name(Some("Instalator DaVinci Resolve (*.zip, *.run)"));
            filter.add_pattern("*.zip");
            filter.add_pattern("*.run");
            let filters = gtk4::gio::ListStore::new::<gtk4::FileFilter>();
            filters.append(&filter);
            let dialog = gtk4::FileDialog::builder()
                .title("Wybierz instalator DaVinci Resolve")
                .filters(&filters)
                .build();
            let win = this.window.clone();
            let buf = buf.clone();
            dialog.open(Some(&win), gtk4::gio::Cancellable::NONE, move |res| {
                if let Ok(file) = res {
                    if let Some(path) = file.path() {
                        match ensure_script() {
                            Ok(script) => {
                                let args = vec![
                                    "--installer".to_string(),
                                    path.to_string_lossy().to_string(),
                                    "--all".to_string(),
                                ];
                                match run_in_terminal(&script, &args) {
                                    Ok(()) => buf.set_text(&format!(
                                        "▶ Otwarto instalator w terminalu dla:\n{}\n",
                                        path.display()
                                    )),
                                    Err(e) => buf.set_text(&format!("BŁĄD: {e}\n")),
                                }
                            }
                            Err(e) => buf.set_text(&format!("BŁĄD: {e}\n")),
                        }
                    }
                }
            });
        });
    }

    // 2. Naprawa klawiatury i skrótów
    let (c_launcher, btn_launcher) = action_card(
        "2. Napraw klawiaturę i skróty",
        "Tworzy launcher z QT_QPA_PLATFORM=xcb i wyłącza konfliktujący moduł KDE appmenu przed startem Resolve (przywraca po 20 s).",
        "Utwórz launcher",
        false,
    );
    {
        let run = run_inline.clone();
        btn_launcher.connect_clicked(move |_| {
            run(vec!["--setup-launcher".into()], "Konfiguracja launchera DaVinci Resolve");
        });
    }

    // 3. Bezpieczna instalacja pluginów
    let (c_plugins, btn_plugins) = action_card(
        "3. Zainstaluj pluginy z ~/Pobrane",
        "Instaluje kompatybilne .fuse i .drfx (chmod 644) z archiwów .zip oraz pomija niekompatybilne binarki Windows (PE32+ .ofx / .exe).",
        "Skanuj i zainstaluj…",
        false,
    );
    {
        let run = run_inline.clone();
        btn_plugins.connect_clicked(move |_| {
            let home = glib::home_dir();
            let downloads = if home.join("Pobrane").is_dir() {
                home.join("Pobrane")
            } else {
                home.join("Downloads")
            };
            run(
                vec![
                    "--plugins".into(),
                    downloads.to_string_lossy().to_string(),
                ],
                "Instalacja pluginów (.fuse / .drfx)",
            );
        });
    }

    // 4. Diagnostyka systemu i ResolveDebug.txt
    let (c_doctor, btn_doctor) = action_card(
        "4. Diagnostyka systemu",
        "Sprawdza GPU, OpenCL, stan KDE appmenu i filtruje ResolveDebug.txt, pomijając nieszkodliwe ostrzeżenia (ArriImageSdk, ProRes RAW).",
        "Uruchom diagnostykę",
        false,
    );
    {
        let run = run_inline.clone();
        btn_doctor.connect_clicked(move |_| {
            run(vec!["--doctor".into()], "Diagnostyka DaVinci Resolve");
        });
    }

    grid.attach(&c_install, 0, 0, 1, 1);
    grid.attach(&c_launcher, 1, 0, 1, 1);
    grid.attach(&c_plugins, 0, 1, 1, 1);
    grid.attach(&c_doctor, 1, 1, 1, 1);
    page.append(&grid);

    // Karta dziennika
    let log_card = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(8)
        .css_classes(["info-card"])
        .build();
    log_card.append(&line("Dziennik operacji", "section-title"));
    log_card.append(&log_scroll);
    page.append(&log_card);

    // Skrócony przewodnik znanych problemów
    let tips = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(6)
        .css_classes(["info-card"])
        .build();
    tips.append(&label("Znane obejścia", "section-title"));
    for tip in [
        "• Przeciąganie okna bez ramki: użyj Meta + lewy przycisk myszy (KDE Wayland i CrystalDE) albo Alt + F3 → Przenieś.",
        "• Błędy ArriImageSdk, ProRes RAW SDK, FusionUtils hotkey JSON i viewStereoSwitchEye w logu są nieszkodliwe.",
        "• Instalatory .exe (Inno Setup 6.7+) zawierają binarki Windows DLL — natywne Resolve na Linuksie ładuje tylko .so/.fuse/.drfx.",
    ] {
        tips.append(&paragraph(tip, "dim"));
    }
    page.append(&tips);

    scrolled(&page).upcast()
}
