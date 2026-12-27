#!/usr/bin/bash
# Sprawdza apps-update na udawanym curl i systemd-sysext.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
mkdir -p "$T/bin" "$T/versions" "$T/rel"
export CRYSTALOS_EXT=$T/extensions/crystalos-apps CRYSTALOS_VERSIONS=$T/versions FAKE=$T PATH="$T/bin:$PATH"

cat >"$T/bin/curl" <<'CURL'
#!/usr/bin/bash
url=${!#}
while (($#)); do [[ $1 == -o ]] && out=$2; shift; done
if [[ $url == */latest ]]; then
    printf 'https://github.com/x/lpm/releases/tag/v%s' "$(cat "$FAKE/latest")"
else
    cp "$FAKE/rel/${url##*/}" "$out"
fi
CURL
printf '#!/usr/bin/bash\n' >"$T/bin/systemd-sysext"
printf '#!/usr/bin/bash\n' >"$T/bin/chcon"
chmod +x "$T/bin/"*

run() { "$ROOT/images/files/usr/libexec/crystalos/apps-update" "$@"; }
fail() { echo "BŁĄD: $1" >&2; exit 1; }
release() {
    echo "$1" >"$T/latest"
    echo "program $1" >"$T/rel/lpm"
    (cd "$T/rel" && sha256sum lpm >lpm.sha256)
}

echo 0.1.0 >"$T/versions/lpm"
release 0.1.0
run >/dev/null
[[ ! -e $CRYSTALOS_EXT ]] || fail "nakładka mimo tej samej wersji"

release 0.1.10
run >/dev/null
[[ $(cat "$CRYSTALOS_EXT/usr/bin/lpm") == "program 0.1.10" ]] || fail "brak nowszej wersji"

release 0.2.0
echo podmiana >"$T/rel/lpm"
! run >/dev/null 2>&1 || fail "przyjęta zła suma"
[[ $(cat "$CRYSTALOS_EXT/version") == 0.1.10 ]] || fail "zła suma zepsuła nakładkę"

run --prune
[[ -e $CRYSTALOS_EXT ]] || fail "sprzątanie usunęło nowszą nakładkę"
echo 0.1.10 >"$T/versions/lpm"
run --prune
[[ ! -e $CRYSTALOS_EXT ]] || fail "nakładka nie ustąpiła obrazowi"
echo "apps-update: OK"
