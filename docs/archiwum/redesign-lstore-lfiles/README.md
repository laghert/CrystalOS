# LStore i LFiles: redesign na Calcite

Wdrożone na gałęziach `claude/modest-wright-y09gbu` (CrystalDE, LStore, LFiles), różnice wobec
projektu są w sekcji „Stan wdrożenia”. Makiety to rysunki w HTML (ciemny motyw, 1280×800,
przykładowe dane), nie zrzuty z GTK.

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

W dwóch panelach F5 kopiuje, a F6 przenosi (wcześniej F6 i Shift+F6). W jednym panelu F5 nadal
odświeża.

Bez zmian w układzie, tylko nowy styl: widoki kolumn i galerii, Właściwości, archiwa, narzędzia
wideo, PDF i obrazu, zmiana wielu nazw.

## Stan wdrożenia

Calcite dostał motyw, szkielet okna, panel boczny, menu, kartę operacji, wiersze formularzy,
okna dialogowe i karty.

Czego brakuje wobec makiet:

- LFiles F4: wyniki wyszukiwania nie są grupowane według daty.
- LFiles F5: inspektor pokazuje wymiary, datę i tagi, ale nie aparat ani miejsce (wymagają EXIF).

Przed scaleniem:

- gałęzie LStore i LFiles budują się tylko z gałęzią CrystalDE, więc scala się je razem;
- `images/sources.lock` wskazuje commity z gałęzi; po scaleniu squashem trzeba je podmienić.
