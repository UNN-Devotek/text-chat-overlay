<img src="assets/icon/text-chat-overlay.svg" width="96" alt="Text Chat Overlay icon">

# Text Chat Overlay

A chat overlay for Fallout 76 on Windows and Linux, built with Tauri 2, Rust, React and TypeScript.
It connects to the Text Chat service and replaces the overlay of
[Fallout Chat Mod](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod).

Unofficial fan project — not affiliated with, endorsed, or sponsored by Bethesda Softworks or ZeniMax Media. Fallout® is a trademark of ZeniMax Media, Inc.

## Installation

Extract ZIP files before running the overlay.
Choose one format for your system.

| System and format | Installation |
| --- | --- |
| Windows x64 setup | Run the setup EXE. Allow the installer to download WebView2 Evergreen if needed. |
| Windows x64 portable | Install WebView2 Evergreen. Run the portable EXE from a writable folder. Keep `TCOData` beside it when moving or updating the app. |
| Linux x64 AppImage | Make the AppImage executable in file properties and open it. If FUSE is unavailable, run it with `--appimage-extract-and-run`. |
| Linux x64 Debian package | In the folder containing the package, run `sudo apt install "./Text Chat Overlay-1.0.0.deb"` with your actual filename. |

Linux requires glibc 2.35 or newer and WebKitGTK 4.1. The packaging targets Ubuntu 22.04
and Debian 12. See [Linux desktops](docs/overlay/window-and-rendering.md#linux-desktops)
for window stacking and session requirements.

Set the display mode of Fallout 76 to Borderless Windowed. No overlay can show over exclusive fullscreen.
On Linux, do not run the game inside gamescope. Install `kdotool` on KDE Wayland or `xdotool` on X11.
Without it the overlay does not hide with the game, and its keys stay active in other programs.

From the first public release on, these commands install the overlay or update it:

```powershell
irm https://github.com/UNN-Devotek/text-chat-overlay/releases/latest/download/install.ps1 | iex
```

```sh
curl -fsSLO https://github.com/UNN-Devotek/text-chat-overlay/releases/latest/download/install.sh && sh install.sh
```

To remove the overlay on Windows, use Installed apps in the Windows settings. On Linux, run `uninstall.sh` from the
same address. Add `--purge` to delete the settings and the sign-in too.

## First start

Prod currently signs in only through the token file of the in-game Text Chat mod.
Sign in once with that mod. Remove it before you install the bridge mod.
Browser sign-in and sending on Local, Party and Server in Prod await backend support.
In Dev, select **Sign in** to open the configured Dev page in your browser.
Review the server bridge step, choose your chat keys and select **Finish**.

Only sending messages on Local, Party and Server requires the optional bridge mod.
Install HUDModLoader 72 or later and exactly one script extender, xScal 0.2.17 or later
or the latest ZFE. Follow the [bridge guide](bridge-mod/INSTALL.txt) to install the
archive in `Optional Server Bridge` and add `TextChatServerBridge` to `Data/hudmodloader.ini`.
The overlay never installs the mod.

## Building from source

Use Node.js 24, npm and rustup. The repository pins Rust and its components.
On Windows x64 install the MSVC C++ build tools, Windows SDK and WebView2.
On Ubuntu 22.04 x64 install build-essential, pkg-config, libwebkit2gtk-4.1-dev,
libayatana-appindicator3-dev, librsvg2-dev, patchelf, xdg-utils and libfuse2.

Run these commands from the repository root. Generate the icons and frontend before running Cargo.

```sh
npm ci
npm run icons
npm run build
npm run package
```

Dev packages go to `artifacts/`. Configure the [Dev addresses](docs/build/build-and-packaging.md#build-variables)
before packaging. A packaged Dev build requires a relay certificate trusted by the system.
For local tests with the [mock relay](docs/api/mock-relay.md), use `--features loopback-relay`. Dev builds hide browser sign-in
when the sign-in URL is empty. See the [build guide](docs/build/build-and-packaging.md)
for production packaging and the [documentation index](docs/README.md) for other topics.

## Privacy

The overlay sends the account ID, the sign-in token, its version and the player's messages to
the relay. With the optional bridge mod it also sends the names of the player and of the players on the
server, in the party and nearby. It collects nothing else. Logs and crash records stay on the computer.

## License

[MIT](LICENSE). See THIRD-PARTY-NOTICES.txt in each overlay ZIP for dependency licenses.
