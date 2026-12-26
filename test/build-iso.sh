#!/usr/bin/bash
# Uruchamiany w maszynie budującej. Buduje testowe ISO (TEST=1) do /root/output.
set -euo pipefail
cd /root/CrystalOS
# CrystalDE z kopii roboczej (vm.sh sync), więc token GitHuba nie jest potrzebny.
podman build --cap-add sys_admin --security-opt label=disable --build-arg TEST="${TEST:-1}" \
    -v /root/local-sources:/local-sources:ro \
    -f iso/Containerfile -t localhost/crystalos-installer .
rm -rf /root/output && mkdir -p /root/output
podman run --rm --privileged --security-opt label=disable \
    -v /var/lib/containers/storage:/var/lib/containers/storage -v /root/output:/output \
    ghcr.io/osbuild/image-builder-cli:latest \
    build --output-dir /output --bootc-ref localhost/crystalos-installer --bootc-default-fs ext4 bootc-generic-iso
find /root/output -name '*.iso' -exec ls -l {} +
