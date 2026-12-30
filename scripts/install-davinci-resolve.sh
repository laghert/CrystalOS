#!/usr/bin/env bash
# install-davinci-resolve.sh
# Pomocnik instalacji i naprawy DaVinci Resolve na Linuksie (CrystalOS / Arch / CachyOS / Fedora / KDE Wayland).
#
# Obsługuje znane problemy:
#   1. Brak reakcji na skróty klawiaturowe (Del, Ctrl+X, Space):
#      - Qt platform plugin "wayland" not found -> QT_QPA_PLATFORM=xcb
#      - Konflikt skrótów z KDE Global Menu (appmenu w kded6) -> tymczasowe wyłączenie przed startem
#   2. Brak ramki / problem z przeciąganiem okna (opcjonalna reguła KWin + wskazówki)
#   3. Konflikty starych bibliotek w /opt/resolve/libs (libglib, libgio, libgmodule, libgobject, libgdk_pixbuf)
#   4. Bezpieczna instalacja pluginów (.fuse / .drfx) z naprawą uprawnień chmod 644
#      oraz blokowaniem niekompatybilnych binarek Windows (PE32+ .ofx / .dll / Inno Setup .exe)
#   5. Diagnostyka ResolveDebug.txt (oddzielenie nieszkodliwych ostrzeżeń od prawdziwych błędów)

set -euo pipefail

RESOLVE_DIR="/opt/resolve"
RESOLVE_BIN="$RESOLVE_DIR/bin/resolve"
LAUNCHER_PATH="$HOME/.local/bin/davinci-resolve-launcher.sh"
DESKTOP_PATH="$HOME/.local/share/applications/DaVinciResolve.desktop"
FUSES_DIR="$HOME/.local/share/DaVinciResolve/Fusion/Fuses"
TEMPLATES_DIR="$HOME/.local/share/DaVinciResolve/Fusion/Templates"
RESOLVE_DEBUG="$HOME/.local/share/DaVinciResolve/logs/ResolveDebug.txt"

c_ok="\033[1;32m"
c_warn="\033[1;33m"
c_err="\033[1;31m"
c_info="\033[1;36m"
c_end="\033[0m"

info() { printf "${c_info}[INFO]${c_end} %s\n" "$*"; }
ok()   { printf "${c_ok}[OK]${c_end}   %s\n" "$*"; }
warn() { printf "${c_warn}[UWAGA]${c_end} %s\n" "$*"; }
err()  { printf "${c_err}[BŁĄD]${c_end} %s\n" "$*" >&2; }

usage() {
  cat <<'EOF'
Użycie:
  install-davinci-resolve.sh [OPCJE]

Opcje:
  --installer <plik.run|.zip>   Zainstaluj DaVinci Resolve (z SKIP_PACKAGE_CHECK=1)
  --setup-launcher              Utwórz launcher naprawiający klawiaturę/Wayland/appmenu + wpis .desktop
  --fix-libs                    Przenieś konfliktujące biblioteki z /opt/resolve/libs do libs/_disabled (sudo)
  --restore-libs                Przywróć biblioteki z /opt/resolve/libs/_disabled (sudo)
  --plugins <katalog>           Zainstaluj kompatybilne pluginy (.fuse, .drfx, .zip) z naprawą chmod 644
  --kwin-rule                   Dodaj regułę KWin ułatwiającą przenoszenie okna Resolve (tylko KDE)
  --doctor                      Sprawdź system, GPU, OpenCL, appmenu i log ResolveDebug.txt
  --all                         Wykonaj: --setup-launcher + --fix-libs + --doctor
  -h, --help                    Pokaż tę pomoc

Przykłady:
  ./install-davinci-resolve.sh --installer ~/Pobrane/DaVinci_Resolve_Linux.zip --all
  ./install-davinci-resolve.sh --plugins ~/Pobrane
  ./install-davinci-resolve.sh --doctor
EOF
}

install_resolve() {
  local src="$1"
  if [[ ! -f "$src" ]]; then
    err "Nie znaleziono pliku: $src"
    exit 1
  fi

  local work=""
  local run_file="$src"
  if [[ "$src" == *.zip ]]; then
    command -v unzip >/dev/null || { err "Brak narzędzia 'unzip'. Zainstaluj je i spróbuj ponownie."; exit 1; }
    work=$(mktemp -d)
    trap '[[ -n "${work:-}" ]] && rm -rf "$work"' EXIT
    info "Rozpakowuję $src..."
    unzip -q "$src" -d "$work"
    run_file=$(find "$work" -maxdepth 2 -type f -name "*.run" | head -n 1 || true)
    if [[ -z "$run_file" ]]; then
      err "W archiwum ZIP nie znaleziono instalatora .run."
      exit 1
    fi
  fi

  chmod +x "$run_file"
  info "Uruchamiam instalator z SKIP_PACKAGE_CHECK=1..."
  sudo SKIP_PACKAGE_CHECK=1 "$run_file" -i -y
  ok "Instalacja DaVinci Resolve zakończona."
}

setup_launcher() {
  mkdir -p "$(dirname "$LAUNCHER_PATH")" "$(dirname "$DESKTOP_PATH")"

  cat > "$LAUNCHER_PATH" <<'LAUNCHER'
#!/usr/bin/env bash
# Launcher DaVinci Resolve:
# - wymusza XCB (naprawia brak pluginu Qt "wayland")
# - tymczasowo wyłącza KDE Global Menu (appmenu) w kded6, aby uniknąć konfliktu skrótów
#   "Ambiguous shortcut overload: Del / Ctrl+X / Space"
set -uo pipefail

export QT_QPA_PLATFORM="${QT_QPA_PLATFORM:-xcb}"

QDBUS=""
if command -v qdbus6 >/dev/null 2>&1; then
  QDBUS="qdbus6"
elif command -v qdbus >/dev/null 2>&1; then
  QDBUS="qdbus"
fi

RESTORE_APPMENU=0
if [[ -n "$QDBUS" ]]; then
  if "$QDBUS" org.kde.kded6 /kded org.kde.kded6.loadedModules 2>/dev/null | grep -qx "appmenu"; then
    "$QDBUS" org.kde.kded6 /kded org.kde.kded6.unloadModule appmenu >/dev/null 2>&1 || true
    RESTORE_APPMENU=1
  fi
fi

# Przywrócenie appmenu po 20 s, gdy Resolve zarejestruje już własne akcje Qt
if [[ "$RESTORE_APPMENU" -eq 1 ]]; then
  (
    sleep 20
    "$QDBUS" org.kde.kded6 /kded org.kde.kded6.loadModule appmenu >/dev/null 2>&1 || true
  ) &
fi

exec /opt/resolve/bin/resolve "$@"
LAUNCHER
  chmod +x "$LAUNCHER_PATH"
  ok "Utworzono launcher: $LAUNCHER_PATH"

  local icon_path="$RESOLVE_DIR/graphics/DV_Resolve.png"
  [[ -f "$icon_path" ]] || icon_path="applications-multimedia"

  cat > "$DESKTOP_PATH" <<EOF
[Desktop Entry]
Version=1.0
Type=Application
Name=DaVinci Resolve
GenericName=DaVinci Resolve
Comment=Revolutionary new tools for editing, visual effects, color correction and professional audio post production
Path=$RESOLVE_DIR/
Exec=$LAUNCHER_PATH %u
Terminal=false
MimeType=application/x-resolveproj;
Icon=$icon_path
StartupNotify=true
StartupWMClass=resolve
Categories=AudioVideo;AudioVideoEditing;Video;Graphics;
EOF

  if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$HOME/.local/share/applications" >/dev/null 2>&1 || true
  fi
  ok "Utworzono lokalny skrót: $DESKTOP_PATH"
}

fix_libs() {
  local libs_dir="$RESOLVE_DIR/libs"
  local disabled_dir="$libs_dir/_disabled"
  if [[ ! -d "$libs_dir" ]]; then
    warn "Katalog $libs_dir nie istnieje — pomijam --fix-libs."
    return 0
  fi

  info "Przenoszę konfliktujące biblioteki z $libs_dir do $disabled_dir..."
  sudo mkdir -p "$disabled_dir"
  local moved=0
  local pattern
  for pattern in 'libglib-2.0.so*' 'libgio-2.0.so*' 'libgmodule-2.0.so*' 'libgobject-2.0.so*' 'libgdk_pixbuf-2.0.so*'; do
    for f in "$libs_dir"/$pattern; do
      [[ -e "$f" || -L "$f" ]] || continue
      sudo mv "$f" "$disabled_dir/"
      moved=$((moved + 1))
    done
  done

  if [[ "$moved" -gt 0 ]]; then
    ok "Przeniesiono $moved bibliotek do $disabled_dir (systemowe wersje przejmą obsługę)."
  else
    info "Brak nowych bibliotek do przeniesienia (prawdopodobnie już naprawione)."
  fi
}

restore_libs() {
  local libs_dir="$RESOLVE_DIR/libs"
  local disabled_dir="$libs_dir/_disabled"
  if [[ ! -d "$disabled_dir" ]]; then
    info "Katalog $disabled_dir nie istnieje — nie ma czego przywracać."
    return 0
  fi
  sudo mv "$disabled_dir"/* "$libs_dir"/
  sudo rmdir "$disabled_dir" || true
  ok "Przywrócono oryginalne biblioteki Resolve."
}

install_plugins() {
  local src_dir="$1"
  if [[ ! -d "$src_dir" ]]; then
    err "Katalog pluginów nie istnieje: $src_dir"
    exit 1
  fi

  mkdir -p "$FUSES_DIR" "$TEMPLATES_DIR"
  local installed_fuses=0
  local installed_drfx=0
  local skipped_win=0

  # 1. Pliki .fuse i .drfx leżące bezpośrednio w katalogu
  shopt -s nullglob
  for f in "$src_dir"/*.fuse; do
    install -m 644 "$f" "$FUSES_DIR/"
    ok "Zainstalowano Fuse: $(basename "$f") (chmod 644)"
    installed_fuses=$((installed_fuses + 1))
  done

  for f in "$src_dir"/*.drfx; do
    install -m 644 "$f" "$TEMPLATES_DIR/"
    ok "Zainstalowano DRFX: $(basename "$f") (chmod 644)"
    installed_drfx=$((installed_drfx + 1))
  done

  # 2. Archiwa ZIP (wyciągamy wyłącznie .fuse i .drfx, pomijamy binarki Windows)
  if command -v unzip >/dev/null 2>&1; then
    for z in "$src_dir"/*.zip; do
      local tmp
      tmp=$(mktemp -d)
      info "Sprawdzam archiwum: $(basename "$z")"
      if unzip -q "$z" -d "$tmp" 2>/dev/null; then
        while IFS= read -r -d '' item; do
          install -m 644 "$item" "$FUSES_DIR/"
          ok "  -> Fuse: $(basename "$item") (chmod 644)"
          installed_fuses=$((installed_fuses + 1))
        done < <(find "$tmp" -type f -iname "*.fuse" -print0)

        while IFS= read -r -d '' item; do
          install -m 644 "$item" "$TEMPLATES_DIR/"
          ok "  -> DRFX: $(basename "$item") (chmod 644)"
          installed_drfx=$((installed_drfx + 1))
        done < <(find "$tmp" -type f -iname "*.drfx" -print0)

        while IFS= read -r -d '' item; do
          if command -v file >/dev/null 2>&1 && file "$item" | grep -qiE "PE32|MS Windows|DLL"; then
            warn "  -> POMINIĘTO (binarka Windows PE32+/DLL): $(basename "$item")"
            skipped_win=$((skipped_win + 1))
          else
            warn "  -> Znaleziono OpenFX ($(basename "$item")): sprawdź ręcznie, czy to natywne linuksowe .so"
          fi
        done < <(find "$tmp" -type f -iname "*.ofx" -print0)
      else
        warn "Nie udało się rozpakować: $(basename "$z")"
      fi
      rm -rf "$tmp"
    done
  else
    warn "Brak 'unzip' — pomijam archiwa .zip."
  fi

  # 3. Ostrzeżenie dla instalatorów .exe (często Inno Setup 6.7+ i Windows DLL)
  for exe in "$src_dir"/*.exe; do
    warn "POMINIĘTO instalator Windows (.exe): $(basename "$exe")"
    warn "  Natywne DaVinci Resolve na Linuksie ładuje tylko linuksowe .so (OpenFX) lub wieloplatformowe .fuse/.drfx."
    skipped_win=$((skipped_win + 1))
  done
  shopt -u nullglob

  info "Podsumowanie pluginów: $installed_fuses × .fuse, $installed_drfx × .drfx, $skipped_win × pominięte (Windows)."
}

add_kwin_rule() {
  local rules_file="$HOME/.config/kwinrulesrc"
  if [[ ! -f "$rules_file" ]]; then
    warn "Brak $rules_file (wygląda na to, że nie używasz KDE/KWin)."
    return 0
  fi
  if grep -q "DaVinci Resolve window fix" "$rules_file"; then
    info "Reguła KWin dla DaVinci Resolve już istnieje."
    return 0
  fi

  local backup="$rules_file.bak.$(date +%s)"
  cp "$rules_file" "$backup"
  info "Utworzono kopię zapasową: $backup"

  cat >> "$rules_file" <<'EOF'

[davinci-resolve-fix]
Description=DaVinci Resolve window fix
wmclass=resolve
wmclassmatch=1
noborder=false
noborderrule=2
EOF
  ok "Dodano regułę KWin w $rules_file."
  info "Przeładuj KWin lub użyj obejścia: Meta + LPM (przeciąganie) albo Alt+F3 -> Przenieś."
}

doctor() {
  echo "=== Diagnostyka DaVinci Resolve ==="
  if [[ -x "$RESOLVE_BIN" ]]; then
    ok "Znaleziono binarkę: $RESOLVE_BIN"
  else
    warn "Brak binarki: $RESOLVE_BIN"
  fi

  if [[ -x "$LAUNCHER_PATH" ]]; then
    ok "Launcher istnieje: $LAUNCHER_PATH"
  else
    warn "Brak launchera (uruchom z --setup-launcher)."
  fi

  # Sprawdzenie KDE appmenu
  local qdbus=""
  command -v qdbus6 >/dev/null 2>&1 && qdbus="qdbus6"
  [[ -z "$qdbus" ]] && command -v qdbus >/dev/null 2>&1 && qdbus="qdbus"
  if [[ -n "$qdbus" ]]; then
    if "$qdbus" org.kde.kded6 /kded org.kde.kded6.loadedModules 2>/dev/null | grep -qx "appmenu"; then
      warn "Moduł KDE 'appmenu' jest aktywny — może psuć skróty (Del, Ctrl+X, Space). Launcher wyłączy go przy starcie."
    else
      ok "Moduł KDE 'appmenu' nie jest aktywny (brak konfliktu skrótów)."
    fi
  else
    info "Nie wykryto qdbus/qdbus6 (prawdopodobnie sesja nie-KDE, np. CrystalDE/Wayfire — brak problemu appmenu)."
  fi

  # GPU i OpenCL
  if command -v nvidia-smi >/dev/null 2>&1; then
    ok "Sterownik NVIDIA aktywny: $(nvidia-smi --query-gpu=name,driver_version --format=csv,noheader | head -n 1)"
  elif command -v clinfo >/dev/null 2>&1; then
    info "OpenCL platformy: $(clinfo -l 2>/dev/null | head -n 4 | tr '\n' ' ')"
  else
    warn "Nie wykryto nvidia-smi ani clinfo — upewnij się, że masz zainstalowany runtime OpenCL/CUDA."
  fi

  # Analiza ResolveDebug.txt
  if [[ -f "$RESOLVE_DEBUG" ]]; then
    info "Ostatnie istotne wpisy w ResolveDebug.txt (z pominięciem nieszkodliwych ostrzeżeń):"
    grep -iE "ERROR|WARN" "$RESOLVE_DEBUG" \
      | grep -vE "ArriImageSdk|ProRes RAW SDK|FusionUtils.*hotkey definition JSON|viewStereoSwitchEye" \
      | tail -n 15 || ok "Brak nietypowych błędów poza znanymi ostrzeżeniami."
    echo ""
    info "Znane nieszkodliwe ostrzeżenia (nie blokują klawiatury ani edycji):"
    echo "  • ArriImageSdk Some requested platforms could not be loaded"
    echo "  • ProRes RAW SDK: unable to open /usr/local/lib/proresraw/plugins"
    echo "  • FusionUtils: hotkey definition JSON string is not valid"
    echo "  • UI.ActionManager: viewStereoSwitchEyeLeft/Right"
  fi

  echo ""
  info "Wskazówka dot. przeciągania okna bez ramki:"
  echo "  • Meta + Lewy przycisk myszy (działa na KDE Wayland oraz Wayfire/CrystalDE)"
  echo "  • Na KDE: Alt + F3 -> Przenieś / odznacz Zmaksymalizuj"
}

if [[ $# -eq 0 ]]; then
  usage
  exit 0
fi

while [[ $# -gt 0 ]]; do
  case "$1" in
    --installer)
      shift
      [[ $# -gt 0 ]] || { err "Brak ścieżki do instalatora."; exit 1; }
      install_resolve "$1"
      ;;
    --setup-launcher)
      setup_launcher
      ;;
    --fix-libs)
      fix_libs
      ;;
    --restore-libs)
      restore_libs
      ;;
    --plugins)
      shift
      [[ $# -gt 0 ]] || { err "Brak katalogu z pluginami."; exit 1; }
      install_plugins "$1"
      ;;
    --kwin-rule)
      add_kwin_rule
      ;;
    --doctor)
      doctor
      ;;
    --all)
      setup_launcher
      fix_libs
      doctor
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      err "Nieznana opcja: $1"
      usage
      exit 1
      ;;
  esac
  shift
done
