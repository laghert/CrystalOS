#!/usr/bin/env bash
# Czas startu i pamięć zainstalowanego systemu testowego (konsolę dodaje debug-disk.sh).
set -euo pipefail
W=${CRYSTALOS_VM_DIR:-$HOME/.cache/crystalos-vm}
s() { python3 -I "$(dirname "$0")/serial.py" "$W/target.serial" "$@"; }
s --wait 120
s 'until systemd-analyze >/dev/null 2>&1; do sleep 1; done; sleep 15' 90
s 'systemd-analyze | cat; systemd-analyze critical-chain graphical.target --no-pager | head -14; echo; systemd-analyze blame --no-pager | head -14; systemctl --failed --no-pager --plain | head'
s 'free -m; zramctl; sysctl vm.swappiness net.ipv4.tcp_congestion_control; cat /sys/block/*/queue/scheduler /sys/kernel/mm/transparent_hugepage/enabled; ps axo rss,comm --sort=-rss | head -14; ps axo pss= | awk "{s+=\$1} END {print \"PSS MB\", int(s/1024)}"'
# PSS na proces (MB): po tym widać, który program urósł.
s 'for p in /proc/[0-9]*; do echo "$(awk "/^Pss:/{print \$2}" $p/smaps_rollup 2>/dev/null) $(cat $p/comm 2>/dev/null)"; done | awk "\$2{m[\$2]+=\$1} END{for(n in m) if(m[n]>10240) print int(m[n]/1024), n}" | sort -rn'
