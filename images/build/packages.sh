#!/usr/bin/bash
# Pakiety i pliki startowe. Osobna warstwa: zmiana w naszych programach nie instaluje ich od nowa.
# Użycie: packages.sh DE
set -euo pipefail
desktop=$1

power=()
# tuned-ppd udostępnia to samo API co power-profiles-daemon i kłóci się z nim.
rpm -q tuned-ppd >/dev/null 2>&1 && power=(--exclude=power-profiles-daemon)
printf 'timeout=20\nretries=10\nfastestmirror=True\n' >>/etc/dnf/dnf.conf
# shellcheck disable=SC2046
dnf -y install --setopt=install_weak_deps=False "${power[@]}" \
    $(cat /ctx/build/packages-common /ctx/build/packages-"$desktop")

# wl: tylko gdy moduł pasuje do jądra obrazu, inaczej dnf ściągnąłby drugie jądro.
kernel=$(rpm -q --qf '%{VERSION}-%{RELEASE}.%{ARCH}' kernel-core)
if compgen -G "/ctx/akmods/kmods/kmod-wl-$kernel-*.rpm" >/dev/null; then
    dnf -y install --setopt=install_weak_deps=False /ctx/akmods/common/broadcom-wl-*.rpm /ctx/akmods/kmods/kmod-wl-"$kernel"-*.rpm
    # Paczka blokuje też brcmfmac i brcmsmac, na których działa większość kart Broadcom.
    rm -f /usr/lib/modprobe.d/broadcom-wl-blacklist.conf /usr/lib/dracut/dracut.conf.d/20-wl.conf
else
    echo "UWAGA: brak sterownika wl dla jądra $kernel" >&2
fi

# Kamera wirtualna (OBS) i pady: moduły budowane przez Universal Blue dla tego samego jądra.
for mod in v4l2loopback xpadneo; do
    if compgen -G "/ctx/akmods/kmods/kmod-$mod-$kernel-*.rpm" >/dev/null; then
        common=(/ctx/akmods/common/"$mod"-[0-9k]*.rpm)
        dnf -y install --setopt=install_weak_deps=False "${common[@]}" /ctx/akmods/kmods/kmod-"$mod"-"$kernel"-*.rpm
    else
        echo "UWAGA: brak modułu $mod dla jądra $kernel" >&2
    fi
done

# Przeglądarkę wybiera się w instalatorze (Flatpak); druga kopia w obrazie tylko by się myliła.
dnf -y remove firefox firefox-langpacks

# Logo przy starcie: CrystalOS zamiast Fedory. Obraz siedzi w plikach startowych (initramfs),
# więc trzeba je zbudować od nowa.
install -Dm644 /ctx/watermark.png /usr/share/plymouth/themes/spinner/watermark.png
# Kamera wirtualna nie należy do plików startowych: załadowana tam nie widzi naszych ustawień.
DRACUT_NO_XATTR=1 dracut --no-hostonly --kver "$kernel" --reproducible --zstd --add ostree --omit-drivers v4l2loopback -f "/usr/lib/modules/$kernel/initramfs.img"
chmod 0600 "/usr/lib/modules/$kernel/initramfs.img"

dnf clean all
rm -rf /var/cache/* /var/log/* /var/lib/dnf
