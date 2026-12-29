# LStore i LFiles: redesign na Calcite

Propozycja do akceptacji. Kod aplikacji nie jest jeszcze zmieniony. Makiety to rysunki w HTML
(ciemny motyw, 1280×800, przykładowe dane), nie zrzuty z GTK.

## Kierunek

Obie aplikacje dostają ten sam szkielet: panel boczny, jeden pasek narzędzi, treść. Wygląd i ruch
pochodzą z Calcite, a nie z osobnych arkuszy w każdej aplikacji.

![System](00-system.png)

## LStore

![Odkrywaj](01-lstore-odkrywaj.png)
![Strona aplikacji](02-lstore-aplikacja.png)
![Biblioteka](03-lstore-biblioteka.png)
![Wyszukiwanie](04-lstore-szukanie.png)

| # | Teraz | Po zmianie | Po co |
|---|---|---|---|
| S1 | 7 pozycji w pasku: Odkrywaj, 4 grupy kategorii, Zainstalowane, Aktualizacje | 3 pozycje: Odkrywaj, Przeglądaj, Biblioteka | mniej wyborów na starcie |
| S2 | Grupy kategorii w pasku | strona Przeglądaj | kategorie w jednym miejscu |
| S3 | Zainstalowane i Aktualizacje osobno, instalacja z pliku na trzeciej stronie | Biblioteka: aktualizacje na górze, lista, przycisk „Zainstaluj z pliku” (upuszczanie zostaje) | jedno miejsce na to, co już masz |
| S4 | Szukanie w pasku bocznym | pole na środku paska narzędzi, Ctrl+K | więcej miejsca, stałe położenie |
| S5 | Flatpak i pakiety lpm mają osobne strony szczegółów | jedna strona programu z wyborem źródła | porównanie wersji i ryzyka przed instalacją |
| S6 | Uprawnienia jako tekst po przecinku | kafelek piaskownicy i lista zwykłym językiem | czytelna decyzja |
| S7 | Przyciski instalacji w bocznym panelu | przycisk w nagłówku programu | główna akcja widoczna od razu |
| S8 | Karta kolejki bez dalszych akcji | kolejka z postępem, liczbą zadań i „Pokaż” | wiadomo, co czeka |
| S9 | Wyniki jako równa lista | najlepsze trafienie, potem lista, filtr źródeł | szybszy wybór |
| S10 | Usuń obok Otwórz w każdym wierszu | usuwanie na stronie programu i w trybie „Zaznacz wiele” | mniej przypadkowych kliknięć |
| S11 | ok. 800 linii własnego CSS w `theme.rs` | tokeny i klocki Calcite | jeden wygląd z LFiles |

Zostają, choć nie ma ich na makietach: opinie (pod opisem), ulubione (filtr w Bibliotece i gwiazdka),
tryb offline, potwierdzenia instalacji z ostrzeżeniami, tryb jasny.

## LFiles

![Lista i inspektor](05-lfiles-lista.png)
![Siatka i menu](06-lfiles-menu.png)
![Dwa panele](07-lfiles-dwa-panele.png)
![Wyszukiwanie](08-lfiles-szukanie.png)

| # | Teraz | Po zmianie | Po co |
|---|---|---|---|
| F1 | libadwaita i Calcite jednocześnie | tylko GTK4 i Calcite | jeden język wizualny |
| F2 | Pasek narzędzi i drugi wiersz filtrów | jeden pasek; filtry pojawiają się w wyszukiwaniu | więcej miejsca na pliki |
| F3 | Menu „Sortuj” | nagłówki kolumn; w siatce sortowanie w „Więcej” | standardowy gest |
| F4 | Pole szukania wciśnięte w pasek ścieżki | przycisk i Ctrl+F, tryb szukania z zakresem, typem, datą i tagiem | pełna ścieżka i czytelny zakres |
| F5 | Panel podglądu 300 px | inspektor: podgląd, metadane, tagi, szybkie akcje | działanie bez okna Właściwości |
| F6 | Długie menu kontekstowe z wyróżnionymi wieloma pozycjami | Wytnij/Kopiuj/Nazwa/Kosz w jednym rzędzie, rzadkie akcje w podmenu | krótsze menu |
| F7 | Pasek boczny: Ulubione, Zakładki, Urządzenia, Tagi | Miejsca (z zakładkami), Urządzenia, Tagi, wolne miejsce na dole | mniej nagłówków |
| F8 | Dwa panele oznaczone cienką linią u góry | ramka i etykieta aktywnego panelu, F5/F6 jako przyciski | widać, skąd i dokąd |
| F9 | Pigułka postępu nad listą | panel operacji na dole: prędkość, czas, pauza, anuluj | kontrola nad kopiowaniem |
| F10 | Animacje: CSS `@keyframes`, `Revealer`, `adw::TimedAnimation` | sprężyny (`Reveal`, `fade_in`) | zgodność z zasadami CrystalDE |
| F11 | Kropki tagów rysowane Cairo | zwykłe widżety ze stylem | jw. |

Skrót F5 dziś odświeża widok. W dwóch panelach miałby kopiować, a F6 zostałoby przenoszeniem
(dziś: F6 kopiuje, Shift+F6 przenosi). To zmiana przyzwyczajeń, do potwierdzenia.

Pauza kopiowania (F9) to nowa funkcja, wymaga zmian w `fileops.rs`. Daty, aparat i miejsce
w inspektorze oraz zakres „Cały komputer” i przełącznik treści też trzeba sprawdzić w kodzie
przed obietnicą.

Bez zmian w układzie, tylko nowy styl: widoki kolumn i galerii, Właściwości, archiwa, narzędzia
wideo, PDF i obrazu, zmiana wielu nazw.

## Praca w Calcite

Dzisiaj jest: `Segmented`, `IndicatorBox`, `Reveal`, `motion`, `grid_layout`, `glyph_grid`, `style`.
Do dopisania: `tokens`, `AppShell`, `Sidebar`, `SearchField`, `Button`, `ListRow`/`Card`,
`Progress`/`OpQueue`, `ContextMenu`, `EmptyState`/`Toast`.

## Kolejność wdrożenia

1. Calcite: tokeny i nowe klocki (CrystalDE).
2. LStore: szkielet i nawigacja, potem Biblioteka i strona programu.
3. LFiles: usunięcie libadwaity (największe ryzyko: karty, dialogi, toasty), potem układ.
4. Tryb jasny, klawiatura, ograniczony ruch; nowe skróty commitów w `images/sources.lock`.
