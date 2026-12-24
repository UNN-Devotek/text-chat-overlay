# Build and packaging

The reference is Fallout Chat Mod 1.4.5 at commit `22b24032333aa7d5d247210d861126e7c6f0f6a6`. For Windows x64 and Linux x64, use stable Tauri 2, stable Rust and a strict TypeScript React frontend built by Vite.

## Build identity and routing

Use `build.beforeBuildCommand` for the locked frontend build and `build.frontendDist` for its output. Set `productName`, `identifier`, `version`, `mainBinaryName`, `bundle.targets`, icons and `bundle.resources` per platform and channel. Produce Windows MSVC and Linux GNU x86_64 builds separately. Stage guides and the Linux rule as resources. Build each edition in a clean staging directory.

| Channel | Rust host selection | Identity and distribution |
| --- | --- | --- |
| Prod | `wss://relay.fo76.chat`, compiled in per the [API contract](../api/backend-api-spec.md). | Identifier `text-chat-overlay` without a domain, name `Text Chat Overlay`, package `text-chat-overlay`. Public stable versions only. |
| Dev | [Build variable](#build-variables) `TCO_DEV_RELAY_URL`. | Append `.dev`, ` Dev` and `-dev`. Use a separate [token file](../auth/auth-and-token-storage.md#locate-the-file). Use `X.Y.Z-dev.YYYYMMDDhhmmss` UTC. Internal use only. Never published. |

The first public release is 1.0.0 for the overlay and for the bridge mod.

Dev and Prod must be installable side by side. A Dev build without a relay URL must build and run without connecting and must show "Dev backend not configured". It must never fall back to Prod. Rust owns routing. The UI must display the same version as Rust. Use one stamp per coordinated build. Raise the version in `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json` and `src-tauri/tauri.prod.conf.json` together, then run `cargo update -p text-chat-overlay --offline` in `src-tauri` for the lockfile. The build stops if they differ, because the relay headers carry the crate version. Keep the full prerelease string in application metadata and filenames even where native version fields require numeric components.

Separate settings, logs, webview storage, credentials, single-instance locks, shortcuts, autostart and package registration by identity. Installers must never migrate Electron data. Portable builds must also distinguish edition and canonical folder. Follow [authentication storage](../auth/auth-and-token-storage.md) for credential ownership. Never copy tokens into release assets.

### Build variables

| Variable | Rule | Used by |
| --- | --- | --- |
| `TCO_DEV_RELAY_URL` | `wss://` host with an optional port and no path. Empty means not configured. | Dev only |
| `TCO_DEV_SIGN_IN_URL` | `https://` page of the mock relay without credentials, query or fragment. Leave it empty for any other relay. Empty hides **Sign in**. | Dev only |
| `TCO_STAMP` | UTC time of a coordinated build as `YYYYMMDDhhmmss`. Default: the current time. | Dev packages |
| `TCO_BRIDGE_ARCHIVE` | Path of the BA2 that the overlay carries. `npm run package` sets it. Without it the overlay does not offer the mod. | Rust build |

- The Rust build compiles the addresses in and fails on an invalid value or on the Prod host. The error names the variable, never its value. The running overlay reads no address from its environment.
- Prod ignores both addresses. `loopback-relay` replaces them with the local mock relay.
- `npm run package` also reads the variables from an uncommitted `.env` file. `.env.example` lists the names. CI reads `TCO_DEV_RELAY_URL` from the repository secret of the same name. The build `mock` uses the secrets `TCO_MOCK_RELAY_URL` and `TCO_MOCK_SIGN_IN_URL` instead.
- Dev packages contain the addresses in readable form, also as public CI artifacts. A Dev backend must not rely on a hidden address.

### Icon

| File in `assets/icon/` | Use |
| --- | --- |
| `text-chat-overlay.svg` | Prod at 48 pixels and above |
| `text-chat-overlay-small.svg` | Prod below 48 pixels, including the tray |
| `text-chat-overlay-dev.svg`, `text-chat-overlay-dev-small.svg` | The same sizes for Dev, in amber and with a DEV plate at large sizes |
| `text-chat-overlay.png`, `text-chat-overlay-dev.png` | 1024-pixel renders for web pages |

The SVG files are the source of every application, installer, tray and package icon. The build renders them to PNG and to one ICO with 16, 24, 32, 48, 64 and 256 pixels. Keep the background transparent. Never use the icon of the reference overlay.

## Windows installation and portability

Use the [built-in NSIS template](https://github.com/tauri-apps/tauri/blob/dev/crates/tauri-bundler/src/bundle/windows/nsis/installer.nsi) with `bundle.windows.nsis.installMode` set to `currentUser`. Default to `%LOCALAPPDATA%\P` and reuse the prior installation directory. Keep directory selection, Desktop and Start Menu shortcuts and per-user uninstall registration. Reject directories owned by another product.

Use `bundle.windows.nsis.installerHooks` with `NSIS_HOOK_PREINSTALL` and `NSIS_HOOK_PREUNINSTALL` to request tray exit, verify process ownership and executable path, then wait for file release. Offer retry or cancellation if locked. Silent mode must fail on unresolved locks.

Preserve settings on replacement and ordinary removal. Remove owned shortcuts and autostart on uninstall.

Never terminate processes by image name, run the legacy uninstaller or patch the manifest separately for elevation.

Tauri 2 has no portable bundler target. Build a separate release binary with `tauri build --no-bundle` and a compiled portable flag. Embed required resources, sign the finished EXE separately and verify it runs from an otherwise empty directory. Never infer edition from the filename. Do not register startup, shortcuts or an uninstaller.

Resolve the real EXE parent. Reject missing, read-only or redirected roots before webview creation. Use adjacent `TCOData/<channel>/` as the portable root containing `settings.json`, `credential.dat`, `Session/` and `logs/`. Reject links escaping the root. Never fall back to an installed profile. Keep the directory when replacing binaries. Portable credentials remain subject to the authentication contract.

### WebView2

Tauri 2 estimates below are added installer sizes. Network need assumes the runtime is absent. Set `bundle.windows.webviewInstallMode.type` on NSIS builds.

| Mode | Added size | Offline first launch | Recommendation |
| --- | --- | --- | --- |
| `downloadBootstrapper` | 0 MB | No | Small online alternative. |
| `embedBootstrapper` | About 1.8 MB | No, bootstrapper downloads Evergreen | Default for all setup editions, including CLI and ZIP delivery. |
| `offlineInstaller` | About 127 MB | Yes | Use only if offline setup becomes required. |
| `fixedVersion` | About 180 MB | Yes | Publisher must redistribute security fixes with the runtime. Avoid for standard downloads. |
| Existing Evergreen | 0 MB | Only if installed | All portable EXEs must check before startup and offer the official Evergreen download if absent. Never install silently. |

A fixed runtime would need a custom sidecar directory for the portable path. A standalone EXE with a missing runtime must display a native error and exit.

## Linux baseline and CLI

Build on Ubuntu 22.04 x64 with glibc 2.35 and WebKitGTK 4.1 development packages. Test on that floor and Debian 12. Check required GLIBC symbol versions of the executable and bundled libraries. Reject requirements above 2.35. Older distributions are unsupported. A newer build host can raise the floor.

Enable Tauri tray support. Install `libwebkit2gtk-4.1-dev` and `libayatana-appindicator3-dev` for the build. Verify the generated deb dependencies include GTK 3, `libwebkit2gtk-4.1-0` and `libayatana-appindicator3-1` or compatible distribution providers. Use `bundle.linux.deb.depends` as needed. Recommend `kdotool` and `xdotool` for the [focus detection](../overlay/game-lifecycle.md).

Set `bundleMediaFramework` for the AppImage, because WebKitGTK plays the notification sound only with the bundled GStreamer plugins. Fail the package check if a needed plugin is missing. Check the AppImage for bundled libraries and unresolved host dependencies on a clean system. The image does not guarantee glibc, graphics driver, compositor or tray compatibility. Verify tray visibility and window behavior in [window and rendering](../overlay/window-and-rendering.md).

On Steam Deck use the native AppImage in Desktop Mode. It has no [test system](../plan/implementation-plan.md#test-systems). [Steam Deck game mode and nested Gamescope sessions are unsupported](../overlay/window-and-rendering.md#linux-desktops). Do not require changes to the system image.

- Preserve `--print-plan` without download and `--format auto|appimage|deb`. Detect distribution, package manager, compositor, session and FUSE. Default to auto.
- Prefer AppImage. The AppImage runtime includes libfuse and needs `/dev/fuse` and a `fusermount3` or `fusermount` program. Without them, use `--appimage-extract-and-run`. On Debian-family hosts with apt-get and a terminal, auto offers deb first with default yes. Declining or lacking a terminal selects AppImage. Explicit deb requires Debian-family apt and visible privilege handling.
- For AppImage, install `$XDG_DATA_HOME/TextChatOverlay/Text Chat Overlay.AppImage` and sibling `.tco-version`. Default data home to `~/.local/share`. Maintain `text-chat-overlay.desktop`, `text-chat-overlay.png`, guide and optional KWin rule. Preserve user rules. Remove only owned groups with KWin 5 or 6 tools.
- Both scripts must resolve the current version from a static HTTPS release index, verify SHA-256 before execution and check Windows signatures. Prompt for reinstall when current and cancel without an answer. Stop only the owned app before replacement. Use a staged download and retain the prior working file on failure. Update the marker after success.

## Branches

| Branch | Role | Packages after a push |
| --- | --- | --- |
| `dev` | Default branch. Every change arrives through a pull request from its own branch | Dev |
| `main` | Released state. Receives only pull requests from `dev` | Prod, unsigned |

GitHub protects both branches, also from administrators: changes only through a pull request, no force push and no deletion. A merge requires these checks of `ci.yml`: `Lint (Windows)`, `Lint (Linux)`, `Type check`, `Unit tests (Windows)`, `Unit tests (Linux)`, `Mock relay` and `Bridge mod`. A pull request to `dev` must also contain the current `dev`. Change the protection together with a job name.

## CI and release gates

1. **Check** every pull request, `dev` and `main`: locked dependencies, lint, Rust formatting, Clippy with warnings denied, strict TypeScript, unit tests and archive contract tests. Cache package downloads and Cargo dependencies by OS, target, toolchain and lockfiles. Never cache signing material or reuse signed outputs across versions.
2. **Build** the packages of the branch after each merge and the build `dev`, `mock` or `prod` on request, on native Windows x64 and Ubuntu 22.04 x64 in parallel. Run the smoke test of step 4 on the unsigned packages. Keep CI artifacts for 90 days as in the source workflows. Anyone signed in to GitHub can download them, so they must contain no credentials. Restrict signing and publication to authorized production jobs. Verify channel, version and target before promotion. Reject any Prod artifact that contains the `loopback-relay` test certificate or the `probe` command.
3. **Sign and verify** only a commit of `main` whose own CI run succeeded, using the existing Azure Trusted Signing account with a separate CI identity limited to this repository. Sign through `bundle.windows.signCommand`. Pass `%1` to a wrapper invoking Microsoft's signing client with SHA-256 and a trusted timestamp. Use the same wrapper for portable. Verify installed binary, uninstaller, setup and portable with `Get-AuthenticodeSignature`, status `Valid` and expected publisher. No subsequent binary edits.
4. **Smoke test** the packaged outputs in disposable profiles. Install, launch, upgrade and uninstall setup with Electron present. Upgrade and uninstall while the overlay runs, and refuse a locked file. Launch portable independently. Check fresh Rust startup and UI-ready evidence within 60 seconds, process health, absence of fatal errors and correct profile paths. Exercise both Linux formats and the no-FUSE path. Fail on missing evidence. Remove only test-owned state.
5. **Scan** final production setup and portable EXEs separately. Require completed VirusTotal results with zero malicious and at most three suspicious verdicts. Poll every 15 seconds for up to 720 seconds and retry reads after HTTP 429 or a server error. Fail closed on errors, missing results or timeout. Bind scan and launch receipts to SHA-256.
6. **Package** only after both platforms pass. Validate ZIP paths, expected files, payload hashes and absence of personal data. Generate SHA256SUMS.txt for raw files, scripts and archives. Upload all files to a draft GitHub release of the source repository. GitHub renames files with spaces, so read the final names back before writing and uploading the index. Attach the signing, launch and scan receipts. Verify sizes and hashes. [Publishing](publishing.md) covers everything after the draft.

Start `release.yml` manually on `main`. It stops at a draft for `vX.Y.Z`. Set repository variables `NEXUS_GAME_DOMAIN`, `NEXUS_MOD_ID` as in [publishing](publishing.md#settings), `AZURE_CLIENT_ID`, `AZURE_TENANT_ID`, `AZURE_SUBSCRIPTION_ID`, `SIGNING_ACCOUNT`, `SIGNING_PROFILE`, `SIGNING_ENDPOINT` (regional URL), `SIGNING_TIMESTAMP_URL` (Microsoft timestamp URL) and `SIGNING_PUBLISHER` (exact certificate subject). Federate the CI identity with GitHub OIDC for this repository’s `main` branch and grant Artifact Signing Certificate Profile Signer on that profile. Set repository secret `VT_API_KEY`. GitHub supplies `GITHUB_TOKEN` as `GH_TOKEN`, `GITHUB_REPOSITORY` and `GITHUB_SHA`. The owner must review the draft and add notes before publishing.

`index.json` starts with `{"version":"X.Y.Z","files":[` and ends with `]}`. Write one object per line in key order `kind`, `name` (final GitHub name), `url` (tag download), `size` (bytes), `sha256` (lowercase hex). Kinds are `windows-setup`, `windows-portable`, `linux-appimage`, `linux-deb`, `website-windows-setup`, `website-windows-portable`, `website-linux`, `nexus-windows-setup`, `nexus-windows-portable`, `nexus-linux-appimage`, `nexus-linux-deb`, `bridge-mod`, `install-ps1`, `install-sh` and `uninstall-sh`.
`receipt-signing.json` and `receipt-scan.json` cover both raw EXEs. `receipt-launch.json` covers all four raw packages. Each uses `{"version":"X.Y.Z","files":[{"kind":"windows-setup","sha256":"…","result":"passed"}]}` with one record per required file.

Scripts read the index from the `releases/latest/download/` path. The index must map version and platform to artifact URL, size and SHA-256. Only user-invoked scripts read it. Do not call the old release API, register releases with chat, install an updater plugin, generate updater feeds or poll for updates. Set `bundle.createUpdaterArtifacts` to false.
