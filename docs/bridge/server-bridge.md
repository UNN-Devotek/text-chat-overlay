# Server bridge

The optional bridge lets the overlay send on Local (0), Party (4) and Server (7). Sign-in and all other channels work without it.

1. The bridge mod runs in the game. It reads the player's name, the world ID and the names of server, party and nearby players from the HUD and writes them to a file.
2. The overlay reads that file once per second.
3. The overlay sends the names to the relay, which selects the recipients.

The player can edit the file, so the names prove neither identity nor membership. Never describe these channels as private.

## Bridge mod

The mod `TextChatServerBridge` is written in Haxe in `bridge-mod/`. It started as a copy of the [reference mod](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/tree/22b24032333aa7d5d247210d861126e7c6f0f6a6/game-mods/FCMBridge/hudmodloader-bridge). `package.py` compiles it to `Interface/TextChatServerBridge.swf` and packs that into `Data/TextChatServerBridge.ba2`, once for Dev and once for Prod. Both builds use the same BA2 name, so the game holds one of them.

- It needs [HUDModLoader](https://www.nexusmods.com/fallout76/mods/3144) 72 or later and exactly one script extender, ZFE with `zfe-storage-v1` or xScal 0.2.17 or later.
- It must read only data that the game gives its HUD and the [world ID](#world-id) of xScal. It must have no visible element, menu, input listener, network access or credentials, and must not change the game or another mod.
- It works beside FCMServerBridge and with or without the in-game Text Chat mod.
- Keep the order and split of its reading methods. The script runtime of the game rejects some equivalent code.
- Only one copy works at a time. A second copy checks every two seconds whether it can take over, because the game can replace the HUD.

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
- Refuse all three while the game runs.
- Add an entry only once. Keep all other bytes of both lists, except that a last line without a line end gets one. Never create a list.
- Replace each file in one step. A read-only file stops the operation. A repetition completes an interrupted one.
- Tell the player the two requirements that the overlay does not check: the version of HUDModLoader and exactly one script extender.
- Removing the overlay keeps the mod.

### HUD data

| Data | Source |
| --- | --- |
| `server` | `MapMenuData`, then `PlayerListData`, then `PublicTeamsData` |
| `party` | `name` in `PartyMenuList.members` |
| `nearby` | `displayName` in `TeamMarkers.Markers` |
| `wanted` | `CharacterInfoData` |

- `server` leaves out the members of the player's team. `party` is empty outside a team. `nearby` holds the players whose nameplate the game shows.
- The game can fill `TeamMarkers` while its provider reports `isTest` and not `dataReady`. For `party` and `nearby` the mod therefore ignores both flags and requires the array. A placeholder without it is not an empty list. `server` requires a ready provider.

### World ID

All players on one game server have the same world ID. The mod calls `Server.GetWorldId` of xScal through `__SFCodeObj.call` on every observation. The reply is a JSON text.

```json
{"inWorld":true,"worldId":"00AB54A98CEB1F0A"}
```

- Export `worldId` only if `inWorld` is true and the ID has 16 characters. ZFE and older versions of xScal report none. The mod then exports an empty text.
- The number exceeds the safe integers of the game's script, so it stays hexadecimal text until Rust decodes it to an unsigned 64-bit integer. Rust treats zero as unknown.

### Export timing

The mod observes the sources every two seconds and on HUD events.

**Age of the lists**

- Leave out `server` when its data is 30 seconds old, and `party` and `nearby` when theirs is 24 seconds old. The lower limit leaves time to write and read the document before its oldest list expires.
- The game publishes a list only when it changes. An unchanged `server` or `nearby` list must not expire while the player stays in the world.
- `party` does not depend on the world. Every clean read of the list and the menu in a world renews it. A new world keeps it.
- A failed read does not clear a list. An expired `server` or `nearby` list returns only when the game publishes it again.
- A loading screen blocks `nearby`, and the main menu blocks every list, until the content changes or the game publishes it again. After a loading screen `server` can show the earlier world for at most 30 seconds.

**Writes**

- Write at most once per second.
- Write at once when the world, world ID, wanted state, state, own name, own ID, `server` or `party` changes, and when `nearby` disappears or becomes available. Write the second active document of a HUD movie at once, because the reader accepts a movie only after it.
- Write other changes of `nearby`, or an unchanged roster with a newer observation, at most every five seconds, because a write through xScal can stall the HUD.
- During loading or empty-roster recovery, hold the last settled observation. If it is still fresh and unsaved, write it once as `active` before `holding`. Increase its age, but keep the lists and the observation sequence.
- If `party` or `nearby` reaches 24 seconds while held, write the observation without it once as `active` under a new sequence, then hold again.
- Skip a holding write that exceeds the size limit.
- Write `inactive` when the held observation expires or the player enters the main menu.

## Discovery and bounded reads

Rust finds and reads the file outside the UI thread. E is `prod` or `dev`, the channel of the build.

| Base folder | Provider | Relative file |
| --- | --- | --- |
| Game | xScal | `Data/modsdata/textchatserverbridge-E.json` |
| Game | ZFE | `Data/ZFE/Storage/TextChatServerBridge/E-state.json` |
| Fallback | ZFE | `ZFE/Storage/TextChatServerBridge/E-state.json` |

1. Start while [game detection](../overlay/game-lifecycle.md) reports running. Take game folders from the [shared installation discovery](../auth/auth-and-token-storage.md#locate-the-file). Prefer the running game's folder over manifest installs.
2. On Windows the fallback folders are `My Games/Fallout 76` under the system Documents folder, and LOCALAPPDATA.
3. On Linux start at `steamapps/compatdata/1151340/pfx/drive_c/users/steamuser` in the library that holds the running game, or in every valid library if none is known. The fallback folders below it are `Documents/My Games/Fallout 76`, `My Documents/My Games/Fallout 76` and `AppData/Local`.
4. On Linux resolve `Data/modsdata` and `Data/ZFE` with the case rule in step 5 of the shared discovery. Deduplicate resolved paths and keep at most 64 candidates. Do not search recursively.
5. Discover immediately and again every 10 seconds without live data. Run one read pass at a time, with 1,000 ms after completion. Discard outstanding results on account change, game exit or shutdown.

Open files read-only and nonblocking. Require a regular file. Reject more than 8,192 bytes, invalid UTF-8 or a document that fails [Schema 2](#schema-2). A partial write fails validation and is read again on the next pass. Never log paths, document contents, credentials, names or identifiers.

### Schema 2

The mod writes one JSON document of at most 8,192 UTF-8 bytes. If it is larger, the mod leaves out `nearby`, then `party`. The reader rejects other keys and, except for the three lists, missing keys. The mod must not write null, because the JSON writer of the game writes it as `{}`. String limits count UTF-16 units.

| Field | Type and validation | Meaning |
| --- | --- | --- |
| schemaVersion | integer 2 | Export format |
| environment | dev or prod | Must match the overlay channel |
| provider | zfe or xscal | Must match the path |
| build | string 1–64 | Version of the mod |
| sessionId | string matching `^[a-z0-9-]{1,64}$` | Random per HUD movie |
| worldGeneration | same syntax | Random per world session of this player. Never a shared room key |
| worldId | empty or 16 hexadecimal digits | [World ID](#world-id) of the game server. Empty if unknown |
| wanted | boolean | The player is wanted. False if unknown |
| sequence | positive safe integer up to 9007199254740991 | Incremented before each save attempt, gaps permitted |
| observationSequence | same integer range | Starts at 1. Advances on a newer observation or a changed world, world ID, wanted state, own name, own ID or list while fresh and not holding |
| observationAgeMs | finite number 0–60000 | Age of the oldest list in the document |
| state | active, holding or inactive | Current data, held data during a transition, or no data |
| ownName | string 0–64 | Account name of the HUD, otherwise the name of the local player in the roster. Nonblank while active |
| ownId | empty or a canonical decimal integer | Account ID, equal to the key in the [token file](../auth/auth-and-token-storage.md#read-and-observe). Join `accountId.hi` and `accountId.lo` of the HUD as decimal text. Empty if unknown |
| server, party, nearby | Absent or a sorted array of 0–24 distinct strings of 1–64 | Other players only. A clean empty read gives `[]`. An absent list is missing, blocked, expired or omitted for size. `server` is always present while active |

### Cursor rules

`ExportCursor` decides whether a file is live, so that the file of an earlier game never counts.

- The first document of a HUD movie is only a baseline. The next newer `active` document with an own name makes the file live.
- `holding` keeps a live file live if its observation is the same. `inactive` ends it at once.
- Within a session reject a lower counter, other content under the same `sequence`, and other names, lists, IDs, world or wanted state under the same `observationSequence` unless the document is `inactive`. Compare names trimmed and in lowercase. Reject a session or world that a newer one replaced. A rejected document ends the live state. Stop accepting after 512 replacements.
- A file stays live for 30 seconds after the read, minus the reported age. Repeats never extend this time. A failed read changes nothing.
- When the game replaces the HUD movie, the previous data stays valid for at most five more seconds if the new movie starts with `active`.
- Keep the cursors of known files until the game exits. Exactly one live file supplies the data. With none, clear it. With several, report a conflict and use none.

## Overlay state and send rule

- The players of the server are the distinct names of `server`, `party` and `nearby`. From a live export show them with `ownName`, and their count up to 24. Show unavailable without live data.
- When a live export has `ownId`, store `ownName` as the [name for the sign-in](../auth/auth-and-token-storage.md#name-for-the-sign-in) of that account.
- Clear the data on game exit or account change. Keep the cursors across reconnects within the same game and account.
- Send [`joinServer`](../api/backend-api-spec.md#joinserver) with the world ID once per connection and whenever the ID changes. Send it before a later chat message on the same socket.
- Send [`serverList`](../api/backend-api-spec.md#serverlist) with `wanted` and the players of the server after `joinServer`, for a new world and then on a timer. Send nothing without live data or when the player leaves the world.
- The timer takes `playerListPeriodMs` ± `playerListJitterMs` from [`config`](../api/backend-api-spec.md#config), by default 60 ± 5 seconds. Choose the deviation at random once per connection. Limit the result to between 5 seconds and one hour.
- Add `nearby` to a message on Local. Add `party` and `ownName` to a message on Party, because the relay ignores a party without the sender. Add nothing on Server.
- Enable a channel while connected and while the live data supplies its recipients. Local and Party need another player in their list. Server needs a world ID or another player on the server. Without a world ID the relay groups players by their lists, which can fail. Reveal the tab at that moment or with its first row, whichever comes first.
- When a channel is unavailable, show the message below and retain the draft. Resume without reselection. Never queue, redirect or automatically retry these sends. Apply the same rule to `/s`, `/p` and `/l`.
- A message sent just after a world change may still reach the previous world.

| First matching condition | Message |
| --- | --- |
| The game is closed | “Start Fallout 76 to send to {channel}.” |
| No export since the game started | “Install the server bridge mod to send to {channel}.” |
| The export is no longer live | “Enter a world to send to {channel}.” |
| Several live exports | “Keep only one script extender to send to {channel}.” |
| The overlay is not connected | “Not connected. Sending to {channel} needs a connection.” |
| The recipients are missing | “No other player found in {channel}.” |
