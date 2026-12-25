#!/usr/bin/bash
# Test zdrowia oblany: zostaw ślad w /var, który przetrwa powrót do poprzedniej wersji.
mkdir -p /var/lib/crystalos
echo "Wersja uruchomiona $(date '+%d.%m.%Y %H:%M') nie przeszła testu po starcie." >/var/lib/crystalos/last-failure
rpm-ostree status --json | python3 -I -c '
import json, sys
for d in json.load(sys.stdin)["deployments"]:
    if d.get("booted") and d.get("container-image-reference-digest"):
        print(d["container-image-reference-digest"])
' >>/var/lib/crystalos/bad-digests
