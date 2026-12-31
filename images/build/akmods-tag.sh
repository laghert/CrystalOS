#!/usr/bin/bash
# Znacznik paczek sterowników Universal Blue pasujący do jądra obrazu bazowego. Domyślne
# „main-45” potrafi mieć nowsze jądro niż baza: wtedy wypadają Wi-Fi Broadcom i kamera wirtualna.
# Użycie: akmods-tag.sh [FEDORA]
set -euo pipefail
fedora=${1:-45}
kernel=$(skopeo inspect --no-tags --format '{{index .Labels "ostree.linux"}}' "docker://ghcr.io/ublue-os/base-main:$fedora")
[[ -n $kernel ]]
echo "main-$fedora-$kernel"
