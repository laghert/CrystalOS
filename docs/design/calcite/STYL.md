# Styl Calcite

Obowiązkowy wygląd wszystkich programów CrystalOS. Wzorzec do oglądania: [makiety.html](makiety.html)
(otwórz w przeglądarce, przycisk „Jasny / ciemny”; generuje go `python3 -I makiety.py`).

Zaakceptowany przez właściciela 30.12.2026. Cel: spokój i dopracowanie na poziomie macOS.

## Gdzie jest kod

| Co | Gdzie |
|---|---|
| Biblioteka Calcite (kolory, arkusz, klocki) | repo `laghert/CrystalDE`, `crates/calcite` |
| Arkusz i tokeny | `crates/calcite/src/theme.rs` |
| Kafelki, karty, wiersze | `crates/calcite/src/ui.rs` |
| Pierścień postępu | `crates/calcite/src/ring.rs` |
| Panel boczny i szkielet okna | `sidebar.rs`, `shell.rs` |
| Przykład małego okna | repo `laghert/Amethyst`, `src/gui.rs` |
| Przykład okna z panelem bocznym | repo `laghert/CrystalOS`, `crates/quartz` |

Nowy program bierze Calcite, **nie libadwaitę**. Kolorów i promieni nie wpisuje się w programie:
brakujący element dodaje się do Calcite.

## Zasady

1. **Jedno okno, jedna decyzja.** Na ekranie jest najwyżej jeden niebieski przycisk.
2. **Jeden pasek tytułu**: czerwony, żółty i zielony przycisk po lewej, bez drugiej belki.
3. Treść siedzi w **grupach** (karta z wierszami rozdzielonymi linią), nie w luźnych etykietach.
4. Krótko i po ludzku, po polsku. Żadnych nazw technicznych tam, gdzie nie są potrzebne.
5. Nie pokazuj danych, których program nie ma. Lepiej pominąć liczbę niż ją zmyślić.
6. Puste miejsce jest w porządku; upychanie i ściskanie tekstu nie.
7. Okno mieści się na ekranie 1280×800 nad dockiem (najwyżej około 900×600).

## Tokeny

| Nazwa | Ciemny | Jasny |
|---|---|---|
| tło okna | `#17181d` | `#f5f5f8` |
| panel boczny | `#1f2027` | `#e9eaf0` |
| karta, grupa | `#22242c` | `#ffffff` |
| tekst | `#f4f4f7` | `#16181f` |
| tekst drugorzędny | `#9a9dab` | `#5d6271` |
| linia | tusz 7,5% | tusz 8% |
| wypełnienie przycisku | tusz 9% | tusz 7% |

Akcent `#3584e4` (lub wybrany w Ustawieniach). Promienie: 8 małe, 10 przyciski i pozycje panelu,
14 karty i grupy, 18 okno. Tekst: 11 drobny, 12 podpis, 13 zwykły, 15 sekcja, 20 nagłówek, 28 duży.
Odstępy: wielokrotności 4; brzeg treści 24–36, między grupami 16–18, wiersz wysoki na 56.

## Klocki i klasy

- Przyciski: `cl-btn` (neutralny), `primary` (gradient akcentu), `danger`, `ghost`, `big`, `small`.
- `ui::tile(ikona, kolor, rozmiar)`: kolorowy kwadrat z białą ikoną symboliczną. Kolory:
  `blue`, `green`, `orange`, `violet`, `gray`. Każdy dział ma zawsze ten sam kolor.
- `ui::group()` + `ui::item()`: lista w karcie; z przodu kafelek, tytuł i podpis, z tyłu stan,
  rozmiar, strzałka albo mały przycisk.
- `ui::hero()`: duży pas ze stanem (maskotka, tytuł, jedno zdanie, przycisk); klasy `ok` i `warn`.
- `ring::Ring`: pierścień postępu wokół ikony.
- `Shell` + `Sidebar`: okno z panelem bocznym; pozycja = kafelek 24 px + nazwa, licznik w `cl-badge`.
- Pytanie przed zmianą: `dialog::AlertDialog`, przycisk potwierdzający z czasownikiem („Wróć”,
  „Odinstaluj”), obok „Anuluj”.

## Układy

- **Małe okno** (instalator, narzędzie jednego zadania): wyśrodkowana ikona, tytuł 20, podpis,
  treść, a na dole stopka z linią: link po lewej, przyciski po prawej.
- **Okno z działami** (Quartz, Ustawienia): panel boczny 216 px, po prawej tytuł 20 z jednym
  zdaniem pod spodem i najwyżej jednym przyciskiem w tym samym rzędzie, niżej grupy.
- Instalacja z pliku: ikona po lewej, folder „Aplikacje” po prawej, strzałki między nimi,
  przeciągnięcie instaluje; przycisk „Zainstaluj” robi to samo dla osób bez myszy.

## Sprawdzenie przed oddaniem

Zrzut ekranu w ciemnym i jasnym trybie (`CALCITE_THEME=light`), okno nie chowa się pod dockiem,
nic nie jest ucięte, jeden pasek tytułu, obsługa klawiaturą działa.
