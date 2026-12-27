#!/bin/sh
# Installs Tearsheet for the current user. No sudo, nothing outside your home folder.
# usage: ./install.sh            install or update
#        ./install.sh --remove   uninstall (your pictures and settings stay)
set -eu
here=$(cd "$(dirname "$0")" && pwd)
bin="$HOME/.local/bin"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
own="$data/tearsheet"
model=tearsheet-model-1.bin
refresh() {
    command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$data/applications" 2>/dev/null || true
    command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -qtf "$data/icons/hicolor" 2>/dev/null || true
}
if [ "${1:-}" = "--remove" ]; then
    [ -x "$bin/tearsheet" ] && "$bin/tearsheet" --leave || true
    rm -f "$bin/tearsheet" "$data/applications/tearsheet.desktop" "$data/icons/hicolor/scalable/apps/tearsheet.svg" "$own/$model"
    refresh
    echo "Tearsheet is removed. Your pictures are still where they were."
    echo "In Chrome, remove the extension at chrome://extensions."
    exit 0
fi
if [ ! -f "$here/$model" ] && [ ! -f "$own/$model" ]; then
    echo "This is the small package for updates. The first time, take the one that ends in -full: it holds the search model."
    exit 1
fi
mkdir -p "$bin" "$own" "$data/applications" "$data/icons/hicolor/scalable/apps"
# Beside the old one first, so that an update works while the app is open.
if [ -f "$here/$model" ]; then
    install -m 644 "$here/$model" "$own/.$model.new"
    mv -f "$own/.$model.new" "$own/$model"
fi
install -m 755 "$here/tearsheet" "$bin/.tearsheet.new"
mv -f "$bin/.tearsheet.new" "$bin/tearsheet"
install -m 644 "$here/tearsheet.svg" "$data/icons/hicolor/scalable/apps/tearsheet.svg"
# The full path works even when ~/.local/bin isn't on PATH.
sed "s|^Exec=.*|Exec=\"$bin/tearsheet\" %F|" "$here/tearsheet.desktop" >"$data/applications/tearsheet.desktop"
refresh
missing=$(ldd "$bin/tearsheet" 2>/dev/null | awk '/not found/{print $1}')
[ -z "$missing" ] || echo "These libraries are missing: $missing"
if ! ldconfig -p 2>/dev/null | grep -q libvulkan.so.1; then
    echo "Vulkan is missing. On Ubuntu or Zorin: sudo apt install libvulkan1 mesa-vulkan-drivers"
fi
# Tells Chrome where the app is, and puts the extension's folder in place.
"$bin/tearsheet" --join || true
echo "Tearsheet is installed. Open it from the app menu, or run: $bin/tearsheet"
