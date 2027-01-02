# Questions and answers

## The overlay

**Do I need the Text Chat mod?**
Once, to link your account. After that the overlay works on its own for Global, Trade, Event, Clan and private messages. For Server, Party and Local the mod must run in bridge mode.

**Do I need a script extender?**
Not for the overlay itself. The Text Chat mod needs xScal, so you need it to link your account and for bridge mode.

**Do people with the mod see my messages?**
Yes. The mod and the overlay use the same chat.

**Can I use both at the same time?**
Yes. With bridge mode on, compatible mod builds keep the in-game registration UI visible while you link your account. Fully close and reopen Fallout 76 after linking to hide the in-game chat. With bridge mode off, both chat windows can stay open.

**Can I put it on my second monitor?**
Yes. Drag it there. It remembers its place.

**The overlay does not show over the game.**
Set Fallout 76 to Borderless Windowed.

**Where are Server, Party and Local?**
They need bridge mode. Turn it on in one of two places:

- In the overlay: down arrow at the top right, **Settings**, **General**, **Use bridge mode**. Then restart the game.
- In the main menu of the game: **XSCAL PLUGINS**, **Text Chat**, **Bridge mode** to ON. Then enter a world. If you were already in one, restart the game.

**Where is the tray icon on Windows?**
Behind the arrow **^** beside the clock, where Windows 11 puts new icons. You can also quit in the overlay: down arrow at the top right, **Quit**.

**It says that the chat service does not know my account.**
Enter a world and look for the verification code in the overlay or the in-game chat. If an older mod hides the in-game chat and no code appears, turn off bridge mode, quit the overlay and restart Fallout 76 to link your account.

**It says that my sign-in expired.**
The chat service renews your sign-in while you are connected, a little before it expires. If you were away in that time, enter a world with the Text Chat mod and xScal. Follow the registration steps again if you receive a verification code.

**Does it run on Steam Deck and Linux?**
Yes, in a normal desktop session. Game Mode and gamescope are not supported.

**Does it work with Game Pass?**
Yes. If it does not find the game, choose the folder in the setup.

**Is it safe?**
The code is public on [GitHub](https://github.com/UNN-Devotek/text-chat-overlay), the Windows files are signed, and each release links its VirusTotal scans. The overlay does not read the memory of the game or inject anything. New files can still cause a warning, because Windows and browsers do not know them yet.

**What does it send?**
Your account ID, your in-game name, your sign-in, the version and your messages go to the Text Chat service. In bridge mode also the ID of your server, whether you are wanted, and the names of the players on your server, in your team and near you. Nothing else is collected.

**Does it update itself?**
No. Download the new version and run it. Your settings stay.

**Is it allowed?**
Bethesda describes its position in its [article about mods](https://help.bethesda.net/app/answers/detail/a_id/44429/kw/mod). The overlay is a separate program and does not change the game. You use it at your own risk.

**Where do I report a problem?**
In the comments of this page. Say which Windows or Linux you use and what you did. Remove names and account IDs from pictures and logs.

## The Text Chat mod

The author answers more in a [separate article](https://www.nexusmods.com/fallout76/articles/231).

**Why are some names above players blue?**
They use the Text Chat mod too. The purple text below a name is the clan.

**After a game update I see "Lookup Failed" everywhere.**
That comes from another mod that changes the texts of the game, for example for sorting or a translation. Update or remove that mod.

**The chat does not appear in the game.**
After a new installation of xScal the first start only asks "Do you want to install it now?". The question can hide behind the game, so press Alt+Tab, select **Yes** and restart the game. If that is not it, check that `TextChat.dll` and `TextChat.dll.sig` are in `Data\XSCAL\Plugins`, and that `ChatMod.ba2` is in `Data`. In bridge mode the window in the game is off on purpose.

**Which key opens the chat in the game?**
The backslash key in a new installation, Insert in some older ones. `openChatKey` in `Data\configuration\chatmod.ini` sets it.

**How do I hide the chat in the game for a while?**
Open it and press Home. It stays hidden until you open it again.

**Does the mod work with Game Pass?**
Yes, says its author.
