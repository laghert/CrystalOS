#!/usr/bin/env bash
# Czas startu i pamięć zainstalowanego systemu testowego (konsolę dodaje debug-disk.sh).
set -euo pipefail
W=${CRYSTALOS_VM_DIR:-$HOME/.cache/crystalos-vm}
s() { python3 -I "$(dirname "$0")/serial.py" "$W/target.serial" "$@"; }
s --wait 120
s 'until systemd-analyze >/dev/null 2>&1; do sleep 1; done; sleep 15' 90
s 'systemd-analyze | cat; systemd-analyze critical-chain graphical.target --no-pager | head -14; echo; systemd-analyze blame --no-pager | head -14; systemctl --failed --no-pager --plain | head'
s 'free -m; zramctl; sysctl vm.swappiness net.ipv4.tcp_congestion_control; cat /sys/block/*/queue/scheduler /sys/kernel/mm/transparent_hugepage/enabled; ps axo rss,comm --sort=-rss | head -14; ps axo pss= | awk "{s+=\$1} END {print \"PSS MB\", int(s/1024)}"'
