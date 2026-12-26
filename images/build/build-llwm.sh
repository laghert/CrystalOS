#!/usr/bin/bash
# Kompozytor llwm w osobnej warstwie: kompiluje się tylko po zmianie jego przypiętej wersji.
set -euo pipefail
export USER=${USER:-root} HOME=${HOME:-/root}
OUT=/out-llwm
mkdir -p $OUT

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
