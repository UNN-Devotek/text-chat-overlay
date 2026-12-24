# Publishing

The workflow `.github/workflows/publish.yml` publishes an approved Prod release to Nexus Mods, GitHub and Discord. It starts from the draft that [build and packaging](build-and-packaging.md#ci-and-release-gates) prepares and verifies. It never publishes a Dev build or a release candidate. The check fails for a prerelease and for an asset name that contains a standalone `dev`.

## Pipeline

Start the workflow by hand from `main` with the release version. One run is active at a time. Later runs wait. Every job uses the GitHub environment `release` and needs the previous job to succeed. The scripts are in `packaging/publish/`.

| Job | Work | Result |
| --- | --- | --- |
| `check` | Validate variables. Match every draft file's size and SHA-256 to the index and `SHA256SUMS.txt`. Reject unexpected assets. Require the signing, launch and scan receipts. Read the Nexus file groups and the webhook without changing them. Unless the run is a dry run, store the four Nexus archives as a workflow artifact. | Release snapshot and missing Nexus uploads. A dry run prints the plan and stops. |
| `nexus` | Compare the snapshot again. Upload each missing archive in turn. | New file versions |
| `github` | Publish the draft as the latest release. Skip if it is already public. | `published=true` only if this run published it |
| `discord` | Post the announcement if this run published the release. | Message ID in the job log |

- Signing and scan receipts must cover both Windows archives. The launch receipt must cover all four. Every file in a receipt must be `passed` and have the SHA-256 of the index.
- A change to the draft after `check` stops the later jobs.
- Put release notes in the draft body. Nexus receives no notes. Write one `type(scope): description` line for each change, features first, in terms of the effect for the player. Use no headings or emojis. Empty notes fail the check.
- After a failure, fix the cause and rerun the failed jobs. Finished uploads and publication are skipped. An upload failure blocks publication and announcement. A manual upload followed by a rerun is allowed.

## Environment variables

Scripts read only the process environment. IDs, addresses and credentials have no defaults. An empty value is unset. Each job reports all its missing and invalid names together, before its first request. Tests use local fixtures and never contact Nexus Mods or Discord.

### Credentials

Secrets of the environment `release`, except that `VT_API_KEY` is a repository secret, because the scan runs before the release is approved.

| Name | Value | Used by |
| --- | --- | --- |
| `NEXUS_API_KEY` | Personal API key of the account that owns the Nexus page | `check`, `nexus` |
| `DISCORD_RELEASE_WEBHOOK_URL` | `https://discord.com/api/webhooks/<id>/<token>` of the updates channel | `check`, `discord` |
| `VT_API_KEY` | VirusTotal API key | Scan in the [release gates](build-and-packaging.md#ci-and-release-gates) |
| `GITHUB_TOKEN` | Supplied by GitHub Actions | `check`, snapshot comparison in `nexus`, `github`, `discord` |

### Settings

Repository variables. The Prod build also reads the first two to compile the address of the Nexus page. It has no access to the `release` environment. IDs are positive numbers without a leading zero.

| Name | Required | Value |
| --- | --- | --- |
| `NEXUS_GAME_DOMAIN` | Yes | `fallout76` |
| `NEXUS_MOD_ID` | Yes | Number in the address of the Nexus page. Never 4082, the page of the Electron overlay, which can be installed beside this one |
| `NEXUS_MOD_FILE_ID_WINDOWS` | Unless Windows is skipped | File group of the setup archive |
| `NEXUS_MOD_FILE_ID_WINDOWS_PORTABLE` | Unless Windows is skipped | File group of the portable archive |
| `NEXUS_MOD_FILE_ID_LINUX` | Yes | File group of the AppImage archive |
| `NEXUS_MOD_FILE_ID_LINUX_DEB` | Yes | File group of the Debian archive |
| `DISCORD_RELEASE_ROLE_ID` | No | Role to notify, 17 to 20 digits. Without it nobody is notified |

### Run inputs

| Name | Default | Value |
| --- | --- | --- |
| `RELEASE_VERSION` | None | `X.Y.Z` without a leading v or a suffix |
| `PUBLISH_DRY_RUN` | `true` | `false` publishes |
| `NEXUS_SKIP_WINDOWS` | `false` | `true` leaves out both Windows archives |
| `DISCORD_SILENT` | `false` | `true` posts without a sound or badge |

The flags accept only `true` or `false`. `GITHUB_REPOSITORY` from GitHub Actions selects the repository.

### Local runs

`packaging/publish/.env.example` lists every name without a value. Keep a local `.env` out of Git and readable only by its owner. Load it with `node --env-file`. Only the check and the announcement support local runs. They also need `GITHUB_REPOSITORY` and a `GITHUB_TOKEN` with write access to the repository contents, because GitHub hides draft releases from other tokens.

## Nexus Mods

Only the four overlay archives go to Nexus Mods. The page has no HUD archive. Windows keeps the previous version. Linux archives it.

1. Read `GET https://api.nexusmods.com/v3/mod-files/{id}/versions` for every group before the first upload. Stop if a group has an `old_version` entry, because the API cannot recategorize it.
2. Copy the description of the newest version. Prefer current versions to archived ones and ignore removed ones. If v3 omits the description, match `game_scoped_id` to `file_id` in `GET /v1/games/{domain}/mods/{mod_id}/files.json`. Stop if none has a description or if it exceeds 255 characters.
3. Skip a group that already has `RELEASE_VERSION` outside the categories `archived` and `removed`.
4. Upload with [Nexus-Mods/upload-action](https://github.com/Nexus-Mods/upload-action), pinned to a full commit hash. Set the category `main` and the archive name without `.zip` as display name, because Nexus Mods appends the extension.
5. Nexus Mods can hold a Windows file for review. Keep every approved Windows version. A person archives old ones after the review.
6. Build ZIP files without Unix extra fields, as `zip -X` does, because other ZIP layouts from Linux failed the Nexus malware scan.

A file group exists only after a manual upload. To set up a page:

1. Create a hidden page. Upload one placeholder archive at version `0.0.1` with a description per group.
2. Copy the group IDs from Advanced on the Files tab into the variables before the final Prod build, because the build embeds the page address.
3. Make the page visible after release approval. A person archives the placeholders after publication.

## Discord

| Part | Value |
| --- | --- |
| `content` | Mention of `DISCORD_RELEASE_ROLE_ID`, or absent |
| `allowed_mentions` | `parse` empty, `roles` with only that ID. Release notes never notify anyone |
| `flags` | 4096 if `DISCORD_SILENT` is `true` |
| Embed title and link | `Text Chat Overlay X.Y.Z`, address of the GitHub release |
| Embed description | Release notes, cut at the last full line within 4,000 characters. The check fails if no line fits |
| Field Download | Windows setup, Windows portable, AppImage and Debian package, from the `browser_download_url` of the assets. Over 1,024 characters fails the check |
| Field Nexus Mods | Address of the Nexus page and the line `Download from Nexus Mods first to endorse the overlay.` |

- The check validates the webhook with `GET`, which posts nothing. A draft release or a dry run never announces.
- Post once with `wait=true` and require a message ID. Retry up to five times after 429 or a 5xx status. Wait `retry_after` seconds for 429, otherwise 2 to the power of the attempt number in seconds. Fail if the delay is invalid or over 30 seconds. Fail at once on any other status.
- Do not retry when the connection fails after sending, because the message may exist. A person checks the channel.

## Support and privacy

- Players report problems in the comments of the Nexus page. Turn GitHub issues off.
- The public README must contain a privacy section. It says that the overlay sends the account ID, the in-game name, the sign-in token, its version and the player's messages to the relay, and with the bridge mod also the ID of the game server, the wanted state and the names of the players on the server, in the party and nearby. It says that nothing else is collected and that logs and crash records stay on the computer.

## Security

- Before the first run, create the `release` environment, restrict deployments to `main` and require the project owner as reviewer. GitHub creates a missing environment without protection. On the GitHub Free plan this rule and environment secrets work only while the repository is public.
- Pass each secret only to the step that uses it. The webhook address is a credential. Never write a secret to a log, artifact, command argument or release file.
- Set workflow permissions to `contents: read`. Only `check`, `nexus` and `github` get `contents: write`. In `nexus`, pass `GITHUB_TOKEN` only to the snapshot comparison step.
- Pin every third-party action to a full commit hash.
