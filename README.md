<img src="assets/logo/text-chat-overlay-banner.svg" width="480" alt="Text Chat Overlay">

# Text Chat Overlay

**Website: [www.fo76.chat](https://www.fo76.chat)** | [Download](https://github.com/UNN-Devotek/text-chat-overlay/releases) | [Installation guide](docs/build/installation.md)

A chat window over Fallout 76 for Windows and Linux. It connects to the Text Chat service, so you chat with players in the game and in other overlays. It is built with Tauri 2, Rust, React and TypeScript.

Unofficial fan project. Not affiliated with, endorsed or sponsored by Bethesda Softworks or ZeniMax Media. Fallout® is a trademark of ZeniMax Media, Inc.

## Features

- **Channels:** Global, Trade, Event, Clan and private messages. With the bridge mode of the Text Chat mod also Server, Party and Local.
- **One account:** it uses the account of the in-game mod. The setup finds it, helps to turn on bridge mode and ends with all settings.
- **Looks:** seven themes, with your own colors for names, text, tabs, frame, background and more. Tags, icons and colors of donors show as in the game.
- **Notifications:** mentions, keywords and unread marks, with sounds that you choose or turn off.
- **Commands:** suggestions for all chat commands and event calls while you type. Moderators also get their commands and a menu on each player.
- **Window:** it shows itself with the game, folds or hides while idle, and stores eight positions. Clicks can go through to the game.
- **Keys:** global keys for every action, also while you play with a controller.

## Installation

The packages for Windows and Linux are on the [releases page](https://github.com/UNN-Devotek/text-chat-overlay/releases/latest).
The [installation guide](docs/build/installation.md) covers requirements, installation, first start, update and removal on Windows and Linux.

The overlay does not read the memory of the game, change its code or inject anything. The guide lists [what it changes](docs/build/installation.md#what-the-overlay-changes) on your PC.

## Documentation

| Topic | Document |
| --- | --- |
| Install, update, remove, solve problems | [Installation](docs/build/installation.md) |
| All settings and keys | [Settings reference](docs/settings/settings-reference.md) |
| Everything else, from the relay contract to the packages | [Documentation index](docs/README.md) |
| Take part | [Contributing](CONTRIBUTING.md) |

## Building from source

Use Node.js 24, npm and rustup. The repository pins Rust and its components.
On Windows x64 install the MSVC C++ build tools, Windows SDK and WebView2.
On Ubuntu 22.04 x64 install build-essential, pkg-config, libwebkit2gtk-4.1-dev,
libayatana-appindicator3-dev, librsvg2-dev, patchelf, xdg-utils, libfuse2,
gstreamer1.0-plugins-base, gstreamer1.0-plugins-good and gstreamer1.0-pulseaudio.

Run these commands from the repository root, in this order. Cargo needs the icons and the frontend.

```sh
npm ci
npm run icons
npm run build
npm run package
```

Dev packages go to `artifacts/`. Set the [Dev addresses](docs/build/build-and-packaging.md#build-variables) first.
A Dev build reads the account from [its own token file](docs/auth/auth-and-token-storage.md#locate-the-file)
and needs a relay certificate that the system trusts.
See the [build guide](docs/build/build-and-packaging.md) for production packages.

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

## Contributing

Open pull requests against `dev`. [CONTRIBUTING.md](CONTRIBUTING.md) has the rules and the checks.

## Privacy

The overlay sends the account ID, the in-game name, the sign-in token, its version and the player's messages to
the relay. In bridge mode it also sends the ID of the game server, the wanted state, and
the names of the players on the server, in the party and nearby.
A release also asks GitHub for the version of the latest release, without any data about the player.
It collects nothing else. Logs and crash records stay on the computer.

## License

[MIT](LICENSE). Every build carries this license and those of its components. **Guide and licenses** at the end of the
settings opens them. The emoji data in `src/chat/emoji.json` has its [own license](src/chat/emoji.LICENSE).

The logo is based on the one of the [Text Chat](https://www.nexusmods.com/fallout76/mods/151) mod, by its author.
It uses the font [Fontdiner Swanky](https://fonts.google.com/specimen/Fontdiner+Swanky) by Font Diner,
under the [Apache License 2.0](assets/font/LICENSE.txt).
