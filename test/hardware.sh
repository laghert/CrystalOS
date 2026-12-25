#!/usr/bin/env bash
# Sprawdza sprzęt widziany przez maszynę testową (konsola root na porcie szeregowym).
# Użycie: hardware.sh info | wifi | suspend
#   info     dysk, sieć, dźwięk, ekrany, Secure Boot, nieudane usługi
#   wifi     tylko testowe ISO: punkt dostępowy WPA2 na wirtualnym radiu i połączenie z nim
#   suspend  usypia system (S3), budzi go i sprawdza, czy sieć i usługi wróciły
set -euo pipefail
W=${CRYSTALOS_VM_DIR:-$HOME/.cache/crystalos-vm}
here=$(dirname "$0")
s() { python3 -I "$here/serial.py" "$W/target.serial" "$@"; }
q() { python3 -I "$here/qmp.py" "$W/target.qmp" "$@"; }
case ${1:-info} in
    info)
        s "lsblk -dno NAME,TRAN,ROTA,SIZE,MODEL; for f in /sys/block/*/queue/scheduler; do echo \$f \$(cat \$f); done | grep -vE 'loop|zram'; nmcli -t -f DEVICE,TYPE,STATE device; cat /proc/asound/cards; grep -H . /sys/class/drm/*/status; mokutil --sb-state; systemctl --failed --no-legend; journalctl -b -p err --no-pager -o cat | sort | uniq -c | sort -rn | head -15" 40 ;;
    wifi)
        s "modprobe mac80211_hwsim radios=2 && sleep 3; nmcli -t -f DEVICE,TYPE device | grep wifi; nmcli device wifi hotspot ifname wlan0 ssid CrystalTest password krysztal1; sleep 4; nmcli device wifi rescan ifname wlan1; sleep 5; nmcli -f SSID,SECURITY,SIGNAL device wifi list ifname wlan1; nmcli device wifi connect CrystalTest password krysztal1 ifname wlan1; nmcli -t -f DEVICE,STATE,CONNECTION device" 60 ;;
    suspend)
        s "systemd-run --on-active=3 --timer-property=AccuracySec=100ms systemctl suspend" 15
        for _ in $(seq 20); do
            sleep 1
            [[ $(q status) == *suspended* ]] && { echo "uśpiony"; asleep=1; break; }
        done
        [[ -n ${asleep:-} ]] || { echo "NIE zasnął"; exit 1; }
        q wakeup
        s --wait 30
        s "sleep 5; journalctl -b -k --no-pager -o cat | grep -E 'PM: suspend (entry|exit)' | tail -2; nmcli -t -f DEVICE,STATE device; systemctl --failed --no-legend; pgrep -a llwm" 30 ;;
    *) sed -n 2,7p "$0"; exit 2 ;;
esac
