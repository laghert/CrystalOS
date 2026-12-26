#!/usr/bin/bash
# Kompiluje kompozytor, CrystalDE, aplikacje L* i narzędzia CrystalOS. Wynik: /out (drzewo /).
set -euo pipefail
export CARGO_HOME=/var/cache/cargo CARGO_TARGET_DIR_BASE=/var/cache/target
export USER=${USER:-root} HOME=${HOME:-/root}
# Wolniejsza kompilacja, szybsze i mniejsze programy.
export CARGO_PROFILE_RELEASE_LTO=thin CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 CARGO_PROFILE_RELEASE_STRIP=true
OUT=/out
mkdir -p $OUT/usr/bin $OUT/usr/share

cargo_build() { # katalog, opcje cargo...
    local dir=$1
    shift
    (cd "$dir" && CARGO_TARGET_DIR="$CARGO_TARGET_DIR_BASE/$(basename "$dir")" cargo build --release "$@")
}
bin() { echo "$CARGO_TARGET_DIR_BASE/$1/release/$2"; }

echo "== llwm"
cd /src/llwm
# Wtyczki crystal-anim/overview dostarcza CrystalDE (budowane niżej, po instalacji nagłówków);
# kopie w llwm nie kompilują się na czystym systemie (brak zadeklarowanych zależności).
sed -i -E "/^[[:space:]]*'crystal-(anim|overview)',$/d" plugins/meson.build
if grep -qE "'crystal-(anim|overview)'" plugins/meson.build; then exit 1; fi
# Bez GPU (maszyna wirtualna) Mesa rysuje w tle na procesorze i na ekran trafia niedokończona klatka:
# po odblokowaniu zostawał stary obraz. Tylko wtedy czekamy na koniec rysowania.
pass=subprojects/wlroots-vkfx/render/gles2/pass.c
sed -i 's|^\t\tglFlush();$|\t\tstatic int software = -1;\n\t\tif (software < 0) {\n\t\t\tconst char *name = (const char *)glGetString(GL_RENDERER);\n\t\t\tsoftware = name \&\& strstr(name, "llvmpipe") != NULL;\n\t\t}\n\t\tif (software) {\n\t\t\tglFinish();\n\t\t} else {\n\t\t\tglFlush();\n\t\t}|' "$pass"
grep -q '#include <string.h>' "$pass" || sed -i '1i #include <string.h>' "$pass"
grep -q llvmpipe "$pass"
meson setup build --prefix=/usr --libdir=lib --buildtype=release \
    -Dvulkan_effects=true -Duse_system_wlroots=disabled -Duse_system_wfconfig=disabled -Dtests=disabled \
    -Dwerror=false -Dwlroots-vkfx:werror=false \
    "-Dcpp_args=-I/src/llwm/plugins/ipc -I/src/llwm/subprojects/wf-json" # dla crystal-tile
ninja -C build
ninja -C build install
DESTDIR=$OUT ninja -C build install
echo /usr/lib >/etc/ld.so.conf.d/crystalde.conf
install -Dm644 /etc/ld.so.conf.d/crystalde.conf $OUT/etc/ld.so.conf.d/crystalde.conf
ldconfig

echo "== CrystalDE"
cd /src/CrystalDE
# Do czasu wypchnięcia zmiany w CrystalDE: pozwól instalować w /usr (w atomic /usr/local to /var).
# shellcheck disable=SC2016 # ${...} ma zostać dosłownie w install.sh
grep -q CRYSTAL_SYSTEM_PREFIX install.sh ||
    sed -i 's|BIN_DIR=/usr/local/bin$|BIN_DIR="${CRYSTAL_SYSTEM_PREFIX:-/usr/local}/bin"|' install.sh
grep -q CRYSTAL_SYSTEM_PREFIX install.sh
cargo_build /src/CrystalDE --workspace --bins
ln -sfn "$CARGO_TARGET_DIR_BASE/CrystalDE" target
DESTDIR=$OUT CRYSTAL_SYSTEM_PREFIX=/usr PKG_CONFIG_PATH=/usr/lib/pkgconfig ./install.sh --cli --skip-build
# Meson instaluje wtyczki CrystalDE do lib64, a llwm szuka ich w /usr/lib/wayfire.
mv $OUT/usr/lib64/wayfire/*.so $OUT/usr/lib/wayfire/
for plugin in crystal-anim crystal-overview crystal-decor; do
    test -f "$OUT/usr/lib/wayfire/lib$plugin.so"
done

echo "== XDGPortaLL"
cargo_build /src/XDGPortaLL
CARGO_TARGET_DIR="$CARGO_TARGET_DIR_BASE/XDGPortaLL" make -C /src/XDGPortaLL install \
    DESTDIR=$OUT PREFIX=/usr LIBEXECDIR=/usr/libexec CARGO_TARGET_DIR="$CARGO_TARGET_DIR_BASE/XDGPortaLL"
# install.sh wybiera portal na podstawie plików hosta, więc ustawiamy go jawnie.
sed -i 's/^default=gtk$/default=xdgportall;gtk/' $OUT/usr/share/xdg-desktop-portal/crystalde-portals.conf

echo "== LFiles"
cargo_build /src/LFiles
install -Dm755 "$(bin LFiles lfiles)" $OUT/usr/bin/lfiles
mkdir -p $OUT/usr/share/lfiles && cp -r /src/LFiles/data $OUT/usr/share/lfiles/
install -Dm644 -t $OUT/usr/share/applications /src/LFiles/data/dev.crystalde.LFiles.desktop
install -Dm644 -t $OUT/usr/share/icons/hicolor/scalable/apps /src/LFiles/data/icons/hicolor/scalable/apps/dev.crystalde.LFiles.svg
printf '[D-BUS Service]\nName=dev.crystalde.LFiles\nExec=/usr/bin/lfiles --gapplication-service\n' |
    install -Dm644 /dev/stdin $OUT/usr/share/dbus-1/services/dev.crystalde.LFiles.service

echo "== LVideos"
cargo_build /src/LVideos
install -Dm755 "$(bin LVideos lvideos)" $OUT/usr/bin/lvideos
install -Dm644 -t $OUT/usr/share/applications /src/LVideos/data/dev.crystalde.LVideos.desktop
mkdir -p $OUT/usr/share/icons && cp -r /src/LVideos/data/icons/hicolor $OUT/usr/share/icons/

echo "== LTerm"
cargo_build /src/LTerm --bins
install -Dm755 -t $OUT/usr/bin "$(bin LTerm lterm)" "$(bin LTerm crystal-term)"
install -Dm644 -t $OUT/usr/share/applications /src/LTerm/data/lterm.desktop
install -Dm644 /src/LTerm/data/lterm.svg $OUT/usr/share/icons/hicolor/scalable/apps/lterm.svg

echo "== LStore"
cargo_build /src/LStore
install -Dm755 "$(bin LStore lstore)" $OUT/usr/bin/lstore
install -Dm644 -t $OUT/usr/share/applications /src/LStore/lstore.desktop
install -Dm644 /src/LStore/assets/lstore.svg $OUT/usr/share/icons/hicolor/scalable/apps/lstore.svg

echo "== lpm"
if [[ -d /src/lpm ]]; then
    cargo_build /src/lpm --locked
    install -Dm755 "$(bin lpm lpm)" $OUT/usr/bin/lpm
fi

echo "== Amethyst"
if [[ -d /src/Amethyst ]]; then
    cargo_build /src/Amethyst --locked
    install -Dm755 "$(bin Amethyst amethyst)" $OUT/usr/bin/amethyst
    install -Dm644 -t $OUT/usr/share/applications /src/Amethyst/data/dev.crystalde.Amethyst.desktop
    install -Dm644 -t $OUT/usr/share/icons/hicolor/scalable/apps /src/Amethyst/data/dev.crystalde.Amethyst.svg
fi

echo "== Ikony WhiteSur"
mkdir -p $OUT/usr/share/icons
(cd /src/WhiteSur && ./install.sh -d $OUT/usr/share/icons)
test -d $OUT/usr/share/icons/WhiteSur-dark

echo "== CrystalOS"
cargo_build /src/CrystalOS --locked -p crystal-firstboot
install -Dm755 -t $OUT/usr/bin "$(bin CrystalOS crystal-firstboot)"
cargo_build /src/CrystalOS --locked -p quartz
install -Dm755 -t $OUT/usr/bin "$(bin CrystalOS quartz)"
install -Dm644 -t $OUT/usr/share/applications /src/CrystalOS/crates/quartz/data/dev.crystalos.Quartz.desktop
install -Dm644 -t $OUT/usr/share/icons/hicolor/scalable/apps /src/CrystalOS/crates/quartz/data/dev.crystalos.Quartz.svg
