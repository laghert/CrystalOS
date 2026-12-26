#!/usr/bin/bash
# Sprawdza auto-update na udawanych poleceniach: pomija wersję, która nie wystartowała.
set -euo pipefail
S=$(dirname "$(realpath "$0")")/../images/files/usr/libexec/crystalos/auto-update
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
mkdir "$T/bin"
# status zwraca obraz, a upgrade zapisuje się w dzienniku
cat >"$T/bin/rpm-ostree" <<F
#!/bin/sh
if [ "\$1" = status ]; then
    echo '{"deployments":[{"booted":true,"container-image-reference":"ostree-unverified-registry:ghcr.io/x/y:z"}]}'
else
    echo "\$@" >>"$T/upgrade.log"
fi
F
printf '#!/bin/sh\necho sha256:nowa\n' >"$T/bin/skopeo"
chmod +x "$T"/bin/*
export PATH=$T/bin:$PATH CRYSTALOS_STATE=$T

"$S"
[[ $(cat "$T/upgrade.log") == upgrade ]] || { echo "nie pobrano nowej wersji"; exit 1; }
rm "$T/upgrade.log"
echo sha256:nowa >"$T/bad-digests"
"$S" >/dev/null
[[ ! -f $T/upgrade.log ]] || { echo "pobrano zepsutą wersję"; exit 1; }
echo OK
