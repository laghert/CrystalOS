#!/usr/bin/bash
# Składa gotowy obraz systemu dla jednego środowiska (po packages.sh). Użycie: image.sh DE
set -euo pipefail
desktop=$1
case $desktop in
    crystalde | kde) dm=sddm ;;
    gnome) dm=gdm ;;
    xfce) dm=lightdm ;;
    *) echo "nieznane środowisko: $desktop" >&2; exit 2 ;;
esac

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
    printf '[Wayland]\nCompositorCommand=/usr/libexec/crystalos/greeter\n' >>/etc/sddm.conf.d/00-crystalos.conf
else
    rm -rf /usr/share/crystalos/greeter.ini
fi
systemctl enable "$dm.service" NetworkManager.service
systemctl enable crystalos-home-snapshot.timer
# Aktualizacje pobiera tylko nasza usługa (omija wersje, które nie wystartowały). Timer bootc
# potrafi sam restartować komputer.
systemctl enable crystalos-update.timer
systemctl enable systemd-sysext.service crystalos-apps-prune.service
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
# Początkujący szuka „Sklepu” i „Plików”, nie naszych marek; marka zostaje w opisie i słowach
# kluczowych, więc wyszukiwarka znajduje oba. Pliki .deb, .exe itd. otwiera sklep.
apps=/usr/share/applications
rename() { # plik, nazwa polska, nazwa angielska
    local file=$apps/$1 brand
    [[ -f $file ]] || return 0
    brand=$(sed -n '/^\[Desktop Entry\]/,/^\[Desktop Action/s/^Name=//p' "$file" | head -1)
    sed -i '/^\[Desktop Entry\]/,/^\[Desktop Action/{/^Name\(\[[a-z_]*\]\)\?=/d;s/^Keywords=/&'"$brand"';/}' "$file"
    sed -i '0,/^\[Desktop Entry\]/s//[Desktop Entry]\nName='"$3"'\nName[pl]='"$2"'/' "$file"
    grep -q '^Keywords=' "$file" || sed -i "0,/^\[Desktop Entry\]/s//[Desktop Entry]\nKeywords=$brand;/" "$file"
}
rename lstore.desktop Sklep Store
rename dev.crystalde.LFiles.desktop Pliki Files
rename lterm.desktop Terminal Terminal
rename dev.crystalde.LVideos.desktop Filmy Videos
rename dev.crystalos.Quartz.desktop "Aktualizacje i naprawa" "Updates and repair"
if [[ -f $apps/lstore.desktop ]]; then
    sed -i 's|^MimeType=.*|MimeType=application/vnd.flatpak;application/vnd.flatpak.ref;application/vnd.debian.binary-package;application/x-deb;application/x-rpm;application/vnd.appimage;application/x-iso9660-appimage;application/x-ms-dos-executable;application/x-msdownload;application/x-msdos-program;application/x-msi;application/vnd.microsoft.portable-executable;|' $apps/lstore.desktop
    # Amethyst zostaje jako polecenie, ale w menu nie dubluje sklepu.
    [[ ! -f $apps/dev.crystalde.Amethyst.desktop ]] || echo 'NoDisplay=true' >>$apps/dev.crystalde.Amethyst.desktop
fi

ldconfig
glib-compile-schemas /usr/share/glib-2.0/schemas
gtk4-update-icon-cache -f -t /usr/share/icons/hicolor 2>/dev/null || true
update-desktop-database /usr/share/applications

# Znak CrystalOS w „O systemie”; ekran startowy podmienia packages.sh.
sed -i '/^LOGO=/d' /usr/lib/os-release
echo 'LOGO=crystalos' >>/usr/lib/os-release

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
# RPM Fusion (m.in. Steam i kodeki) dla pakietów doinstalowywanych na komputerze. Dopiero na końcu,
# żeby nie zmieniać tego, z czego składa się sam obraz.
dnf -y install \
    "https://mirrors.rpmfusion.org/free/fedora/rpmfusion-free-release-$(rpm -E %fedora).noarch.rpm" \
    "https://mirrors.rpmfusion.org/nonfree/fedora/rpmfusion-nonfree-release-$(rpm -E %fedora).noarch.rpm"
dnf clean all
rm -rf /var/cache/* /var/log/* /var/lib/dnf
