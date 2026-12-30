<img src="assets/logo/text-chat-overlay-banner.svg" width="480" alt="Text Chat Overlay">

# Text Chat Overlay

A chat overlay for Fallout 76 on Windows and Linux. It connects to the Text Chat service and is built with Tauri 2, Rust, React and TypeScript.

Unofficial fan project. Not affiliated with, endorsed or sponsored by Bethesda Softworks or ZeniMax Media. Fallout® is a trademark of ZeniMax Media, Inc.

## Features

- Reads and sends on Global, Trade, Event and Clan, and in private messages. With the bridge mode of the Text Chat mod also on Server, Party and Local.
- Uses the account of the in-game mod. The setup helps to link it, to turn on bridge mode and to choose looks and keys.
- Seven themes, with an own color for names, text, tabs, frame, background and more, picked inside the overlay.
- Moves by its header, resizes at the edges and stores eight positions. It can fold to its tabs or hide while idle, and the mouse brings it back.
- Global keys for every action, also beside a controller. Clicks go through to the game while you play.
- Mentions, keywords, unread marks, emoji, message search in private messages, and copying of any text.

## Installation

Only [Dev builds](docs/build/installation.md#dev-builds) for testing are on the [releases page](https://github.com/UNN-Devotek/text-chat-overlay/releases) so far.
The [installation guide](docs/build/installation.md) covers requirements, installation, first start, update and removal on Windows and Linux.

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
the relay. In bridge mode it also sends the ID of the game server, the wanted state, and
the names of the players on the server, in the party and nearby.
It collects nothing else. Logs and crash records stay on the computer.

## License

[MIT](LICENSE). Each overlay ZIP and package has this license as `LICENSE.txt` and the licenses of its components as
`THIRD-PARTY-NOTICES.txt`. The emoji data in `src/chat/emoji.json` has its [own license](src/chat/emoji.LICENSE).

The logo is based on the one of the [Text Chat](https://www.nexusmods.com/fallout76/mods/151) mod, by its author.
It uses the font [Fontdiner Swanky](https://fonts.google.com/specimen/Fontdiner+Swanky) by Font Diner,
under the [Apache License 2.0](assets/font/LICENSE.txt).
