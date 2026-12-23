<img src="assets/icon/text-chat-overlay.svg" width="96" alt="Text Chat Overlay icon">

# Text Chat Overlay

A chat overlay for Fallout 76 on Windows and Linux, built with Tauri 2, Rust, React and TypeScript.
The project aims to connect to the Text Chat service and replace the overlay of
[Fallout Chat Mod](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod).

**Status — project skeleton.** The app loads its name and version in a hidden window.
Chat and relay connections are not implemented.

- [Documentation](docs/README.md)
- [Features](docs/features/feature-parity.md)
- [Implementation plan](docs/plan/implementation-plan.md)
- [Contributor rules](AGENTS.md)

## Development

Use Node.js 24, npm and rustup. The repository pins Rust and its components.
On Windows x64 install the MSVC C++ build tools, Windows SDK and WebView2.
On Ubuntu 22.04 x64 install build-essential, pkg-config, libwebkit2gtk-4.1-dev,
libayatana-appindicator3-dev, librsvg2-dev, patchelf, xdg-utils and libfuse2.

Run these commands from the repository root. Generate the icons and frontend before running Cargo.

```sh
npm ci
npm run icons
npm run build
npm run lint
npm test -- src --silent
cd src-tauri
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --lib
cd ..
```

Run `npm run package` for unsigned Dev packages in `artifacts/`.
Use `npm run package -- --prod` to select both the Prod feature and configuration.
Windows builds NSIS setup and a separate portable executable. Linux builds AppImage and deb.
Packaging renders the icons again and stamps Dev builds in UTC.

## Privacy

The planned overlay sends the account ID, the sign-in token, its version and the player's messages to
the relay. With the optional bridge mod it also sends the names of the player and of the players on the
server, in the party and nearby. It collects nothing else. Logs and crash records stay on the computer.

## License

[MIT](LICENSE). This project is not affiliated with Bethesda Softworks.
