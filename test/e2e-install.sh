#!/usr/bin/env bash
# Przechodzi instalator w maszynie testowej (ekran 1280x800), głównie klawiaturą: konto ola/krysztal1,
# domyślny pulpit i aplikacje, cały dysk. Zatrzymuje się po starcie instalacji.
# Użycie: e2e-install.sh [HASŁO_LUKS]
set -euo pipefail
d() { "$(dirname "$0")/drive.sh" "$@"; }
next() { d key alt+right; sleep 0.5; }
next                # język
next                # sieć
d type Ola          # imię; nazwa konta wypełnia się sama
d key tab tab; d type krysztal1
d key tab tab; d type krysztal1
next
next                # pulpit
next                # sterowniki
sleep 1
if [[ -n ${1:-} ]]; then
    d click 1083 408
    d click 860 463; d type "$1"
fi
next                # dysk
next                # aplikacje
d key spc           # potwierdzenie
[[ -n ${E2E_STOP:-} ]] || next
