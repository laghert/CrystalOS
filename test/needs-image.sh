#!/usr/bin/bash
# Sprawdza, kiedy zmiana wymaga nowego obrazu systemu.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
cd "$T"
git init -q .
git config user.email test@localhost
git config user.name test
mkdir -p images/build
printf 'lpm\nLTerm\n' >images/build/overlay-apps
printf 'CrystalDE|u|1\nlpm|u|1\n' >images/sources.lock
git add -A && git commit -qm start

check() { # oczekiwany wynik, opis
    git add -A && git commit -qm "$2"
    [[ $("$ROOT/images/build/needs-image.sh" HEAD~1 HEAD) == "$1" ]] || { echo "BŁĄD: $2" >&2; exit 1; }
}
sed -i 's/^lpm|u|1/lpm|u|2/' images/sources.lock
check false "sam program z nakładki"
sed -i 's/^CrystalDE|u|1/CrystalDE|u|2/' images/sources.lock
check true "pulpit"
sed -i 's/|2$/|3/' images/sources.lock
check true "pulpit razem z programem"
sed -i 's/^lpm|u|3/lpm|u|4/' images/sources.lock
echo x >images/Containerfile
check true "program i inny plik"
[[ $("$ROOT/images/build/needs-image.sh" 0000000000000000000000000000000000000000 HEAD) == true ]] || { echo "BŁĄD: nieznany commit" >&2; exit 1; }
echo "needs-image: OK"
