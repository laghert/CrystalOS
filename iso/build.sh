#!/usr/bin/bash
set -euxo pipefail
mkdir -p "$(realpath /root)"
# shellcheck disable=SC2046
dnf -y install --setopt=install_weak_deps=False $(cat /ctx/packages)

useradd --create-home installer
printf 'installer ALL=(root) NOPASSWD: /usr/bin/crystal-install-backend\n' >/etc/sudoers.d/installer
chmod 440 /etc/sudoers.d/installer
systemctl enable crystal-kiosk.service NetworkManager.service
systemctl disable bootc-fetch-apply-updates.timer || true
systemctl disable bootloader-update.service || true # nośnik jest tylko do odczytu
systemctl mask getty@tty1.service
systemctl set-default graphical.target

label=CrystalOS
# gpt_auto=0: systemd nie włącza sam partycji swap z dysków komputera. Dysk z włączonym swapem jest
# „w użyciu”, więc znikał z listy w instalatorze.
kargs="quiet rhgb root=live:CDLABEL=$label rd.live.image enforcing=0 systemd.gpt_auto=0"
if [[ ${TEST:-0} == 1 ]]; then
    # Wirtualne radio Wi-Fi i sztuczna bateria do testów bez prawdziwego sprzętu.
    dnf -y install --setopt=install_weak_deps=False dnsmasq "kernel-modules-internal-$(rpm -q --qf '%{VERSION}-%{RELEASE}' kernel-core)" || echo "bez modułów testowych"
    kargs="root=live:CDLABEL=$label rd.live.image enforcing=0 systemd.gpt_auto=0 console=tty0 console=ttyS0,115200"
    printf '[[registry]]\nprefix="ghcr.io/laghert/crystalos"\nlocation="10.0.2.2:5000/crystalos"\ninsecure=true\n' \
        >/etc/containers/registries.conf.d/99-crystalos-test.conf
    mkdir -p /etc/systemd/system/serial-getty@ttyS0.service.d
    printf '[Service]\nExecStart=\nExecStart=-/sbin/agetty --autologin root -L 115200 %%I vt102\n' \
        >/etc/systemd/system/serial-getty@ttyS0.service.d/autologin.conf
fi

# Znak CrystalOS na ekranie startowym. Dopiero po instalacji pakietów, bo motyw z pakietu
# przynosi własny (fedorowy) i nadpisałby nasz.
install -Dm644 /ctx/watermark.png /usr/share/plymouth/themes/spinner/watermark.png

# shellcheck disable=SC2012 # nazwy jąder nie mają spacji
kernel=$(ls /usr/lib/modules | head -1)
DRACUT_NO_XATTR=1 dracut -v --force --zstd --reproducible --no-hostonly \
    --add "dmsquash-live dmsquash-live-autooverlay" \
    "/usr/lib/modules/$kernel/initramfs.img" "$kernel"
# Bez tego sprawdzenia płyta z fedorowym znakiem przechodzi budowanie bez słowa.
lsinitrd -f usr/share/plymouth/themes/spinner/watermark.png "/usr/lib/modules/$kernel/initramfs.img" | cmp - /ctx/watermark.png

mkdir -p /boot/efi /usr/lib/bootc-image-builder
cp -a /usr/lib/efi/*/*/EFI /boot/efi/
cat >/usr/lib/bootc-image-builder/iso.yaml <<YAML
label: "$label"
grub2:
  timeout: 5
  entries:
    - name: "Zainstaluj CrystalOS"
      linux: "/images/pxeboot/vmlinuz $kargs"
      initrd: "/images/pxeboot/initrd.img"
    - name: "Zainstaluj CrystalOS (bezpieczna grafika)"
      linux: "/images/pxeboot/vmlinuz $kargs nomodeset"
      initrd: "/images/pxeboot/initrd.img"
YAML
dnf clean all
rm -rf /var/cache/* /var/log/*
