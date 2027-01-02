# Build and packaging

The overlay builds for Windows x64 and Linux x64 with Tauri 2, the Rust toolchain pinned in `rust-toolchain.toml` and a strict TypeScript React frontend built by Vite. CI builds each system natively.

## Build identity and channels

`src-tauri/tauri.conf.json` is the Dev configuration. `src-tauri/tauri.prod.conf.json` overrides product name, identifier, binary name, version and icons for Prod.

| | Prod | Dev |
| --- | --- | --- |
| Cargo feature | `prod` | none |
| Product name | `Text Chat Overlay` | `Text Chat Overlay Dev` |
| Identifier | `text-chat-overlay` | `text-chat-overlay.dev` |
| Binary and Debian package | `text-chat-overlay` | `text-chat-overlay-dev` |
| Relay | `wss://relay.fo76.chat`, compiled in per the [API contract](../api/backend-api-spec.md) | [Build variable](#build-variables) `TCO_DEV_RELAY_URL` |
| Token file | `textchat.json` | `textchat-dev.json`, see [token file](../auth/auth-and-token-storage.md#locate-the-file) |
| Version | `X.Y.Z` | `X.Y.Z`. The footer adds `[DEV]` |
| Distribution | GitHub release, Nexus Mods | GitHub prerelease for testers |

- Dev and Prod install side by side. Each identity has its own settings, logs, webview storage, credentials, single-instance lock, shortcuts, autostart and package registration. Installers never read or migrate data of the Electron overlay. Never copy tokens into release assets.
- Rust owns the routing. A Dev build without a relay URL runs without connecting and shows "Dev backend not configured." It never falls back to Prod.
- `build.rs` fails the build if the channel feature and the Tauri identifier or product name disagree. It also fails if the Tauri version differs from the crate version, because the relay headers carry the crate version. Raise the version in `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json` and `src-tauri/tauri.prod.conf.json` together, then run `cargo update -p text-chat-overlay --offline` in `src-tauri`.
- Test builds use the Cargo features `loopback-relay` (Dev only, a compile error with `prod`) and `perf-probes`. See the [architecture](../architecture/architecture.md#test-seams). The feature `portable` builds the portable EXE.
- `bundle.createUpdaterArtifacts` is false. The overlay has no updater plugin and no update feed.

### Build variables

| Variable | Rule | Used by |
| --- | --- | --- |
| `TCO_DEV_RELAY_URL` | `wss://` host with an optional port and no path. Empty means not configured. | Dev only |
| `TCO_DEV_SIGN_IN_URL` | `https://` page of the mock relay without credentials, query or fragment. Leave it empty for any other relay. Empty hides **Sign in**. | Dev only |

- The Rust build compiles the addresses in and fails on an invalid value or on the Prod host. The error names the variable, never its value. The running overlay reads no address from its environment.
- Prod ignores both addresses. `loopback-relay` replaces them with the local mock relay.
- `npm run package` also reads an uncommitted `.env` file. `.env.example` lists the names. CI reads `TCO_DEV_RELAY_URL` from the repository secret of the same name. The build `mock` uses the secrets `TCO_MOCK_RELAY_URL` and `TCO_MOCK_SIGN_IN_URL` instead.
- Dev packages contain the addresses in readable form, also as public CI artifacts and in public [Dev releases](publishing.md#dev-release). A Dev backend must not rely on a hidden address.

### Icon

| File in `assets/` | Use |
| --- | --- |
| `icon/text-chat-overlay.svg` | Prod at 48 pixels and above |
| `icon/text-chat-overlay-small.svg` | Prod below 48 pixels, including the tray |
| `icon/text-chat-overlay-dev.svg`, `icon/text-chat-overlay-dev-small.svg` | The same sizes for Dev, with amber letters, and a DEV plate at large sizes |
| `logo/text-chat-overlay-banner.svg`, `logo/text-chat-overlay-square.svg` | The full name, for the README and web pages |
| `logo/text-chat-banner.svg`, `logo/text-chat-square.svg` | The logo of the Text Chat mod |
| `logo/text-chat-overlay-wide.svg` | The logo of the overlay in 16:9, for the main image on Nexus Mods |
| `logo/nexus-*.svg` | The headers of the [Nexus Mods pages](../nexus/README.md) |
| `logo/draw.py` | Draws all of these files. It needs Python 3 and fontTools |
| `sounds/` | The sounds of the overlay as mono WAV files with 44.1 kHz and 16 bit. `synth.py` draws all of them. It needs Python 3 and NumPy |
| `font/` | Fontdiner Swanky, the font of the letters, with its license |

Change `draw.py`, never a single SVG file. The SVG files hold the letters as outlines, so they do not need the font. No package contains the font.

`npm run icons` renders the icons to `src-tauri/icons/<channel>/` as PNG files, a `tray.png` with 128 pixels and one `icon.ico` with 16, 24, 32, 48, 64 and 256 pixels. They are the source of every application, installer, tray and package icon. The largest PNG file comes first in the Tauri configuration, because Linux uses the first one for the window and the taskbar. That folder is not committed, so run the command before Cargo.

## Packages

`npm run package` builds Dev, `npm run package -- --prod` builds Prod, into `artifacts/`. The steps:

1. Generate `THIRD-PARTY-NOTICES.txt` from the locked Rust and npm dependencies. It also covers NSIS, its Tauri plugin, the AppImage runtime and the libraries in the AppImage, with the texts in `packaging/licenses/`. A component without a license fails the build. The AppImage carries the copyright file of each Ubuntu library and the texts of the GNU licenses, and the package check fails if one is missing.
2. Stage the guide, the notices and, on Linux, the KWin rule as resources, then run `tauri build --locked`: `nsis` on Windows, `appimage` and `deb` on Linux. On Windows run it again with `--no-bundle --features portable`. The AppImage sets `bundleMediaFramework`. The deb recommends `kdotool` and `xdotool`.
3. Copy each output to the name below. The version inside a Dev Debian package is `V+<UTC time of the commit>`, because apt skips a package with the installed version.

`P` is the product name and `V` the version. The [installation guide](installation.md) describes how a player installs, updates and removes each package.

| Package | File name | Contents |
| --- | --- | --- |
| Windows setup | `P Setup V.exe` | NSIS installer with app, icon, guide, notices and the WebView2 bootstrapper |
| Windows portable | `P Portable V.exe` | Standalone EXE built with `portable`, signed on its own |
| Linux AppImage | `P-V.AppImage` | App, guide, KWin rule, notices, GStreamer plugins |
| Debian package | `P-V.deb` | App, desktop entry, icon, guide, KWin rule, notices |

### Downloads

GitHub gets the packages themselves and no archives, because a browser sees the signature of an EXE, but not of an EXE in a ZIP. Nexus Mods gets the EXE files in the same way and the Linux packages in [one ZIP](publishing.md#nexus-mods).

| Download | Package |
| --- | --- |
| `TextChatOverlay-<release version>-Windows-Setup.exe` | Windows setup |
| `TextChatOverlay-<release version>-Windows-Portable.exe` | Portable EXE |
| `TextChatOverlay-<release version>-Linux-x64.AppImage` | AppImage |
| `TextChatOverlay-<release version>-Linux-x64.deb` | Debian package |

The release version is `X.Y.Z` for Prod and `X.Y.Z-dev.N` for Dev. `packaging/release/files.mjs` owns the names. Every release also has `SHA256SUMS.txt` with one line `<sha256>  <name>` per file.

`packaging/release/notes.mjs` writes the notes of every release: a table with each file, its use and its VirusTotal scan, the installation steps of each package from its guide, and a link to the [installation guide](installation.md) at the tag of the release.

Every build carries `LICENSE.txt`, `THIRD-PARTY-NOTICES.txt`, the guide of its package and in Dev `DEV-BUILD.txt` inside the program, because the packages come without other files. The Linux builds also carry the KWin rule. `packaging/build.mjs` prepares the files in `packaging/generated/documents/`, and `src-tauri/build.rs` embeds that folder. **Guide and licenses** at the end of the settings writes them to `documents/` in the profile and opens the folder. A build without the packaging script holds only the license.

`packaging/guides.mjs` joins a guide from the part for the package, the part for Linux and the part for the game in `packaging/guides/`. It uses the product and package names of the build channel.

- Linux has no portable edition. The AppImage keeps its profile in the standard user folders.
- An installer or package never writes to the game. Only the running overlay does, and only the files that [AGENTS.md](../../AGENTS.md#security-rules) names. The project's own [bridge mod](../bridge/server-bridge.md#bridge-mod) is not part of any package.

## Windows installation and portability

The setup uses the built-in Tauri NSIS template with `bundle.windows.nsis.installMode` set to `currentUser`. It installs to `%LOCALAPPDATA%\<product name>` by default, reuses a registered folder, and keeps the folder choice, Desktop and Start Menu shortcuts and the per-user uninstall entry.

`packaging/windows/hooks.nsh` frees the folder before install and before uninstall. It runs no script and no other program, because virus scanners flag an installer that does:

- A folder with an EXE must be the folder and binary registered under the per-user uninstall key. Any other such folder belongs to another product, and the setup refuses it.
- The setup closes a running overlay with the session-end request that Restart Manager uses, because the tray intercepts `WM_CLOSE`. It does so only if the installed EXE is in use, and finds the process by the single-instance window with the identifier of the product. It waits up to 20 seconds until the file can be written. Otherwise it refuses the folder.
- After a refusal the setup shows "Choose an empty folder or the registered `<product>` folder. Close the installed overlay from the tray and retry." with Retry and Cancel. Silent mode aborts with error level 1.

A setup that finds its installation updates it without a question: it starts itself again with `/P /UPDATE /R`, closes the overlay, replaces the files, keeps shortcuts and start at login, and opens the new version. It never runs the old uninstaller.

An update keeps the settings, with the position, size and theme. Uninstall removes the shortcuts and the start-at-login entry. It keeps the settings unless the player selects "Delete the application data" in the uninstaller of the template, which deletes the folders of the identifier in `%APPDATA%` and `%LOCALAPPDATA%`. An installation of the Electron overlay stays as it is.

The portable EXE registers no startup entry, shortcut or uninstaller. It uses the channel's Tauri identifier with the suffix `.portable`. All portable EXEs for that channel share a profile and single-instance identity for the current Windows user.

- The identifier names the folder under the user's local application data directory. The folder holds `settings.json`, `credential.dat`, `panel-recovery.json`, `Session/` (webview storage), `logs/` and, on request, `documents/`. Startup fails if the folder is unwritable or if its directories resolve outside it.
- When the shared profile has no settings, the app looks for legacy settings in `TCOData/<channel>/` beside the executable. Otherwise it can find the folder of one running legacy portable copy of the same channel. It waits for that copy to quit before reading its files. If more than one qualifies, startup stops and asks the player to run the new EXE beside the copy to import.
- Import copies the settings and any sealed service credential without changing the old profile. It refuses linked files and does not replace files already in the shared profile.

Installed settings use a separate identifier. Credentials follow the [authentication contract](../auth/auth-and-token-storage.md). `TCO_PORTABLE_NO_DIALOG=1` suppresses the startup error dialog for scripts.

### WebView2

The setup sets `bundle.windows.webviewInstallMode.type` to `embedBootstrapper`. It adds about 1.8 MB. If the runtime is missing, the bootstrapper downloads the Evergreen runtime, so setup needs a network then.

Every Windows edition checks the runtime at startup. If it is missing, a native error shows "Microsoft Edge WebView2 is not installed. Get the Evergreen Runtime at https://developer.microsoft.com/microsoft-edge/webview2" and asks "Open this page now?". Yes opens the page in the browser. Then the overlay exits. The portable EXE never downloads or installs the runtime, because scanners flag a program that does.

## Linux baseline and command-line installers

CI builds on Ubuntu 22.04 x64 with glibc 2.35 and the WebKitGTK 4.1 development packages. No ELF file in the AppImage or the deb may need a GLIBC symbol above 2.35. Older distributions are unsupported, and a newer build host raises the floor. The tray needs the Tauri `tray-icon` feature.

The AppImage must bundle the GStreamer plugins `coreelements`, `playback`, `typefindfunctions`, `wavparse`, `audioconvert`, `audioresample`, `autodetect` and `pulseaudio`. WebKitGTK plays the notification sound only with them. The deb `Depends` must name `libgtk-3-0`, `libwebkit2gtk-4.1-0` and `libayatana-appindicator3-1`. The deb recommends `kdotool` and `xdotool` for the [focus detection](../overlay/game-lifecycle.md). Glibc, graphics driver, compositor and tray support remain the host's, see [window and rendering](../overlay/window-and-rendering.md).

On Steam Deck use the native AppImage in Desktop Mode. [Game mode and nested Gamescope sessions are unsupported](../overlay/window-and-rendering.md#linux-desktops).

### Command-line installers

`install.sh` and `uninstall.sh` in `packaging/cli/` are release assets for Linux. Windows has none, because scanners flag a script that downloads and starts a program. They manage Prod only. A user starts them. They read `releases/latest/download/index.json` over HTTPS, take URL, size and SHA-256 from it, and refuse a URL outside `releases/download/`. They never register a login entry. The [app](../overlay/game-lifecycle.md) does that for both Linux formats.

- If the installed version is equal or newer, `install.sh` asks "Install it again? [y/N]". No terminal or no `y` ends the script.
- `install.sh [--print-plan] [--format auto|appimage|deb]` detects distribution, package manager, compositor, session and FUSE (`/dev/fuse` and `fusermount3` or `fusermount`). `--print-plan` prints the result and exits before any download. `auto` chooses AppImage. On a Debian-family host with `apt-get` and a terminal it asks "Install system-wide with apt-get? [Y/n]" and chooses deb unless the answer is no. `--format deb` needs such a host, a terminal and `sudo`.
- The AppImage goes to `$XDG_DATA_HOME/TextChatOverlay/` (default `~/.local/share`) as `Text Chat Overlay.AppImage` with the marker `.tco-version`, the guide, the KWin rule, `text-chat-overlay.png` and `text-chat-overlay.desktop`. The desktop entry adds `--appimage-extract-and-run` without FUSE. The script links the desktop file and icon into the user's `applications/` and `icons/` folders, and refuses a file that is not its own link or a link inside the installation folder. It does not import the KWin rule.
- Before replacing a file, `install.sh` sends `TERM` to the overlay process of the current user that runs this installation. If it is still running after 15 seconds, the script stops with "Quit Text Chat Overlay and retry." It restores the previous AppImage if the marker cannot be written. After the replacement it opens the overlay again if it closed it.
- `uninstall.sh [--purge]` stops with "Quit Text Chat Overlay from the tray and retry." while the overlay runs. For a managed AppImage it removes the file, its siblings, the links and the autostart entry that launches it. It removes only the `text-chat-overlay-keepabove` group of `kwinrulesrc` with `kreadconfig` and `kwriteconfig` 6 or 5. `--purge` also deletes the `text-chat-overlay` folders in the config, data and cache homes. For the deb it prints the apt command.

## Branches

| Branch | Role | Packages after a push |
| --- | --- | --- |
| `dev` | Default branch. Every change arrives through a pull request from its own branch | Dev, the Windows files signed |
| `main` | Released state. Receives only pull requests from `dev` | Prod, unsigned |

GitHub protects both branches, also from administrators: changes only through a pull request, no force push and no deletion. A merge requires these checks of `ci.yml`: `Lint (Windows)`, `Lint (Linux)`, `Type check`, `Unit tests (Windows)`, `Unit tests (Linux)`, `Mock relay` and `Bridge mod`. A pull request to `dev` must also contain the current `dev`. Change the protection together with a job name.

## CI and release gates

### ci.yml

Runs on every pull request, on pushes to `dev` and `main`, and on request. A manual run takes `build` (`dev`, `mock` or `prod`, default `dev`) and runs only the `Bridge mod` and package jobs. Rust caches are saved only on `dev`.

| Job | Work |
| --- | --- |
| `Lint (Windows)`, `Lint (Linux)` | `npm run lint`, formatting, Clippy with warnings denied for the Dev and `prod,portable` builds. Linux also lints the test builds. |
| `Type check` | `npm run typecheck` |
| `Unit tests (Windows)`, `Unit tests (Linux)` | Frontend and Rust tests. Linux also runs the packaging tests and checks that the build fails for `prod` with `loopback-relay` and for `TCO_DEV_RELAY_URL=wss://relay.fo76.chat`. |
| `Mock relay` | Format, Clippy and tests of `tests/relay` |
| `Bridge mod` | Haxe 4.3.7 (checked by SHA-256), the bridge tests, then `package.py`. The result is not packaged. |
| `Sign (Windows)` | After a push to `dev`: builds and signs the Windows packages as in [release.yml](#releaseyml). Only this job may request the signing identity. It uses no cache, runs no install script and starts no package. |
| `Package (Windows)`, `Package (Linux)` | After a push or a manual run: `npm run package` (Prod for `main` or `build=prod`), then the smoke test. After a push to `dev` the Windows files come signed from `Sign (Windows)`. All others are unsigned. Uploads `artifacts/` as `<build>-<OS>-x64` for 90 days. |

Anyone signed in to GitHub can download CI artifacts, so they hold no credentials.

`packaging/release/previous.mjs` downloads the packages of the five newest published releases of the channel first. The smoke test is `packaging/release/windows.ps1` and `packaging/release/linux.py`. It runs in a disposable profile on a clean runner. It rejects a package that contains the `loopback-relay` test certificate or the `probe` command. The overlay must log ` started <version> <system>` and ` page ready <version> <system>` in `logs/main.log` within 60 seconds, stay alive, and log no ` ERROR `, `panic` or `fatal`.

- Windows: setup, portable EXE, installed app and uninstaller have a `Valid` signature with a timestamp and the publisher `SIGNING_PUBLISHER` (not checked for unsigned packages). A setup over a running overlay closes it and keeps the profile. A login entry that is turned off in Task Manager stays off. A setup over a locked EXE fails. The uninstaller removes app, uninstaller and start entry and keeps the profile. A sentinel Electron installation survives. The portable EXE starts from an otherwise empty folder.
- Update: each downloaded release is installed and started with a saved position, size and theme, then updated to the new package as a player does it: the setup, the portable EXE, the AppImage and the Debian package. The old program must end, exactly one new program must run, and the settings must be unchanged. This build is also updated to a changed copy of itself. A failure blocks the release, because both release workflows need this test.
- Licenses: `packaging/release/licenses.py` checks that the AppImage has a copyright file for each library of Ubuntu. It runs where the AppImage is built, because it asks `dpkg` for the packages.
- Linux: `release.yml` tests on a machine that has only the graphics libraries of a desktop, because the AppImage takes those from the system. The AppImage starts, also with `--appimage-extract-and-run`. The deb installs and is removed with apt, and the app exits with 0 on `SIGTERM`.

### dev-release.yml

Scans and publishes the Dev packages of a commit. See [Dev release](publishing.md#dev-release).

### release.yml

"Prod release 1 - draft", started by hand on `main`. It stops at a draft GitHub release `vX.Y.Z`. The input `platform` (`all`, `windows` or `linux`, default `all`) selects the platforms. The jobs of the other platform are skipped, and the release has none of its files. The jobs, in order:

1. `checked`: a successful `ci.yml` push run exists for the commit on `main`.
2. `sign` (Windows) and `linux` build the Prod packages.
3. `sign`: log in to Azure with OIDC and run `npm run package -- --prod`. `bundle.windows.signCommand` runs `packaging/release/sign.ps1` with `%1`, which calls `signtool` from the Microsoft signing client with SHA-256 and a timestamp. The same script signs the portable EXE. The signing client is downloaded by NuGet version and SHA-256.
4. `windows-smoke`, `linux-smoke`: the smoke test. The job fails if a file hash changes during it.
5. `scan`: VirusTotal scan of every package. It polls every 15 seconds for up to 720 seconds per file and retries a read after HTTP 429 or a server error. Any other error or a timeout fails that file. A file passes if the analysis is complete, the SHA-256 matches, no verdict is malicious and at most 3 are suspicious. The job scans the remaining files after a failure. It succeeds only if every file passes.
6. `package`: run `packaging/release/draft.mjs`. It refuses an existing release `vX.Y.Z`, creates the draft with the [notes of the downloads](#downloads), uploads every file, uploads the metadata and checks state, size and SHA-256 of every asset.

The draft holds each package, the two scripts and the metadata below. A person can delete the draft and start again. [Publishing](publishing.md#prod-release) covers everything after the draft. The owner reviews the draft and adds notes. GitHub may reject the workflow token if the target commit changes a workflow file relative to the default branch. Start the run with the workflow files on `main` and `dev` in sync.

`index.json` starts with `{"version":"X.Y.Z","files":[` and ends with `]}`. It holds one object per line in key order `kind`, `name` (final GitHub name), `url` (tag download), `size` (bytes), `sha256` (lowercase hex). Kinds are `windows-setup`, `windows-portable`, `linux-appimage`, `linux-deb`, `install-sh` and `uninstall-sh`.

`receipt-signing.json` covers both Windows EXEs. A release without Windows does not have it. `receipt-launch.json` and `receipt-scan.json` cover every package. Each uses `{"version":"X.Y.Z","files":[{"kind":"windows-setup","sha256":"…","result":"passed"}]}` with one record per required file. A receipt hash must equal the hash of the uploaded file. `SHA256SUMS.txt` lists the assets in `index.json`.

Repository variables: `AZURE_CLIENT_ID`, `AZURE_TENANT_ID`, `AZURE_SUBSCRIPTION_ID`, `SIGNING_ACCOUNT`, `SIGNING_PROFILE`, `SIGNING_ENDPOINT` (regional URL), `SIGNING_TIMESTAMP_URL` (Microsoft timestamp URL) and `SIGNING_PUBLISHER` (exact certificate subject). `sign` stops if a variable of Azure or signing is empty. Repository secret: `VT_API_KEY`. The Azure identity is federated with GitHub OIDC for the branches `main` and `dev` of this repository and holds the role Artifact Signing Certificate Profile Signer on the profile. GitHub supplies `GITHUB_TOKEN` as `GH_TOKEN`, `GITHUB_REPOSITORY` and `GITHUB_SHA`. Release artifacts between jobs live one day. No signing material is cached.
