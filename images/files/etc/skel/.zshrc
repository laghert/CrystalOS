# Twoje ustawienia zsh: dopisuj poniżej. Domyślne CrystalOS aktualizują się razem z systemem.
# (W kontenerach Distrobox tego pliku może nie być, stąd warunek.)
if [[ -r /usr/share/crystalos/zshrc ]]; then
    source /usr/share/crystalos/zshrc
fi
