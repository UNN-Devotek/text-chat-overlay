#!/bin/sh
set -eu

case "$*" in ''|--purge) ;; *) echo 'Usage: uninstall.sh [--purge]' >&2; exit 1 ;; esac
data=${XDG_DATA_HOME:-$HOME/.local/share}
config=${XDG_CONFIG_HOME:-$HOME/.config}
dir="$data/TextChatOverlay"
app="$dir/Text Chat Overlay.AppImage"
echo 'For the Debian package, run sudo apt remove text-chat-overlay.'
for proc in /proc/[0-9]*; do
    exe=$(readlink "$proc/exe") || continue
    case $exe in
        */text-chat-overlay|*'/text-chat-overlay (deleted)')
            echo 'Quit Text Chat Overlay from the tray and retry.' >&2; exit 1 ;;
    esac
done
if [ ! -L "$dir" ] && [ -f "$dir/.tco-version" ] && [ ! -L "$dir/.tco-version" ]; then
    for link in "$data/applications/text-chat-overlay.desktop" "$data/icons/hicolor/256x256/apps/text-chat-overlay.png"; do
        if [ "$(readlink "$link")" = "$dir/${link##*/}" ]; then rm "$link"; fi
    done
    login="$config/autostart/Text Chat Overlay.desktop"
    program=$(sed -n 's/^Exec="\(.*\)".*/\1/p' "$login" 2>/dev/null || :)
    # An AppImage knows its path without links.
    if [ -n "$program" ] && { [ "$program" = "$app" ] || [ "$program" = "$(readlink -f "$app")" ]; }; then rm "$login"; fi
    rm -f "$app" "$dir/INSTALL.txt" "$dir/text-chat-overlay-keepabove.kwinrule" \
        "$dir/text-chat-overlay.desktop" "$dir/text-chat-overlay.png" "$dir/.tco-version"
    rmdir "$dir" 2>/dev/null || :
fi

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
    rm -rf "$config/text-chat-overlay" "$data/text-chat-overlay" "${XDG_CACHE_HOME:-$HOME/.cache}/text-chat-overlay"
fi
