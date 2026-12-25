#!/usr/bin/env bash
# Skrót do sterowania maszyną testową: drive.sh click X Y | type TEKST | key ... | shot
set -euo pipefail
W=${CRYSTALOS_VM_DIR:-$HOME/.cache/crystalos-vm}
q() { python3 -I "$(dirname "$0")/qmp.py" "$W/target.qmp" "$@"; }
case $1 in
    click) q click "$2" "$3" 1280 800; sleep 1.2 ;;
    shot) q shot "$W/shot.png" ${2:+"$2"} ;;
    *) q "$@"; sleep 0.5 ;;
esac
