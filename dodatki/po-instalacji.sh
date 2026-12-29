#!/usr/bin/bash
# Dodatki dla początkujących na już zainstalowanym CrystalOS, bez nowego obrazu.
# Zwykłe nazwy programów, hasła z Windowsa w wyszukiwarce, brakujące programy i strona pomocy.
# Uruchom jako zwykły użytkownik (bez sudo). Cofnięcie nazw i pomocy: po-instalacji.sh --cofnij
set -euo pipefail

data=${XDG_DATA_HOME:-$HOME/.local/share}
apps=$data/applications
help_page=$data/crystalos/pomoc.html
mark='X-CrystalOS-Dodatki=1'
read -r -a system_dirs <<<"${CRYSTALOS_APP_DIRS:-/var/lib/flatpak/exports/share/applications /usr/share/applications}"

[[ $EUID -ne 0 ]] || { echo "Uruchom bez sudo." >&2; exit 1; }

# Usuwa tylko pliki, które sam utworzył.
if [[ ${1:-} == --cofnij ]]; then
    for f in "$apps"/*.desktop; do
        [[ -f $f ]] && grep -qx "$mark" "$f" && rm -- "$f"
    done
    rm -f -- "$help_page"
    echo "Cofnięte. Doinstalowane programy zostają (usuniesz je w Sklepie)."
    exit 0
fi

flatpaks=(
    io.missioncenter.MissionCenter org.gnome.Calendar org.gnome.Snapshot
    org.gnome.SimpleScan org.gnome.FileRoller io.bassi.Amberol
)
if [[ ${1:-} != --bez-programow ]]; then
    flatpak remote-add --system --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo &&
        flatpak install --system --noninteractive --or-update flathub "${flatpaks[@]}" ||
        echo "Nie udało się pobrać programów (internet?). Uruchom skrypt ponownie." >&2
fi

# name PLIK "Polska nazwa (pusta = bez zmiany)" "hasła;po;średniku;"
name() {
    local file=$1 pl=$2 words=$3 source= dir
    for dir in "${system_dirs[@]}"; do
        [[ -f $dir/$file ]] && { source=$dir/$file; break; }
    done
    [[ -n $source ]] || return 0
    # Własnego wpisu użytkownika nie ruszamy.
    if [[ -f $apps/$file ]] && ! grep -qx "$mark" "$apps/$file"; then
        echo "Pomijam $file: masz już własny wpis."
        return 0
    fi
    awk -v pl="$pl" -v words="$words" -v mark="$mark" '
        function list(s) { if (s != "" && s !~ /;$/) s = s ";"; return s }
        function finish() {
            if (pl != "") print "Name[pl]=" pl
            else if (old_name != "") print "Name[pl]=" old_name
            print "Keywords=" list(en) words
            print "Keywords[pl]=" list(plk != "" ? plk : en) words
            print mark
            done = 1
        }
        /^\[/ { if (main && !done) finish(); main = ($0 == "[Desktop Entry]") }
        main && /^Name\[pl\]=/ { old_name = substr($0, index($0, "=") + 1); next }
        main && /^Keywords=/ { en = substr($0, index($0, "=") + 1); next }
        main && /^Keywords\[pl\]=/ { plk = substr($0, index($0, "=") + 1); next }
        main && $0 == mark { next }
        { print }
        END { if (main && !done) finish() }
    ' "$source" >"$apps/$file"
}

mkdir -p "$apps" "$(dirname "$help_page")"
name lstore.desktop "Sklep" "sklep;programy;aplikacje;instaluj;pobierz;microsoft store;"
name dev.crystalde.LFiles.desktop "Pliki" "pliki;foldery;eksplorator;mój komputer;explorer;"
name lterm.desktop "Terminal" "konsola;wiersz polecenia;cmd;powershell;"
name dev.crystalde.LVideos.desktop "Filmy" "filmy;wideo;odtwarzacz;"
name dev.crystalde.Amethyst.desktop "Instalator programów" "instalator;exe;msi;deb;rpm;setup;"
name dev.crystalos.Quartz.desktop "Naprawa i aktualizacje" "naprawa;aktualizacje;windows update;przywracanie;kopia;sterowniki;"
name dev.crystalde.Settings.desktop "Ustawienia" "panel sterowania;control panel;opcje;konfiguracja;"
name dev.crystalde.Calculator.desktop "Kalkulator" "kalkulator;liczydło;"
name io.missioncenter.MissionCenter.desktop "Menedżer zadań" "menedżer zadań;task manager;procesy;pamięć;"
name org.gnome.TextEditor.desktop "" "notatnik;notepad;tekst;"
name org.gnome.Loupe.desktop "" "zdjęcia;obrazy;fotografie;"
name org.gnome.DiskUtility.desktop "" "dyski;partycje;pendrive;formatowanie;"
name org.gnome.FileRoller.desktop "" "zip;rar;7zip;winrar;rozpakuj;"
name org.libreoffice.LibreOffice.writer.desktop "" "word;dokument;"
name org.libreoffice.LibreOffice.calc.desktop "" "excel;arkusz;"
name org.libreoffice.LibreOffice.impress.desktop "" "powerpoint;prezentacja;"

cat >"$help_page" <<'HTML'
<!DOCTYPE html>
<html lang="pl"><meta charset="utf-8"><meta name="viewport" content="width=device-width">
<title>Pomoc CrystalOS</title>
<style>:root{color-scheme:light dark}body{font:16px/1.6 system-ui,sans-serif;max-width:40rem;margin:2rem auto;padding:0 1rem}summary{font-weight:600;cursor:pointer;padding:.4rem 0}</style>
<h1>Pomoc</h1>
<p>Klawisz <b>Super</b> to ten z logo Windows. <b>Super + Spacja</b> otwiera wyszukiwarkę, <b>Super + D</b> wszystkie programy.</p>
<details><summary>Nie mam dźwięku</summary>Naciśnij Super + Q i sprawdź głośność. Potem w Ustawieniach, w części o dźwięku, wybierz właściwe głośniki lub słuchawki.</details>
<details><summary>Nie działa internet</summary>Naciśnij Super + Q i sprawdź, czy Wi-Fi jest włączone i wybrana jest Twoja sieć.</details>
<details><summary>Jak zrobić zrzut ekranu?</summary>Super + Shift + S.</details>
<details><summary>Jak zainstalować program?</summary>Otwórz <b>Sklep</b>. Pliki pobrane z internetu (.exe, .deb, .rpm) otwórz dwuklikiem.</details>
<details><summary>Coś się zepsuło po aktualizacji</summary>Otwórz <b>Naprawa i aktualizacje</b> i wybierz „Wróć do poprzedniej wersji”.</details>
<details><summary>Skasowałem plik</summary>Zajrzyj do kosza w Plikach. Jeśli go tam nie ma, w <b>Naprawie</b> wybierz „Przywróć pliki”.</details>
<details><summary>Program się zawiesił</summary>Otwórz <b>Menedżer zadań</b> i zakończ go.</details>
</html>
HTML
cat >"$apps/dev.crystalos.Pomoc.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Help
Name[pl]=Pomoc
Keywords=pomoc;help;jak;problem;dźwięk;internet;zrzut ekranu;
Icon=help-browser
Exec=xdg-open "$help_page"
$mark
DESKTOP
echo "Gotowe. Wyloguj się i zaloguj ponownie, żeby zobaczyć nowe nazwy."
