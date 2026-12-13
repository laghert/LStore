# LStore — CrystalDE App Store (Flathub / Flatpak)

**LStore** to sklep z aplikacjami dla CrystalDE, napisany w **Rust** z wykorzystaniem **GTK4** oraz **Libadwaita** (ciemny motyw, Liquid Glass, zaokrąglenia 18px/10px). Źródłem katalogu jest wyłącznie **Flathub (API v2)**; model danych pozostaje ogólny (lista źródeł), więc w przyszłości można dołączyć kolejne repozytoria.

---

## Funkcje

- **Ekran główny (Odkrywaj):**
  - **Polecane** — editorial karuzela (`AdwCarousel`) z dużymi kartami feature; tło karty to gradient wyprowadzony ze średniego koloru ikony aplikacji (deterministyczna paleta brandu, gdy ikona jest offline).
  - **Kolejka instalacji („Trwa instalacja”)** — lista zadań z paskami postępu, przyciskami **Anuluj** (kill procesu flatpak), **Ponów** po błędzie i **Zamknij** dla ukończonych zadań.
  - **Nowości i aktualizacje** — karta z listą dostępnych aktualizacji i przyciskiem **Aktualizuj wszystko**.
  - **Popularne** — siatka kart (`FlowBox`, równe wysokości).
  - **Kategorie** — rząd chipów przenoszących do katalogu.
- **Karty aplikacji:** ikona 64px (squircle + monogram), nazwa, wykonawca/summary, ocena i pobrania, badge stanu instalacji, przycisk Instaluj/Otwórz.
- **Widok szczegółów:** hero z ikoną 96px i metrykami (ocena, pobrania, architektura), **metadata w `AdwActionRow`** (wersja, rozmiar pobierania/po instalacji, licencja, kategoria, wiek, strona projektu), karuzela zrzutów ekranu z pełnoekranowym lightboxem, Co nowego, uprawnienia piaskownicy, recenzje ODRS, podobne aplikacje. **Instaluj / Otwórz / Odinstaluj w headerbarze** + pasek postępu w hero.
- **Wyszukiwarka w headerbarze** (`AdwToolbarView`) filtrująca na żywo (debounce 280 ms), z tagami i historią wyszukiwań.
- **Zainstalowane:** sekcja „Dostępne aktualizacje”, „Aktualizuj wszystko”, instalacja z pliku `.flatpak` / `.flatpakref` (lub drag & drop na okno), filtrowanie listy, odinstalowanie z potwierdzeniem.
- **Ulubione i historia wyszukiwania** w `~/.config/lstore/`.
- **Ustawienia:** filtr ARM64, cache obrazów (`~/.cache/lstore/images`), język.
- **Integracja z CrystalDE:** progres instalacji/aktualizacji wysyłany na Dynamic Island przez `XDG_RUNTIME_DIR/crystalde.sock` (JSONL); `lstore --search <zapytanie>` dla Spotlight.
- **Ograniczony cache tekstur w RAM/VRAM:** `ImageCache` utrzymuje kolejkę LRU (maks. 160 wpisów) z dyskowym cache w `~/.cache/lstore/images`.
- Cache zainstalowanych pakietów i wszystkich operacji sieciowych/`flatpak` w wątkach tła — wątek UI nie blokuje się.

> **Dokumentacja:** Szczegóły architektury i protokołu IPC opisano w [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Uruchomienie

```bash
cd ~/Projects/LStore
./run.sh            # gotowa binarka
# lub
cargo run --release
```

Wyszukiwanie z CLI:

```bash
lstore --search firefox
lstore --search=gimp
```

## Wymagania

- Linux + Wayland (GTK4 ≥ 4.12, Libadwaita ≥ 1.5)
- `flatpak` z dodanym repozytorium Flathub

## Struktura

```
src/
├── main.rs            # okno, widoki (Home/Katalog/Ulubione/Zainstalowane/Ustawienia), kolejka instalacji, IPC CrystalDE
├── models.rs          # model danych (Platform/AppSummary/AppDetails/InstallProgress), ulubione, historia
├── installer.rs       # flatpak install/update/uninstall z postępem, anulowanie zadań, cache zainstalowanych
├── image_loader.rs    # asynchroniczny cache ikon i zrzutów ekranu
├── settings.rs        # ustawienia (~/.config/lstore/settings.json)
├── api/
│   ├── mod.rs         # search_unified / fetch_details (punkt rozszerzeń o kolejne źródła)
│   ├── flathub.rs     # Flathub API v2 + ODRS (popularne, kategorie, wyszukiwanie, szczegóły, opinie)
│   └── curated.rs     # wybór redakcji (offline fallback)
└── ui/
    ├── app_card.rs    # karta aplikacji (FlowBox)
    ├── details_view.rs# widok szczegółów + lightbox
    ├── installed_view.rs # biblioteka + aktualizacje
    ├── settings_view.rs
    ├── style.css      # design system (Liquid Glass)
    └── mod.rs         # CSS loader, toasty, rejestr przycisków instalacji
```
