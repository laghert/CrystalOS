# Plan porządków w CrystalOS

Spisany 26.12.2026. Podstawa: [MAPA-DUBLI.md](MAPA-DUBLI.md). Status: **propozycja do zatwierdzenia**.

## Stan na 2026-12-26

Zrobione i zacommitowane lokalnie (nic nie wypchnięte):

| Repozytorium | Gałąź | Co |
|---|---|---|
| lpm | `silnik` | jedyny silnik i rejestr programów |
| Amethyst | `okno` | samo okno nad `lpm` |
| LStore | `wyglad` | nowy wygląd; pliki i AUR przez `lpm` |
| CrystalDE | `aktualizacje` | Ustawienia przez `system-action` |
| LFiles | `akcenty` | kolory jak w pulpicie |

Przed przypięciem tych wersji w `images/sources.lock`: `lpm` musi mieć repozytorium na GitHubie
i wpis w tym pliku, bo Amethyst i LStore bez niego nie działają.

Niesprawdzone: instalacja w kontenerach, aktualizacja i cofanie w maszynie wirtualnej.

## Zasada

Każda funkcja ma jednego właściciela. Okna (LStore, Quartz, Ustawienia) tylko go wywołują.

| Funkcja | Właściciel |
|---|---|
| Programy: instaluj, usuń, aktualizuj, lista | silnik `lpm` (biblioteka i polecenie z JSON) |
| Aktualizacja i cofanie systemu | `libexec/crystalos/upgrade` i `system-action` |
| Motyw, akcent, wspólne kontrolki, postęp zadań | `calcite` |
| Sklep | LStore |
| Ustawienia komputera | Ustawienia CrystalDE |
| Naprawa i obsługa systemu | Quartz |

## Decyzje (26.12.2026)

- **`lpm` i Amethyst w jedno.** Silnikiem jest `lpm`; Amethyst zostaje tylko oknem, które go wywołuje.
- **LStore przebudować graficznie od nowa**, jak najładniej. Bez forka emporio.
- **Wygląd LStore: wariant D** (układ magazynowy w ciemnym szkle z paskiem bocznym).
- **Część zadań robią agenci Antigravity** (zlecenia w [zadania/](zadania/)).
- Teraz tylko planujemy. Nic nie rusza bez Twojego „start”.

## Zadania dla agentów

| Zlecenie | Repozytorium | Kiedy |
|---|---|---|
| [1. Silnik lpm](zadania/1-silnik-lpm.md) | `lpm` (czyta `Amethyst`) | fala 1 |
| [2. LStore: nowy wygląd](zadania/2-lstore-wyglad.md) | `LStore` | fala 1 |
| [3. Amethyst jako okno](zadania/3-amethyst-okno.md) | `Amethyst` | fala 2, po 1 |
| [4. Drobne: akcenty i Ustawienia](zadania/4-drobne.md) | `LFiles`, `CrystalDE` | fala 1 |

Każde repozytorium ma w danej chwili jednego wykonawcę.

Po agentach zostaje (dla mnie albo kolejnej fali): przełączenie LStore na silnik, Quartz,
pierwszy start, odinstalowanie z menu, wspólny motyw, jeden kreator.

## Zanim agenci ruszą

1. `lpm` ma niezacommitowane zmiany i **nie ma zdalnego repozytorium**. Zacommitować i założyć.
2. Gałęzie bazowe: `lpm` `master`, `LStore` `lpm-redesign`, `Amethyst` `main`,
   `LFiles` `ui-przebudowa`, `CrystalDE` `fix/tapeta`. Każdy agent pracuje na nowej gałęzi od swojej bazy.

## Etapy (kolejność całości)

| # | Zadanie | Repozytoria | Gotowe, gdy |
|---|---|---|---|
| 0 | Scalić gałęzie, wypchnąć, poprawić `sources.lock`, dodać `lpm` | wszystkie | obraz z `sources.lock` zawiera to, co masz lokalnie |
| 1 | Kolory akcentu w LFiles; jedna kopia wtyczek okien | LFiles, llwm, CrystalDE | 7 akcentów działa; skrypt budowania nic nie wycina z llwm |
| 2 | Ustawienia używają wspólnej aktualizacji | CrystalDE | brak `rpm-ostree upgrade` w Ustawieniach |
| 3 | Jeden silnik: obsługa plików i Windows z Amethysta trafia do `lpm` | lpm, Amethyst | jeden komplet kontenerów, jedna lista programów, stare wpisy przeniesione |
| 4 | LStore tylko przez silnik | LStore | znikają `src/amethyst.rs` i osobna lista programów |
| 5 | Quartz, pierwszy start i odinstalowanie z menu przez silnik | CrystalOS, CrystalDE | nikt poza silnikiem nie woła `flatpak install/update` |
| 6 | Wspólny motyw i postęp zadań w `calcite` | CrystalDE, CrystalOS | brak skopiowanych `theme.rs` i `task.rs` |
| 7 | Jeden kreator po instalacji | CrystalOS, CrystalDE | po pierwszym logowaniu otwiera się jedno okno |
| 8 | Przegląd dubli wewnątrz CrystalDE | CrystalDE | dopisane do mapy |

Kolejność: 0, potem 1 i 2 (niezależne), potem 3, 4, 5. Reszta po nich.
Testy: etapy 1 i 2 bez budowania obrazu, pełny obraz i VM po etapie 0 i po etapie 5.

## LStore a emporio

**Rekomendacja: nie forkować.** Zostawić LStore i przebudować go przy etapie 4.

| | LStore | emporio |
|---|---|---|
| Okno | GTK4 i `calcite` | gpui (własny wygląd, bez `calcite`) |
| Źródła programów | Flatpak, `lpm`, Amethyst | tylko Flatpak |
| Aktualizacje systemu | nie | systemd-sysupdate (CrystalOS używa `rpm-ostree`/`bootc`) |
| Licencja | brak pliku licencji | MIT albo Apache-2.0 |
| Dojrzałość | Twój kod, ok. 4200 linii | jeden autor, 4 gwiazdki, wydania od 10.12.2026 |

Fork oznaczałby przepisanie wyglądu albo rezygnację z `calcite`, dopisanie `lpm`
i wymianę aktualizacji systemu.

Warto podpatrzeć: edycję uprawnień, jedną kolejkę zadań, format list polecanych z Bazaar.
Przy kopiowaniu kodu trzeba zachować informację o licencji i autorze.

Informacje o emporio pochodzą z README, `Cargo.toml` i `DESIGN.md`
(<https://github.com/M0Rf30/emporio>). Jego kodu źródłowego nie czytałem i nie uruchamiałem.

## Do decyzji

1. Programy Windows: Bottles (jak w Amethyście, propozycja) czy Lutris (jak w `lpm`).

## Uwagi

- Instalator robi teraz inna sesja AI: etapy 5 i 7 uzgodnić z nią.
- Etap 0 wymaga Twojej zgody na scalanie i wypychanie.
