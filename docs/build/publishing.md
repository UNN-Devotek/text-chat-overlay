# Publishing

Publish approved Prod releases to Nexus Mods, GitHub and Discord from the draft that [build and packaging](build-and-packaging.md#ci-and-release-gates) prepares and verifies. Never publish a Dev build or a release candidate.

## Feature inventory

Source paths refer to the [reference repository](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/tree/22b24032333aa7d5d247210d861126e7c6f0f6a6).

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| BLD-023 | Nexus Mods publishing | Linux replaces previous files. Windows adds files for review. | CI follows [Nexus rules](#nexus-mods) for four overlay archives. No HUD archive. | Adapted | `Packaging/publish-nexus-release.ps1` $platforms, `Packaging/publish-nexus.ps1` Invoke-Nexus, `Packaging/nexus-file-metadata.ps1` Get-NexusExistingDescription |
| BLD-024 | Discord announcement | Bot posts an embed and notifies an opt-in role. | CI sends equivalent [webhook content](#discord) without backend or bot. | Adapted | `backend/src/services/discordService.ts` postReleaseAnnouncement, `backend/src/utils/releaseAnnouncement.ts` releaseAnnouncementMessage |
| BLD-025 | Release configuration | Mixed configuration sources. | Validate environment variables before uploading. | Adapted | `Packaging/release.ps1` Import-DotEnv, `backend/src/utils/releaseAnnouncement.ts` nexusModUrl |

## Pipeline

Start `.github/workflows/publish.yml` manually from `main` with the release version. Only one run may be active. Each job requires the previous job to succeed.

| Job | Work | Result |
| --- | --- | --- |
| `check` | Validate variables. Check every draft file’s size and SHA-256 against the index. Require signing, launch and scan receipts. Check Nexus file groups and webhook without changes. | Verified files and missing Nexus uploads. Dry runs print the plan and stop. |
| `nexus` | Compare the release snapshot again before uploading missing archives sequentially. | New file versions |
| `github` | Publish the draft as the latest release. Skip if already public. | `published=true` only if this run published it |
| `discord` | Post the announcement if this run published the release. | Message ID in the job log |

- Put release notes in the draft body. Nexus receives no notes. Write one `type(scope): description` line for each change, with features first. Describe the effect for the player. Use no headings or emojis. Empty notes fail the check.
- After a failure, fix the cause and rerun the failed jobs. Uploads and publication skip completed work.
- Upload failure blocks GitHub publication and announcement. A manual upload followed by a rerun is allowed.

## Environment variables

Scripts read only the process environment. No user profile, registry or configuration file. IDs, addresses and credentials have no defaults. Empty means unset. Report all missing and invalid names together.

### Credentials

Store these as secrets of the GitHub environment `release`. `VT_API_KEY` is a repository secret, because the scan runs before the release is approved.

| Name | Value | Used by |
| --- | --- | --- |
| `NEXUS_API_KEY` | Personal API key of the account that owns the Nexus page. Use the account of the reference overlay | `check`, `nexus` |
| `DISCORD_RELEASE_WEBHOOK_URL` | `https://discord.com/api/webhooks/<id>/<token>` of the updates channel of the reference project | `check`, `discord` |
| `VT_API_KEY` | VirusTotal API key | Scan in the [release gates](build-and-packaging.md#ci-and-release-gates) |
| `GITHUB_TOKEN` | Supplied by GitHub Actions | `check`, snapshot comparison in `nexus`, `github`, `discord` |

### Settings

Store these as repository variables. The Prod build also reads the first two to compile the address of the Nexus page, and it has no access to the `release` environment.

| Name | Required | Value |
| --- | --- | --- |
| `NEXUS_GAME_DOMAIN` | Yes | `fallout76` |
| `NEXUS_MOD_ID` | Yes | Number in the address of the Nexus page. Never 4082, the page of the reference overlay |
| `NEXUS_MOD_FILE_ID_WINDOWS` | Unless Windows is skipped | File group of the setup archive |
| `NEXUS_MOD_FILE_ID_WINDOWS_PORTABLE` | Unless Windows is skipped | File group of the portable archive |
| `NEXUS_MOD_FILE_ID_LINUX` | Yes | File group of the AppImage archive |
| `NEXUS_MOD_FILE_ID_LINUX_DEB` | Yes | File group of the Debian archive |
| `DISCORD_RELEASE_ROLE_ID` | No | Role to notify, 17 to 20 digits. Use the overlay update role of the reference project. Without it the announcement notifies nobody |

### Run inputs

The workflow form supplies these values as environment variables.

| Name | Default | Value |
| --- | --- | --- |
| `RELEASE_VERSION` | None | `X.Y.Z` without a leading v or a suffix |
| `PUBLISH_DRY_RUN` | `true` | `false` publishes |
| `NEXUS_SKIP_WINDOWS` | `false` | `true` leaves out both Windows archives |
| `DISCORD_SILENT` | `false` | `true` posts without a notification sound or badge |

`GITHUB_REPOSITORY` from GitHub Actions selects the repository.

### Local runs

`packaging/publish/.env.example` lists every name without a value. A local copy named `.env` must be ignored by Git and readable only by its owner. Load it with `node --env-file`. Only the check and the announcement support local runs. They also need `GITHUB_REPOSITORY` and a `GITHUB_TOKEN` with write access to the repository contents, because GitHub hides draft releases from other tokens.

## Nexus Mods

| Archive | File group variable | Previous version |
| --- | --- | --- |
| BLD-008 Windows setup | `NEXUS_MOD_FILE_ID_WINDOWS` | Kept |
| BLD-009 Windows portable | `NEXUS_MOD_FILE_ID_WINDOWS_PORTABLE` | Kept |
| BLD-010 AppImage | `NEXUS_MOD_FILE_ID_LINUX` | Archived |
| BLD-011 Debian package | `NEXUS_MOD_FILE_ID_LINUX_DEB` | Archived |

1. Read `GET https://api.nexusmods.com/v3/mod-files/{id}/versions` for every group before the first upload. Stop if a group contains an `old_version` entry, because the API cannot recategorize it.
2. Copy the description of the newest version unchanged. Prefer current versions to archived ones. If v3 omits the description field, match `game_scoped_id` to `file_id` in `GET /v1/games/{domain}/mods/{mod_id}/files.json`. Stop if none has a description or if it exceeds 255 characters.
3. Skip a group that already has `RELEASE_VERSION` outside the categories `archived` and `removed`.
4. Upload with [Nexus-Mods/upload-action](https://github.com/Nexus-Mods/upload-action), pinned to a full commit hash. Set the category `main` and the archive name without `.zip` as the display name, because Nexus Mods appends the extension.
5. Nexus Mods can hold a Windows file for review. Keep every approved Windows version. A person archives old ones after the review.
6. Build the ZIP files without Unix extra fields, as `zip -X` does. The reference recorded failed malware scans on Nexus Mods for other ZIP layouts from Linux.

A file group exists only after a manual upload. For the first release,

1. Create a hidden page. Manually upload one placeholder archive at version `0.0.1` with a description per group.
2. Copy group IDs from Advanced on the Files tab. Set the variables before building final Prod packages because they include the page address.
3. Make the page visible after release approval. A person must archive the placeholders after publication.

The upload action and the v3 upload API are beta versions. Check the action's release notes before changing the pinned version.

## Discord

| Part | Value |
| --- | --- |
| `content` | Mention of `DISCORD_RELEASE_ROLE_ID`, or absent |
| `allowed_mentions` | `parse` empty, `roles` with only that ID. Release notes can never notify anyone |
| `flags` | 4096 if `DISCORD_SILENT` is `true` |
| Embed title and link | `Text Chat Overlay X.Y.Z`, address of the GitHub release |
| Embed description | Release notes, cut at the last full line within 4,000 characters |
| Field Download | Windows setup, Windows portable, AppImage and Debian package. Maximum 1,024 characters |
| Field Nexus Mods | Address of the Nexus page, and that an endorsement requires a download from there first |

- Take the download addresses from the `browser_download_url` values of the published release.
- The check validates the webhook with `GET`, which posts nothing.
- Post once with `wait=true` and require a message ID. Retry up to five times after status 429, waiting up to 30 seconds for `retry_after`. Use exponential backoff for a missing delay or a 5xx status. Do not retry when the connection fails after sending, because the message may exist. A person then checks the channel.

## Support and privacy

- Players report problems in the comments of the Nexus page. Turn GitHub issues off.
- The public README must contain a privacy section. It says that the overlay sends the account ID, the sign-in token, its version and the player's messages to the relay, and, once the service supports the game channels, with the bridge mod also the names of the player and of the players on the server, in the party and nearby. It says that nothing else is collected and that logs and crash records stay on the computer.

## End of the Electron overlay

The Electron overlay stops 30 days after the first public release. On release day, announce the date in its update notice and on its Nexus page. What players must do before the shutdown depends on [OQ-AUTH-07](../plan/open-questions.md#questions-with-working-defaults).

## Security

- Before the first run, create the `release` environment, restrict deployments to `main` and require the project owner as a reviewer. GitHub creates a missing environment without protection. On the GitHub Free plan this rule and environment secrets work only while the repository is public.
- Pass each secret only to the step that uses it. The webhook address is a credential. Never write a secret to a log, artifact, command argument or release file.
- Set workflow permissions to `contents: read`. Only `check`, `nexus` and `github` receive `contents: write`. In `nexus`, pass `GITHUB_TOKEN` only to the snapshot comparison step.
- Pin every third-party action to a full commit hash.

## References

- [Nexus Mods upload action inputs](https://github.com/Nexus-Mods/upload-action#inputs) and [API schema](https://github.com/Nexus-Mods/upload-action/blob/main/src/openapi.schema.ts)
- [Discord webhooks](https://docs.discord.com/developers/resources/webhook) and [message limits](https://docs.discord.com/developers/resources/message)
- [GitHub releases](https://docs.github.com/en/rest/releases/releases), [release assets](https://docs.github.com/en/rest/releases/assets) and [environments](https://docs.github.com/en/actions/reference/workflows-and-actions/deployments-and-environments)
- [Reference release guide](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/blob/22b24032333aa7d5d247210d861126e7c6f0f6a6/docs/deployment/releasing-the-overlay.md)
