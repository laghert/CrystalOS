# CrystalOS

System dla początkujących na Fedorze 45 w modelu atomic (`bootc`), z CrystalDE jako domyślnym
pulpitem i lekkim netinstallerem zamiast Live ISO. Stan: MVP.

## Struktura

- `data/catalog.toml` — środowiska, sterowniki, moduły zgodności, aplikacje i szacowane rozmiary.
- `crates/core` — model, kalkulator rozmiaru, plan instalacji.
- `crates/installer` — pełnoekranowy instalator (GTK4 + Calcite, biblioteka widżetów CrystalDE).
- `crates/backend` — wykonawca planu (jedyna część z uprawnieniami root).
- `crates/firstboot` — pobieranie aplikacji i kontenerów po pierwszym logowaniu.
- `amethyst` (osobne repozytorium `~/Projects/Amethyst`) — `.deb`, `.rpm`, AppImage, `.exe`/`.msi`, AUR i wspólny rejestr.
- `images` — `Containerfile` wariantów `crystalde`, `gnome`, `kde`, `xfce` (+ `-nvidia`).
- `iso` — kontener instalatora (`cage` + instalator).
- `test` — maszyny wirtualne i zrzuty ekranu.

## Przenoszenie plików ze starego systemu

Po wyborze dysku instalator szuka kont Windows i Linux (ext4, Btrfs, XFS), luźnych plików i gier
(Steam, Epic, GOG, `~/Games` i inne).
Pliki są domyślnie zaznaczone, gry nie. Źródła otwiera tylko do odczytu.

- Pliki z dysku, który zostaje, kopiuje po instalacji prosto na nowe konto.
- Pliki z kasowanego dysku najpierw kopiuje na dysk USB i porównuje z oryginałem bajt po bajcie.
  Dopiero potem czyści dysk. Kopia zostaje na USB.
- Partycji zaszyfrowanych (BitLocker, LUKS), LVM ani plików trzymanych tylko w chmurze OneDrive nie
  da się przenieść. Ustawień programów (`AppData`, pliki z kropką, np. `.ssh`) i dowiązań nie
  przenosi.
- Dla plików z Linuksa najlepszy dysk na kopię to ext4: inne formaty nie przyjmują części nazw.
- Skopiowane gry trafiają do „Stare gry”; trzeba je potem dodać w launcherze.

## Praca lokalna (nic nie zmienia na komputerze)

```bash
cargo test
cargo run -p crystal-installer            # „tryb na sucho”
cargo build && test/screenshots.sh out    # zrzuty ekranu (wayfire headless + grim)
```

Instalator kasuje dyski tylko z `--live`, które ustawia wyłącznie ISO. Backend bez `--execute`
tylko wypisuje plan.

## Pełny test w maszynach wirtualnych (bez roota i bez podmana na hoście)

```bash
# raz: obraz Fedora-Cloud-Base-Generic-45 (qcow2) do ~/.cache/crystalos-vm/
test/vm.sh builder
test/vm.sh sync
test/vm.sh ssh /root/CrystalOS/test/build-image.sh crystalde
test/vm.sh ssh podman push --tls-verify=false localhost/crystalos:crystalde localhost:5000/crystalos:crystalde
test/vm.sh ssh /root/CrystalOS/test/build-iso.sh
```

Testowe ISO (`TEST=1`) ma konsolę root na porcie szeregowym i pobiera obraz z lokalnego
rejestru. **Nie wolno go publikować.**

## Stan testów (2026-12-24, maszyna wirtualna, renderowanie programowe)

Sprawdzone dla wariantu `crystalde`: start ISO do instalatora, pełna instalacja na cały dysk bez
szyfrowania, start systemu z autologowaniem, pobranie Firefoksa po pierwszym logowaniu, LFiles,
LTerm, instalacja i usunięcie `.deb` przez App Handler.

Niesprawdzone: warianty `gnome`, `kde`, `xfce`, `-nvidia`; LUKS; partycjonowanie ręczne; Wi-Fi;
`.rpm`, AUR, AppImage i `.exe`/`.msi`; prawdziwy sprzęt; workflow CI.

## Przed pierwszym buildem w CI

1. Zacommituj i wypchnij zmiany w `CrystalDE`: obecne commity się nie kompilują bez
   niezacommitowanych plików. Potem zaktualizuj hash w `images/sources.lock`.
2. Dodaj sekret `SOURCES_TOKEN` (odczyt prywatnego `CrystalDE`).
3. Po wypchnięciu `install.sh` można usunąć łatkę na `CRYSTAL_SYSTEM_PREFIX` z `build-apps.sh`.

## Znane ograniczenia

- UEFI albo BIOS (BIOS niesprawdzony); Secure Boot niesprawdzony.
- LMusic w katalogu nie da się pobrać: adres wydania AppImage zwraca 404.
- Wtyczki `crystal-anim` i `crystal-overview` z llwm nie budują się na czystym systemie (brakujące
  zależności nagłówków), więc obraz bierze je z CrystalDE.
- CrystalDE nie aktywuje `graphical-session.target`; robi to za nią
  `/usr/libexec/crystalos/session-env`.
- Partycja systemowa musi być Btrfs; ext4/xfs tylko dla katalogu domowego.
- Aplikacje i kontenery pobierają się po pierwszym logowaniu, nie w instalatorze.
- W instalatorze układ klawiatury przełącza się Alt+Shift (pl, us, de, ua). Zaczyna od „pl”,
  więc z klawiaturą niemiecką trzeba go przełączyć przed wpisaniem hasła.
- Nowe konta mają zsh (konfiguracja w `/usr/share/crystalos/zshrc`, własne zmiany w `~/.zshrc`).
  Konto założone wcześniej przełączy `sudo usermod -s /usr/bin/zsh NAZWA` i skopiowanie
  `/etc/skel/.zshrc` do katalogu domowego.
- Rozmiary w instalatorze to szacunki.
- Kontenery Distrobox nie są piaskownicą: program ma dostęp do katalogu domowego.
- Warianty `-nvidia` nie były testowane na karcie NVIDIA.
