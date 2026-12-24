# Server bridge

The optional bridge mod enables sending on Local (0), Party (4) and Server (7). It writes the server ID and the names of server, party and nearby players to a file. The overlay forwards them to the relay, which selects the recipients. Sign-in and all other channels work without the mod.

The player can edit the file, so the names prove neither identity nor membership. Never describe these channels as private. A message sent just after a world change may still reach the previous world.

## Bridge mod

The mod is named `TextChatServerBridge`. Its Haxe source in `bridge-mod/` started as a copy of the [reference mod 0.2.21](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/tree/22b24032333aa7d5d247210d861126e7c6f0f6a6/game-mods/FCMBridge/hudmodloader-bridge).

- [HUDModLoader](https://www.nexusmods.com/fallout76/mods/3144) 72 or later loads `Interface/TextChatServerBridge.swf` from `Data/TextChatServerBridge.ba2`. It loads only listed mods, so the [installation](#installation) adds the name.
- The player installs HUDModLoader and exactly one script extender, ZFE with `zfe-storage-v1` or xScal 0.2.17 or later.
- The mod must read only data that the game gives its HUD and the [world ID](#world-id) of xScal. It must have no visible element, menu, input listener, network access or credentials, and must not change the game or another mod.
- While a marked copy of the mod runs, a second copy must not read, write or mark itself. It checks again every two seconds, so that it takes over when the game replaces the HUD.
- The mod must work beside FCMServerBridge and with or without the in-game Text Chat mod. The Text Chat mod loads if `HUDModLoader.ba2` stands before `ChatMod.ba2` in the archive list. Only the first registration of an account needs it.
- Insert opens the input of the overlay and of the Text Chat mod. A player who uses both must change one key ([OQ-SET-01](../plan/open-questions.md)).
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
- Refuse all three while the game runs.
- Add an entry only once. Keep all other bytes of both lists, except that a last line without a line end gets one. Never create a list.
- Replace each file in one step. A read-only file stops the operation. A repetition completes an interrupted one.
- State both requirements that the overlay does not check: the version of HUDModLoader and exactly one script extender.
- Removing the overlay keeps the mod.

### HUD data

| Data | Source |
| --- | --- |
| `server` | `MapMenuData`, then `PlayerListData`, then `PublicTeamsData` |
| `party` | `name` in `PartyMenuList.members` |
| `nearby` | `displayName` in `TeamMarkers.Markers` |
| `wanted` | `CharacterInfoData` |

- The game can fill `TeamMarkers` while its provider reports `isTest` and not `dataReady`. For `party` and `nearby` the mod ignores both flags and requires the array. A placeholder without it is not an empty list. All other lists require a ready provider.
- `server` leaves out the members of the player's team.
- `party` is empty outside a team.
- `nearby` holds the players whose nameplate the game shows. Without another player in range the game does not publish it again, so the list expires. The overlay treats an absent and an empty list alike.

### World ID

All players on one game server have the same world ID. The mod calls `Server.GetWorldId` of xScal through `__SFCodeObj.call` on every observation. The reply is a JSON text.

```json
{"inWorld":true,"worldId":"00AB54A98CEB1F0A"}
```

- Export `worldId` only if `inWorld` is true and the ID has 16 characters.
- ZFE and older versions of xScal report no world ID. The mod then exports an empty text.
- The number exceeds the safe integers of the game's script, so it stays hexadecimal text until Rust decodes it to an unsigned 64-bit integer. Rust treats zero as unknown.

### Export timing

Observe the sources every two seconds and on HUD events.

**Age of the lists**

- Leave out `server` when its data is 30 seconds old, and `party` and `nearby` when theirs is 24 seconds old. The lower limit leaves time to write and read the document before its oldest list expires.
- The game publishes a list only when it changes. An unchanged `server` or `nearby` list must not expire while the player stays in the world.
- `party` does not depend on the world. Every clean read of the list and the menu in a world renews it, also if the mod did not see the game publish it. A new world keeps it.
- A failed read of a list or of the menu does not clear a list. The list expires at its own limit. An expired `server` or `nearby` list returns only when the game publishes it again.
- A loading screen blocks `nearby` until its content changes or the game publishes it again, also behind that screen. The main menu blocks every list in the same way. After a loading screen `server` can show the earlier world for at most 30 seconds.

**Writes**

- Write at most once per second.
- Write a change of world, world ID, wanted state, state, own name, own ID, `server` or `party` at once, and also when `nearby` disappears or becomes available. Write the second active document of a HUD movie at once, because the reader accepts a movie only after it.
- Write other changes of `nearby`, or an unchanged roster with a newer observation, at most every five seconds, because a write through xScal can stall the HUD.
- During loading or empty-roster recovery, pin the last settled observation. If it is still fresh and unsaved, publish it once as `active` before writing `holding`. Increase its age without changing the lists or observation sequence.
- If `party` or `nearby` reaches 24 seconds while pinned, publish the observation without it once as `active` under a new sequence, then hold again.
- If the larger age or counter makes a holding write exceed the size limit, skip that write.
- Write `inactive` when the pinned observation expires or the player enters the main menu.

### In-game results

All results are with xScal. The two-player rows are from one player on Linux and one on Windows in one public world of 24 players, on the Dev relay.

| Check | Result |
| --- | --- |
| `server` after fast travel and after ten minutes without input | Current on Windows |
| `party` with each new member and after fast travel | Current on Windows |
| `nearby` as players come and go | Current on Windows. Open on Linux |
| `server`, `party` and world ID on Linux through Proton | Exported |
| Two players: world ID | Equal in both exports |
| Two players: `server`, `party` and `ownName` together | All 24 players |
| Two players: connection | No disconnect in five minutes |
| Two players: Server, Windows to Linux | Accepted by the relay and in the playback of both accounts |
| Two players: Server, Linux to Windows | Open. Missing in the playback of both accounts, cause unknown |
| Two players: Party and Local | Open. The players need one team and a place next to each other |
| Wanted player | Open |
| `party` and `nearby` after a HUD rebuild and the main menu | Open |
| Unchanged `party` for five minutes | Open |
| Any check with ZFE | Open |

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
| schemaVersion | integer 2 | Export format |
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
- The writer expires 30 seconds after read start. Evidence expires at read start plus 30 seconds minus reported age. Both deadlines are exclusive. Repeats can only shorten evidence validity.
- Missing or malformed reads preserve only valid evidence until its existing deadlines.
- While establishing a baseline, a new active movie with nonblank self can retain the previous live snapshot for at most 5 seconds within its evidence deadline. Inactive or holding replacements cannot.
- Explicit inactive writes clear liveness.

Exactly one live path must remain at pass completion. Zero clears selection. Multiple live paths cause provider conflict. Emit one local update per path, generation and write sequence, adding read-to-completion time to age, capped at 60,000 ms.

## Overlay state and send rule

- The players of the server are the distinct names of `server`, `party` and `nearby`. From a live export show them with `ownName`, and their count up to 24. Show unavailable without live data.
- When a live snapshot has `ownId`, store `ownName` as the [name for the sign-in](../auth/auth-and-token-storage.md#name-for-the-sign-in) of that account.
- Clear the snapshot on game exit or account change. Keep the cursor across reconnects within the same game and account.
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
| Static file at startup, wrong environment, another schema version, pipe, partial JSON or 8,193 bytes | No initial live snapshot |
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
