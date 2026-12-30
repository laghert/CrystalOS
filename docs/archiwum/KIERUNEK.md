# Kierunek CrystalOS

Spisane 29.12.2026 na podstawie uwag właściciela projektu.

## Założenia

- ISO instalacyjne to netinstall: większość systemu pobiera z internetu.
- System jest dla początkujących.
- Po instalacji wszystko ma działać samo. Żadnych skryptów poinstalacyjnych ani ręcznych kroków.

## Co z tego wynika (propozycja)

- Poprawki trafiają do obrazu systemu (`ghcr.io/laghert/crystalos`), który instalator pobiera.
  Poprawka w systemie nie wymaga wtedy nowego ISO, tylko nowego obrazu.
- Nowe ISO jest potrzebne po zmianach w instalatorze.

## Proponowana kolejność

1. Zrobione na gałęzi: nazwy i hasła z Windowsa są częścią systemu, skrypt po instalacji usunięty.
2. Zebrać poprawki w `main`, żeby CI zbudowało i opublikowało obraz.
3. Przejść jedną pełną instalację z wydaniowego ISO i obejrzeć system.
4. Przeglądarka i podstawowe programy gotowe po pierwszym uruchomieniu.
5. Jedne „Pierwsze kroki”, potem spójny wygląd.
