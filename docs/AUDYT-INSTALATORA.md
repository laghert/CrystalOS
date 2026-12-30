# Audyt instalatora CrystalOS — ocena zrzutów i lista poprawek

Data przeglądu: 2026-12-26  
Zakres: 4 motywy (`crystal`, `akwarium`, `win9x`, `xp`) × 9 stron (`01-jezyk` … `09-instalacja`) = **36 zrzutów ekranu** (`1280×800`, headless Wayfire + `grim`).

## Ocena ogólna motywów

| Motyw | Ocena | Krótkie podsumowanie |
| --- | :---: | --- |
| **Crystal (`crystal`)** | **9/10** | Najbardziej spójny, czytelny i dopracowany. Dobry kontrast, czytelna hierarchia i pasek boczny z Akselkiem. |
| **Retro XP (`xp`)** | **8,5/10** | Świetnie oddany klimat XP (granatowe pasy, kulki postępu, okienko Luna i „czysty” ekran instalacji bez ramki). |
| **Retro 98 (`win9x`)** | **8/10** | Autentyczny styl (pikselowa czcionka, niebieski deseń, szare wypukłe okna, żółty dymek). |
| **Akwarium (`akwarium`)** | **6/10** | Przyjazny i bardzo charakterystyczny wizualnie, ale jako jedyny ma krytyczne błędy przepełnienia i ucinania treści przy `1280×800`. |

---

## Część A — Problemy wykryte na zrzutach ekranu

### Krytyczne (głównie `akwarium`)
1. **`akwarium` / 08 Podsumowanie:** cały prawy panel wyjeżdża poza prawą krawędź okna — przycisk **„Zainstaluj” jest ucięty do „Zainst”**, a prawa strona kart „Dysk”, „Komputer” i „Programy” wychodzi poza ekran.
2. **`akwarium` / 02 Sieć:** w karcie „Sieci Wi-Fi” druga linijka komunikatu („Jeśli masz kabel, nic więcej nie trzeba.”) jest ucięta w połowie wysokości.
3. **`akwarium` / 03 Konto:** karta podglądu ekranu logowania pod przełącznikami „Administrator” / „Bez logowania” jest niemal całkowicie przycięta (widać samą górną ramkę).

### Wspólne dla wszystkich 4 motywów
4. **09 Instalacja w trybie „na sucho”:** w każdym motywie od razu pojawia się błąd `crystal-install-backend: Brak dostępu (os error 13)` i stan „Instalacja przerwana” zamiast symulowanego postępu lub neutralnego komunikatu trybu podglądu.
5. **02 Sieć:** nagłówek karty **„Sieci Wi-Fi”** we wszystkich motywach niepotrzebnie łamie się na dwie linie (`Sieci` / `Wi-Fi`), mimo wolnego miejsca obok.
6. **07 Aplikacje i 08 Podsumowanie:** przy wysokości `800px` ostatnie wiersze (`GIMP`/`OBS Studio`, na podsumowaniu `Rozmiar`/`Zgodność`) są przycięte pod dolnym paskiem nawigacji bez wyraźnego paska przewijania lub cienia sugerującego scroll.
7. **01 Język:** wszystkie 4 języki używają tej samej symbolicznej ikony flagi zamiast rozpoznawalnych flag lub skrótów (`PL`, `EN`, `DE`, `UA`).
8. **03 Konto:** etykieta siły hasła **`Słabe ✓ pasują`** jest zbita — brakuje separatora/odstępu (np. `Słabe • ✓ pasują`).

### Specyficzne dla motywów
9. **`win9x` i `xp` / 03 Konto:** podgląd ekranu logowania („Ola / Tak przywita Cię ekran logowania”) zachowuje nowoczesny ciemny gradient, zaokrąglone rogi i awatar, co mocno wybija się ze stylistyki Windows 98 i XP.
10. **`xp` / 01–08 lewy panel:** pod napisem „Instalacja potrwa jeszcze: zależy od łącza” wyświetla się **pusty, nieopisany biały pasek postępu** — wygląda na niedokończony element.
11. **`xp` / 09 Instalacja:** czerwony komunikat błędu na błękitnym tle ma słaby kontrast.
12. **`win9x` / 01 Język:** kafelki języków są bardzo wysokie i mają sporo pustej przestrzeni w środku (szczególnie zaznaczony niebieski blok).
13. **`win9x` / 06 Dysk:** w przeciwieństwie do `crystal`, `akwarium` i `xp` brakuje tu ilustracji dysku (karty zajmują całą szerokość).
14. **`crystal` / czas pierwszej klatki:** startuje wyraźnie wolniej niż pozostałe motywy (2,2 s dawało pustą klatkę; winne prawdopodobnie rozmywanie tapety na CPU w `load_wallpaper` w `crates/installer/src/theme.rs`).

---

## Część B — 20 dodatkowych problemów i możliwości ulepszenia

### UX, układ i czytelność
1. **Brak podglądu rozmiaru dysku i wybranego modelu na stronie 06 Dysk** (np. „Samsung SSD 980 1 TB (`/dev/nvme0n1`)”), zanim użytkownik przejdzie do podsumowania.
2. **Wyraźniejsze ostrzeżenie destrukcyjne na stronie 08 Podsumowanie:** przed kliknięciem „Zainstaluj” warto dodać wizualnie odróżniony pasek ostrzegawczy (ikona + nazwa dysku + informacja o nieodwracalnym usunięciu danych) zamiast samego tekstu i małego checkboxa.
3. **Możliwość edycji wyboru prosto z Podsumowania:** kliknięcie sekcji „Dysk”, „Konto” czy „Programy” na stronie 08 mogłoby przenosić bezpośrednio do odpowiedniego kroku (np. mały przycisk „Zmień”).
4. **Szybszy powrót przez pasek etapów po lewej:** klikalne ukończone kroki w panelu bocznym (`crystal`, `akwarium`, a w przyszłości fazy w `win9x`/`xp`) zamiast konieczności wielokrotnego klikania „Wstecz”.
5. **Lepsze oznaczenie scrolla na listach:** wymuszenie widocznego paska przewijania lub subtelnego zanikania gradientu u dołu list na stronach `02 Sieć`, `07 Aplikacje` i `08 Podsumowanie`, żeby użytkownik wiedział, że pod spodem są kolejne opcje.
6. **Brak filtrowania / kategorii na stronie 07 Aplikacje:** przy większym katalogu przydadzą się pigułki filtrów („Wszystkie”, „Polecane”, „Przeglądarki”, „Komunikacja”, „Praca”) i przycisk „Zaznacz polecane”.
7. **Przewidywany rozmiar jako żywy detal przy wyborze aplikacji i sterowników:** oprócz małego napisu w stopce (`Pobranie ~3,5 GB • Na dysku ~9,5 GB`) warto pokazać krótką deltę przy przełączaniu pozycji (np. `„+120 MB”`) oraz animowane przeliczenie.
8. **Obsługa niedostępnych pulpitów (04 Pulpit):** `GNOME`, `KDE Plasma` i `XFCE` są oznaczone jako „Wkrótce”, ale nadal można je kliknąć i dopiero po kliknięciu „Dalej” pojawia się błąd (`ui.rs` → `check_page`). Lepiej albo wyraźnie wyszarzyć/oznaczyć kafelki jako nieklikalne do wyboru instalacji, albo dodać przycisk „Dalej” jako nieaktywny z jasnym komunikatem pod listą.
9. **Brak rzeczywistych zrzutów dla pozostałych pulpitów** (`desktop.rs` rysuje w Cairo schematyczne placeholdery dla GNOME, KDE i XFCE) — warto docelowo podmienić je na prawdziwe zrzuty lub wyraźnie podpisać „Schematyczny podgląd”.
10. **Lepsza pusta lista Wi-Fi (02 Sieć):** oprócz „Nie widać żadnych sieci Wi-Fi” warto dodać krótkie rozróżnienie, czy brakuje karty Wi-Fi, czy po prostu nie znaleziono sieci (oraz przycisk przejścia dalej bez konieczności klikania „Odśwież”).
11. **Ostrzeżenie przy wyłączonym szyfrowaniu dysku / automatycznym logowaniu:** na stronach `03 Konto` i `06 Dysk`/`08 Podsumowanie` warto dyskretnie zasugerować konsekwencje („Bez logowania” zmniejsza bezpieczeństwo; szyfrowanie chroni dane na laptopie).
12. **Przycisk „Motyw: …” zajmuje dużo miejsca w dolnym pasku:** w mniejszych rozdzielczościach lub dłuższych nazwach tłumaczeń może ściskać przyciski nawigacji (jak było widać przy przepełnieniu w `akwarium-08`). Rozwiązanie: kompaktowa ikona palety/pędzla z tooltipem i menu wyboru wszystkich 4 motywów od razu zamiast cyklicznego klikania.

### Spójność wizualna i polerka motywów
13. **Etykieta „Tryb na sucho” w `akwarium`:** w lewym dolnym rogu nakłada się blisko krawędzi i pikselowych kryształków tła — warto dać jej stały bezpieczny margines albo przenieść do górnego paska obok loga.
14. **Brak ogonka w dymku Aksela (`xp`, `crystal`, `akwarium`):** dymki wyglądają jak zwykłe prostokątne etykiety — delikatny trójkącik wskazujący na maskotkę od razu poprawi kompozycję.
15. **Kropki postępu w stopce `xp`:** 9 małych kwadracików w prawym dolnym rogu ma niski kontrast na ciemnym granacie i jest trudnych do zauważenia (szczególnie nieaktywne).
16. **Nierówna gęstość ikon/kafelków w `win9x` / 05 Sterowniki:** białe ramki wokół `.deb`, `.rpm`, `AUR`, `AppImage`, `.exe` wyglądają nieco inaczej niż reszta okna 98 — ujednolicenie paddingu i wyrównania tekstu do górnej linii poprawi rytm siatki.
17. **Kontrast czerwonego tekstu błędu na ciemnym tle (`crystal` / 09 Instalacja):** warto użyć nieco jaśniejszej czerwieni/koralu lub subtelnej pigułki tła (podobnej do `.c-error` w `akwarium`) dla lepszej czytelności WCAG.
18. **Spójność napisów w `ui.rs` (`crystal`, `akwarium`, `win9x`, `xp`):** w `win9x` etykieta czasu ma „zależy od łącza”, a w `xp` w trakcie błędu instalacji przełącza się na „jeszcze liczę…” — warto zamienić to na „przerwano” przy błędzie.

### Wydajność, dostępność (a11y) i jakość kodu
19. **Optymalizacja `load_wallpaper` w `crates/installer/src/theme.rs`:** zamiast każdorazowego dekodowania i 3-krotnego rozmywania pudełkowego JPEG na CPU w czasie uruchamiania okna, lepiej albo wbudować gotową, małą, wstępnie rozmytą tapetę (kilkadziesiąt KB), albo liczyć ją w wątku w tle i podmienić płynnie po starcie.
20. **Niespójność i tłumaczenia (i18n):** użytkownik wybiera język na stronie `01 Język` (Polski, English, Deutsch, Українська), ale reszta napisów w interfejsie instalatora (`ui.rs`, `pages.rs`, `theme.rs`, `desktop.rs`) jest zahardkodowana po polsku. Warto przygotować warstwę słowników/tłumaczeń, żeby zmiana języka realnie zmieniała język instalatora.
21. **Rozbicie `crates/installer/src/pages.rs` (1084 linie):** jeden duży plik odpowiada za 9 ekranów, walidację, podsumowanie i logikę instalacji — rozbicie go na osobne moduły (`pages/region.rs`, `pages/network.rs`, `pages/account.rs`, `pages/disk.rs`, `pages/apps.rs`, `pages/summary.rs`, `pages/install.rs`) znacząco ułatwi rozwój i recenzje.
22. **Automatyczne testy regresji wizualnej:** rozszerzenie `test/screenshots.sh` o pętlę po wszystkich 4 motywach (`CRYSTALOS_MOTYW`) oraz sprawdzenie minimalnych rozmiarów zrzutów (żeby nie przepuszczać pustych klatek ~4,7 KB) i ewentualny test na mniejszej rozdzielczości (`1024×768` / `1280×720`) pozwoliłoby natychmiast łapać takie błędy jak przepełnienie w `akwarium-08-podsumowanie.png`.
23. **Spójne skróty klawiaturowe i fokus:** `Alt+Left`/`Alt+Right` już działają, ale warto dodać `Enter` dla zatwierdzenia pól tekstowych (z jasnym wskazaniem domyślnego przycisku po zmianie motywu — `set_default_widget` już jest, ale warto przetestować na każdym ekranie) oraz poprawne opisy dostępności (`accessible::Property::Label`) dla przycisków nawigacji, ikony podglądu hasła i pól wyboru języka.

---

## Część C — Runda 2: zgłoszenie ze zrzutu + 35 kolejnych rzeczy do zmiany / dodania / ulepszenia

### Zgłoszenie użytkownika (podgląd ekranu logowania, strona `03 Konto`)
- **Pigułka „Stasiu / Tak przywita Cię ekran logowania”:**
  - napis „Tak przywita Cię ekran logowania” zawija się na **2 linie** (`Tak przywita Cię ekran` / `logowania`) zamiast zostać w jednej,
  - brakuje odstępu pionowego między pogrubionym `Stasiu` a podtytułem (litery niemal się stykają),
  - cały blok tekstowy jest zepchnięty w dół względem okrągłego awatara `S`,
  - brakuje równomiernego paddingu (napis `logowania` jest za blisko dolnej krawędzi pigułki).

### Kolejne 35 problemów, poprawek i możliwości ulepszenia

#### A. Błędy i zachowanie UI (znalezione w kodzie)
1. **Brak pola „Powtórz hasło” i wskaźnika siły dla hasła szyfrowania (`pages.rs` → `disk`):** literówka w haśle LUKS po włączeniu „Zaszyfruj dysk” trwale odetnie dostęp do danych.
2. **Synchroniczne `nmcli` w wątku GUI (`system.rs` → `output`, `pages.rs` → `network`):** `connect_map` i „Odśwież listę” blokują interfejs GTK na czas odpytywania Wi-Fi.
3. **Synchroniczne `lsblk` w wątku GUI (`system.rs` → `block_devices`):** na wolnych lub usypiających dyskach ekran `06 Dysk` potrafi chwilowo zamarznąć.
4. **Brak jawnego anulowania timera porad (`pages.rs` → `install`):** `timeout_add_local` zatrzymuje się dopiero po `Event::Exit`; przy powrocie z błędu i ponownym starcie warto mieć jednoznaczny `Cancel` / reset.
5. **Brak przycisków „Kopiuj log” / „Zapisz log” (`pages.rs` → `install`):** po błędzie instalacji log jest wyłącznie w `gtk::TextView`, bez wygodnego sposobu eksportu do zgłoszenia.
6. **Brak stanu „Łączenie…” i spinnera wewnątrz dialogu Wi-Fi (`pages.rs` → `connect_dialog`):** dialog natychmiast się zamyka po kliknięciu „Połącz”; przy błędnym haśle nie zachowuje contextu do szybkiej poprawki.
7. **Brak obsługi ukrytych sieci Wi-Fi (`pages.rs` → `network`):** lista pokazuje tylko rozgłaszane SSID (brak przycisku „Połącz z ukrytą siecią”).
8. **Resetowanie wybranych partycji po zamknięciu `gnome-disks` (`pages.rs` → `disk` → `reload`):** zamknięcie narzędzia dysków czyści `efi`, `boot`, `root`, `home` nawet jeśli partycje nie zniknęły.
9. **Brak przycisku „Odśwież dyski” (`pages.rs` → `disk`):** `connect_map` ma `mapped = Cell::new(false)`, więc po podłączeniu dysku/USB na żywo nie da się odświeżyć listy w trybie prostym.
10. **Pusta nazwa użytkownika dla pism spoza łacinki i brak fallbacku (`system.rs` → `username_from`):** brakuje transliteracji m.in. cyrylicy i części znaków diakrytycznych (`é`, `è`, `ç`, `č`, `ř`, `š`, `ž`) — np. `username_from("李")` zwraca `""`.
11. **Zbyt łagodna ocena bardzo krótkich haseł (`pages.rs` → `strength`):** 4-znakowe hasło typu `aA1!` dostaje ocenę `3` („Może być”). Warto nałożyć limit maksymalnej oceny dla haseł `< 8` znaków.
12. **Brak wskaźnika Caps Lock w polach haseł (`widgets.rs` → `secret`, `pages.rs` → `account`/`disk`):** łatwo wpisać niechcący błędne hasło z włączonym Caps Lockiem.
13. **Brak ikony podglądu („oka”) na polu „Powtórz hasło” (`pages.rs` → `account`):** `ui.password2` jest zwykłym `entry()` z `set_visibility(false)`, więc nie da się podejrzeć drugiego pola przy różnicy haseł.
14. **Brak walidacji na żywo dla `Nazwa do logowania` i `Nazwa komputera` (`pages.rs` → `account`):** spacja, wielka litera lub niedozwolony znak są wykrywane dopiero po kliknięciu „Dalej”.
15. **Brak wstępnego sprawdzenia `crystal-install-backend` przed stroną 8 (`pages.rs` → `install`):** istnienie i uprawnienia wykonywania backendu sprawdzane są dopiero po przejściu na ekran instalacji.
16. **Brak potwierdzenia przy zamykaniu okna w trakcie instalacji (`ui.rs`):** `Alt+F4` lub przycisk `×` w trakcie zapisywania dysku nie pyta o potwierdzenie.
17. **Brak obsługi `inhibit` (zapobieganie uśpieniu ekranu/komputera) na stronie `09 Instalacja`:** `gtk::Application::inhibit` (`IDLE | SUSPEND`) powinien chronić przed uśpieniem w połowie instalacji.

#### B. Sprzęt, bezpieczeństwo i przypadki brzegowe
18. **Wykrywanie baterii / ładowarki (`/sys/class/power_supply`):** brak ostrzeżenia „Podłącz laptopa do zasilacza” przed startem instalacji.
19. **Wykrywanie trybu UEFI vs Legacy BIOS (`/sys/firmware/efi`):** tryb ręczny zakłada partycję EFI, ale nie ostrzega przy starcie w trybie Legacy BIOS.
20. **Wykrywanie statusu Secure Boot:** brak informacji dla użytkownika, jak Secure Boot wpływa na sterowniki (np. NVIDIA).
21. **Brak sprawdzania pamięci RAM:** domyślny swap to sztywne `4 GB`, nawet na komputerach z bardzo małą ilością RAM (np. `2 GB`) lub dużą (`64 GB`).
22. **Brak ograniczenia `swap_gb` względem rozmiaru wybranego dysku (`pages.rs` → `disk`):** `SpinButton` pozwala ustawić `64 GB` nawet na mniejszym dysku, a `layout()` po cichu przycina wolne miejsce do `0 GB`.
23. **Brak ochrony przed wyborem tej samej partycji dla dwóch ról (`pages.rs` → `disk`):** w trybie ręcznym można ustawić tę samą partycję jako `/boot` i `System` (lub `EFI`) aż do późnej walidacji.
24. **Mieszanie jednostek `MiB` i `GB` (`system.rs` → `collect`):** kod dzieli bajty przez `1_048_576` (MiB), a UI opisuje pojemność jako `GB` (co tworzy pozorne rozbieżności względem etykiety dysku).
25. **Rozpoznawanie typów nośników dla `mmcblk` / eMMC (`system.rs` → `medium`):** karty SD i eMMC są błędnie oznaczane jako `"SSD"`.
26. **Bardziej szczegółowe nazwy istniejących systemów (`system.rs` → `contents`):** rozpoznawane są głównie `ntfs`/`BitLocker`/`ext4`, ale przydałaby się informacja np. o `Windows Boot Manager` czy wykrytych dystrybucjach z `os-release`.
27. **Diagnostyka błędu `sudo -n` w trybie `live` (`pages.rs` → `install`):** gdy `sudo` wymaga hasła lub brakuje reguły sudoers, użytkownik widzi wyłącznie ogólny błąd uruchomienia backendu.

#### C. Nowe funkcje i jakość projektu
28. **Pole wyszukiwania na stronie `07 Aplikacje`:** ułatwi szybkie znajdowanie programów po nazwie i opisie wraz ze wzrostem katalogu.
29. **Pole testowe klawiatury na stronie `01 Język`:** krótkie pole typu „Sprawdź znaki: ą ć ę ł ń ó ś ź ż” pozwoli od razu zweryfikować wybrany układ.
30. **Podgląd aktualnej godziny obok strefy czasowej (`01 Język`):** np. `Teraz: 22:15 (CET)` obok dropdownu `Europe/Warsaw`.
31. **Personalizacja awatara na stronie `03 Konto`:** kliknięcie kółka z literą mogłoby zmieniać kolor gradientu lub pozwalać wybrać ikonę (np. Aksela).
32. **Przełącznik „Mniej ruchu” (wyłączanie animacji tła i maskotki):** `Scena` respektuje już `is_gtk_enable_animations()`, ale w środowisku live użytkownik nie ma prostego przycisku w samym instalatorze.
33. **Zaokrąglenie i zabezpieczenie wymiarów w `skala.rs`:** `(width as f32 / s) as i32` przy ułamkowych skalach może zostawiać 1–2 px marginesu; warto też zabezpieczyć przypadek `width <= 0 || height <= 0`.
34. **Testy jednostkowe dla `pages.rs` (`strength`, `layout`, `toggle`):** `system.rs`, `skala.rs` i `theme.rs` mają testy, ale kluczowa logika haseł i partycjonowania jeszcze nie.
35. **Dokumentacja kontrastu i motywów (`crystal.css`, `aqua.css`, `win9x.css`, `xp.css`):** wspólny zestaw zmiennych/tokenów kolorów błędów, ostrzeżeń i akcentów ułatwi utrzymanie kontrastu WCAG i zapobiegnie sytuacjom typu słabo widoczny czerwony tekst na błękicie `xp`.
