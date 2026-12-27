#!/usr/bin/bash
# Sprawdza apps-update na udawanym curl i systemd-sysext.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
mkdir -p "$T/bin" "$T/apps" "$T/rel"
export CRYSTALOS_EXT=$T/extensions/crystalos-apps CRYSTALOS_APPS=$T/apps FAKE=$T PATH="$T/bin:$PATH"

cat >"$T/bin/curl" <<'CURL'
#!/usr/bin/bash
url=${!#}
while (($#)); do [[ $1 == -o ]] && out=$2; shift; done
cp "$FAKE/rel/${url##*/}" "$out"
CURL
printf '#!/usr/bin/bash\n' >"$T/bin/systemd-sysext"
printf '#!/usr/bin/bash\n' >"$T/bin/chcon"
chmod +x "$T/bin/"*

run() { "$ROOT/images/files/usr/libexec/crystalos/apps-update" "$@"; }
fail() { echo "BŁĄD: $1" >&2; exit 1; }
sha() { printf "$1%.0s" {1..40}; }
release() { # czas, commit lpm, commit LTerm
    echo "time $1" >"$T/rel/manifest.txt"
    local pair name commit
    for pair in "lpm $2" "LTerm $3"; do
        read -r name commit <<<"$pair"
        rm -rf "$T/out" && mkdir -p "$T/out/usr/bin"
        echo "$commit" >"$T/out/usr/bin/$name"
        tar -C "$T/out" -czf "$T/rel/$name-$commit.tar.gz" .
        echo "app $name $commit $(sha256sum "$T/rel/$name-$commit.tar.gz" | cut -d' ' -f1)" >>"$T/rel/manifest.txt"
    done
}
has() { [[ -e $CRYSTALOS_EXT/usr/bin/$1 ]]; }

echo 100 >"$T/apps/.time"
sha a >"$T/apps/lpm"
sha b >"$T/apps/LTerm"

release 90 "$(sha c)" "$(sha d)"
run >/dev/null
[[ ! -e $CRYSTALOS_EXT ]] || fail "starszy spis przesłonił obraz"

release 200 "$(sha c)" "$(sha b)"
run >/dev/null
has lpm || fail "brak nowego programu"
! has LTerm || fail "niezmieniony program w nakładce"

release 300 "$(sha e)" "$(sha f)"
echo podmiana >"$T/rel/LTerm-$(sha f).tar.gz"
! run >/dev/null 2>&1 || fail "przyjęta zła suma"
[[ $(cat "$CRYSTALOS_EXT/usr/bin/lpm") == "$(sha c)" ]] || fail "zła suma zepsuła nakładkę"

run --prune
has lpm || fail "sprzątanie usunęło nowszą nakładkę"
echo 200 >"$T/apps/.time"
run --prune
[[ ! -e $CRYSTALOS_EXT ]] || fail "nakładka nie ustąpiła obrazowi"
echo "apps-update: OK"
