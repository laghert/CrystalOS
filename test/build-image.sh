#!/usr/bin/bash
# Uruchamiany w maszynie budującej: build-image.sh DE
set -euo pipefail
cd /root/CrystalOS
desktop=${1:-crystalde}
stamp=$(cat /root/local-sources/*.tar.gz 2>/dev/null | sha256sum | cut -c1-16)
podman build -f images/Containerfile --build-arg SOURCES_STAMP="$stamp" --build-arg VERSION="45.$(date +%Y%m%d.%H%M)" --target final --build-arg AKMODS_TAG="$(images/build/akmods-tag.sh)" --build-arg DESKTOP="$desktop" \
    -v /root/local-sources:/local-sources:z -t "localhost/crystalos:$desktop" .
