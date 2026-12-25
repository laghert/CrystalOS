#!/usr/bin/env bash
# Zrzuty ekranu aplikacji CrystalOS w niewidocznym kompozytorze (wayfire headless + grim).
# Użycie: test/screenshots.sh KATALOG_WYJŚCIOWY   (binaria z $CARGO_TARGET_DIR/debug)
set -euo pipefail
OUT=$(mkdir -p "$1" && cd "$1" && pwd)
BIN=${CARGO_TARGET_DIR:-$(cd "$(dirname "$0")/.." && pwd)/target}/debug
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
mkdir -m700 "$T/run"
mkdir -p "$T/home/.config"
printf '{"compat":["deb","windows"],"apps":["firefox","discord"]}\n' >"$T/firstboot.json"
: >"$T/przyklad.deb"
printf '[core]\nplugins = autostart place\nxwayland = false\n[autostart]\nautostart_wf_shell = false\nshots = %s/run.sh\n[output:HEADLESS-1]\nmode = 1280x800@60\n[place]\nmode = center\n' "$T" >"$T/wayfire.ini"
cat >"$T/run.sh" <<RUN
#!/usr/bin/env bash
shot() { # nazwa, polecenie...
    local name=\$1; shift
    "\$@" >>"$T/app.log" 2>&1 & local pid=\$!
    sleep 4
    grim "$OUT/\$name.png"
    kill \$pid; wait \$pid
}
i=1
for name in jezyk siec konto srodowisko sterowniki dysk aplikacje podsumowanie instalacja; do
    CRYSTALOS_PAGE=\$((i - 1)) shot "0\$i-\$name" "$BIN/crystal-installer"
    i=\$((i + 1))
done
CRYSTALOS_FIRSTBOOT="$T/firstboot.json" shot 10-pierwszy-start "$BIN/crystal-firstboot"
AMETHYST=${AMETHYST:-$(cd "$(dirname "$0")/../../Amethyst" && pwd)/target/debug/amethyst}
if [[ -x $AMETHYST ]]; then
    shot 11-instalacja-pliku "$AMETHYST" "$T/przyklad.deb"
    shot 12-programy "$AMETHYST"
fi
kill \$(cat "$T/wayfire.pid")
RUN
chmod +x "$T/run.sh"
env -u WAYLAND_DISPLAY -u DISPLAY HOME="$T/home" XDG_CONFIG_HOME="$T/home/.config" XDG_RUNTIME_DIR="$T/run" \
    WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 LANG=pl_PL.UTF-8 \
    dbus-run-session -- sh -c 'echo $$ >"$1/wayfire.pid"; exec wayfire -c "$1/wayfire.ini"' sh "$T" >"$T/wayfire.log" 2>&1 || true
ls "$OUT"/*.png || { tail -30 "$T/wayfire.log" "$T/app.log"; exit 1; }
