# LStore — sklep z aplikacjami CrystalDE

Aplikacje Flatpak (Flathub i inne dodane źródła) w oknie pisanym na GTK4 i Calcite.

- Odkrywaj, kategorie, błyskawiczne wyszukiwanie z lokalnego katalogu.
- Instalacja, usuwanie i aktualizacje przez libflatpak, z postępem i anulowaniem.
- Ulubione, opinie, zrzuty ekranu, rozmiary i uprawnienia.
- Instalacja z pliku `.flatpak` / `.flatpakref` (otwarcie pliku albo upuszczenie na okno).
- `lstore --search <zapytanie>` dla Spotlight, postęp na Dynamic Island.

## Budowanie

Wymaga Rust, GTK ≥ 4.12, libflatpak (z nagłówkami) oraz repozytorium CrystalDE obok (`../CrystalDE`, dla Calcite).

```bash
cargo run --release
```

Skróty: `Ctrl+K` szukaj, `Alt+←` wstecz, `Ctrl+Q` zamknij.

Budowa i przepływ danych: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).
