#!/usr/bin/env bash
# Testy konfiguracji Distrobox, NVIDIA CDI, distrobox-warm oraz bezpiecznego udev-sync.
set -euo pipefail

repo=$(cd "$(dirname "$0")/.." && pwd)
files="$repo/images/files"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

echo "1. Składnia skryptów i JSON"
bash -n "$files/usr/libexec/crystalos/distrobox-warm"
bash -n "$files/usr/libexec/crystalos/nvidia-check"
python3 -m py_compile "$files/usr/libexec/crystalos/udev-sync"
python3 -c "import json, sys; d=json.load(open(sys.argv[1])); assert d['schema_version']==1 and d['rules']" \
    "$files/usr/share/crystalos/distrobox-compat.json"

echo "2. Profile Distrobox (bez --init, lazy)"
for ini in lpm-rpm.ini lpm-deb.ini lpm-arch.ini; do
    p="$files/etc/distrobox/$ini"
    test -f "$p"
    grep -q '^init=false$' "$p"
    grep -q '^start_now=false$' "$p"
    grep -q '^pull=false$' "$p"
done
grep -q '^container_manager="podman"$' "$files/etc/distrobox/distrobox.conf"
grep -q '^driver = "overlay"$' "$files/usr/share/containers/storage.conf"

echo "3. Sprawdzenie unitów systemd"
grep -q 'ConditionPathExists=/dev/nvidia0' "$files/usr/lib/systemd/system/crystalos-nvidia-cdi.service"
grep -q 'Nice=19' "$files/usr/lib/systemd/user/crystalos-distrobox-warm.service"
grep -q 'IOSchedulingClass=idle' "$files/usr/lib/systemd/user/crystalos-distrobox-warm.service"

echo "4. Test distrobox-warm (mock podman/distrobox)"
mkdir -p "$tmp/bin" "$tmp/cfg/crystalos"
cat >"$tmp/bin/podman" <<'EOF'
#!/usr/bin/env bash
if [[ $1 == container && $2 == exists && ( $3 == lpm-deb || $3 == custom-dev ) ]]; then
    exit 0
fi
exit 1
EOF
cat >"$tmp/bin/distrobox" <<EOF
#!/usr/bin/env bash
echo "\$*" >>"$tmp/warmed.log"
EOF
chmod +x "$tmp/bin/podman" "$tmp/bin/distrobox"
echo "custom-dev" >"$tmp/cfg/crystalos/warm-containers"
PATH="$tmp/bin:$PATH" XDG_CONFIG_HOME="$tmp/cfg" "$files/usr/libexec/crystalos/distrobox-warm"
grep -qx 'enter --no-tty lpm-deb -- true' "$tmp/warmed.log"
grep -qx 'enter --no-tty custom-dev -- true' "$tmp/warmed.log"
! grep -q 'lpm-rpm' "$tmp/warmed.log"

echo "5. Test nvidia-check (zgodność i rozjazd)"
printf 'NVRM version: NVIDIA UNIX x86_64 Kernel Module  570.124.04  Tue Mar  4 00:00:00 UTC 2026\n' >"$tmp/nv-ver"
cat >"$tmp/bin/distrobox" <<'EOF'
#!/usr/bin/env bash
echo "570.124.04"
EOF
chmod +x "$tmp/bin/distrobox"
PATH="$tmp/bin:$PATH" CRYSTALOS_NVIDIA_VERSION_FILE="$tmp/nv-ver" \
    "$files/usr/libexec/crystalos/nvidia-check" lpm-deb | grep -q 'OK:'
cat >"$tmp/bin/distrobox" <<'EOF'
#!/usr/bin/env bash
echo "565.77"
EOF
chmod +x "$tmp/bin/distrobox"
if PATH="$tmp/bin:$PATH" CRYSTALOS_NVIDIA_VERSION_FILE="$tmp/nv-ver" \
    "$files/usr/libexec/crystalos/nvidia-check" lpm-deb >/dev/null 2>&1; then
    echo "BŁĄD: nvidia-check nie wykrył rozjazdu wersji" >&2
    exit 1
fi

echo "6. Test udev-sync (biała lista, blokada RUN+=, path traversal)"
mkdir -p "$tmp/scan/etc/udev/rules.d" "$tmp/dest"
cat >"$tmp/scan/etc/udev/rules.d/70-safe.rules" <<'EOF'
SUBSYSTEM=="hidraw", ATTRS{idVendor}=="1234", ATTRS{idProduct}=="5678", MODE="0660", TAG+="uaccess"
EOF
cat >"$tmp/scan/etc/udev/rules.d/71-evil.rules" <<'EOF'
SUBSYSTEM=="usb", ATTRS{idVendor}=="1234", RUN+="/bin/sh -c 'id > /tmp/pwn'"
EOF

if CRYSTALOS_UDEV_SCAN_DIR="$tmp/scan" CRYSTALOS_UDEV_DEST="$tmp/dest" CRYSTALOS_UDEV_NO_RELOAD=1 \
    python3 "$files/usr/libexec/crystalos/udev-sync" scan lpm-deb >/dev/null; then
    echo "BŁĄD: udev-sync scan powinien zwrócić błąd dla RUN+=" >&2
    exit 1
fi

CRYSTALOS_UDEV_SCAN_DIR="$tmp/scan" CRYSTALOS_UDEV_DEST="$tmp/dest" CRYSTALOS_UDEV_NO_RELOAD=1 \
    python3 "$files/usr/libexec/crystalos/udev-sync" apply lpm-deb >/dev/null 2>&1

test -f "$tmp/dest/90-crystalos-lpm-deb-70-safe.rules"
test ! -f "$tmp/dest/90-crystalos-lpm-deb-71-evil.rules"

if CRYSTALOS_UDEV_SCAN_DIR="$tmp/scan" CRYSTALOS_UDEV_DEST="$tmp/dest" CRYSTALOS_UDEV_NO_RELOAD=1 \
    python3 "$files/usr/libexec/crystalos/udev-sync" scan "../evil" >/dev/null 2>&1; then
    echo "BŁĄD: udev-sync powinien odrzucić nieprawidłową nazwę kontenera" >&2
    exit 1
fi

CRYSTALOS_UDEV_SCAN_DIR="$tmp/scan" CRYSTALOS_UDEV_DEST="$tmp/dest" CRYSTALOS_UDEV_NO_RELOAD=1 \
    python3 "$files/usr/libexec/crystalos/udev-sync" remove lpm-deb >/dev/null
test ! -f "$tmp/dest/90-crystalos-lpm-deb-70-safe.rules"

echo "OK: wszystkie testy Distrobox przeszły pomyślnie."
