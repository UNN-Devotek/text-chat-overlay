# Server bridge

The optional bridge mod enables sending on Local (0), Party (4) and Server (7). It writes the server ID and the names of server, party and nearby players to a file. The overlay forwards them to the relay, which selects recipients. Sign-in and all other channels work without the mod.

The player can edit the file, so the names cannot prove identity or membership. Never describe these channels as private. A message sent just after a world change may still reach the previous world.

## Feature inventory

Paths in this table refer to the [reference repository](#references) unless prefixed with `docs/api/`.

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| BRG-001 | Optional HUD bridge | Separate credential-free HUDModLoader archive | Extend the [mod](#bridge-mod) for party and nearby names | Adapted | game-mods/FCMBridge/hudmodloader-bridge/package.py build |
| BRG-002 | Windows discovery | Running install, Steam libraries and ZFE fallbacks | Check the same roots in Rust | Adapted | cross-platform-overlay/local-bridge-paths.js discoverBridgePaths |
| BRG-003 | Proton discovery | Process metadata, Steam manifests and matching prefixes | Preserve discovery bounds and precedence | Parity | cross-platform-overlay/local-bridge-paths.js steamLibraries |
| BRG-004 | ZFE support | Scoped storage and fallback locations | Read the same locations under the new mod name | Parity | game-mods/FCMBridge/hudmodloader-bridge/FcmBridgeStorage.hx save |
| BRG-005 | xScal support | Named or registered mod storage | Use named storage with xScal 0.2.17 or later | Adapted | game-mods/FCMBridge/hudmodloader-bridge/FcmBridgeStorage.hx xscal |
| BRG-006 | Startup and recovery | Waits for advancing files | Require liveness. Retry discovery without live data | Adapted | cross-platform-overlay/local-bridge-files.js watchExports |
| BRG-007 | Multiple providers | Selection clears | Report conflict. Select neither | Adapted | cross-platform-overlay/local-bridge-files.js watchExports |
| BRG-008 | Loading and HUD rebuild | Briefly retain prior evidence | Keep live evidence during holding and the bounded HUD handoff | Parity | cross-platform-overlay/local-bridge-files.js ExportCursor |
| BRG-009 | Expiry and damaged files | Evidence expires | Retain valid samples until expiry | Adapted | cross-platform-overlay/local-bridge-files.js readBoundedFile |
| BRG-010 | Game exit and account changes | Leave and clear ownership | Clear local state and discard pending reads | Adapted | cross-platform-overlay/local-bridge-relay.js LocalBridgeRelay.clear |
| BRG-011 | Shared Server room | Reciprocal sightings | Send the server ID and the [player list](#overlay-state-and-send-rule). The relay groups the players | Adapted | backend/src/services/relay/worldRosterService.ts computeRooms |
| BRG-012 | Server composer | Requires exact live binding | Enable channel 7 under the [send rule](#overlay-state-and-send-rule) | Adapted | admin-dashboard/src/features/chat/bridgeFeed.ts bridgeSendPayload |
| BRG-013 | Party composer | Independent of roster | Enable channel 4 under the send rule | Adapted | docs/api/backend-api-spec.md channels and limits |
| BRG-014 | Local composer | No export route | Enable channel 0 under the send rule | Adapted | docs/api/backend-api-spec.md channels and limits |
| BRG-015 | Server tab and connection feedback | Appears after first confirmation, reports disconnected sends | Show local status independently of relay availability | Adapted | admin-dashboard/src/features/chat/ChatOverlay.tsx lastBridgeChannelId |
| BRG-016 | Live and self messages | Server and General merge | Display relay rows under the chat rules | Adapted | admin-dashboard/src/features/chat/bridgeFeed.ts mergeBridgeRows |
| BRG-017 | Reconnect and room replay | Room replay | Use connected playback and lastMsgGot. No room history request | Adapted | backend/src/websocket/bridgeConnection.ts watch |
| BRG-018 | Session transcript | Survives hops and reconnects, cleared at game-session end | Keep accepted rows separate from send authority | Parity | admin-dashboard/src/features/chat/bridgeFeed.ts clearBridgeSessionRows |
| BRG-019 | Observed player count | Bound count | Show local names and count without participation flags | Adapted | backend/src/websocket/bridgeConnection.ts observedPlayerStats |
| BRG-020 | Native prototype | Development pairing | Requires FCM relay | Dropped | cross-platform-overlay/native-bridge-prototype.js NativeBridgePrototypeRelay |
| BRG-021 | Cosmetic nameplates | Optional native FCM receiver | Omit the separate FCM transport | Dropped | game-mods/FCMBridge/hudmodloader-bridge/FCMServerBridge.hx updateNameplates |
| BRG-022 | Account-wide legacy lookup | Device lease lookup | No legacy lookup or fallback | Dropped | backend/src/services/relay/overlayServerBridge.ts resolveOverlayBridge |
| BRG-023 | Delivery failures | Send errors | Follow Text Chat errors. Keep drafts. Never retry automatically | Adapted | backend/src/websocket/bridgeConnection.ts send |

## Bridge mod

The mod is named `TextChatServerBridge`. Its Haxe source in `bridge-mod/` is a copy of the reference mod 0.2.21 in `game-mods/FCMBridge/hudmodloader-bridge/` and the shared files it uses. Keep its reading, world tracking and storage code. Change only these parts.

- Export the three lists, the world ID and the wanted state below in [Schema 2](#schema-2) instead of one merged list.
- Rename the mod, its classes, its marker and its files. The game can load both mods, and equal class names could then collide.
- Remove nameplates, native chat, the native prototype and the diagnostic builds.

- HUDModLoader 72 or later loads `Interface/TextChatServerBridge.swf` from `Data/TextChatServerBridge.ba2`. The player installs HUDModLoader and exactly one script extender, ZFE with `zfe-storage-v1` or xScal 0.2.17 or later.
- HUDModLoader loads only listed mods. Its default list contains FCMServerBridge but not the new name. The [installation](#installation) adds it.
- The mod must read only data that the game gives its HUD and the [world ID](#world-id) of xScal. It must have no visible element, menu, input listener, network access or credentials, and must not change the game or another mod.
- While a marked copy of the mod runs, a second copy must not read, write or mark itself. It checks again every two seconds, so that it takes over when the game replaces the HUD. The files are separate from those of FCMServerBridge, so both mods may be installed.
- The mod must work with and without the in-game Text Chat mod. Both load when `HUDModLoader.ba2` stands before `ChatMod.ba2` in the archive list. Only the first registration of an account needs the Text Chat mod. With both chats on screen, Insert opens the input of each, so the player must change one of the two keys (OQ-SET-01).
- Dev and Prod are separate builds with separate export files. Both use the same BA2 name, so the game holds one of them.

### Installation

Every package carries the BA2 of its channel. Setup and the Identity tab of the settings show its state in the selected game folder. The overlay writes only when the player selects Install, Update or Remove there.

| State | Condition | Actions |
| --- | --- | --- |
| Needs HUDModLoader | `Data/HUDModLoader.ba2` or `Data/hudmodloader.ini` is missing, or no archive list names `HUDModLoader.ba2` | Open the HUDModLoader page, check again |
| Absent | `Data/TextChatServerBridge.ba2` is missing | Install |
| Outdated | The BA2 differs from the carried one, or an entry is missing | Update, Remove |
| Installed | The BA2 is equal and every entry exists | Remove |

An archive list is a line `key=a.ba2,b.ba2` of `Fallout76Custom.ini`, or of `Project76Custom.ini` in the Game Pass edition. The file is in `My Games/Fallout 76` under the system Documents folder on Windows and under `Documents` or `My Documents` of the [Proton user folder](#discovery-and-bounded-reads) on Linux.

- Install and Update write the BA2, then add the line `TextChatServerBridge` to `hudmodloader.ini`, then insert `TextChatServerBridge.ba2` directly after `HUDModLoader.ba2` in each archive list that names it. Remove deletes both entries, then the BA2.
- Refuse Install, Update and Remove while the game runs.
- Add an entry only once. Keep all other bytes of both lists, except that a last line without a line end gets one. Never create a list.
- Replace each file in one step. A read-only file stops the operation. A repetition completes an interrupted one.
- State both requirements that the overlay does not check: the version of HUDModLoader and exactly one script extender.
- Removing the overlay keeps the mod.

### HUD data

| List | Source | Evidence |
| --- | --- | --- |
| `server` | `MapMenuData`, then `PlayerListData`, then `PublicTeamsData` | Used by the reference mod |
| `party` | `name` in `PartyMenuList.members` | The in-game Text Chat mod uses it |
| `nearby` | `displayName` in `TeamMarkers.Markers` | The in-game Text Chat mod uses it |

The game can fill `TeamMarkers` while its provider reports `isTest` and not `dataReady`. For `party` and `nearby` the mod therefore ignores both flags and requires the array. A placeholder without it is not an empty list. All other lists require a ready provider.

The in-game trial in [Phase 5](../plan/implementation-plan.md#phase-5--server-bridge) must still record both lists after a HUD rebuild and the main menu, whether an unchanged party list stays readable for five minutes, and the wanted state of a wanted player.

`CharacterInfoData` supplies the wanted state of the player.

Verified in the game on Windows with xScal:

- `server` is current after fast travel and after ten minutes without input. It leaves out the members of the player's team.
- `party` is empty outside a team, follows each new member and is current after fast travel.
- `nearby` holds the players whose nameplate the game shows. It follows them as they come and go.
- Without another player in range the game does not publish `nearby` again, so the list expires. The overlay treats an absent and an empty list alike.

Verified in the game on Linux through Proton with xScal: `server`, `party` and the world ID. `nearby` is not verified on Linux.

### World ID

All players on one game server have the same world ID. The mod calls `Server.GetWorldId` of xScal through `__SFCodeObj.call` on every observation. The reply is a JSON text.

```json
{"inWorld":true,"worldId":"00AB54A98CEB1F0A"}
```

- Export `worldId` only if `inWorld` is true and the ID has 16 characters.
- ZFE and older versions of xScal report no world ID. The mod then exports an empty text.
- The number exceeds the safe integers of the game's script, so it stays hexadecimal text until Rust decodes it to an unsigned 64-bit integer. Rust treats zero as unknown.

### Trial with two players

One player on Linux and one on Windows, in one public world of 24 players, on the Dev relay:

| Check | Result |
| --- | --- |
| World ID | Equal in both exports |
| Players of the server | `server`, `party` and `ownName` together gave all 24 players |
| Connection | No disconnect on either system in five minutes |
| Server, Windows to Linux | The relay accepted the message and returned it in the playback of both accounts |
| Server, Linux to Windows | Open. The message is missing in the playback of both accounts, and the cause is unknown |
| Party and Local | Open. In the last exports the players were not in one team and not near each other |
| Wanted player | Open |

The next trial must send one message on Server, Party and Local from each system, with both players in one team and next to each other. Record for each message whether it appears on the other screen.

### Export timing

- Observe the sources every two seconds and on HUD events. Export `server` while its data is younger than 30 seconds, and `party` and `nearby` while theirs is younger than 24 seconds. Leave out an older list. The lower limit leaves time to write and read the document before its oldest list expires.
- A failed read of a list or of the menu does not clear a list. The list expires at its own limit and an expired `server` or `nearby` list returns only when the game publishes it again.
- The game publishes a list only when it changes. Apply the reference rule for quiet worlds (`continueEvidence`) to `server` and `nearby`, so that an unchanged list does not expire while the player stays in the world.
- A party does not depend on the world. Continue `party` after every clean read of the list and the menu in a world, also if the mod did not see the game publish it. A new world keeps it.
- A loading screen blocks `nearby` until its content changes or the game publishes it again, also behind that screen. The main menu blocks every list in the same way. After a loading screen `server` can show the earlier world for at most 30 seconds, as in the reference mod.
- Write at most once per second. Write a change of world, world ID, wanted state, state, own name, own ID, `server` or `party` at once, and also when `nearby` disappears or becomes available. Write the second active document of a HUD movie at once, because the reader accepts a movie only after it. Write other changes of `nearby`, or an unchanged roster with a newer observation, at most every five seconds, because a write through xScal can stall the HUD.
- During loading or empty-roster recovery, pin the last settled observation. If it is still fresh and unsaved, publish it once as `active` before writing `holding`. Increase its age without changing the lists or observation sequence. If `party` or `nearby` reaches 24 seconds, publish the observation without it once as `active` under a new sequence, then hold again. If the larger age or counter makes a holding write exceed the size limit, skip that write. Write `inactive` when it expires or the player enters the main menu.

## Discovery and bounded reads

Rust owns discovery, the bounded reader and the cursor, and runs them off the UI thread. The build channel sets E to `prod` for Prod or `dev` for Dev.

| Base folder | Provider | Relative file |
| --- | --- | --- |
| Game | xScal | `Data/modsdata/textchatserverbridge-E.json` |
| Game | ZFE | `Data/ZFE/Storage/TextChatServerBridge/E-state.json` |
| Fallback | ZFE | `ZFE/Storage/TextChatServerBridge/E-state.json` |

1. Start while [game detection](../overlay/game-lifecycle.md) reports running. Take game folders from the [shared installation discovery](../auth/auth-and-token-storage.md#locate-the-file). Prefer the running game's folder over manifest installs.
2. On Windows the fallback folders are `My Games/Fallout 76` under the system Documents folder, and LOCALAPPDATA.
3. On Linux start at `steamapps/compatdata/1151340/pfx/drive_c/users/steamuser` in the library that holds the running game, or in every valid library if none is known. The fallback folders below it are `Documents/My Games/Fallout 76`, `My Documents/My Games/Fallout 76` and `AppData/Local`.
4. On Linux resolve `Data/modsdata` and `Data/ZFE` with the case rule in step 5 of the shared discovery. Deduplicate resolved paths and keep at most 64 candidates. Do not search recursively.
5. Discover immediately and again every 10 seconds without live data. Keep the cursors of known files until the game exits. Run one read pass at a time, with 1,000 ms after completion. Check expiry every 1,000 ms and on each use. Discard outstanding results on account change, game exit or shutdown.

Open files read-only and nonblocking. Require a regular file. Reject more than 8,192 bytes, invalid UTF-8 or a document that fails [Schema 2](#schema-2). A partial write fails validation and is read again on the next pass. Never log paths, document contents, credentials, names or identifiers.

### Schema 2

The mod passes one JSON document to provider storage. Writer and reader cap it at 8,192 UTF-8 bytes. If a document is larger, the mod leaves out `nearby`, then `party`. The reader rejects other keys and, except for the three lists, missing keys. The mod must not write null, because the JSON writer of the game writes it as `{}`. String limits count UTF-16 units.

| Field | Type and validation | Meaning |
| --- | --- | --- |
| schemaVersion | integer 2 | Export format. The reference mod writes 1 |
| environment | dev or prod | Compile-time target, must match the overlay channel |
| provider | zfe or xscal | Selected storage adapter, must match the path |
| build | string 1–64 | Version of the mod |
| sessionId | string matching `^[a-z0-9-]{1,64}$` | Random per HUD movie |
| worldGeneration | same syntax | Random per world session of this player. Never a shared room key |
| worldId | empty or 16 hexadecimal digits | [World ID](#world-id) of the game server. Empty if unknown |
| wanted | boolean | The player is wanted. False if unknown |
| sequence | positive safe integer up to 9007199254740991 | Incremented before each save attempt, gaps permitted |
| observationSequence | same integer range | Starts at 1. Advances on a newer observation or a changed world, world ID, wanted state, own name, own ID or list while fresh and outside holding |
| observationAgeMs | finite number 0–60000 | Age of the oldest list in the document |
| state | active, holding or inactive | Settled fresh sample, pinned transition or loss of evidence |
| ownName | string 0–64 | Account name of the HUD, otherwise the name of the local player in the roster. Nonblank while active |
| ownId | empty or a canonical decimal integer | Account ID, equal to the key in the [token file](../auth/auth-and-token-storage.md#read-and-observe). Join `accountId.hi` and `accountId.lo` of the HUD as decimal text. Empty if unknown |
| server, party, nearby | Absent or a sorted array of 0–24 distinct strings of 1–64 | Other players only. A clean empty read gives `[]`. An absent list is missing, blocked, expired or omitted for size. `server` is always present while active |

### Cursor rules

`ExportCursor` keeps watermarks across failed reads.

- Baseline each movie on its first sample. A later advancing active write with nonblank self can establish liveness even for that baseline observation. Holding can only retain an identical live observation.
- Compare provider, world ID, wanted state, trimmed lowercase self, own ID and all three sorted normalized lists. Ignore identical repeats.
- Reject either counter regressing within a session, content changes at equal write sequence, or noninactive evidence or generation changes at equal observation sequence.
- Retire provider/session/world tuples and replaced sessions. Reject reuse. Stop accepting at 512 retired entries.

Both deadlines are exclusive. The writer expires 30 seconds after read start. Evidence expires at read start plus 30 seconds minus reported age. Repeats can only shorten evidence validity.

- Missing or malformed reads preserve only valid evidence until its existing deadlines.
- While establishing a baseline, a new active movie with nonblank self can retain the previous live snapshot for at most 5 seconds within its evidence deadline. Inactive or holding replacements cannot.
- Explicit inactive writes clear liveness.

Exactly one live path must remain at pass completion. Zero clears selection. Multiple live paths cause provider conflict. Emit one local update per path, generation and write sequence, adding read-to-completion time to age, capped at 60,000 ms. Repeated file contents cannot renew a lease.

## Overlay state and send rule

The players of the server are the distinct names of `server`, `party` and `nearby`, because `server` leaves out team members. From a live export show them with `ownName`, and their count up to 24. Show unavailable without live data.

When a live snapshot has `ownId`, store `ownName` as the [name for the sign-in](../auth/auth-and-token-storage.md#name-for-the-sign-in) of that account.

Keep the current live snapshot. Clear it on game exit or account change. Keep the cursor across reconnects within the same game and account.

- Send [`joinServer`](../api/backend-api-spec.md#joinserver) with the world ID once per connection and whenever the live snapshot shows another ID. Send it before a later chat message on the same socket.
- Send [`serverList`](../api/backend-api-spec.md#serverlist) with `wanted` and the players of the server after `joinServer`, for a new world and then on a timer. Send nothing without a live snapshot or when the player leaves the world.
- The timer takes `playerListPeriodMs` ± `playerListJitterMs` from [`config`](../api/backend-api-spec.md#config), by default 60 ± 5 seconds. Choose the deviation at random once per connection. Limit the result to between 5 seconds and one hour.
- Add `nearby` to a message on Local. Add `party` and `ownName` to a message on Party, because the relay ignores a party without the sender. Add nothing on Server.
- Enable a channel while connected and while the live snapshot supplies its recipients. Local and Party need another player in their list. Server needs a world ID or another player on the server. Without a world ID the relay groups players by their lists, which can fail. Reveal the tab at that moment or with its first row, whichever comes first.
- When a channel is unavailable, show the message below and retain the draft. Resume without reselection. Never queue, redirect or automatically retry these sends. Apply the same rule to `/s`, `/p` and `/l`.

| First matching condition | Message |
| --- | --- |
| The game is closed | “Start Fallout 76 to send to {channel}.” |
| No export since the game started | “Install the server bridge mod to send to {channel}.” |
| The export is no longer live | “Enter a world to send to {channel}.” |
| Several live exports | “Keep only one script extender to send to {channel}.” |
| The overlay is not connected | “Not connected. Sending to {channel} needs a connection.” |
| The recipients are missing | “No other player found in {channel}.” |

## Acceptance cases

| Scenario | Required result |
| --- | --- |
| No bridge mod | Sign-in and all other channels work. Rows on 0, 4 and 7 are shown. Sending there explains the missing mod |
| Static file at startup, wrong environment, schema 1, pipe, partial JSON or 8,193 bytes | No initial live snapshot |
| Two live paths or an inactive write from the sole provider | Clear selection and count |
| Holding, repeated reads or HUD replacement | Preserve only the remaining deadline and enforce the handoff cap |
| Two players on one server | Both receive each other's messages on Server |
| The player changes the server | One `joinServer` with the new ID, then a player list |
| The player leaves the world | No message to the relay. Sending is disabled |
| Reconnect on the same server | `joinServer` again |
| A lists B as nearby | A message from A on Local reaches B |
| Party members in different worlds | Party works. Server and Local do not connect them |
| No recipient is online in the chat | The relay sends an Alert. The message does not appear |
| `party` or `nearby` is absent | Only Party or Local is unavailable |
| Installation beside other mods, repeated and removed | The mod appears once in both lists. After the removal all other entries are unchanged |
| Expiry or disconnect during composition | Disable the channel until live data and the connection return, and retain the text |

## References

- [Reference source at the reviewed revision](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/tree/22b24032333aa7d5d247210d861126e7c6f0f6a6). Discovery paths and provider versions above describe this code's behavior. They are not platform guarantees.
- [Reference bridge mod](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/tree/22b24032333aa7d5d247210d861126e7c6f0f6a6/game-mods/FCMBridge/hudmodloader-bridge) and its [roster parser](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/blob/22b24032333aa7d5d247210d861126e7c6f0f6a6/game-mods/FCMBridge/hudmodloader-chat/FcmHudRosterReader.hx)
- [Room continuity and native HUD exceptions](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/blob/22b24032333aa7d5d247210d861126e7c6f0f6a6/docs/realtime/server-room-continuity.md)
- [HUDModLoader](https://www.nexusmods.com/fallout76/mods/3144)
