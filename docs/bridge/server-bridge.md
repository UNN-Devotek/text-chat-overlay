# Server bridge

The optional bridge lets the overlay send on Local (0), Party (4) and Server (7). Sign-in and all other channels work without it.

1. The bridge mod runs in the game. It writes player names from the HUD and the world ID and details from xScal to a file.
2. The overlay reads that file once per second.
3. The overlay sends the names to the relay, which selects the recipients.

The player can edit the file, so the names prove neither identity nor membership. Never describe these channels as private.

## Bridge mod

The mod `TextChatServerBridge` is written in Haxe in `bridge-mod/`. It started as a copy of the [reference mod](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/tree/22b24032333aa7d5d247210d861126e7c6f0f6a6/game-mods/FCMBridge/hudmodloader-bridge). `package.py` compiles it to `Interface/TextChatServerBridge.swf` and packs that into `Data/TextChatServerBridge.ba2`. The same build serves the Dev and the Prod overlay.

- It needs [HUDModLoader](https://www.nexusmods.com/fallout76/mods/3144) 72 or later and a script extender, xScal 0.2.17 or later or ZFE with `zfe-storage-v1`. With both it uses xScal.
- It must read only data that the game gives its HUD and the [world ID and details](#world-id) from xScal. It must have no visible element, menu, input listener, network access or credentials, and must not change the game or another mod.
- It works beside FCMServerBridge and with or without the in-game Text Chat mod.
- Keep the order and split of its methods. The script runtime of the game rejects some equivalent code when it enters a method, for example `observe` and `decode` as one method. It also lacks `Array.removeAt`, which `Array.remove` of Haxe calls. The tests run outside the game and show neither.
- The game shows no script error. Until its first document the mod therefore writes `{"error":"<step>: <reason>"}` to the [bridge file](#bridge-file), once per reason. The overlay ignores it, because it has no `name`.
- Only one copy works at a time. A second copy checks every two seconds whether it can take over, because the game can replace the HUD.

### Installation

Every package carries the BA2. Setup and the Identity tab of the settings show its state in the selected game folder. The overlay writes only when the player selects Install, Update or Remove there.

For manual installation, `Server Bridge/` in the release archive contains the BA2 under `Data/` and [the installation guide](../../bridge-mod/INSTALL.txt).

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
- Tell the player the two requirements that the overlay does not check: the version of HUDModLoader and the script extender.
- Removing the overlay keeps the mod.

### HUD data

| Data | Source |
| --- | --- |
| `name`, `id` | `AccountInfoData`. Without an account name, the local player in the lists |
| `server` | The first of `MapMenuData`, `PlayerListData` and `PublicTeamsData` that has names |
| `party` | `name` in `PartyMenuList.members` |
| `nearby` | `displayName` in `TeamMarkers.Markers` |
| `wanted` | `CharacterInfoData` |

- `id` is `accountId.hi` and `accountId.lo` joined as decimal text.
- `party` is empty outside a team. `nearby` holds the players whose nameplate the game shows.
- The game can fill `PartyMenuList` and `TeamMarkers` while their provider reports `isTest` and not `dataReady`. For them the mod ignores both flags and requires the array. A placeholder without it is not an empty list. `server` requires a ready provider.
- Use the provider of the last HUD event for a source. Read the cache of the game only before the first event, because it can be older.
- After a loading screen leave out `nearby`, and after the main menu leave out every list, until the game publishes it again. The cached list belongs to the earlier place.
- An empty `PublicTeamsData` does not make an empty `server`, because it leaves out the players without a team.
- Take one sample every two seconds. Keep no list, world ID, world details or `wanted` from the previous sample. Read a source that fails less often, down to once in 30 seconds.

### World ID

All players on one game server have the same world ID. The mod calls `Server.GetWorldId` of xScal through `__SFCodeObj.call` in every sample. The reply is a JSON text.

```json
{"inWorld":true,"worldId":"00AB54A98CEB1F0A","worldType":1,"worldRegion":2,"isOwner":false}
```

- Write `worldId` only if `inWorld` is true and the ID has 16 characters. ZFE and older versions of xScal report no ID.
- The number exceeds the safe integers of the game's script, so it stays hexadecimal text until Rust decodes it to an unsigned 64-bit integer.
- Write `worldType`, `worldRegion` and `isOwner` with that ID only if the same reply gives two unsigned integers and a boolean. Otherwise write just the ID. Ignore `region` and the names of the codes.

## Bridge file

Any mod may write this file. The Dev and the Prod overlay read the same one. The Text Chat mod 7.0 and later writes it in its bridge mode (`bridgeMode = true` at the top of `Data/configuration/chatmod.ini`) and then replaces the bridge mod of this project.

```json
{"time":1800000000000,"name":"PlayerA","id":"42","worldId":"00000000000000A1","worldType":1,"worldRegion":2,"isOwner":false,"wanted":false,"server":["PlayerB"],"party":["PlayerC"],"nearby":[]}
```

| Field | Type | Required | Meaning |
| --- | --- | --- | --- |
| `time` | number | Yes | Unix time of this write in milliseconds. It must differ from the last write. The overlay never compares it with a clock |
| `name` | string | Yes | Account name of the player |
| `id` | decimal string | No | Account ID of the player, equal to the key in the [token file](../auth/auth-and-token-storage.md#read-and-observe) |
| `worldId` | 1 to 16 hexadecimal digits | No | [World ID](#world-id) of the game server, with or without leading zeros. Zero means unknown |
| `worldType` | unsigned 32-bit integer or null | No | World type code |
| `worldRegion` | unsigned 32-bit integer or null | No | World region code |
| `isOwner` | boolean or null | No | Whether the player owns the world |
| `wanted` | boolean | No | The player is wanted. Missing means false |
| `server` | array of strings | No | Players on the game server. It may leave out the players of the other two lists, because the overlay adds them |
| `party` | array of strings | No | Players in the player's team |
| `nearby` | array of strings | No | Players near the player |

The world details are `worldType`, `worldRegion` and `isOwner`. Write all three with a valid `worldId`, omit all three or set all three to null. The overlay ignores all three if the ID is invalid or missing, or if any detail is missing, null or of the wrong type.

| Script extender | File below the `Data` folder of the game | Call |
| --- | --- | --- |
| xScal | `modsdata/textchatbridge.json` | `modStorage.save("textchatbridge", text)` |
| ZFE | `ZFE/Storage/TextChatServerBridge/state.json` | `call("writeStorage", request)` |

`modStorage` belongs to the object `__SFCodeObj`, and `text` is the JSON text of the document. ZFE provides `call` on `__ZFE`, `ZFECodeObj`, `__SFCodeObj` or `BRG_OBJ`. Its `request` is a JSON text with the document as a string in `text`. The reply is a JSON text with `"success":true` and `"status":"saved"`.

```json
{"vendor":"TextChatServerBridge","path":"state.json","text":"{\"time\":1800000000000,\"name\":\"PlayerA\"}"}
```

Rules for the writer:

1. Write one complete JSON object in UTF-8 of at most 32,768 bytes.
2. Write only in a world, without a loading screen and with a known `name`. Otherwise write no document. Do not mark the end of a world or of the game.
3. Write every 10 seconds, also without a change. Write a change earlier, but leave five seconds between the end of a write and the next one, because a write can stall the HUD.
4. Leave out a field that cannot be read. Never write null, except for the world details. The JSON writer of the game turns it into `{}`.
5. Write `[]` only for a list that was read as empty.
6. Write at most 48 names per list, each 1 to 64 UTF-16 units long and without the name of the player.
7. Write what the HUD shows now. The overlay [holds values](#held-values) that are missing for a while.
8. Only one mod may write a file.

## Discovery and bounded reads

Rust finds and reads the files outside the UI thread.

| Order | Base folder | Script extender | Relative file |
| --- | --- | --- | --- |
| 1 | Game | xScal | `Data/modsdata/textchatbridge.json` |
| 2 | Game | ZFE | `Data/ZFE/Storage/TextChatServerBridge/state.json` |
| 3 | Fallback | ZFE | `ZFE/Storage/TextChatServerBridge/state.json` |

1. Start while [game detection](../overlay/game-lifecycle.md) reports running. Take game folders from the [shared installation discovery](../auth/auth-and-token-storage.md#locate-the-file). Prefer the running game's folder over manifest installs.
2. On Windows the fallback folders are `My Games/Fallout 76` under the system Documents folder, and LOCALAPPDATA.
3. On Linux start at `steamapps/compatdata/1151340/pfx/drive_c/users/steamuser` in the library that holds the running game, or in every valid library if none is known. The fallback folders below it are `Documents/My Games/Fallout 76`, `My Documents/My Games/Fallout 76` and `AppData/Local`.
4. On Linux resolve `Data/modsdata` and `Data/ZFE` with the case rule in step 5 of the shared discovery. Deduplicate resolved paths and keep at most 64 files. Do not search recursively.
5. Discover immediately and again every 10 seconds until a file counts. Run one read pass at a time, with 1,000 ms after completion. Discard outstanding results on account change, game exit or shutdown.

Open files read-only and nonblocking. Require a regular file. Never log paths, file contents, credentials, names or identifiers.

A file above 32,768 bytes, or one without a valid `time` and `name`, changes nothing and is read again on the next pass. Ignore unknown keys. An optional field of the wrong type counts as missing, also a list with an element that is not a string. Trim names. Drop names that are empty, above 64 UTF-16 units or with control characters, repeated names and the name of the player. Compare names without case. Keep the first 48 of a list.

### Held values

An Expedition, a Daily Op and a Raid replace the HUD for one to two minutes. The overlay holds the values of the file, so that sending continues.

- The first document after a game start, overlay start or account change is only a starting point, because it can come from an earlier game. The file counts from its next different `time`.
- A present value replaces the held one. A missing world ID, `server` or `party` stays for 300 seconds after it was last present. A missing `nearby` counts as empty, because the player moves. After 300 seconds without a new document nothing counts.
- Hold the world details with the ID. A document with the same ID and no valid details keeps the held details until the ID expires.
- An empty list replaces held names only after the documents have shown it as empty for 15 seconds, because a new HUD can show empty lists before the game fills them. The 15 seconds start again after a document without the list and after a pause of 15 seconds between two documents.
- A world is new if its ID differs from the last known one. If either ID is missing, it is new if the last `server` list with names and the present one share none. This comparison leaves out the members of the team, who can change the world together.
- In a new world drop the held `server`, `nearby`, world ID and world details. Keep `party`.
- The first file that counts, in the order of discovery, supplies all values.
- Game exit, an account change and the end of a sleep of the computer clear everything. A reconnect clears nothing.

## Overlay state and send rule

The data is live while a file counts. Held values are live data.

- The players of the server are the distinct names of `server`, `party` and `nearby`. Show them with `name`, and their count. Show unavailable without live data.
- When a new document counts and has `id`, store `name` as the [name for the sign-in](../auth/auth-and-token-storage.md#name-for-the-sign-in) of that account.
- Send [`joinServer`](../api/backend-api-spec.md#joinserver) with the world ID and the complete set of details if known. Send it once per connection and whenever the ID or a detail changes, before a later chat message on the same socket. After a reconnect during a loading screen use the held ID and details.
- Send [`serverList`](../api/backend-api-spec.md#serverlist) with `wanted` and the players of the server when live data first counts, for a new world and then on a timer. Send it after `joinServer` on the first ID of a connection and on an ID change. A change to the details alone neither sends a list nor resets the timer. Send nothing without live data.
- The timer takes `playerListPeriodMs` ± `playerListJitterMs` from [`config`](../api/backend-api-spec.md#config), by default 60 ± 5 seconds. Choose the deviation at random once per connection. Limit the result to between 5 seconds and one hour.
- Add `nearby` to a message on Local. Add `party` and `name` to a message on Party, because the relay ignores a party without the sender. Add nothing on Server.
- Enable a channel while connected and while the live data supplies its recipients. Local and Party need another player in their list. Server needs a world ID or another player on the server. Without a world ID the relay groups players by their lists, which can fail. Reveal the tab at that moment or with its first row, whichever comes first.
- When a channel is unavailable, show the message below and retain the draft. Resume without reselection. Never queue, redirect or automatically retry these sends. Apply the same rule to `/s`, `/p` and `/l`.
- A message sent just after a world change may still reach the previous world.

| First matching condition | Message |
| --- | --- |
| The game is closed | “Start Fallout 76 to send to {channel}.” |
| No file has counted since the game started | “Install the server bridge mod and enter a world to send to {channel}.” |
| The data is no longer live | “Enter a world to send to {channel}.” |
| The overlay is not connected | “Not connected. Sending to {channel} needs a connection.” |
| The recipients are missing | “No other player found in {channel}.” |
