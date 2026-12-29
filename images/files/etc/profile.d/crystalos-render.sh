# shellcheck shell=sh
# Bez obsługiwanego GPU (maszyna wirtualna, stary sprzęt) lepszy wolny pulpit niż czarny ekran.
export WLR_RENDERER_ALLOW_SOFTWARE=1

# Bez węzła renderującego nie ma czym liczyć grafiki i GTK bierze programowego Vulkana, który
# w maszynie wirtualnej zajmował ok. 370 MB więcej w samej powłoce. Cairo robi to samo taniej.
if [ -z "${GSK_RENDERER:-}" ]; then
    _crystalos_gpu=
    for _crystalos_node in "${CRYSTALOS_DRI:-/dev/dri}"/renderD*; do
        [ -e "$_crystalos_node" ] && _crystalos_gpu=1
    done
    [ -n "$_crystalos_gpu" ] || export GSK_RENDERER=cairo
    unset _crystalos_gpu _crystalos_node
fi
