#!/usr/bin/bash
# Pobiera źródła w wersjach z sources.lock do /src.
# Jeśli w /local-sources leży NAZWA.tar.gz (testy lokalne), używa go zamiast sieci.
# Prywatne repozytorium (CrystalDE) wymaga sekretu "github_token".
set -euo pipefail
mkdir -p /src
token_file=/run/secrets/github_token
while IFS='|' read -r name url sha; do
    [[ -z "$name" || "$name" == \#* ]] && continue
    dest=/src/$name
    [[ -e $dest ]] && continue # pobrane we wcześniejszej warstwie
    if [[ -f /local-sources/$name.tar.gz ]]; then
        mkdir -p "$dest"
        tar -xzf "/local-sources/$name.tar.gz" -C "$dest"
        echo "$name: z lokalnego archiwum"
        continue
    fi
    auth=()
    if [[ -s $token_file ]]; then
        basic=$(printf 'x-access-token:%s' "$(<$token_file)" | base64 -w0)
        auth=(-c "http.https://github.com/.extraheader=Authorization: Basic $basic")
    fi
    git init -q "$dest"
    git -C "$dest" "${auth[@]}" fetch -q --depth 1 "$url" "$sha"
    git -C "$dest" checkout -q FETCH_HEAD
    if [[ -f $dest/.gitmodules ]]; then
        git -C "$dest" submodule update -q --init --recursive --depth 1
    fi
    echo "$name: $sha"
done < /ctx/sources.lock

# Programy spoza sources.lock tylko do testów lokalnych (np. lpm, zanim ma repozytorium).
for archive in /local-sources/*.tar.gz; do
    [[ -e $archive ]] || continue
    name=$(basename "$archive" .tar.gz)
    [[ -d /src/$name ]] && continue
    mkdir -p "/src/$name"
    tar -xzf "$archive" -C "/src/$name"
    echo "$name: dodatkowe lokalne archiwum"
done
