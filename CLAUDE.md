# CrystalOS — zacznij tutaj

CrystalOS to system dla początkujących: obraz `bootc` na Fedorze 45 z własnym pulpitem CrystalDE
i własnymi programami. Ten plik mówi, gdzie jesteś i czego pilnować.

## Zasady

- Z właścicielem rozmawiaj **po polsku**; teksty w programach i komentarze też po polsku.
- **Nic nie publikuj bez wyraźnej zgody.** Wypchnięcie obrazu albo `main` trafia do wszystkich
  zainstalowanych systemów.
- **Nie buduj na GitHubie.** Buduje się lokalnie, a commity wypychane do `main` mają `[skip ci]`.
- Po instalacji wszystko ma działać samo: żadnych ręcznych kroków ani skryptów poinstalacyjnych.
- Komputer właściciela to CachyOS, nie CrystalOS. Niczego na nim nie instaluj ani nie aktualizuj;
  sprawdzaj testami i maszynami wirtualnymi (`test/vm.sh`).
- Repo jest publiczne: bez haseł, tokenów i danych z komputera właściciela (także na zrzutach).

## Wygląd

Przed każdą zmianą interfejsu przeczytaj [docs/design/calcite/STYL.md](docs/design/calcite/STYL.md)
i obejrzyj [makiety](docs/design/calcite/makiety.html). Wszystkie programy używają biblioteki Calcite
z repo CrystalDE (`crates/calcite`), bez libadwaity.

## Gdzie co jest

[docs/SYSTEM.md](docs/SYSTEM.md): repozytoria, jak system się składa, jak się aktualizuje,
budowanie, testy i publikowanie.

| Katalog tutaj | Co |
|---|---|
| `images/` | przepis na obraz (`Containerfile`), pliki systemu, `sources.lock` z wersjami programów |
| `iso/` | instalacyjne ISO |
| `crates/installer`, `backend`, `core` | instalator |
| `crates/firstboot` | pobieranie programów po pierwszym logowaniu |
| `crates/quartz`, `ui` | Quartz (stan systemu, aktualizacje, naprawa) i wspólne uruchamianie poleceń |
| `test/` | testy i maszyny wirtualne |
| `docs/archiwum/` | historia; nie traktuj jako stanu obecnego |

Quartz i instalator sięgają po Calcite ścieżką `../../../CrystalDE`, więc CrystalDE (prywatne repo)
musi leżeć obok tego repozytorium.
