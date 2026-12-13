# LStore — Architektura i Integracja

**LStore** jest natywnym sklepem z aplikacjami Flathub/Flatpak dla **CrystalDE**, zbudowanym w **Rust + GTK4 + Libadwaita**.

---

## Przepływ danych i komponenty

| Moduł | Rola |
|---|---|
| `src/main.rs` | Okno główne (`AdwApplicationWindow`), widoki (`Home`, `Katalog`, `Ulubione`, `Zainstalowane`, `Ustawienia`), obsługa `--search`, kolejka instalacji oraz komunikacja JSONL z `crystalde.sock` |
| `src/models.rs` | Struktury `Platform`, `AppSummary`, `AppDetails`, `InstallProgress`, historia wyszukiwania oraz lista ulubionych (`~/.config/lstore/`) |
| `src/api/flathub.rs` | Klient Flathub API v2 oraz recenzji ODRS (popularne, kategorie, wyszukiwanie, metadane, uprawnienia, zrzuty ekranu) |
| `src/api/curated.rs` | Wybór redakcji oraz fallback offline |
| `src/installer.rs` | Wykonywanie `flatpak install/update/uninstall` w wątkach roboczych, parsowanie postępu, anulowanie zadań (`kill`), cache zainstalowanych aplikacji |
| `src/image_loader.rs` | Dwupoziomowy cache ikon i zrzutów ekranu: pamięć LRU (`MEM_MAX_ENTRIES = 160`) + dysk (`~/.cache/lstore/images`) |
| `src/settings.rs` | Trwała konfiguracja użytkownika (`~/.config/lstore/settings.json`) |
| `src/ui/` | Komponenty UI: `app_card.rs`, `details_view.rs` (karuzela + lightbox), `installed_view.rs`, `settings_view.rs`, `style.css` |

---

## Integracja z CrystalDE

- **Dynamic Island**: postęp operacji Flatpak jest emitowany jako zdarzenia JSONL na gniazdo `$XDG_RUNTIME_DIR/crystalde.sock`.
- **Spotlight**: wywołanie `lstore --search <zapytanie>` uruchamia aplikację bezpośrednio w trybie wyników wyszukiwania.
- **Cross-kompilacja ARM64**: repozytorium zawiera konfigurację `.cargo/config.toml` oraz skrypty `scripts/aarch64-*`.
