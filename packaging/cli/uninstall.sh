#!/bin/sh
set -eu

case "$*" in ''|--purge) ;; *) echo 'Usage: uninstall.sh [--purge]' >&2; exit 1 ;; esac
# The package build writes the names of its channel here.
name='Text Chat Overlay'
package=text-chat-overlay
profile=text-chat-overlay

for proc in /proc/[0-9]*; do
    exe=$(readlink "$proc/exe") || continue
    case $exe in
        */"$package"|*"/$package (deleted)")
            echo "Quit $name from the tray and retry." >&2; exit 1 ;;
    esac
done

if [ "$(dpkg-query -W -f='${db:Status-Status}' "$package" 2>/dev/null)" = installed ]; then
    sudo apt-get remove -y "$package"
fi

data=${XDG_DATA_HOME:-${HOME:?}/.local/share}
config=${XDG_CONFIG_HOME:-${HOME:?}/.config}
dir="$data/TextChatOverlay"
# install.sh manages only the release.
if [ "$package" = text-chat-overlay ] && [ ! -L "$dir" ] && [ -f "$dir/.tco-version" ] && [ ! -L "$dir/.tco-version" ]; then
    for link in "$data/applications/text-chat-overlay.desktop" "$data/icons/hicolor/256x256/apps/text-chat-overlay.png"; do
        if [ "$(readlink "$link")" = "$dir/${link##*/}" ]; then rm "$link"; fi
    done
    for file in "$name.AppImage" INSTALL.txt text-chat-overlay-keepabove.kwinrule uninstall.sh \
        text-chat-overlay.desktop text-chat-overlay.png .tco-version; do
        rm -f "${dir:?}/${file:?}"
    done
    rmdir "$dir" 2>/dev/null || :
fi
if [ -f "$0" ]; then
    case $0 in */*) here=${0%/*} ;; *) here=. ;; esac
    for image in "${here:?}/${name:?}"-[0-9]*.AppImage; do
        if [ -f "$image" ]; then rm -f "${image:?}"; fi
    done
fi
rm -f "${config:?}/autostart/${name:?}.desktop"

group=text-chat-overlay-keepabove
rules=$(readlink -f "$config/kwinrulesrc" || :)
if [ -f "$rules" ] && grep -Fxq "[$group]" "$rules"; then
    for v in 6 5; do
        if command -v "kreadconfig$v" >/dev/null && command -v "kwriteconfig$v" >/dev/null; then
            names=$("kreadconfig$v" --file kwinrulesrc --group General --key rules)
            case ",$names," in *",$group,"*)
                kept=$(printf '%s' "$names" | awk -v RS=, -v group="$group" 'length && $0 != group {printf "%s%s", sep, $0; sep=","}')
                count=$(echo "$kept" | awk -F, '{print NF}')
                "kwriteconfig$v" --file kwinrulesrc --group General --key rules "$kept"
                "kwriteconfig$v" --file kwinrulesrc --group General --key count "$count" ;;
            esac
            # kwriteconfig cannot delete a whole group.
            tmp=$(mktemp "${rules%/*}/.kwinrulesrc.XXXXXXXX")
            trap 'rm -f "$tmp"' EXIT
            trap 'exit 1' HUP INT TERM
            awk -v header="[$group]" '/^\[/ {skip=($0==header)} !skip' "$rules" > "$tmp"
            mv "$tmp" "$rules"
            dbus-send --dest=org.kde.KWin /KWin org.kde.KWin.reconfigure || :
            break
        fi
    done
fi
if [ "${1:-}" = --purge ]; then
    cache=${XDG_CACHE_HOME:-${HOME:?}/.cache}
    rm -rf "${config:?}/${profile:?}" "${data:?}/${profile:?}" "${cache:?}/${profile:?}"
fi
echo "$name is removed. Delete an AppImage that you keep in another folder yourself."
