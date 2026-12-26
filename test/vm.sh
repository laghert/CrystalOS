#!/usr/bin/env bash
# Testy CrystalOS bez roota: obrazy i ISO powstają w maszynie budującej, instalacja w drugiej.
#   test/vm.sh builder    uruchom maszynę budującą (Fedora cloud + podman)
#   test/vm.sh ssh CMD    polecenie w maszynie budującej
#   test/vm.sh sync       wyślij repozytorium i źródła
#   test/vm.sh install    uruchom ISO w maszynie testowej z pustym dyskiem
#   test/vm.sh boot       uruchom zainstalowany system (bez ISO)
#   test/vm.sh shot VM PLIK.png   zrzut ekranu (VM = builder|target)
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
W=${CRYSTALOS_VM_DIR:-$HOME/.cache/crystalos-vm}
SOURCES=${CRYSTALOS_SOURCES:-$(dirname "$ROOT")}
OVMF=/usr/share/edk2/x64
mkdir -p "$W"
SSH=(ssh -i "$W/key" -p 2222 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o LogLevel=ERROR root@127.0.0.1)

builder() {
    [[ -f $W/key ]] || ssh-keygen -q -t ed25519 -N '' -f "$W/key"
    local base
    # shellcheck disable=SC2012 # nazwa obrazu chmurowego nie ma spacji
    base=$(ls "$W"/Fedora-Cloud-Base-*.qcow2 | head -1)
    local fresh=0
    [[ -f $W/builder.qcow2 ]] || { cp --reflink=auto "$base" "$W/builder.qcow2"; fresh=1; }
    mkdir -p "$W/seed"
    printf 'instance-id: crystalos-builder\nlocal-hostname: builder\n' >"$W/seed/meta-data"
    printf '#cloud-config\ndisable_root: false\nusers:\n  - name: root\n    ssh_authorized_keys:\n      - %s\n' "$(cat "$W/key.pub")" >"$W/seed/user-data"
    : >"$W/seed/vendor-data"
    (cd "$W/seed" && exec python3 -I -m http.server 8137 --bind 127.0.0.1) >"$W/seed.log" 2>&1 &
    echo $! >"$W/seed.pid"
    qemu-system-x86_64 -enable-kvm -cpu host -smp 10 -m "${BUILDER_MEM:-12G}" \
        -drive "file=$W/builder.qcow2,if=none,id=hd,discard=unmap,node-name=disk" -device virtio-blk-pci,drive=hd -S \
        -nic "user,model=virtio,hostfwd=tcp:127.0.0.1:2222-:22,hostfwd=tcp:127.0.0.1:5000-:5000" \
        -smbios "type=1,serial=ds=nocloud;s=http://10.0.2.2:8137/" \
        -display none -serial "file:$W/builder.log" -qmp "unix:$W/builder.qmp,server,nowait" \
        -daemonize -pidfile "$W/builder.pid"
    # Powiększenie dysku przed pierwszym startem (bez qemu-img).
    ((fresh)) && python3 -I "$ROOT/test/qmp.py" "$W/builder.qmp" resize disk 80
    python3 -I "$ROOT/test/qmp.py" "$W/builder.qmp" cont
    for _ in $(seq 60); do
        "${SSH[@]}" true 2>/dev/null && { kill "$(cat "$W/seed.pid")" 2>/dev/null || true; echo "maszyna budująca gotowa"; return; }
        sleep 3
    done
    echo "maszyna budująca nie odpowiada, zob. $W/builder.log" >&2
    return 1
}

sync_sources() {
    tar -C "$ROOT" --exclude=./target --exclude=./crates/installer/target --exclude=./.git --exclude=./output -cz . |
        "${SSH[@]}" 'rm -rf /root/CrystalOS && mkdir -p /root/CrystalOS /root/local-sources && tar -xz -C /root/CrystalOS'
    # Kopie drzew roboczych (z niezacommitowanymi zmianami); żaden token nie trafia do maszyny.
    # Pozostałe programy pobierają się z GitHuba w wersjach z sources.lock.
    local name
    for name in CrystalDE LFiles Amethyst; do
        # Stała kolejność i prawdziwe daty: bez zmian archiwum jest identyczne (cache), a cargo
        # po dacie widzi zmienione pliki. Wyzerowane daty dawały obraz ze starym kodem.
        (cd "$SOURCES/$name" && git ls-files -co --exclude-standard -z | sort -z |
            tar --null --no-recursion --owner=0 --group=0 --ignore-failed-read -T - -c | gzip -n) |
            "${SSH[@]}" "cat >/root/local-sources/$name.tar.gz"
    done
}

# Maszyna testowa: UEFI, pusty dysk, sieć NAT, ekran sterowany przez QMP. Sprzęt wybiera HW:
#   virt    szybkie urządzenia virtio (domyślnie)
#   pc      NVMe, sieć Intel, dźwięk HDA, dwa monitory, instalator na pendrivie USB 3
#   old     2 rdzenie bez AVX (Nehalem), 4 GB RAM, talerzowy dysk SATA (ok. 100 operacji/s)
#   secure  jak pc, z firmware obsługującym Secure Boot
#   bios    jak virt, ale bez UEFI (stary komputer)
# shellcheck disable=SC2054 # przecinki należą do argumentów QEMU
target() { # z_iso
    local hw=${HW:-virt} code=OVMF_CODE.4m.fd
    [[ -f $W/target.raw ]] || truncate -s 48G "$W/target.raw"
    [[ -f $W/target-vars.fd ]] || cp "$OVMF/OVMF_VARS.4m.fd" "$W/target-vars.fd"
    local disk="file=$W/target.raw,format=raw,if=none,id=hd,discard=unmap,cache=none"
    local cpu=(-cpu host -smp 4 -m "${TARGET_MEM:-6G}") net=virtio
    local dev=(-device virtio-blk-pci,drive=hd,bootindex=1) usb=0
    case $hw in
        virt | bios) ;;
        pc | secure)
            [[ $hw == secure ]] && code=OVMF_CODE.secboot.4m.fd
            dev=(-device nvme,drive=hd,serial=crystal-nvme,bootindex=1 -device secondary-vga,id=ekran2,xres=1920,yres=1080
                -audiodev none,id=snd -device ich9-intel-hda -device hda-duplex,audiodev=snd)
            net=e1000e usb=1 ;;
        old)
            cpu=(-cpu Nehalem -smp 2 -m "${TARGET_MEM:-4G}")
            disk+=,throttling.iops-total=${OLD_IOPS:-100},throttling.iops-total-max=300,throttling.bps-total=110000000
            dev=(-device ide-hd,drive=hd,rotation_rate=7200,bootindex=1) net=e1000 ;;
        *) echo "nieznany sprzęt: $hw" >&2; return 2 ;;
    esac
    local cd=() iso="file=$W/crystalos.iso,format=raw,media=cdrom,readonly=on,if=none,id=cd"
    if [[ $1 == 1 ]]; then
        if ((usb)); then
            cd=(-drive "file=$W/crystalos.iso,format=raw,readonly=on,if=none,id=cd" -device usb-storage,drive=cd,bus=xhci.0,bootindex=0)
        else
            cd=(-drive "$iso" -device ide-cd,drive=cd,bootindex=0)
        fi
    fi
    local firmware=(-drive "if=pflash,format=raw,readonly=on,file=$OVMF/$code"
        -drive "if=pflash,format=raw,file=$W/target-vars.fd")
    [[ $hw != bios ]] || firmware=()
    qemu-system-x86_64 -enable-kvm -machine q35,smm=on "${cpu[@]}" \
        -global ICH9-LPC.disable_s3=0 -global driver=cfi.pflash01,property=secure,value="$([[ $hw == secure ]] && echo on || echo off)" \
        "${firmware[@]}" \
        -drive "$disk" "${dev[@]}" \
        -nic "user,model=$net" -device VGA,id=ekran1,xres=1280,yres=800 -device qemu-xhci,id=xhci "${cd[@]}" \
        -device usb-tablet,bus=xhci.0 -device usb-kbd,bus=xhci.0 \
        -display none -serial "unix:$W/target.serial,server,nowait" -qmp "unix:$W/target.qmp,server,nowait" \
        -daemonize -pidfile "$W/target.pid"
}

case ${1:-} in
    builder) builder ;;
    ssh) shift; "${SSH[@]}" "$@" ;;
    sync) sync_sources ;;
    install) target 1 ;;
    boot) target 0 ;;
    shot) python3 -I "$ROOT/test/qmp.py" "$W/$2.qmp" shot "$3" ;;
    *) sed -n '2,9p' "$0"; exit 2 ;;
esac
