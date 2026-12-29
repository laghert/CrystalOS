# Mapa dubli w CrystalOS

Stan z 26.12.2026, z lokalnych kopii repozytoriów (razem z niezacommitowanymi zmianami).
Powstała z czytania i przeszukiwania kodu. Nic nie było budowane ani uruchamiane.

## Co z czego się składa

| Repozytorium | Co robi | W `images/sources.lock` | Lokalnie względem przypiętej wersji |
|---|---|---|---|
| CrystalOS | obraz, instalator, pierwszy start, Quartz | (to repo) | gałąź `feat/instalator-aksel` |
| CrystalDE | pulpit, Ustawienia, `calcite` | tak | 1 commit do przodu |
| llwm | kompozytor | tak | 3 commity do przodu |
| XDGPortaLL | portal | tak | to samo |
| LFiles | pliki | tak | przypiętego commita nie ma w lokalnej historii (gałąź `ui-przebudowa`) |
| LVideos | wideo | tak | 3 commity do przodu |
| LTerm | terminal | tak | to samo |
| LStore | sklep | tak (`ce33db0`, pierwsza wersja) | 6 commitów do przodu (`lpm-redesign`) |
| Amethyst | programy z innych systemów | tak | to samo |
| lpm | menedżer pakietów | **nie**, tylko lokalne buildy | |

## 1. Instalowanie i usuwanie programów

Silników są trzy, a wywołań dużo więcej.

| Kto | Flatpak | deb / rpm / Arch / AUR | AppImage | Windows | Lista zainstalowanych |
|---|---|---|---|---|---|
| `lpm` | polecenie `flatpak` | kontenery `lpm-ubuntu`, `lpm-fedora`, `lpm-arch` | `~/Applications` | Lutris | `~/.local/state/lpm/installed.tsv` |
| Amethyst | polecenie `flatpak` | kontenery `amethyst-deb`, `amethyst-rpm`, `amethyst-arch` | `~/Applications` | Bottles | `~/.local/share/amethyst/apps.json` |
| LStore | biblioteka libflatpak (`src/flatpak.rs`) | przez `lpm` i przez Amethysta | przez Amethysta | przez Amethysta | czyta obie |

Poza tym:

- `crates/firstboot` sam woła `flatpak install` i sam pobiera AppImage przez `curl`, potem `amethyst install`.
- CrystalDE odinstalowuje z menu przez `amethyst uninstall` (`crystal-core/src/uninstall.rs`), więc nie zna programów z `lpm`.
- Katalog programów do wyboru jest w `data/catalog.toml`, osobno od tego, co pokazuje LStore.

**Skutek:** ten sam program może trafić do dwóch kontenerów, a lista „co mam zainstalowane” zależy od tego, kogo zapytasz.

**Wspólny mianownik:** jeden silnik z wyjściem JSON, reszta go tylko wywołuje. `lpm` ma już JSON i używa go LStore. Amethyst ma obsługę plików, Windows i spięcie z pulpitem.

## 2. Aktualizacje i cofanie

| Gdzie | System | Flatpak | Kontenery | Pomija wersję, która nie wystartowała |
|---|---|---|---|---|
| `libexec/crystalos/auto-update` (w tle) | wspólny `upgrade` | nie | nie | **tak** |
| Quartz (`libexec/crystalos/system-action`) | wspólny `upgrade` | tak | Amethysta | **tak** |
| Ustawienia (`crystal-control/src/pages/updates.rs`) | `rpm-ostree` | tak | nie | nie |
| LStore | nie | tak | Amethysta | |
| `lpm update` | `rpm-ostree` | tak | `lpm-*` | nie |
| `amethyst update` | nie | tylko `--user` | `amethyst-*` | |

Cofanie do poprzedniej wersji systemu też jest dwa razy: w Quartz i w Ustawieniach.

**Skutek:** wersję, którą automat celowo omija, można nadal pobrać z Ustawień albo `lpm`.

**Zrobione (26.12.2026):** automat i Quartz idą przez `images/files/usr/libexec/crystalos/upgrade` (test: `test/update.sh`). Zostają Ustawienia i `lpm`.

**Wspólny mianownik:** ten sam skrypt także dla Ustawień i `lpm`. Jeden ekran aktualizacji, pozostałe miejsca tylko do niego odsyłają.

## 3. Wygląd i kolory

- `crates/ui/src/theme.rs` i `Amethyst/src/theme.rs` to skopiowany plik (Amethyst ma to napisane w komentarzu). Style `style.css` też są skopiowane i już się różnią.
- Kolory akcentu są przepisane ręcznie w trzech miejscach obok źródła (`CrystalDE/crates/crystal-core/src/config.rs`, `AccentPreset::hex`): `crates/ui`, Amethyst, `LFiles/src/crystalde.rs`.
- **LFiles się rozjechał:** `indigo` i `slate` mają inne wartości, a `emerald`, `amber` i `rose` nie są obsługiwane, więc wybrany akcent w tych trzech przypadkach nie działa.
- LFiles, LTerm, CrystalOS i Amethyst każde po swojemu czytają motyw jasny/ciemny.
- `calcite` (wspólne kontrolki) używają: pulpit, instalator, LFiles, LVideos, LStore. Nie używają: Quartz, pierwszy start, Amethyst, LTerm, XDGPortaLL.

**Wspólny mianownik:** motyw i akcent czytane w jednym miejscu (`calcite`), kopie do usunięcia.

## 4. Uruchamianie poleceń z postępem i anulowaniem

Cztery osobne wersje tego samego:

- `CrystalOS/crates/ui/src/lib.rs` (`spawn`, `Cancel`, `TaskView`)
- `Amethyst/src/task.rs` (prawie to samo)
- `LStore/src/lpm.rs` (`stream`, `Cancel`)
- `lpm/src/install.rs` (`Running`)

**Wspólny mianownik:** jedna mała biblioteka. Jeśli punkt 1 da jeden silnik, część tego zniknie sama.

## 5. Mniejsze

| Temat | Miejsca | Czy ruszać |
|---|---|---|
| Wtyczki `crystal-anim` i `crystal-overview` | llwm i CrystalDE; budowanie obrazu wycina kopie z llwm | tak, tanie |
| Powitanie po instalacji | `crystal-control --setup` (wygląd) i `crystal-firstboot` (pobieranie) | tak: jeden kreator |
| Wykrywanie NVIDII | `installer/src/system.rs`, `quartz/src/system.rs`, `crystal-core/src/gpu.rs` | przy okazji |
| Sprawdzanie internetu (`nmcli`) | `installer/src/system.rs`, `firstboot/src/main.rs` (identyczne) | przy okazji |

## Proponowana kolejność

1. **Aktualizacje** (punkt 2): zostały Ustawienia i `lpm`.
2. **Akcent w LFiles** (punkt 3): kilka linii.
3. **Decyzja: `lpm` czy Amethyst jako rdzeń** (punkt 1). Największa rzecz; od niej zależy punkt 4.
4. Reszta przy okazji.

Zasada na przyszłość: nowa funkcja ma jednego właściciela. Inne programy ją wywołują, nie piszą od nowa.

## Czego ta mapa nie obejmuje

- Kodu C++ w llwm i wtyczek w CrystalDE (poza tym, co widać w skrypcie budowania).
- Projektów spoza `sources.lock` i `lpm` (np. LMusic, LSkate).
- Dubli wewnątrz samego CrystalDE, największego repozytorium. To osobny przegląd.
