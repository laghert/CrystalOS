# Jak działa CrystalOS

Stan z 30.12.2026. Gdy coś tu nie zgadza się z kodem, rację ma kod: popraw ten plik.

## Repozytoria

Wszystkie na GitHubie pod `laghert/`, lokalnie w `~/Projects/`.

| Repo | Co robi | Zależy od |
|---|---|---|
| CrystalOS | obraz, instalator, pierwszy start, Quartz | CrystalDE (Calcite) |
| CrystalDE (prywatne) | pulpit: pasek i wyspa, dock, wyszukiwarka, Ustawienia; biblioteka **Calcite** | llwm |
| llwm | kompozytor (fork Wayfire); w obrazie z łatką `images/build/llwm-xwm.patch` | |
| XDGPortaLL | portal (okna wyboru pliku itp.) | |
| LFiles | menedżer plików | Calcite |
| LStore | sklep z programami Flatpak | Calcite, lpm |
| LTerm | terminal | Calcite |
| LVideos | odtwarzacz wideo | |
| Amethyst | instalowanie programów z pliku (AppImage, deb, rpm, exe, flatpakref) | Calcite, lpm |
| lpm | silnik instalowania i usuwania; okna tylko go wywołują (`docs/PROTOKOL.md`) | |

Obraz bierze dokładnie commity z `images/sources.lock`. Zmiana w programie trafia do systemu dopiero
po wypchnięciu commita i wpisaniu go tam.

## Aktualizacje u użytkownika

1. **Obraz systemu**: `ghcr.io/laghert/crystalos:crystalde` i `:crystalde-nvidia`. Quartz porównuje
   skrót obrazu w rejestrze z uruchomionym i woła `/usr/libexec/crystalos/system-action upgrade`.
   Nowa wersja działa po restarcie; poprzednia zostaje do cofnięcia.
2. **Nakładka programów**: wydanie `programy` w repo CrystalOS (robi je `.github/workflows/apps.yml`).
   `apps-update` nakłada je na `/usr`. Obraz nowszy od nakładki wygrywa i nakładka znika.
3. **Flatpaki** ze Sklepu i programy z plików (`amethyst update`).

## Budowanie i publikowanie (lokalnie)

Na CrystalOS z podmanem obraz buduje się wprost, z magazynem na dużym dysku
(`podman --root …`), `--secret id=github_token,env=…` dla CrystalDE oraz
`--build-arg AKMODS_TAG="$(images/build/akmods-tag.sh)"`: bez niego sterowniki mogą być dla innego
jądra niż baza. Listy `images/build/packages-*` nie mogą mieć komentarzy.
Bez podmana obraz buduje maszyna wirtualna.

```bash
test/vm.sh builder
```

- Źródła można podać bez GitHuba: `NAZWA.tar.gz` (np. z `git archive`) w `/root/local-sources`.
- W maszynie ustaw `STORAGE_DRIVER=overlay STORAGE_OPTS=overlay.mountopt=nodev`, inaczej każdy krok
  porównuje cały obraz i wygląda na zawieszony.
- `BUILD_TIME` musi być nowszy niż ostatnia nakładka programów, a `VERSION` nowsza niż wydana.
- Nie rób `podman image prune`: kasuje cache warstw.
- Publikacja: `podman push` obu wariantów do ghcr.io (token `gh` z prawem `write:packages`),
  potem `git push` do `main` z `[skip ci]`.

GitHub Actions sam buduje w poniedziałki z `main` (poprawki bezpieczeństwa z Fedory).

## Testy

```bash
cargo test
```

```bash
cargo clippy --all-targets -- -D warnings
```

- `test/*.sh` to testy skryptów systemowych (lista w `.github/workflows/build.yml`).
- Maszyna testowa: `test/vm.sh boot`, sterowanie `test/drive.sh`, zrzut `test/vm.sh shot`.
  Osobny katalog maszyny: `CRYSTALOS_VM_DIR`.
- Zaktualizowany system kończ zwykłym wyłączeniem: twarde zabicie maszyny gubi pobraną wersję.
