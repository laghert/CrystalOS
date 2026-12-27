#!/usr/bin/bash
# Sprawdza, że ekran logowania dostaje układ klawiatury z /etc/vconsole.conf.
set -euo pipefail
S=$(dirname "$(realpath "$0")")/../images/files/usr/libexec/crystalos/greeter
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
# shellcheck disable=SC2016 # zmienne rozwija udawany kompozytor
printf '#!/bin/sh\necho "${XKB_DEFAULT_LAYOUT:-brak} ${XKB_DEFAULT_OPTIONS:-brak} $2"\n' >"$T/llwm"
chmod +x "$T/llwm"
export PATH=$T:$PATH CRYSTALOS_VCONSOLE=$T/vconsole.conf
unset XKB_DEFAULT_LAYOUT XKB_DEFAULT_OPTIONS
[[ $("$S") == "brak brak /usr/share/crystalos/greeter.ini" ]] || { echo "bez pliku: zły wynik"; exit 1; }
printf 'KEYMAP=us\nXKBLAYOUT=us,ua\nXKBOPTIONS=grp:alt_shift_toggle\n' >"$T/vconsole.conf"
[[ $("$S") == "us,ua grp:alt_shift_toggle /usr/share/crystalos/greeter.ini" ]] || { echo "układ nie dotarł"; exit 1; }
echo OK
