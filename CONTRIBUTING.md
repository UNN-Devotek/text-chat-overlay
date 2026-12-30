# Contributing

Contributions are welcome. For a larger change open a draft pull request early, so that the direction is clear before you
finish the work.

## Pull requests

1. Fork the repository and create a branch from `dev`, for example `fix/unread-dot` or `feat/new-theme`.
2. Make one change per pull request. Keep it small, and leave unrelated clean-ups out.
3. Run the [checks](#checks).
4. Open the pull request against **`dev`**, never against `main`. `main` holds the released state and receives only pull requests from `dev`.
5. Say what changes for the player, why, and how you tested it. Add a picture if the interface changes. Name what you could not test, such as the other system.
6. Bring your branch up to date with `dev` before the merge.

The required checks must pass. They run on Windows and Linux. A maintainer reviews and merges.

Write a commit message as a short sentence that says what the commit does, for example `Keep the unread dot after a reconnect`.

## Rules for the code

[AGENTS.md](AGENTS.md) holds the rules for every contributor: structure, comments, security and documentation. The most important ones:

- Write the simplest code that does what the documentation asks for. Do not add options or layers for later.
- Update the owning document in the same change if behavior changes. The [index](docs/README.md) names it. A change to packages, requirements or first start also updates the [installation guide](docs/build/installation.md).
- Add a test for changed behavior, in `tests/` in the layout of the source.
- Do not add message types or fields that the [relay contract](docs/api/backend-api-spec.md) does not define.
- Do not read game memory, inject code, or change game files beyond those that AGENTS.md names.
- Never commit a Dev relay address, a token, a log or data of players.

Discuss a new dependency in the pull request. Its license must allow use in an MIT project.

## Checks

The [README](README.md#building-from-source) lists the tools and the build steps. Run the npm checks from the repository root and the Cargo checks from `src-tauri`:

```sh
npm run lint
npm run typecheck
npm test -- --silent
npm run test:packaging
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --lib
```

`npm run dev` shows the interface with simulated data in a browser at `/experiments/preview/`. The README also describes a build for the local mock relay, which needs no account.

## Reports

- **Defects and ideas:** GitHub issues are off. Write a comment on the Nexus Mods page of the overlay once it is public, or open a pull request.
- **Security:** report a vulnerability privately with [Report a vulnerability](https://github.com/UNN-Devotek/text-chat-overlay/security/advisories/new). Do not describe it in a public place before a fix is released.

Remove tokens, account IDs and player names from logs and pictures.

## License

The project is under the [MIT License](LICENSE). By contributing you agree that your contribution is under the same license, and you confirm that you may contribute it.
Name the source and the license of code, pictures, sounds or fonts that are not your own.
