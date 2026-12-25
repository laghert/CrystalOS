#!/usr/bin/bash
# Test zdrowia oblany: zostaw ślad w /var, który przetrwa powrót do poprzedniej wersji.
mkdir -p /var/lib/crystalos
echo "Wersja uruchomiona $(date '+%d.%m.%Y %H:%M') nie przeszła testu po starcie." >/var/lib/crystalos/last-failure
