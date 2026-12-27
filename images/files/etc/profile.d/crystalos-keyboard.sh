# shellcheck shell=sh
# Przełącznik układów (np. us,ua po Alt+Shift) dla sesji; sam układ pulpit ma w swoich ustawieniach.
if [ -r /etc/vconsole.conf ]; then
    _crystalos_xkb=$(sed -n 's/^XKBOPTIONS=//p' /etc/vconsole.conf | tr -d "\"'")
    [ -z "$_crystalos_xkb" ] || export XKB_DEFAULT_OPTIONS="$_crystalos_xkb"
    unset _crystalos_xkb
fi
