#!/usr/bin/env bash
# Instalacja samym backendem przez konsolę testowego ISO (bez klikania). Do wariantów pulpitu
# i partycjonowania ręcznego. Użycie: backend-install.sh PULPIT auto|manual [URZĄDZENIE]
set -euo pipefail
W=${CRYSTALOS_VM_DIR:-$HOME/.cache/crystalos-vm}
desktop=$1 mode=$2 dev=${3:-/dev/vda}
s() { python3 -I "$(dirname "$0")/serial.py" "$W/target.serial" "$@"; }
p=$dev; [[ $dev == *[0-9] ]] && p=${dev}p
if [[ $mode == manual ]]; then
    # Osobny katalog domowy ext4 i istniejąca partycja EFI z cudzym plikiem (dual boot).
    s "sgdisk --zap-all $dev; sgdisk -n1:0:+1G -t1:ef00 -n2:0:+2G -n3:0:+30G -n4:0:0 $dev; udevadm settle; mkfs.vfat -F32 ${p}1; mount ${p}1 /mnt; mkdir -p /mnt/EFI/Inny; echo zostaw >/mnt/EFI/Inny/plik; umount /mnt" 60
    disk="{\"mode\":\"manual\",\"efi\":\"${p}1\",\"format_efi\":false,\"boot\":\"${p}2\",\"root\":\"${p}3\",\"home\":{\"device\":\"${p}4\",\"filesystem\":\"ext4\",\"format\":true},\"passphrase\":null,\"swap_gb\":2}"
else
    disk="{\"mode\":\"auto\",\"device\":\"$dev\",\"passphrase\":null,\"swap_gb\":2}"
fi
json="{\"locale\":\"pl_PL.UTF-8\",\"keyboard\":\"pl\",\"timezone\":\"Europe/Warsaw\",\"hostname\":\"crystal\",\"user\":{\"name\":\"ola\",\"full_name\":\"Ola\",\"password\":\"krysztal1\",\"admin\":true,\"autologin\":true},\"desktop\":\"$desktop\",\"apps\":[],\"disk\":$disk}"
s "dmesg -n 1; systemctl stop crystal-kiosk; echo '$json' >/run/c.json; crystal-install-backend --execute </run/c.json >/run/install.log 2>&1; r=\$?; tail -n 3 /run/install.log | cut -c1-300; (exit \$r)" "${LIMIT:-1500}"
