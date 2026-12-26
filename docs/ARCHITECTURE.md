# LStore — architektura

GTK4 + Calcite (bez libadwaity), pakiety przez libflatpak.

| Moduł | Rola |
|---|---|
| `src/catalog.rs` | Katalog z lokalnych plików AppStream (`appstream.xml.gz` każdego źródła), wyszukiwanie i kategorie |
| `src/flatpak.rs` | libflatpak: źródła, zainstalowane, rozmiary i uprawnienia, kolejka transakcji w jednym wątku |
| `src/online.rs` | Dodatki z sieci: popularność z Flathuba, opinie ODRS, obrazki z pamięcią na dysku |
| `src/island.rs` | Postęp na Dynamic Island (JSONL na `$XDG_RUNTIME_DIR/crystalde.sock`) |
| `src/ui/` | Okno i stan (`mod.rs`), strony (`pages.rs`), wspólne klocki (`widgets.rs`), `style.css` |

Zasady:

- Nic blokującego w wątku interfejsu: praca idzie przez `ui::background` albo kolejkę transakcji.
- Bez sieci działa przeglądanie, szukanie i lista zainstalowanych.
- Zamknięcie okna w trakcie instalacji chowa je; program kończy się po zakończeniu kolejki.

Testy: `cargo test`, a instalacja i usuwanie na sztucznym repozytorium: `scripts/test-flatpak.sh`.
