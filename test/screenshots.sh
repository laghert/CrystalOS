#!/usr/bin/env bash
# Zrzuty ekranu aplikacji CrystalOS w niewidocznym kompozytorze (wayfire headless + grim).
# Użycie: test/screenshots.sh KATALOG_WYJŚCIOWY   (binaria z $CARGO_TARGET_DIR/debug)
# Instalator jest fotografowany w każdym motywie z $MOTYWY, w rozdzielczości $ROZMIAR,
# w języku $JEZYK (pl, en, de, uk). TYLKO_INSTALATOR=1 pomija resztę aplikacji.
set -euo pipefail
MOTYWY=${MOTYWY:-crystal akwarium win9x xp}
ROZMIAR=${ROZMIAR:-1280x800}
OUT=$(mkdir -p "$1" && cd "$1" && pwd)
BIN=${CARGO_TARGET_DIR:-$(cd "$(dirname "$0")/.." && pwd)/target}/debug
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
mkdir -m700 "$T/run"
mkdir -p "$T/home/.config"
printf '{"compat":["deb","windows"],"apps":["firefox","discord"]}\n' >"$T/firstboot.json"
: >"$T/przyklad.deb"
printf '[core]\nplugins = autostart place\nxwayland = false\n[autostart]\nautostart_wf_shell = false\nshots = %s/run.sh\n[output:HEADLESS-1]\nmode = %s@60\n[place]\nmode = center\n' "$T" "$ROZMIAR" >"$T/wayfire.ini"
AMETHYST=${AMETHYST:-$(dirname "$0")/../../Amethyst/target/debug/amethyst}
cat >"$T/run.sh" <<RUN
#!/usr/bin/env bash
shot() { # nazwa, polecenie...
    local name=\$1; shift
    "\$@" >>"$T/app.log" 2>&1 & local pid=\$!
    sleep 4
    grim "$OUT/\$name.png"
    kill \$pid; wait \$pid
}
# Pierwsze uruchomienie w świeżym katalogu domowym buduje pamięć czcionek i trwa dłużej niż zrzut.
"$BIN/crystal-installer" >>"$T/app.log" 2>&1 & sleep 6; kill \$!; wait \$!
for motyw in $MOTYWY; do
    i=1
    for name in jezyk siec konto srodowisko sterowniki dysk aplikacje podsumowanie instalacja; do
        CRYSTALOS_MOTYW=\$motyw CRYSTALOS_PAGE=\$((i - 1)) shot "\$motyw-0\$i-\$name" "$BIN/crystal-installer"
        i=\$((i + 1))
    done
    CRYSTALOS_MOTYW=\$motyw CRYSTALOS_PAGE=5 CRYSTALOS_SUB=1 shot "\$motyw-06-dysk-wybor" "$BIN/crystal-installer"
done
if [[ -n "${TYLKO_INSTALATOR:-}" ]]; then
    kill \$(cat "$T/wayfire.pid"); exit
fi
CRYSTALOS_FIRSTBOOT="$T/firstboot.json" shot 10-pierwszy-start "$BIN/crystal-firstboot"
if [[ -x $AMETHYST ]]; then
    shot 11-instalacja-pliku "$AMETHYST" "$T/przyklad.deb"
    shot 12-programy "$AMETHYST"
fi
kill \$(cat "$T/wayfire.pid")
RUN
chmod +x "$T/run.sh"
env -u WAYLAND_DISPLAY -u DISPLAY HOME="$T/home" XDG_CONFIG_HOME="$T/home/.config" XDG_RUNTIME_DIR="$T/run" \
    WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 LANG=pl_PL.UTF-8 DBUS_SYSTEM_BUS_ADDRESS=unix:path=/nonexistent CRYSTALOS_JEZYK="${JEZYK:-}" \
    dbus-run-session -- sh -c 'echo $$ >"$1/wayfire.pid"; exec wayfire -c "$1/wayfire.ini"' sh "$T" >"$T/wayfire.log" 2>&1 || true
ls "$OUT"/*.png || { tail -30 "$T/wayfire.log" "$T/app.log"; exit 1; }
# Pusta klatka (aplikacja nie zdążyła się narysować albo padła) to kilka kilobajtów.
if puste=$(find "$OUT" -name '*.png' -size -12k | grep .); then
    echo "Puste klatki:" >&2
    echo "$puste" >&2
    exit 1
fi
