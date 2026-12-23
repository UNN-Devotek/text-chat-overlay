<img src="assets/icon/text-chat-overlay.svg" width="96" alt="Text Chat Overlay icon">

# Text Chat Overlay

A chat overlay for Fallout 76 on Windows and Linux, built with Tauri 2, Rust, React and TypeScript.
It connects to the Text Chat service and replaces the overlay of
[Fallout Chat Mod](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod).

**Status: planning.** This repository contains the specifications and the icon. There is no code or
download yet.

- [Documentation](docs/README.md)
- [Features](docs/features/feature-parity.md)
- [Implementation plan](docs/plan/implementation-plan.md)
- [Contributor rules](AGENTS.md)

## Privacy

The planned overlay sends the account ID, the sign-in token, its version and the player's messages to
the relay. With the optional bridge mod it also sends the names of the player and of the players on the
server, in the party and nearby. It collects nothing else. Logs and crash records stay on the computer.

## License

[MIT](LICENSE). This project is not affiliated with Bethesda Softworks.
