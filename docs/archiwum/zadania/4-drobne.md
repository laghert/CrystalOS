# Zadanie 4: kolory akcentu i aktualizacje w Ustawieniach

Rozmawiaj i pisz komentarze po polsku.

## A. LFiles (`~/Projects/LFiles`, nowa gałąź `akcenty` od `ui-przebudowa`)
Przeczytaj `CLAUDE.md`. `src/crystalde.rs` ma własną tabelę akcentów, niezgodną z pulpitem.
Wartości mają być takie jak `AccentPreset::hex` w `~/Projects/CrystalDE/crates/crystal-core/src/config.rs`:
blue, indigo, purple, emerald, amber, rose, slate. Dodaj test. Jeśli da się użyć kodu z CrystalDE
zamiast kopii bez dużej zależności, zrób to.

## B. Ustawienia (`~/Projects/CrystalDE`, nowa gałąź `aktualizacje` od `fix/tapeta`)
Plik `crates/crystal-control/src/pages/updates.rs`.
- Gdy istnieje `/usr/libexec/crystalos/system-action`: aktualizacja systemu przez
  `pkexec /usr/libexec/crystalos/system-action upgrade`, cofanie przez `... rollback`.
  Kod 3 przy aktualizacji znaczy: zepsuta wersja pominięta; pokaż powód z wyjścia.
- Bez tego pliku zachowanie bez zmian.

## Nie rób
Nie zmieniaj `calcite`, `crystal-core`, `crystal-physics` ani innych repozytoriów. Nie uruchamiaj
aktualizacji ani cofania na tym komputerze. Nie wypychaj bez zgody.

## Gotowe, gdy
`cargo test` i `cargo clippy` dla zmienionych paczek przechodzą.
