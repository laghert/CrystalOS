# Audyt CrystalOS i CrystalDE: droga do poziomu Linux Mint

29.12.2026. Kod: `origin/main` CrystalOS i przypięty w nim CrystalDE (`1b1e6a0`).
Na żywo: obraz z 26.12 i ISO z audytu instalatora w maszynie wirtualnej **bez GPU** (1280×800),
dysk w trybie `-snapshot`, więc nic się w nim nie zmieniło.

Oznaczenia: **[zmierzone]** widziałem w VM, **[kod]** wynika z kodu, **[hipoteza]** do sprawdzenia.
Nakład: S do pół dnia, M 1–3 dni, L tydzień lub więcej (szacunek dla pracy ręcznej).

## W skrócie: co najpierw

1. Pamięć `crystal-session` (największy zysk w RAM).
2. Wyszukiwarka, która nie pokazuje bzdur (największy zysk w odczuciu jakości).
3. Jeden kreator po instalacji i przeglądarka od razu w systemie.
4. Jeden język wyglądu: LStore, Ustawienia, instalator, Quartz.

---

## 1. Optymalizacyjne

### Gdzie dziś jest pamięć [zmierzone]

`free`: **1672 MB** zajęte z 5902 MB (po kreatorze i otwarciu terminala).

| Proces | RSS |
|---|---|
| `crystal-session` | 742 MB po chwili używania, ok. 500 MB zaraz po starcie |
| `lterm` | 262 MB |
| `llwm` | 187 MB |
| `kdeconnectd` | 58 MB |
| `firewalld` | 55 MB |
| `XDGPortaLL` | 51 MB |

RSS liczy też pamięć współdzieloną, więc wierszy nie należy sumować.

Test A/B po restarcie samej sesji:

| Rysowanie GTK | `crystal-session` | cały system |
|---|---|---|
| domyślne (Vulkan programowy) | 501 MB | 1471 MB |
| `GSK_RENDERER=cairo` | 131 MB | 1193 MB |

**Ważne zastrzeżenie:** to wynik bez GPU. Na prawdziwej karcie bufory leżą gdzie indziej i zysk
będzie prawdopodobnie mniejszy. Zanim cokolwiek zmienisz dla wszystkich, zmierz na sprzęcie.

### Do zrobienia

| # | Co | Zysk | Nakład |
|---|---|---|---|
| O1 | Wykryć brak GPU (VM, stary sprzęt) i ustawić `GSK_RENDERER=cairo` w `crystalos-render.sh`. Sprawdzić płynność i efekty szkła. | ok. 280 MB w VM [zmierzone] | S |
| O2 | Zmierzyć to samo na prawdziwym komputerze (`vulkan`, `gl`, `cairo`), osobno dla sesji, LTerm i LFiles. | decyduje o O1 | S |
| O3 | Sterta `crystal-session`: 415 MB w `[heap]`, wzrost z 500 do 742 MB po otwarciu kilku okien. Przejść `heaptrack`, sprawdzić, czy miniatury, podglądy z docka i tapety są zwalniane. | możliwy wyciek [hipoteza] | M |
| O4 | Budować ciężkie okna (launcher, wyszukiwarka, centrum powiadomień, emoji, schowek) dopiero przy pierwszym otwarciu i niszczyć po czasie bezczynności. `main.rs` inicjuje dziś wszystkie moduły na starcie [kod]. | [hipoteza] | M |
| O5 | `kdeconnectd` uruchamiać dopiero po włączeniu „Telefonu” w Ustawieniach. | ok. 30–55 MB | S |
| O6 | `ModemManager` włączać tylko, gdy jest modem. | ok. 10 MB | S |
| O7 | `firewalld` zostawić. 55 MB to cena zapory; Mint ma ją domyślnie wyłączoną, nie warto go w tym gonić. | – | – |
| O8 | Rozmiar obrazu: sprawdzić, czy potrzebne są `tesseract`, `orca`, `kvantum`, `qt6ct` i zależności Qt od KDE Connect. | dysk i czas aktualizacji, nie RAM | M |
| O9 | Dodać do `test/measure.sh` sumę PSS per proces w sesji użytkownika i próg w CI, żeby regresje było widać. | pilnowanie wyniku | S |

**Realny cel:** 1,1–1,2 GB w VM. Dla porównania jeden test podaje dla Mint 22.3 Cinnamon
[ok. 1001 MB](https://computingforgeeks.com/linux-mint-system-requirements/) (pojedyncze źródło,
inna metoda). Minimum Minta to 2 GB, zalecane 4 GB.

---

## 2. Wyglądowe

### Skąd bierze się wrażenie „AI-slop” [zmierzone na zrzutach]

To nie jeden element, tylko kilka języków wyglądu naraz:

| # | Gdzie | Co razi | Poprawka | Nakład |
|---|---|---|---|---|
| W1 | **LStore** | Fioletowo-różowe gradienty, fioletowe tło, baner „Jeden sklep, wszystkie źródła”, pod nim drugi wielki baner. Wygląda jak inna firma niż reszta systemu. | Tło i akcent z `calcite`, bez gradientów na przyciskach, baner sloganowy usunąć, karuzelę zmniejszyć. | M |
| W2 | **Instalator** | Na każdym ekranie nagłówek z gradientem niebiesko-fioletowym; kolorowe kafelki-ikony przy każdej etykiecie; ramka w ramce (Konto, Sieć). | Zwykły tytuł bez tła; kolor tylko dla zaznaczenia; pola bez osobnych kart. | M |
| W3 | **Ustawienia → Start** | Wielka grafika z renderem kryształów i napisem na niej; osiem różnych kolorów ikon w pasku bocznym. | Mały wiersz z nazwą komputera i miniaturą prawdziwej tapety; ikony jednokolorowe. | S |
| W4 | **Aksel** | Sam w sobie dobry, ale mówi na każdym ekranie, a obok stoi logo w innym stylu. | Zostawić na powitaniu, instalacji i błędach; bez dymków gdzie indziej. | S |
| W5 | **Kropki okien jak w macOS**, dock z lupą, „Dynamiczna wyspa” | Czytane jako kopia Apple. | Decyzja o tożsamości: albo świadomie to zostaje, albo własne przyciski po prawej i zwykły pasek domyślnie. Mint stawia na układ znany z Windows. | M |
| W6 | **Ikony** | WhiteSur (styl macOS) obok własnych ikon L*, Aksela i ikon GNOME. | Jeden zestaw dla aplikacji systemowych, w jednym kształcie. | M |
| W7 | **Teksty** | Slogany i obietnice („Jeden sklep…”, „pulpit będzie Twój”, „Pomogę Ci się rozgościć”). | Krótkie nazwy czynności, bez marketingu. | S |

Zasada dla całości: **jeden akcent, zero dekoracyjnych gradientów, płaskie powierzchnie,
szkło tylko na panelu, docku i menu.** Warto ją spisać w `calcite` i egzekwować we wszystkich
aplikacjach (dziś `crates/ui` i instalator mają własne style [kod]).

---

## 3. UX-owe

### Błędy zauważone podczas testu

| # | Co | Poprawka | Nakład |
|---|---|---|---|
| U1 | Wpisanie **„fire”** w wyszukiwarkę daje Quartz, LFiles, LVideos, LStore, Dyski… [zmierzone]. Dopasowanie rozmyte trafia po pojedynczych literach w słowach kluczowych. | Próg wyniku; najpierw początek nazwy; gdy programu nie ma, „Zainstaluj Firefoksa”. | S–M |
| U2 | **Autostart odpala się ponownie przy każdym restarcie powłoki**: po trzech restartach były trzy okna pierwszego startu [zmierzone]. | Nie uruchamiać przy `CRYSTAL_RECOVERED`; `crystal-firstboot` jako jedna instancja. | S |
| U3 | Kliknięcie **daty** na środku paska otwiera licznik „Skupienie 00:00”, nie kalendarz [zmierzone]. | Data i godzina w jednym miejscu, kliknięcie = kalendarz z powiadomieniami. | S |
| U4 | „Jasność: Brak odpowiedzi” i „Bluetooth …” bez sprzętu [zmierzone]. | Ukryć kafelek albo napisać „Brak urządzenia”. | S |
| U5 | Na pasku „Ustawienia Cry…” i tytuł „FirstBoot” [zmierzone]. | Nazwy „Ustawienia”; `StartupWMClass` i nazwa dla pierwszego startu. | S |

### Braki względem Minta

| # | Co | Mint | U nas | Nakład |
|---|---|---|---|---|
| U6 | **Jedno powitanie** | [jeden ekran „Pierwsze kroki”](https://itsfoss.com/linux-mint-basic-settings) | kreator CrystalDE (6 kroków), potem drugie okno „Zostało kilka rzeczy do pobrania” | M |
| U7 | **Przeglądarka od razu** | jest | trzeba ją dopiero pobrać | M: w obrazie albo pobierana w instalatorze |
| U8 | **Menu aplikacji** | pełne menu z kategoriami | mały dymek z 6 ikonami i miniaturami pulpitów | M: siatka wszystkich programów po otwarciu |
| U9 | **Kopie i przywracanie** | Timeshift z oknem | migawki katalogu domowego i cofanie systemu są, przywracanie plików w Quartz już w `main` | S: dopilnować, żeby było łatwo znaleźć |
| U10 | **Drukarki i skanery** | działa od razu | w Ustawieniach jest strona drukarek; samego drukowania i skanowania nie sprawdzałem | M |
| U11 | **Sterowniki** | osobne narzędzie | wybór w instalatorze i podgląd w Quartz; brak „doinstaluj NVIDIA” po fakcie (nie sprawdzałem w `main`) | M |

### Uproszczenia dla początkującego

| # | Co | Nakład |
|---|---|---|
| U12 | Nazwy: LStore, lpm, Amethyst, Quartz, LFiles, LTerm. Początkujący szuka „Sklep”, „Pliki”, „Aktualizacje”. Dać nazwy opisowe w menu, markę w „O programie”. | S |
| U13 | **Amethyst wchłonąć do sklepu**: dwuklik w plik otwiera okno instalacji, bez osobnej aplikacji w menu. | M |
| U14 | Pokazywać ludzki język: nie „ostree-unverified-registry:ghcr.io/…” w Quartz, nie „Szkło / HDR”, nie „tint_alpha”, nie wartość „1” przy kryciu. | S |
| U15 | Kreator: dodać układ klawiatury i sieć tylko gdy brakuje; usunąć „HDR” i suwak krycia. Trzy kroki zamiast sześciu. | S |
| U16 | Instalator przy 1280×800: ekran Konto wymaga przewijania, gdy pojawi się błąd; „Funkcje zaawansowane” na ekranie dysku wisi między dwiema kartami [zmierzone]. | S |
| U17 | Instalator pokazuje GNOME, KDE i XFCE jako „Wkrótce”. Do czasu ich gotowości ukryć cały krok albo zostawić sam podgląd. | S |

### Sprawdzanie podpisu obrazu

CI **już podpisuje** obrazy (cosign bez klucza), ale komputer tego podpisu nie sprawdza:
obraz jest pobierany jako `ostree-unverified-registry`. `policy.json` nie umie sprawdzić podpisu
bez klucza z GitHub Actions, więc potrzebna jest para kluczy (`COSIGN_PRIVATE_KEY` w sekretach
repozytorium, klucz publiczny w obrazie). To musi zrobić właściciel repozytorium. (M)

**Poprawka:** pierwsza wersja audytu błędnie mówiła, że obrazy nie są podpisywane, i opisywała
stary wygląd LStore (W1): nowy sklep wszedł do `main` po zbudowaniu testowanego obrazu.

---

## Proponowana kolejność

| Etap | Zadania | Efekt |
|---|---|---|
| 1. Szybkie poprawki | U1–U5, U14, O1–O2, W3, W7 | mniej błędów, mniej RAM w VM |
| 2. Jeden wygląd | W1, W2, W6, decyzja o W5 | koniec wrażenia sklejki |
| 3. Pierwsza godzina | U6, U7, U8, U15, U13 | poziom Minta dla nowego użytkownika |
| 4. Głębiej | O3, O4, O8, U10, U11, podpisy | wydajność i zaufanie |

## Czego nie sprawdziłem

- Prawdziwego sprzętu: GPU, Wi-Fi, dźwięk, usypianie, drukarki, skalowanie.
- Najnowszego obrazu z `main` (testowany jest z 26.12). W przypiętym dziś kodzie sprawdziłem
  tylko U2 (brak zabezpieczenia autostartu) i mechanizm dopasowania z U1.
- Jasnego motywu, układu „Windows”, wariantów GNOME/KDE/XFCE/NVIDIA.
- Kodu LStore, LFiles, LTerm, LVideos, Amethyst, lpm, llwm i XDGPortaLL: oceniałem je po działaniu
  i po skryptach budujących, nie czytałem ich źródeł.
