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

### Removal

| Installation | Removal |
| --- | --- |
| Windows setup | Installed apps in the Windows settings |
| Windows portable | Delete the folder. It contains the settings and the sign-in |
| AppImage from `install.sh` | Run `uninstall.sh` from the same address. Add `--purge` to delete the settings and the sign-in too |
| AppImage from a download | Turn off **Start at login** in the tray menu, quit and delete the file |
| Debian package | Turn off **Start at login** in the tray menu, quit and run `sudo apt remove text-chat-overlay` |

## First start

Register once with the in-game Text Chat mod. The overlay then uses that account and renews
its sign-in by itself. It also needs your in-game name. Enter it once, or install the optional
bridge mod and enter a world once. Review the server bridge step, choose your chat keys and select **Finish**.

Sending on Local, Party and Server awaits support in the chat service. Keep the in-game mod until then.
Afterwards sending there requires the bridge mod. It works with and without the in-game mod.
Install HUDModLoader 72 or later and exactly one script extender, xScal 0.2.17 or later
or the latest ZFE. Then close the game and select **Install server bridge mod** in the setup or under **Settings**, **Identity**.
The overlay adds one file to the `Data` folder of the game and one entry to each of its two mod lists. **Remove** undoes this.
Remove the mod before you remove the overlay. The [bridge guide](bridge-mod/INSTALL.txt) describes the same steps by hand.

## Building from source

Use Node.js 24, npm and rustup. The repository pins Rust and its components.
On Windows x64 install the MSVC C++ build tools, Windows SDK and WebView2.
On Ubuntu 22.04 x64 install build-essential, pkg-config, libwebkit2gtk-4.1-dev,
libayatana-appindicator3-dev, librsvg2-dev, patchelf, xdg-utils, libfuse2,
gstreamer1.0-plugins-base, gstreamer1.0-plugins-good and gstreamer1.0-pulseaudio.

Packaging needs the [bridge mod](docs/bridge/server-bridge.md#bridge-mod). Install Haxe 4.3 and Python 3 and run `python3 package.py` in `bridge-mod`.

Run these commands from the repository root. Generate the icons and frontend before running Cargo.

```sh
npm ci
npm run icons
npm run build
npm run package
```

Dev packages go to `artifacts/`. A build for the Dev relay reads the account from
[its own token file](docs/auth/auth-and-token-storage.md#locate-the-file). Configure the [Dev addresses](docs/build/build-and-packaging.md#build-variables)
before packaging. A packaged Dev build requires a relay certificate trusted by the system.
See the [build guide](docs/build/build-and-packaging.md) for production packaging and the
[documentation index](docs/README.md) for other topics.

`npm run dev` shows the interface with simulated data in a browser at `/dev/`. To test the whole overlay, build it for the local
[mock relay](docs/api/mock-relay.md). Only builds for the mock relay have a browser sign-in.

```sh
npx tauri build --debug --no-bundle --features loopback-relay
export TCO_MOCK_ACCESS_CODE=local-test-code TCO_MOCK_TOKEN_KEY="$(openssl rand -hex 32)"
export TCO_MOCK_TLS_CERT=tests/relay/tls/localhost.pem TCO_MOCK_TLS_KEY=tests/relay/tls/localhost.key
cargo run --locked --manifest-path tests/relay/Cargo.toml
```

Then start `src-tauri/target/debug/text-chat-overlay-dev` and sign in with any name and the access code.
The browser warns about the test certificate.

## Privacy

The overlay sends the account ID, the in-game name, the sign-in token, its version and the player's messages to
the relay. Once the chat service supports Local, Party and Server, it also sends the names that the optional
bridge mod provides: of the player and of the players on the server, in the party and nearby.
It collects nothing else. Logs and crash records stay on the computer.

## License

[MIT](LICENSE). See THIRD-PARTY-NOTICES.txt in each overlay ZIP for dependency licenses.
