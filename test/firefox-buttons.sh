#!/usr/bin/env bash
# Styl przycisków Firefoksa: dopisywany raz, własne reguły użytkownika zostają.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
export HOME
HOME=$(mktemp -d)
trap 'rm -rf "$HOME"' EXIT
export CRYSTALOS_FIREFOX_CSS=$root/images/files/usr/share/crystalos/firefox-buttons.css
run=$root/images/files/usr/libexec/crystalos/firefox-buttons
fail() { echo "BŁĄD: $1" >&2; exit 1; }

"$run" || fail "bez Firefoksa skrypt ma nic nie robić"
p=$HOME/.var/app/org.mozilla.firefox/.mozilla/firefox/abc.default
q=$HOME/.mozilla/firefox/wlasny
mkdir -p "$p" "$q/chrome"
touch "$p/times.json" "$q/times.json"
echo '.titlebar-button { color: red; }' >"$q/chrome/userChrome.css"
"$run"
"$run"
[[ $(grep -c 'crystalos:przyciski' "$p/chrome/userChrome.css") == 1 ]] || fail "styl ma być raz"
[[ $(grep -c legacyUserProfile "$p/user.js") == 1 ]] || fail "ustawienie ma być raz"
[[ $(<"$q/chrome/userChrome.css") == '.titlebar-button { color: red; }' ]] || fail "własny styl zmieniony"
[[ ! -e $q/user.js ]] || fail "własny profil ruszony"
echo '#nav-bar { color: red; }' | cat - "$p/chrome/userChrome.css" >"$p/nowy"
mv "$p/nowy" "$p/chrome/userChrome.css"
"$run"
grep -q '#nav-bar' "$p/chrome/userChrome.css" || fail "cudza reguła zniknęła"
[[ $(grep -c 'crystalos:przyciski' "$p/chrome/userChrome.css") == 1 ]] || fail "styl zdublowany"
echo "firefox-buttons: OK"
