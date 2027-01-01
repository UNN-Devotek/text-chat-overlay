# Publishing

Three workflows publish the [downloads](build-and-packaging.md#downloads). A person starts each one in the Actions tab of the repository or with `gh workflow run`.

| Release | Branch | Workflows | Tag | Result |
| --- | --- | --- | --- | --- |
| Dev | `dev` | `dev-release.yml` | `vX.Y.Z-dev.N` | GitHub prerelease |
| Prod | `main` | `release.yml`, then `publish.yml` | `vX.Y.Z` | Nexus Mods, GitHub release, Discord |

`dev-release.yml` and `release.yml` take the input `platform`: `all` (default), `windows` or `linux`. A release has only the files of the selected platforms. Both Windows packages or both Linux packages always go together.

## Dev release

```sh
gh workflow run dev-release.yml --ref dev -f platform=all
```

- The workflow needs a successful `ci.yml` push run of that commit on `dev`. It downloads the packages built and tested for the selected platforms.
- `N` is one more than the highest build number in a tag or release record for that version. The tag points to the commit. If a failed upload leaves a draft or tag, a rerun uses the next number.
- One Dev release runs at a time. A new request replaces an older pending request while a release is running.
- The release holds the packages and `SHA256SUMS.txt` under the [names of the downloads](build-and-packaging.md#downloads). Its notes are `packaging/release/dev-notes.md`, the downloads with their VirusTotal scans, the installation steps and the merged pull requests that GitHub lists.
- A prerelease never becomes the latest release, so the [command-line installers](build-and-packaging.md#command-line-installers) ignore it.
- The Windows files are signed as those of a Prod release. VirusTotal scans every package. The notes show the result, but only a Prod release needs a clean one. Nexus Mods and Discord receive nothing.
- The packages contain the readable [Dev relay address](build-and-packaging.md#build-variables).

## Prod release

`release.yml` [builds, signs, tests and scans](build-and-packaging.md#releaseyml) the packages and stops at a draft. The owner reviews the draft and adds notes. `publish.yml` then publishes it. It never publishes a Dev build or a release candidate. The check fails for a prerelease and for an asset name that contains a standalone `dev`.

```sh
gh workflow run release.yml --ref main -f platform=all
gh workflow run publish.yml --ref main -f version=X.Y.Z -f dry_run=false
```

With `-f github_only=true` it publishes on GitHub alone and needs no variable or secret of Nexus Mods and Discord. A later run without it uploads the same packages to Nexus Mods. It posts no announcement, because the release is public already. [`discord.ts`](#local-runs) can post it.

Start `publish.yml` from `main` with the release version. It publishes the platforms of the draft. One run is active at a time. A new request replaces an older pending request. Every job uses the GitHub environment `release` and needs the previous job to succeed. The scripts are in `packaging/publish/`.

| Job | Work | Result |
| --- | --- | --- |
| `check` | Validate variables. Match every draft file's size and SHA-256 to the index and `SHA256SUMS.txt`. Reject unexpected assets. Require the signing, launch and scan receipts. Read the Nexus file groups and the webhook without changing them. Unless the run is a dry run, store the packages as a workflow artifact. | Release snapshot and missing Nexus uploads. A dry run prints the plan and stops. |
| `nexus` | Compare the snapshot again. Upload each missing package in turn. | New file versions |
| `github` | Publish the draft. It becomes the latest release only if it holds both platforms, because the command-line installers of both read the latest release. Skip if it is already public. | `published=true` only if this run published it |
| `discord` | Post the announcement if this run published the release. | Message ID in the job log |

- The signing receipt must cover both Windows packages. The launch and scan receipts must cover every package of the release. Every file in a receipt must be `passed` and have the SHA-256 of the index.
- A change to the draft after `check` stops the later jobs.
- If the Prod tag already exists, it must point to the commit that built the draft. The jobs check this before uploading to Nexus Mods and before publishing on GitHub.
- Edit the draft on the web page of GitHub. A change through the API must repeat `tag_name` and `target_commitish`, or the draft loses its version.
- Put release notes in the draft body, in place of its first line and above the section Download, which stays. Nexus receives no notes. Write one `type(scope): description` line for each change, features first, in terms of the effect for the player. Use no headings or emojis. Notes that are empty or still hold the first line fail the check. Discord gets only the part above Download.
- After a failure, fix the cause and rerun the failed jobs. Finished uploads and publication are skipped. An upload failure blocks publication and announcement. A manual upload followed by a rerun is allowed.

## Environment variables

Scripts read only the process environment. IDs, addresses and credentials have no defaults. An empty value is unset. Each job validates the environment before its first request. The Nexus plan checks the group IDs for the selected uploads before reading any Nexus group. Tests use local fixtures and never contact Nexus Mods or Discord.

### Credentials

Secrets of the environment `release`, except that `VT_API_KEY` is a repository secret, because the scan runs before the release is approved.

| Name | Value | Used by |
| --- | --- | --- |
| `NEXUS_API_KEY` | Personal API key of the account that owns the Nexus page | `check`, `nexus` |
| `DISCORD_RELEASE_WEBHOOK_URL` | `https://discord.com/api/webhooks/<id>/<token>` of the updates channel. Optional: without it nothing is announced | `check`, `discord` |
| `VT_API_KEY` | VirusTotal API key | Scan in the [release gates](build-and-packaging.md#ci-and-release-gates) |
| `GITHUB_TOKEN` | Supplied by GitHub Actions | `check`, snapshot comparison in `nexus`, `github`, `discord` |

### Settings

Repository variables. IDs are positive numbers without a leading zero.

| Name | Required | Value |
| --- | --- | --- |
| `NEXUS_GAME_DOMAIN` | Except with `GITHUB_ONLY` | `fallout76` |
| `NEXUS_MOD_ID` | Except with `GITHUB_ONLY` | Number in the address of the Nexus page. Never 4082, the page of the Electron overlay, which can be installed beside this one |
| `NEXUS_MOD_FILE_ID_WINDOWS` | Windows in draft and `NEXUS_SKIP_WINDOWS=false` | File group of the setup |
| `NEXUS_MOD_FILE_ID_WINDOWS_PORTABLE` | Windows in draft and `NEXUS_SKIP_WINDOWS=false` | File group of the portable EXE |
| `NEXUS_MOD_FILE_ID_LINUX` | Linux in draft | File group of the Linux ZIP |
| `DISCORD_RELEASE_ROLE_ID` | No | Role to notify, 17 to 20 digits. Without it nobody is notified |

### Run inputs

| Name | Default | Value |
| --- | --- | --- |
| `RELEASE_VERSION` | None | `X.Y.Z` without a leading v or a suffix |
| `PUBLISH_DRY_RUN` | `true` | `false` publishes |
| `GITHUB_ONLY` | `false` | `true` leaves out Nexus Mods and Discord |
| `NEXUS_SKIP_WINDOWS` | `false` | `true` uploads no Windows package to Nexus Mods. GitHub still publishes both |
| `DISCORD_SILENT` | `false` | `true` posts without a sound or badge |

The flags accept only `true` or `false`. `GITHUB_REPOSITORY` from GitHub Actions selects the repository.

### Local runs

`packaging/publish/.env.example` lists every name without a value. Keep a local `.env` out of Git and readable only by its owner. Load it with `node --env-file`. Only the check and the announcement support local runs. They also need `GITHUB_REPOSITORY` and a `GITHUB_TOKEN` with write access to the repository contents, because GitHub hides draft releases from other tokens.

## Nexus Mods

Nexus Mods gets three files. It refuses an AppImage and a Debian package, so both go into one ZIP. The EXE files go up as they are. The page has no HUD archive. Windows keeps the previous version. Linux archives it. No file offers the download with a mod manager.

| File | Name on the page | Contents |
| --- | --- | --- |
| `TextChatOverlay-X.Y.Z-Windows-Setup.exe` | `TextChatOverlay X.Y.Z Windows Setup` | Setup |
| `TextChatOverlay-X.Y.Z-Windows-Portable.exe` | `TextChatOverlay X.Y.Z Windows Portable` | Portable EXE |
| `TextChatOverlay-X.Y.Z-Linux App Image & Deb.zip` | `TextChatOverlay X.Y.Z Linux App Image - Deb` | A folder with the name of the ZIP that holds the AppImage and the Debian package |

The job `nexus` packs the ZIP from the verified files.

1. Read `GET https://api.nexusmods.com/v3/mod-files/{id}/versions` for every group before the first upload. Stop if a group has an `old_version` entry, because the API cannot recategorize it.
2. Skip a group that already has `RELEASE_VERSION` outside the categories `archived` and `removed`.
3. Take the description of the file from `packaging/publish/nexus.ts`. It has at most 255 characters.
4. Upload with [Nexus-Mods/upload-action](https://github.com/Nexus-Mods/upload-action), pinned to a full commit hash, in the category `main`.
5. Nexus Mods can hold a Windows file for review. Keep every approved Windows version. A person archives old ones after the review.

A file group exists only after a manual upload. To set up a page:

1. Create a hidden page. Upload one placeholder file at version `0.0.1` per group.
2. Copy the group IDs from Advanced on the Files tab into the variables. A group ID is a number of about seven digits, such as `8764851`. A code of letters or the 14-digit ID of the page does not work.
3. Write to the support of Nexus Mods before the first upload, because the guidelines ask for it for a program with a network connection. Give the reason and the address of the source code.
4. Fill in the disclosure of the [AI policy](https://help.nexusmods.com/article/180-ai-policy-changes-2026) accurately, for the files and for the images and texts of the page. The project owner decides on the classification.
5. Use the [texts of the page](../nexus/README.md). Say on the page what the overlay needs and does: the account of the Text Chat mod and its Discord link, the data that goes to the relay as in the [privacy section](#support-and-privacy), the WebView2 download of the setup, the [changes on the PC](installation.md#what-the-overlay-changes), and that there is no automatic updater.
6. Keep the page hidden until the first real files passed the scan and a person archived the placeholders, because public placeholders are prohibited.

## Discord

| Part | Value |
| --- | --- |
| `content` | Mention of `DISCORD_RELEASE_ROLE_ID`, or absent |
| `allowed_mentions` | `parse` empty, `roles` with only that ID. Release notes never notify anyone |
| `flags` | 4096 if `DISCORD_SILENT` is `true` |
| Embed title and link | `Text Chat Overlay X.Y.Z`, address of the GitHub release |
| Embed description | Release notes, cut at the last full line within 4,000 characters. The check fails if no line fits |
| Field Download | The packages of the release for Windows setup, Windows portable, AppImage and Debian package, from the `browser_download_url` of the assets. Over 1,024 characters fails the check |
| Field Nexus Mods | Address of the Nexus page. It asks for no endorsement, because the [guidelines](https://help.nexusmods.com/article/28-file-submission-guidelines) prohibit it |

- Without a webhook the check and the job `discord` skip it and pass. A person announces the release.
- The check validates the webhook with `GET`, which posts nothing. A draft release or a dry run never announces.
- Post once with `wait=true` and require a message ID. Retry up to five times after 429 or a 5xx status. Wait `retry_after` seconds for 429, otherwise 2 to the power of the attempt number in seconds. Fail if the delay is invalid or over 30 seconds. Fail at once on any other status.
- Do not retry when the connection fails after sending, because the message may exist. A person checks the channel.

## Support and privacy

- Players report problems in the comments of the Nexus page. Turn GitHub issues off.
- The public README must contain a privacy section. It says that the overlay sends the account ID, the in-game name, the sign-in token, its version and the player's messages to the relay, and in bridge mode also the ID of the game server, the wanted state and the names of the players on the server, in the party and nearby. It says that a release asks GitHub for the latest version. It says that nothing else is collected and that logs and crash records stay on the computer.

## Security

- Before the first run, create the `release` environment, restrict deployments to `main` and require the project owner as reviewer. GitHub creates a missing environment without protection. On the GitHub Free plan this rule and environment secrets work only while the repository is public.
- Pass each secret only to the step that uses it. The webhook address is a credential. Never write a secret to a log, artifact, command argument or release file.
- Set workflow permissions to `contents: read`. In `publish.yml` only `check`, `nexus` and `github` get `contents: write`. In `nexus`, pass `GITHUB_TOKEN` only to the snapshot comparison step.
- Pin every third-party action to a full commit hash.
