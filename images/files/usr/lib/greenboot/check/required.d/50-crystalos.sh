#!/usr/bin/bash
# Czy ta wersja systemu umie pokazać pulpit? Błąd oznacza, że greenboot ponowi start, a po
# trzech próbach wróci do poprzedniej wersji. Sprawdzamy tylko to, co nie zależy od sprzętu,
# sieci ani ustawień użytkownika: fałszywy alarm cofałby dobre aktualizacje.
set -u
fail() { echo "CrystalOS: $*" >&2; exit 1; }

echo "Sprawdzam, czy programom niczego nie brakuje…"
for f in /usr/bin/{llwm,crystal-*,lfiles,lvideos,lterm,lstore,amethyst,quartz,sddm,gdm,lightdm} /usr/sbin/{gdm,lightdm} \
    /usr/libexec/XDGPortaLL /usr/lib/wayfire/*.so; do
    [[ -f $f ]] || continue
    missing=$(ldd "$f" 2>/dev/null | grep 'not found') && fail "brak bibliotek dla $f: $missing"
done

# shellcheck source=/dev/null
. /usr/lib/os-release
if [[ ${VARIANT_ID:-} == crystalde ]]; then
    timeout 20 llwm --version >/dev/null 2>&1 || fail "kompozytor llwm się nie uruchamia"
fi

echo "Sprawdzam ekran logowania (do kilkunastu sekund)…"
# Ekran logowania ma wstać i nie paść zaraz po starcie.
for _ in $(seq 60); do
    systemctl is-active --quiet display-manager.service && break
    sleep 2
done
sleep 15
systemctl is-active --quiet display-manager.service || fail "ekran logowania nie działa"
echo "System w porządku."
