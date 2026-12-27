#!/usr/bin/bash
# cargo-cache.sh wczytaj|zapisz KATALOG
# Przenosi podręczne katalogi budowania (RUN --mount=type=cache: skompilowane biblioteki Rusta)
# między KATALOG, który zapamiętuje actions/cache, a miejscem, w którym trzyma je podman.
set -euo pipefail
mounts=/var/tmp/buildah-cache-0
case $1 in
wczytaj)
    [[ -d $2 ]] || exit 0
    sudo rm -rf "$mounts"
    sudo mv "$2" "$mounts"
    sudo chown -R root:root "$mounts"
    ;;
zapisz)
    # Wszystkie etapy z warstw: nic się nie kompilowało i nie ma czego zapisać.
    [[ -d $mounts ]] || { echo "brak $mounts"; exit 0; }
    sudo du -sh "$mounts"
    sudo mv "$mounts" "$2"
    sudo chown -R "$(id -u):$(id -g)" "$2"
    ;;
*)
    echo "użycie: cargo-cache.sh wczytaj|zapisz KATALOG" >&2
    exit 2
    ;;
esac
