# Kontenery Distrobox (`rpm` / `deb` / `pacman`) w CrystalOS

## Podział ról

- **Host (`bootc` / `rpm-ostree`):** jądro, sterowniki GPU, `gamescope`, `gamemode`, PipeWire, Wayland,
  wymagania bezpieczeństwa i anti-cheat.
- **Flatpak / AppImage:** przeglądarki i zwykłe aplikacje GUI (szczególnie z własnym sandboxem Chromium/Electron).
- **Distrobox (`lpm-rpm`, `lpm-deb`, `lpm-arch`):** narzędzia CLI, środowiska deweloperskie i aplikacje GUI
  niedostępne jako Flatpak/AppImage.

## Kontenery „na żądanie” (lazy)

System **nie** tworzy i **nie** rozgrzewa trzech kontenerów z góry. Profile w `/etc/distrobox/`:

- `distrobox.conf` — domyślne ustawienia pod Podmana (`container_manager="podman"`),
- `lpm-rpm.ini` — Fedora 45 (bez `--init`),
- `lpm-deb.ini` — Debian 13 (bez `--init`),
- `lpm-arch.ini` — Arch Linux (bez `--init`).

Ręczne utworzenie z profilu (jeśli użytkownik chce):

```bash
distrobox assemble create --file /etc/distrobox/lpm-rpm.ini
```

Kontener powstaje automatycznie dopiero wtedy, gdy `lpm` / `Amethyst` lub użytkownik go potrzebuje.

## Rozgrzewanie po zalogowaniu

Unit użytkownika `crystalos-distrobox-warm.service` działa z niskim priorytetem (`Nice=19`,
`IOSchedulingClass=idle`) i uruchamia `/usr/libexec/crystalos/distrobox-warm`. Rozgrzewa **wyłącznie
już istniejące** kontenery (`lpm-rpm`, `lpm-deb`, `lpm-arch` oraz starsze `amethyst-*`, `lpm-ubuntu`,
`lpm-fedora`), bez `--init` (~5–15 MB RAM na kontener).

Aby wskazać własny kontener do rozgrzewania, dopisz jego nazwę (po jednej w linii) w:
`~/.config/crystalos/warm-containers`.

## GPU (AMD / Intel / NVIDIA)

- AMD/Intel: współdzielenie `/dev/dri` działa domyślnie.
- NVIDIA: w obrazie `-nvidia` doinstalowany jest `nvidia-container-toolkit`, a usługa
  `crystalos-nvidia-cdi.service` (`ConditionPathExists=/dev/nvidia0`) automatycznie regeneruje
  `/etc/cdi/nvidia.yaml`.
- W `lpm` flaga `--nvidia` jest dodawana automatycznie, gdy istnieje `/dev/nvidiactl` lub `/dev/nvidia0`.
- Zgodność wersji sterownika sprawdza `/usr/libexec/crystalos/nvidia-check <kontener>` (lub `lpm check-nvidia`).

## Ograniczenia

- **Rollback `bootc` nie cofa zmian w kontenerach!** Obrazy i kontenery Podmana żyją w katalogu
  użytkownika (`/var/home/.../.local/share/containers`).
- **Katalog domowy** jest współdzielony z hostem (`~`), więc zmiany w plikach konfiguracyjnych w domu
  są wspólne między hostem i kontenerami.
- **Sterownik magazynu Podmana:** upewnij się, że Podman używa natywnego `overlay` (nie `vfs`).
  W `images/files/usr/share/containers/storage.conf` nie wymuszamy `vfs`.
- **SELinux:** profile `.ini` używają `--security-opt label=disable`, aby aplikacje w kontenerach mogły
  swobodnie współdzielić `/dev`, PipeWire (`/run/user/$UID`) i katalog domowy bez blokad AVC.

## Bezpieczna synchronizacja regułek `udev`

Pakiety w kontenerze nie mają prawa modyfikować regułek `udev` na hoście. Służy do tego
`/usr/libexec/crystalos/udev-sync` (wywoływany przez `pkexec` z polityką `dev.crystalos.UdevSync`):

- skanuje `/etc/udev/rules.d/` i `/usr/lib/udev/rules.d/` w kontenerze,
- akceptuje wyłącznie dyrektywy z białej listy (`SUBSYSTEM`, `KERNEL`, `ATTRS{idVendor}`,
  `ATTRS{idProduct}`, `MODE`, `TAG+="uaccess"` itd.),
- **twardo blokuje** niebezpieczne dyrektywy (`RUN+=`, `PROGRAM=`, `IMPORT{program}=`),
- po zatwierdzeniu zapisuje je do `/etc/udev/rules.d/90-crystalos-<kontener>-*.rules` i przeładowuje
  `udevadm control --reload-rules && udevadm trigger`.

## Równoległe aktualizacje i reguły kompatybilności

Polecenie `lpm update --containers` (oraz w przyszłości UI):
- pobiera metadane i pakiety równolegle w istniejących kontenerach,
- instaluje je kolejno z niskim priorytetem I/O (`ionice -c3`).

Lokalny plik reguł kompatybilności: `/usr/share/crystalos/distrobox-compat.json`.

## Opcjonalne parametry jądra pod EAC Linux v2 / Fortnite (do decyzji właściciela)

Nie są włączane domyślnie w obrazie, ponieważ `lockdown=integrity` i `intel_iommu=on` mogą wpływać
na niepodpisane moduły jądra (`akmods`) lub starsze urządzenia PCIe. Po przetestowaniu na sprzęcie
docelowym można je włączyć plikiem `/usr/lib/bootc/kargs.d/70-crystalos-eac.toml`:

```toml
kargs = [
    "sysctl.kernel.kexec_load_disabled=1",
    "iommu.passthrough=0",
    "intel_iommu=on",
    "lockdown=integrity",
]
```
