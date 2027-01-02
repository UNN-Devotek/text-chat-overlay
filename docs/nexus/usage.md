# Usage and settings

## Part 1: The overlay

### Everyday use

- The overlay shows itself when Fallout 76 runs. Start it from its icon to see it without the game.
- Press **Insert** to type, **Enter** to send and **Esc** to go back to the game.
- **Page Up** and **Page Down** switch the tabs. **All** shows every channel together.
- **Delete** hides and shows the overlay. **Home** opens the settings. **End** lets clicks go through to the game or stops that. The top of the overlay shows **Click-through** while it is on.
- Drag the overlay by its header. Pull its edges to resize it.
- Click a name to mention the player. Right-click a message to reply, whisper, copy or ignore.
- Hold the mouse over the dot in the header to see your connection, and in bridge mode the players on your server.

You can change every key under **Settings**, **Keybinds**. They also work while you play with a controller.

### Channels

| Tab | Who reads it |
| --- | --- |
| Global, Trade, Event | Everyone, on every server |
| Clan | Your clan |
| PM | One player |
| Server, Party, Local | Players on your server, in your team or near you. They need bridge mode |

You can hide tabs, sort them by dragging and give each one its own color.

### Move and recolor with one key

Each of the eight presets holds a position and size, a look, or both.

1. Move, size and color the overlay as you like.
2. Open **Settings**, **Keybinds**. At a preset select **SET POS** for the position and size, and **SET LOOK** for the theme, colors, font, scale and transparency.
3. Press its key to bring it all back. The keys are Shift+F1 to Shift+F8 until you change them.

### Look

Under **Settings**, **Appearance** you find seven themes, the font, the scale and the transparency. You can color names, text, tabs, frame, lines, input, help text, unread dots, badges and pop-ups. Many parts can show a gradient. Colors of donors always stay as the server sends them.

### Sounds and notifications

Under **Settings**, **General** you choose a sound for new messages and one for mentions, keywords and private messages. Each has a preview and a volume. Add your own keywords there, for example the name of an item that you are looking for.

### Bridge mode

In bridge mode the Text Chat mod tells the overlay who is around you. Compatible mod builds keep their in-game registration UI visible while you link your account. After linking, fully close and reopen Fallout 76 to hide the in-game chat. You can turn bridge mode on in either place:

- **In the overlay:** select the down arrow at the top right, then **Settings**. Under **General** turn on **Use bridge mode**. If the game runs, restart it.
- **In the game:** in the main menu select **XSCAL PLUGINS**, then **Text Chat**, and set **Bridge mode** to ON. Then enter a world. If you were already in a world, restart the game.

## Part 2: Commands

They work in the overlay and in the Text Chat mod, unless a line says otherwise. Type `/` in the overlay to see them all.

| Command | What it does |
| --- | --- |
| `/help` | Shows the commands. `/help clan` explains a group |
| `/rules` | Shows the rules |
| `/g`, `/t`, `/e`, `/c`, `/s`, `/p`, `/l` and a message | Sends it to Global, Trade, Event, Clan, Server, Party or Local |
| `/w NAME message` | Whispers to a player |
| `/re message` in the overlay, `/r message` in the mod | Answers the last whisper |
| `/codes`, `/minerva`, `/fish` | Nuke codes, where Minerva is, and the fish of the season |
| `/online`, `/count` | How many people are connected, and how many are on your server |
| `/roll 1 6` | Rolls dice. Not in the public channels |
| `/me waves` | Says what you do |
| `/emotes` | Lists the emotes |
| `/clan`, `/giveaway`, `/event-filters`, `/block`, `/style` | Clans, giveaways, event calls, your block list and your colors |
| `/bat-signal message` | Calls the moderators |

In the overlay, event shortcuts such as `/acp` for A Colossal Problem announce the event on your server. In the mod, `/ev` announces the current event and `/help event` lists the shortcuts.

## Part 3: The Text Chat mod

If you use the chat window of the mod in the game, these basics help. Its author has the full [usage article](https://www.nexusmods.com/fallout76/articles/232).

- Press the backslash key to open the chat. Enter sends, Esc closes, Tab switches the tabs, and the up and down keys scroll.
- The chat shows itself for a new message and hides after a while. `/timeout` and a number of seconds changes that.
- To keep it hidden until you open it again, open the chat and press Home.
- Most settings are in the main menu under **XSCAL PLUGINS**, **Text Chat**. They are saved at once.
- The rest is in `Data\configuration\chatmod.ini` in the game folder. The mod creates the file when you load in for the first time. After a change type `/reload` in the chat.
- `openChatKey` sets the key, `fontSize` the size of the text and `enableChatNoise` the sound.
- `/locx` and `/locy` move the chat, `/width` and `/height` change its size, all in pixels.
- `/global`, `/trade` and `/event` turn a channel off and on. `/season` estimates how long rank 100 takes.
