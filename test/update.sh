#!/usr/bin/bash
# Sprawdza auto-update na udawanych poleceniach: pomija wersję, która nie wystartowała.
set -euo pipefail
S=$(dirname "$(realpath "$0")")/../images/files/usr/libexec/crystalos/auto-update
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
mkdir "$T/bin"
cat >"$T/bin/rpm-ostree" <<'F'
#!/bin/sh
if [ "$1" != status ]; then
    echo "$@" >>"$CRYSTALOS_STATE/rpm-ostree.log"
    [ ! -f "$CRYSTALOS_STATE/conflict" ]
    exit
fi
layered='[]'
[ ! -f "$CRYSTALOS_STATE/layered" ] || layered='["htop"]'
echo "{\"deployments\":[{\"requested-packages\":$layered},{\"booted\":true,\"container-image-reference\":\"ostree-unverified-registry:ghcr.io/x/y:z\"}]}"
F
printf '#!/bin/sh\necho sha256:nowa\n' >"$T/bin/skopeo"
# shellcheck disable=SC2016 # $T rozwija się przy tworzeniu, "$@" w udawanym poleceniu
printf '#!/bin/sh\necho "$@" >>"%s/bootc.log"\n' "$T" >"$T/bin/bootc"
chmod +x "$T"/bin/*
export PATH=$T/bin:$PATH CRYSTALOS_STATE=$T

"$S"
[[ $(cat "$T/bootc.log") == upgrade ]] || { echo "nie pobrano nowej wersji"; exit 1; }
rm "$T/bootc.log"
echo sha256:nowa >"$T/bad-digests"
"$S" >/dev/null
[[ ! -f $T/bootc.log ]] || { echo "pobrano zepsutą wersję"; exit 1; }
# Z doinstalowanym pakietem „bootc” odmawia, więc aktualizuje „rpm-ostree”.
rm "$T/bad-digests"
touch "$T/layered"
"$S" >/dev/null
[[ $(cat "$T/rpm-ostree.log") == upgrade && ! -f $T/bootc.log ]] || { echo "pakiety lokalne: zła droga aktualizacji"; exit 1; }
# Konflikt pakietu: zostaje ślad dla powiadomienia i Quartz, nic nie jest usuwane samo.
touch "$T/conflict"
"$S" >/dev/null && { echo "konflikt przeszedł bez błędu"; exit 1; }
[[ $(cat "$T/update-blocked") == htop ]] || { echo "brak informacji o blokadzie"; exit 1; }
rm "$T/conflict" "$T/rpm-ostree.log"
"$(dirname "$S")/system-action" upgrade-clean
[[ $(cat "$T/rpm-ostree.log") == "upgrade --uninstall=htop" ]] || { echo "złe usuwanie pakietów"; exit 1; }
"$S" >/dev/null
[[ ! -f $T/update-blocked ]] || { echo "blokada została po udanej aktualizacji"; exit 1; }
echo OK
