# Text Chat Overlay

> **For the moderators and staff of Nexus Mods:** I have sent an email to your support and moderation team that explains this project and shares its full source code. I am awaiting your response. The source is also public at [github.com/UNN-Devotek/text-chat-overlay](https://github.com/UNN-Devotek/text-chat-overlay). I will gladly answer any question and make any change you need.

**From the creator of FCM (Fallout Chat Mod).** FCM and Text Chat have combined their services in an effort to give the whole community one chat to enjoy together.

**Text chat for Fallout 76 in its own window.** Drag it anywhere, even to your second monitor, make it look the way you want, and keep talking while you play.

Text Chat Overlay is a small app for Windows and Linux that shows the chat of the [Text Chat](https://www.nexusmods.com/fallout76/mods/151) mod on top of your game. You talk to the same people, whether they use the mod or the overlay.

## Features

- **Chat with everyone.** Global, Trade, Event, Clan and private messages. Server, Party and Local too, with the bridge mode of the Text Chat mod.
- **Put it where you want.** Drag it by its header, resize it at the edges, or move it to another monitor.
- **Move and recolor it with one key.** Save up to eight presets. Each one keeps a position and size, a look with theme, colors, font, scale and transparency, or both, and gets its own key.
- **Make it yours.** Seven default themes, your own colors and gradients for almost every part, fonts, scale, transparency and scanlines.
- **Hear what matters.** Pick a sound for new messages and another one for mentions, keywords and private messages. Terminal beeps, typewriter, bottle caps, Geiger counter and more, each with its own volume, or no sound at all.
- **Never miss your name.** Mentions, your own keywords, unread marks and a button that jumps to the mention.
- **There when you play, gone when you do not.** It shows itself when Fallout 76 starts and hides when you quit. It can also fold to its tabs or fade out while the chat is quiet.
- **Out of the way.** Clicks can go through to the game. Every action can have its own key, which also works while you play with a controller.
- **Never out of date.** The dot at the top blinks red when a new version is out, and the menu beside it opens the download.
- **All commands at hand.** Type / and pick from the list: nuke codes, Minerva, fishing, event calls, clans, giveaways, emotes and more.

## How is it different from the Text Chat mod?

The Text Chat mod draws its chat inside the game. The overlay is a separate window beside it. They work together, and you need the mod once to create your account.

| | Text Chat mod | Text Chat Overlay |
| --- | --- | --- |
| Where the chat is | Inside the game | Its own window, on any monitor |
| Script extender required | Yes, xScal | No for Global, Trade, Event, Clan and private messages, once your account is linked. Yes for Server, Party and Local, because the bridge mode of the mod needs xScal |
| After a game update | Waits for the new Address Library of xScal, which usually comes fast | Global, Trade, Event, Clan and private messages work right away, once your account is linked |
| Position and size | Settings, commands or the configuration file | Drag with the mouse, or eight saved presets that move and recolor the chat with one key each |
| Look | Settings and the configuration file | Themes, color pickers and gradients, with every change shown at once |
| Sounds | Chat sound on or off | A choice of sounds, each with a preview and its own volume |
| Server, Party and Local | Built in | Through the mod in its bridge mode |

**In short:** if you like the chat inside the game, stay with the mod. If you want a chat that you can move, restyle and put on a second screen, take the overlay.

## What you need

- Windows 10 or 11, or a 64-bit Linux desktop. Steam Deck works in Desktop Mode.
- Fallout 76 in Borderless Windowed. Steam and Game Pass are supported.
- A Text Chat account. Link it once with the Text Chat mod, which needs xScal. The overlay guides you through it. After that the chat service renews your sign-in while you are connected. If you stay away so long that it expires, start the game once more with the mod to sign in again.
- For Server, Party and Local: the Text Chat mod 7.0 or later with xScal 0.7.45 or later, in bridge mode.

## Open and honest

- **Open source.** Read every line, build it yourself or suggest a change: [github.com/UNN-Devotek/text-chat-overlay](https://github.com/UNN-Devotek/text-chat-overlay)
- **No spyware, no ads, no tracking.** The overlay talks to the Text Chat service, and it asks GitHub whether a newer version exists. The chat service gets your messages, your in-game name and account, and in bridge mode the players around you, so that Server, Party and Local reach the right people. Nothing else is collected, and logs stay on your PC.
- **Hands off the game.** It does not read the memory of the game, inject anything or record your keys. It writes to the files of the Text Chat mod in only two cases. When the chat service sends a fresh sign-in token before the old one expires, the overlay saves it for the next start, just like the mod does. And when you turn bridge mode on or off, it changes that one setting.
- **Light.** Written in Rust. The Windows setup is about 6 MB, because it uses the browser engine that Windows already has.
- **Signed.** The Windows files are signed, and each release on GitHub links its VirusTotal scans.

## Get started

1. New to Text Chat? Install the [Text Chat](https://www.nexusmods.com/fallout76/mods/151) mod and link your account first. Keep the overlay closed until you are registered.
2. Download the setup of the overlay and run it.
3. Follow its setup. It finds your game and your account and lets you choose your look.
4. Start Fallout 76. The chat is there.

The articles have the details: Installation, Usage and settings, Questions and answers.

## Thanks

- **The author of [Text Chat](https://www.nexusmods.com/fallout76/mods/151)**, for the mod and the chat service that this overlay is built for. The rules and the terms of use of the Text Chat service apply here too.
- **The author of [xScal](https://www.nexusmods.com/fallout76/mods/4183)**, the script extender that makes the Text Chat mod and its bridge mode possible. Thank you for your work and for the fast updates after every game patch.

Unofficial fan project. Not affiliated with, endorsed or sponsored by Bethesda Softworks or ZeniMax Media.
