#!/usr/bin/bash
# needs-image.sh OD DO: wypisuje „false”, gdy między commitami zmieniły się tylko przypięte
# wersje programów z nakładki (te wychodzą paczkami, bez nowego obrazu). Inaczej „true”.
set -euo pipefail
from=$1 to=$2
files=$(git diff --name-only "$from" "$to" 2>/dev/null) || files=
if [[ $files != images/sources.lock ]]; then
    echo true
    exit 0
fi
overlay=$(paste -sd'|' images/build/overlay-apps)
# Zmienione wiersze bez nagłówków; zostaje coś spoza listy = potrzebny obraz.
if git diff -U0 "$from" "$to" -- images/sources.lock | grep -E '^[+-]' | grep -vE '^(\+\+\+|---) ' |
    grep -qvE "^[+-]($overlay)\|"; then
    echo true
else
    echo false
fi
