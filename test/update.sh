#!/usr/bin/bash
# Sprawdza auto-update na udawanych poleceniach: pomija wersję, która nie wystartowała.
set -euo pipefail
S=$(dirname "$(realpath "$0")")/../images/files/usr/libexec/crystalos/auto-update
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
mkdir "$T/bin"
cat >"$T/bin/rpm-ostree" <<'F'
#!/bin/sh
echo '{"deployments":[{"booted":true,"container-image-reference":"ostree-unverified-registry:ghcr.io/x/y:z"}]}'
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
echo OK
