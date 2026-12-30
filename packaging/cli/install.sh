#!/bin/sh
set -eu

die() { echo "$*" >&2; exit 1; }
format=auto
plan=no
while [ "$#" -gt 0 ]; do
    case $1 in
        --print-plan) plan=yes ;;
        --format) [ "$#" -gt 1 ] || die 'Expected auto, deb or appimage.'; shift; format=$1 ;;
        --format=*) format=${1#*=} ;;
        *) die "Usage: install.sh [--print-plan] [--format auto|appimage|deb]" ;;
    esac
    shift
done

if [ -r /etc/os-release ]; then . /etc/os-release; fi
manager=none
for tool in apt-get dnf pacman zypper apk; do
    if command -v "$tool" >/dev/null; then manager=$tool; break; fi
done
deb=no
case " ${ID:-} ${ID_LIKE:-} " in
    *" debian "*|*" ubuntu "*) if [ "$manager" = apt-get ]; then deb=yes; fi ;;
esac
desktop=${XDG_CURRENT_DESKTOP:-unknown}
case $desktop in
    *KDE*) compositor=KWin ;;
    *GNOME*) compositor=Mutter ;;
    *) compositor=$desktop ;;
esac
fuse=no
if [ -c /dev/fuse ] && { command -v fusermount3 || command -v fusermount; } >/dev/null; then fuse=yes; fi
if [ "$format" = auto ]; then
    format=appimage
    if [ "$deb" = yes ] && [ -t 0 ]; then
        format=deb
        if [ "$plan" = no ]; then
            printf 'Install system-wide with apt-get? [Y/n] '
            read -r answer || exit 1
            case $answer in n|N|no|No|NO) format=appimage ;; esac
        fi
    fi
fi
case $format in
    deb) [ "$deb" = yes ] || die 'Debian or Ubuntu with apt-get required.' ;;
    appimage) ;;
    *) die 'Expected auto, deb or appimage.' ;;
esac
echo "distribution=${ID:-unknown} manager=$manager compositor=$compositor session=${XDG_SESSION_TYPE:-unknown} fuse=$fuse format=$format"
extra=
if [ "$format" = appimage ] && [ "$fuse" = no ]; then extra=' --appimage-extract-and-run'; echo "$extra"; fi
[ "$plan" = no ] || exit 0

data=${XDG_DATA_HOME:-$HOME/.local/share}
dir="$data/TextChatOverlay"
app="$dir/Text Chat Overlay.AppImage"
marker="$dir/.tco-version"
if [ "$format" = deb ]; then
    [ -t 0 ] && command -v sudo >/dev/null || die 'Run in a terminal with sudo.'
    current=$(dpkg-query -W -f='${Version}' text-chat-overlay 2>/dev/null || true)
    target=/usr/bin/text-chat-overlay
    stage=$(mktemp -d)
else
    mkdir -p "$dir"
    [ ! -L "$dir" ] && [ ! -L "$app" ] && [ ! -L "$marker" ] || die 'Unexpected link in the installation.'
    current=
    if [ -f "$app" ]; then current=$(cat "$marker") || die 'Unmanaged AppImage.'; fi
    target=$app
    stage=$(mktemp -d "$dir/.stage.XXXXXXXX")
fi
trap 'rm -rf "$stage"' EXIT
trap 'exit 1' HUP INT TERM
base=https://github.com/UNN-Devotek/text-chat-overlay/releases
download() { curl -qfsSL --proto '=https' -o "$2" "$1"; }
download "$base/latest/download/index.json" "$stage/index"
version=$(sed -nE '1s/^\{"version":"([0-9]+\.[0-9]+\.[0-9]+)","files":\[$/\1/p' "$stage/index")
entry=$(grep -F "{\"kind\":\"linux-$format\"," "$stage/index") || die 'Invalid release index.'
url=$(echo "$entry" | sed -nE 's/^.*"url":"([^"]+)".*$/\1/p')
size=$(echo "$entry" | sed -nE 's/^.*"size":([0-9]+),.*$/\1/p')
hash=$(echo "$entry" | sed -nE 's/^.*"sha256":"([a-f0-9]{64})"\},?$/\1/p')
[ -n "$version" ] && [ "${#hash}" = 64 ] || die 'Invalid release index.'
case $url in "$base"/download/*) ;; *) die 'Unexpected download URL.' ;; esac
if [ -n "$current" ] && [ "$(printf '%s\n' "$version" "$current" | sort -V | tail -n 1)" = "$current" ]; then
    printf 'Installed: %s. Latest release: %s. Install it again? [y/N] ' "$current" "$version"
    [ -t 0 ] && read -r answer || exit 0
    case $answer in y|Y|yes|Yes|YES) ;; *) exit 0 ;; esac
fi

file="$stage/overlay.$format"
download "$url" "$file"
[ "$(wc -c < "$file")" = "$size" ] || die 'Size mismatch.'
actual=$(sha256sum < "$file")
[ "${actual%% *}" = "$hash" ] || die 'SHA-256 mismatch.'

stopped=no
stop_overlay() {
    [ -f "$target" ] || return 0
    uid=$(id -u)
    image=$(readlink -f "$target")
    for proc in /proc/[0-9]*; do
        read -r name < "$proc/comm" || continue
        case $name in text-chat-overl*) ;; *) continue ;; esac
        [ "$(stat -c %u "$proc")" = "$uid" ] || continue
        exe=$(readlink "$proc/exe") || continue
        case $exe in
            /usr/bin/text-chat-overlay) [ "$format" = deb ] || continue ;;
            */usr/bin/text-chat-overlay)
                [ "$format" = appimage ] && grep -zFxq "APPIMAGE=$image" "$proc/environ" || continue ;;
            *) continue ;;
        esac
        kill -TERM "${proc##*/}" || continue
        stopped=yes
        # The overlay takes up to 12 s to save and to restore the desktop.
        for delay in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15; do
            [ -d "$proc" ] || break
            sleep 1
        done
        [ ! -d "$proc" ] || die 'Quit Text Chat Overlay and retry.'
    done
}
reopen_overlay() {
    # shellcheck disable=SC2086 # Without FUSE this is one option, else nothing.
    if [ "$stopped" = yes ]; then setsid "$target" $extra </dev/null >/dev/null 2>&1 & fi
}

if [ "$format" = deb ]; then
    stop_overlay
    sudo apt-get install --reinstall "$file" || { reopen_overlay; exit 1; }
    reopen_overlay
    exit 0
fi
chmod +x "$file"
(cd "$stage" && ./overlay.appimage --appimage-extract 'usr/share/*' >/dev/null)
share="$stage/squashfs-root/usr/share"
icon="$data/icons/hicolor/256x256/apps"
mkdir -p "$icon" "$data/applications"
for link in "$icon/text-chat-overlay.png" "$data/applications/text-chat-overlay.desktop"; do
    if [ -e "$link" ] || [ -L "$link" ]; then
        [ "$(readlink "$link")" = "$dir/${link##*/}" ] || die "Unmanaged file: $link"
    else
        ln -s "$dir/${link##*/}" "$link"
    fi
done
cp "$share/doc/text-chat-overlay/INSTALL.txt" "$dir/"
cp "$share/text-chat-overlay/text-chat-overlay-keepabove.kwinrule" "$share/text-chat-overlay/uninstall.sh" "$dir/"
cp "$share/icons/hicolor/256x256/apps/text-chat-overlay.png" "$dir/"
cat > "$stage/text-chat-overlay.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Text Chat Overlay
Exec="$app"$extra
Icon=text-chat-overlay
Categories=Game;
Terminal=false
DESKTOP
mv "$stage/text-chat-overlay.desktop" "$dir/"
echo "$version" > "$stage/version"
stop_overlay
if [ -f "$app" ]; then ln "$app" "$stage/previous"; fi
mv -fT "$file" "$app"
if ! mv -fT "$stage/version" "$marker"; then
    if [ -f "$stage/previous" ]; then mv -fT "$stage/previous" "$app"; else rm "$app"; fi
    die 'Failed to update the version marker.'
fi
reopen_overlay
