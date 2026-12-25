#!/usr/bin/bash
# Sprawdza /usr/libexec/crystalos/session na udawanej sesji.
set -euo pipefail
S=$(dirname "$(realpath "$0")")/../images/files/usr/libexec/crystalos/session
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
export HOME=$T XDG_CONFIG_HOME=$T/config XDG_STATE_HOME=$T/state
mkdir -p "$T/config/crystalde"
echo zepsute >"$T/config/crystalde/wayfire.ini"
# shellcheck disable=SC2016 # zmienne rozwija dopiero udawana sesja
printf '#!/bin/sh\necho "safe=${CRYSTAL_SAFE_MODE:-0}" >>"%s/log"\nexit ${CODE:-0}\n' "$T" >"$T/fake"
chmod +x "$T/fake"
export CRYSTALOS_SESSION_COMMAND=$T/fake

CODE=1 "$S" && exit 1
CODE=1 "$S" && exit 1
[[ -f $T/config/crystalde/wayfire.ini ]] || { echo "ustawienia ruszone za wcześnie"; exit 1; }
CODE=0 "$S"
if [[ -d $T/config/crystalde ]] || [[ $(cat "$T"/config/crystalde.zepsute-*/wayfire.ini) != zepsute ]]; then
    echo "brak kopii ustawień"; exit 1
fi
[[ $(tail -1 "$T/log") == safe=1 && ! -f $T/state/crystalos/session-failures ]] || { echo "zły tryb awaryjny"; exit 1; }
# Udana sesja zeruje licznik.
CODE=1 "$S" && exit 1
CODE=0 "$S"
CODE=1 "$S" && exit 1
[[ $(cat "$T/state/crystalos/session-failures") == 1 ]] || { echo "licznik nie wyzerowany"; exit 1; }
echo OK
