# Zadanie 1: `lpm` jako jedyny silnik programów

Rozmawiaj i pisz komentarze po polsku.

**Repozytorium:** `~/Projects/lpm`, nowa gałąź `silnik` od `master`.
**Tylko do czytania:** `~/Projects/Amethyst` (`src/ops.rs`, `src/main.rs`), `~/Projects/LStore` (`src/lpm.rs`, `src/amethyst.rs`).

## Cel
`lpm` przejmuje wszystko, co dziś umie Amethyst. Okna (Amethyst, LStore, Quartz) tylko go wywołują.

## Zakres
1. Instalacja z pliku: `.deb`, `.rpm`, `.pkg.tar.zst`, AppImage, `.exe`/`.msi`, `.flatpakref`; pakiety z AUR.
2. Przygotowanie środowisk (odpowiednik `amethyst setup deb|rpm|aur|windows`).
3. Jeden komplet kontenerów i jedna lista zainstalowanych.
4. Przeniesienie istniejących danych: `~/.local/share/amethyst/apps.json` i kontenery `amethyst-*`.
   Użytkownik nie może stracić zainstalowanych programów ani skrótów w menu.
5. Interfejs dla okien: polecenia z `--json` i `--gui` (lista, szukanie, plan, instalacja z postępem,
   usuwanie, aktualizacje). Opisz go w `docs/PROTOKOL.md` z przykładami. Od tego zależą inne zadania.
6. `lpm update` na CrystalOS aktualizuje system przez `pkexec /usr/libexec/crystalos/system-action upgrade`,
   nie przez `rpm-ostree upgrade`. Kod 3 znaczy: zepsuta wersja pominięta.

Istniejące wywołania `lpm` używane przez LStore mają działać dalej.

## Nie rób
- Nie zmieniaj innych repozytoriów.
- Nie instaluj, nie usuwaj i nie aktualizuj niczego na tym komputerze (to CachyOS). Sprawdzaj testami i `--demo`.
- Nie wypychaj i nie scalaj bez zgody właściciela.

## Gotowe, gdy
- `cargo test` i `cargo clippy` przechodzą.
- Każda funkcja z `amethyst --help` ma odpowiednik w `lpm`.
- `docs/PROTOKOL.md` istnieje, a w raporcie wypisane jest, czego nie sprawdzono na prawdziwym systemie.

Programy Windows: Bottles, chyba że właściciel zdecyduje inaczej.
