#!/usr/bin/bash
# Składa gotowy obraz systemu dla jednego środowiska. Użycie: image.sh DE
set -euo pipefail
desktop=$1
case $desktop in
    crystalde | kde) dm=sddm ;;
    gnome) dm=gdm ;;
    xfce) dm=lightdm ;;
    *) echo "nieznane środowisko: $desktop" >&2; exit 2 ;;
esac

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

cp -a /out/. /
if [[ $desktop != crystalde ]]; then
    # Aplikacje L* zostają wszędzie; powłoka CrystalDE tylko w swoim wariancie.
    rm -f /usr/share/wayland-sessions/crystalde.desktop /usr/share/applications/dev.crystalde.Settings.desktop \
        /usr/lib/systemd/user/crystalde-session.service
fi
cp -a /ctx/files/. /
if [[ $desktop != crystalde ]]; then
    # Ciemny motyw, czcionka i ikony to wygląd CrystalDE; inne środowiska zostają przy swoim.
    rm -f /usr/share/glib-2.0/schemas/zz-crystalos.gschema.override
    rm -rf /etc/skel/.config/crystalde
fi
curl -fsSL --retry 3 -o /etc/flatpak/remotes.d/flathub.flatpakrepo --create-dirs https://dl.flathub.org/repo/flathub.flatpakrepo
if [[ $desktop == crystalde ]]; then
    printf '[General]\nDisplayServer=wayland\n[Theme]\nCurrent=crystalos\n' >/etc/sddm.conf.d/00-crystalos.conf
    # Bez wtyczki layer-shell: nie ma jej w obrazie, a z nią ustawioną powitanie się nie uruchamia.
    # Powitanie SDDM w Wayland potrzebuje kompozytora; llwm już mamy.
    printf '[Wayland]\nCompositorCommand=env WLR_RENDERER_ALLOW_SOFTWARE=1 llwm -c /usr/share/crystalos/greeter.ini\n' >>/etc/sddm.conf.d/00-crystalos.conf
else
    rm -rf /usr/share/crystalos/greeter.ini
fi
systemctl enable "$dm.service" NetworkManager.service
systemctl enable crystalos-home-snapshot.timer
# Aktualizacje pobiera tylko nasza usługa (omija wersje, które nie wystartowały). Timer bootc
# potrafi sam restartować komputer.
systemctl enable crystalos-update.timer
systemctl enable crystalos-flatpaks.service
systemctl --global enable crystalos-update-notify.timer
systemctl mask bootc-fetch-apply-updates.timer bootc-fetch-apply-updates.service rpm-ostreed-automatic.timer
# Samonaprawa: nieudany start nowej wersji cofa ją (greenboot), zepsute ustawienia pulpitu
# odkłada na bok /usr/libexec/crystalos/session.
systemctl enable greenboot-healthcheck.service greenboot-set-rollback-trigger.service
if [[ $desktop == crystalde ]]; then
    sed -i 's|^Exec=.*|Exec=/usr/libexec/crystalos/session|' /usr/share/wayland-sessions/crystalde.desktop
    grep -qx 'Exec=/usr/libexec/crystalos/session' /usr/share/wayland-sessions/crystalde.desktop
fi
# Znacznik udanego startu stawia greenboot; fedorowy robi to po swojemu i kończy się błędem.
systemctl --global mask grub-boot-success.timer grub-boot-success.service
# Nazwa w menu startowym i Ustawieniach. ID zostaje „fedora”, bo zależą od niego narzędzia.
sed -i -E 's/^NAME=.*/NAME="CrystalOS"/; s/^PRETTY_NAME=.*/PRETTY_NAME="CrystalOS '"$(rpm -E %fedora)"'"/; /^(VARIANT|VARIANT_ID|HOME_URL|DOCUMENTATION_URL|SUPPORT_URL|BUG_REPORT_URL|DEFAULT_HOSTNAME)=/d' /usr/lib/os-release
printf 'VARIANT_ID=%s\nHOME_URL="https://github.com/laghert/CrystalOS"\nDEFAULT_HOSTNAME="crystal"\n' "$desktop" >>/usr/lib/os-release
# Usługi, które wydłużają start albo nic nie robią na domowym komputerze: czekanie na sieć,
# przebudowa indeksu appstream i stron man, repozytorium Flatpak Fedory (mamy Flathub), mcelog (nie działa
# z nowymi procesorami), logowanie domenowe i pamięć podręczna dnf.
for unit in NetworkManager-wait-online.service fedora-atomic-desktop-appstream-cache-refresh.service \
    fedora-atomic-desktop-mandb-update.service \
    flatpak-add-fedora-repos.service mcelog.service sssd.service dnf-makecache.timer; do
    systemctl disable "$unit" 2>/dev/null || true
done
systemctl set-default graphical.target
ldconfig
# Ekran startowy siedzi w initramfs: bez przebudowy zostałby na nim znak wodny Fedory.
mkdir -p "$(realpath /root)"
DRACUT_NO_XATTR=1 dracut --force --no-hostonly --reproducible --zstd --add ostree \
    --kver "$kernel" "/usr/lib/modules/$kernel/initramfs.img"
chmod 600 "/usr/lib/modules/$kernel/initramfs.img"
glib-compile-schemas /usr/share/glib-2.0/schemas
gtk4-update-icon-cache -f -t /usr/share/icons/hicolor 2>/dev/null || true
update-desktop-database /usr/share/applications

# Każdy plik wykonywalny musi mieć komplet bibliotek.
missing=0
for f in /usr/bin/{lfiles,lvideos,lterm,lstore,amethyst,llwm,crystal-*} /usr/libexec/XDGPortaLL /usr/lib/wayfire/*.so; do
    [[ -f $f ]] || continue
    if ldd "$f" 2>/dev/null | grep 'not found'; then
        echo "brak bibliotek: $f" >&2
        missing=1
    fi
done
((missing == 0))
# Przeglądarkę wybiera się w instalatorze (Flatpak); druga kopia w obrazie tylko by się myliła.
dnf -y remove firefox firefox-langpacks
# RPM Fusion (m.in. Steam i kodeki) dla pakietów doinstalowywanych na komputerze. Dopiero na końcu,
# żeby nie zmieniać tego, z czego składa się sam obraz.
dnf -y install \
    "https://mirrors.rpmfusion.org/free/fedora/rpmfusion-free-release-$(rpm -E %fedora).noarch.rpm" \
    "https://mirrors.rpmfusion.org/nonfree/fedora/rpmfusion-nonfree-release-$(rpm -E %fedora).noarch.rpm"
dnf clean all
rm -rf /var/cache/* /var/log/* /var/lib/dnf
