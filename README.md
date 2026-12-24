<img src="assets/icon/text-chat-overlay.svg" width="96" alt="Text Chat Overlay icon">

# Text Chat Overlay

A chat overlay for Fallout 76 on Windows and Linux. It connects to the Text Chat service and is built with Tauri 2, Rust, React and TypeScript.

Unofficial fan project. Not affiliated with, endorsed or sponsored by Bethesda Softworks or ZeniMax Media. Fallout® is a trademark of ZeniMax Media, Inc.

## Installation

Only [test builds](https://github.com/UNN-Devotek/text-chat-overlay/releases) exist so far. They are named Text Chat Overlay Dev,
use the Dev chat service and need the sign-in that `DEV-BUILD.txt` in the ZIP describes.
The commands below work once the first release is public.

Choose one format, extract its ZIP and follow `INSTALL.txt` in it.

| System and format | Installation |
| --- | --- |
| Windows x64 setup | Run the setup EXE. Let it download WebView2 Evergreen if needed. |
| Windows x64 portable | Install WebView2 Evergreen. Drag the folder with the EXE to a place where you can write. Keep `TCOData` beside the EXE when you move or update the app. |
| Linux x64 AppImage | Make the file executable and open it. Without FUSE, run it with `--appimage-extract-and-run`. |
| Linux x64 Debian package | Run `sudo apt install ./*.deb` in the extracted folder. |

Linux needs glibc 2.35 or newer and WebKitGTK 4.1. Ubuntu 22.04 and Debian 12 are the targets.
See [Linux desktops](docs/overlay/window-and-rendering.md#linux-desktops) for session requirements.

Set Fallout 76 to Borderless Windowed. No overlay can show over exclusive fullscreen.
On Linux, do not run the game inside gamescope. Install `kdotool` on KDE Wayland or `xdotool` on X11.
Without it the overlay does not hide with the game, and its keys stay active in other programs.

These commands install or update the overlay:

```powershell
irm https://github.com/UNN-Devotek/text-chat-overlay/releases/latest/download/install.ps1 | iex
```

```sh
curl -fsSLO https://github.com/UNN-Devotek/text-chat-overlay/releases/latest/download/install.sh && sh install.sh
```

### Removal

Remove the bridge mod first.

| Installation | Removal |
| --- | --- |
| Windows setup | Installed apps in the Windows settings |
| Windows portable | Delete the folder. It holds the settings and the sign-in |
| AppImage from `install.sh` | Run `uninstall.sh` from the same address. `--purge` also deletes the settings and the sign-in |
| AppImage from a download | Turn off **Start at login** in the tray menu, quit and delete the file |
| Debian package | Turn off **Start at login** in the tray menu, quit and run `sudo apt remove text-chat-overlay` |

## First start

Register once with the in-game Text Chat mod. The overlay then uses that account and renews
its sign-in by itself. It also needs your in-game name. Enter it once, or install the bridge mod
and enter a world once. Review the server bridge step, choose your chat keys and select **Finish**.

Sending on Local, Party and Server needs the bridge mod. It works with and without the in-game mod.
First install HUDModLoader 72 or later and a script extender: xScal 0.2.17 or later,
or ZFE with `zfe-storage-v1`. Close the game and select **Install server bridge mod** in the setup
or under **Settings**, **Identity**. The overlay adds one file to the `Data` folder of the game, one entry to
`hudmodloader.ini` and one entry to the archive list of the game's custom INI file. **Remove** undoes this.
The folder `Server Bridge` of each ZIP holds the file and the [steps by hand](bridge-mod/INSTALL.txt).

## Building from source

Use Node.js 24, npm and rustup. The repository pins Rust and its components.
On Windows x64 install the MSVC C++ build tools, Windows SDK and WebView2.
On Ubuntu 22.04 x64 install build-essential, pkg-config, libwebkit2gtk-4.1-dev,
libayatana-appindicator3-dev, librsvg2-dev, patchelf, xdg-utils, libfuse2,
gstreamer1.0-plugins-base, gstreamer1.0-plugins-good and gstreamer1.0-pulseaudio.

Packaging needs the [bridge mod](docs/bridge/server-bridge.md#bridge-mod). Install Haxe 4.3 and Python 3 and run `python3 package.py` in `bridge-mod`.
Then run these commands from the repository root, in this order. Cargo needs the icons and the frontend.

```sh
npm ci
npm run icons
npm run build
npm run package
```

Dev packages go to `artifacts/`. Set the [Dev addresses](docs/build/build-and-packaging.md#build-variables) first.
A Dev build reads the account from [its own token file](docs/auth/auth-and-token-storage.md#locate-the-file)
and needs a relay certificate that the system trusts.
See the [build guide](docs/build/build-and-packaging.md) for production packages and the
[documentation index](docs/README.md) for other topics.

Before a pull request run the npm checks from the repository root and the Cargo checks from `src-tauri`:

```sh
npm run lint
npm run typecheck
npm test -- --silent
npm run test:packaging
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --lib
```

`npm run dev` shows the interface with simulated data in a browser at `/experiments/preview/`. To test the whole overlay, use a build for the local
[mock relay](docs/api/mock-relay.md). Only mock relay builds have a browser sign-in.

```sh
npx tauri build --debug --no-bundle --features loopback-relay
export TCO_MOCK_ACCESS_CODE=local-test-code TCO_MOCK_TOKEN_KEY="$(openssl rand -hex 32)"
export TCO_MOCK_TLS_CERT=tests/relay/tls/localhost.pem TCO_MOCK_TLS_KEY=tests/relay/tls/localhost.key
cargo run --locked --manifest-path tests/relay/Cargo.toml
```

Start `src-tauri/target/debug/text-chat-overlay-dev` and sign in with any name and the access code.
The browser warns about the test certificate.

## Privacy

The overlay sends the account ID, the in-game name, the sign-in token, its version and the player's messages to
the relay. With the optional bridge mod it also sends the ID of the game server, the wanted state, and
the names of the players on the server, in the party and nearby.
It collects nothing else. Logs and crash records stay on the computer.

## License

[MIT](LICENSE). Each overlay ZIP has THIRD-PARTY-NOTICES.txt with the dependency licenses.
