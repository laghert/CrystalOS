#!/usr/bin/bash
# Sprawdza aktualizację (automat i Quartz) na udawanych poleceniach: pomija wersję, która nie wystartowała.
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
ref=ostree-unverified-registry:ghcr.io/x/y:z
[ ! -f "$CRYSTALOS_STATE/local" ] || ref=ostree-unverified-image:containers-storage:x
echo "{\"deployments\":[{\"requested-packages\":$layered},{\"booted\":true,\"timestamp\":1800000000,\"container-image-reference\":\"$ref\"}]}"
F
cat >"$T/bin/skopeo" <<'F'
#!/bin/sh
case "$*" in
*Created*) if [ -f "$CRYSTALOS_STATE/older" ]; then echo "2020-01-01 00:00:00 +0000 UTC"; else echo "2030-01-01 00:00:00 +0000 UTC"; fi ;;
*) echo sha256:nowa ;;
esac
F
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

# Quartz: ta sama ochrona, a zepsuta wersja kończy się kodem 3 i niczego nie usuwa.
Q=$(dirname "$S")/system-action
echo sha256:nowa >"$T/bad-digests"
rm -f "$T/rpm-ostree.log" "$T/bootc.log"
for verb in upgrade upgrade-clean; do
    code=0
    "$Q" $verb >/dev/null || code=$?
    [[ $code == 3 ]] || { echo "Quartz $verb: zły kod $code przy zepsutej wersji"; exit 1; }
done
[[ ! -f $T/rpm-ostree.log && ! -f $T/bootc.log ]] || { echo "Quartz pobrał zepsutą wersję"; exit 1; }
rm "$T/bad-digests" "$T/layered"
"$Q" upgrade
[[ $(cat "$T/bootc.log") == upgrade ]] || { echo "Quartz nie pobrał nowej wersji"; exit 1; }
# Obraz lokalny: automat go nie rusza, a ręczna aktualizacja działa.
rm "$T/bootc.log"
touch "$T/local"
"$S"
[[ ! -f $T/bootc.log ]] || { echo "automat ruszył obraz lokalny"; exit 1; }
"$Q" upgrade
[[ $(cat "$T/bootc.log") == upgrade ]] || { echo "Quartz nie zaktualizował obrazu lokalnego"; exit 1; }
# Opublikowany obraz starszy od zainstalowanego (system z płyty): niczego nie cofamy.
rm "$T/bootc.log" "$T/local"
touch "$T/older"
"$S" >/dev/null
"$Q" upgrade >/dev/null
[[ ! -f $T/bootc.log ]] || { echo "cofnięto system do starszej wersji"; exit 1; }
echo OK
