# Zadanie 2: LStore, nowy wygląd

Rozmawiaj i pisz teksty w programie po polsku.

**Repozytorium:** `~/Projects/LStore`, nowa gałąź `wyglad` od `lpm-redesign`.
**Przeczytaj:** `README.md`, `docs/ARCHITECTURE.md`, `~/Projects/CrystalDE/ARCHITECTURE.md`, `PRODUCT.md`,
`~/Projects/CrystalDE/crates/calcite`.

## Cel
Obecny wygląd właściciel ocenia jako fatalny. Zaprojektuj warstwę okna od nowa, tak ładnie, jak się da.

## Wybrany kierunek: D (26.12.2026)
Układ treści jak w sklepie magazynowym, w ciemnym szkle z paskiem bocznym.
Wzory (1280×800): `~/Projects/CrystalOS/docs/makieta/lstore/D-odkrywaj.png` i `D-aplikacja.png`
(obok te same ekrany w HTML, z dokładnymi kolorami i wymiarami).
Online, tylko dla właściciela: <https://claude.ai/artifact/Hi83VeBrm9MriHrhdEvTWR#artboard-D-odkrywaj>

- Pasek boczny: szukanie (Ctrl+K), Odkrywaj, kategorie, Zainstalowane, Aktualizacje z licznikiem.
- Odkrywaj: nagłówek, dwie duże karty polecanych, ponumerowana lista w dwóch kolumnach.
- Strona aplikacji: zrzuty i opis po lewej; po prawej panel z przyciskami, szczegółami i opiniami.
- Dane w makietach są przykładowe, a litery zastępują prawdziwe ikony.
- Ekranów kategorii, szukania, Zainstalowane i Aktualizacje nie narysowano: zrób je w tym samym stylu
  i pokaż właścicielowi przed kodem.
- Nie ma działu „Pakiety”: pakiety spoza Flatpaka pokazuj w zwykłym szukaniu i Zainstalowanych,
  z nazwą źródła. Funkcje zostają.

## Kod (po akceptacji brakujących ekranów)
- GTK4 i `calcite`; styl „Liquid Glass” jak w CrystalDE. Obowiązują zakazy z `ARCHITECTURE.md`
  (m.in. bez przejść CSS; ruch to sprężyny).
- Jasny i ciemny motyw, akcent użytkownika.
- Stany: ładowanie, pusto, błąd, brak sieci, postęp i anulowanie.
- Obsługa samą klawiaturą, widoczny fokus, nic nie ucięte przy 1280×800 i skali 200%.
- `src/ui/mod.rs` i `pages.rs` mają po ok. 1000 linii; podziel je.

## Nie rób
- Nie usuwaj funkcji (ulubione, opinie, uprawnienia, pliki, `--search`, postęp na Dynamic Island).
- Nie zmieniaj `src/lpm.rs`, `src/amethyst.rs`, `src/flatpak.rs` poza tym, co wymusza nowe okno:
  przełączenie na nowy silnik to osobne zadanie.
- Nie zmieniaj `calcite` ani innych repozytoriów; brakującą kontrolkę zrób w LStore i zgłoś w raporcie.
- Nie instaluj ani nie usuwaj prawdziwych programów. Nie wypychaj bez zgody.

## Gotowe, gdy
`cargo test` i `cargo clippy` przechodzą, a w raporcie są zrzuty każdego ekranu w obu motywach.
