# Zadanie 3: Amethyst jako samo okno

**Zacznij dopiero po zadaniu 1.** Rozmawiaj po polsku.

**Repozytorium:** `~/Projects/Amethyst`, nowa gałąź `okno` od `main`.
**Przeczytaj:** `~/Projects/lpm/docs/PROTOKOL.md`.

## Cel
Amethyst to tylko interfejs. Całą pracę wykonuje `lpm`.

## Zakres
- Usuń własną logikę instalowania (`src/ops.rs`, listę programów); okno wywołuje `lpm`.
- Zostaje: okno otwierane dla plików `.deb`, `.rpm`, AppImage, `.exe`, `.msi`, `.flatpakref`, lista i usuwanie.
- Polecenia `amethyst install|aur|setup|list|update|remove` zostają jako przekazanie do `lpm`,
  bo używają ich CrystalOS, CrystalDE i LStore.
- Nazwa `dev.crystalde.Amethyst.desktop` się nie zmienia.

## Nie rób
Nie zmieniaj innych repozytoriów. Czego brakuje w `lpm`, zgłoś w raporcie. Nie instaluj niczego
na tym komputerze. Nie wypychaj bez zgody.

## Gotowe, gdy
`cargo test` i `cargo clippy` przechodzą i w Amethyście nie ma wywołań `distrobox` ani `flatpak`.
