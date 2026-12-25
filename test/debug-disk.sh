#!/usr/bin/env bash
# Dodaje konsolę root na porcie szeregowym do systemu zainstalowanego w maszynie testowej.
# Wymaga działającej maszyny z testowym ISO (test/vm.sh install). Tylko do testów.
# Użycie: debug-disk.sh [URZĄDZENIE_Z_BTRFS] [HASŁO_LUKS]
set -euo pipefail
W=${CRYSTALOS_VM_DIR:-$HOME/.cache/crystalos-vm}
dev=${1:-/dev/vda3} pass=${2:-}
s() { python3 -I "$(dirname "$0")/serial.py" "$W/target.serial" "$1" "${2:-15}"; }
if [[ -n $pass ]]; then
    s "printf %s '$pass' | cryptsetup open --key-file=- $dev dbg; echo OTWARTE"
    dev=/dev/mapper/dbg
fi
s "mkdir -p /mnt/t; mount -o subvol=root $dev /mnt/t; D=\$(echo /mnt/t/ostree/deploy/default/deploy/*.0); U=\$D/etc/systemd/system; mkdir -p \$U/getty.target.wants \$U/serial-getty@ttyS0.service.d; ln -sf /usr/lib/systemd/system/serial-getty@.service \$U/getty.target.wants/serial-getty@ttyS0.service; printf '[Service]\nExecStart=\nExecStart=-/sbin/agetty --autologin root -L 115200 %%I vt102\n' >\$U/serial-getty@ttyS0.service.d/autologin.conf; chcon -R --reference=\$D/etc/systemd/system \$U/getty.target.wants \$U/serial-getty@ttyS0.service.d; cat \$U/serial-getty@ttyS0.service.d/autologin.conf; sync; umount /mnt/t; echo KONSOLA_DODANA" 20
[[ -z $pass ]] || s "cryptsetup close dbg"
