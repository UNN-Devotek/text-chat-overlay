# Installation

This article has two parts. Part 1 installs the overlay. Part 2 installs the Text Chat mod, which you need once to link your account, and for Server, Party and Local.

**Never linked an account? Do part 2 first.**

## Part 1: The overlay

### Windows

1. Download the **Windows setup** and run it. It needs no administrator rights.
2. Start **Text Chat Overlay** on the last page. Its setup opens by itself.
3. Set Fallout 76 to **Borderless Windowed**. No overlay can show over exclusive fullscreen.

If you do not want to install anything, take the **portable** EXE and run it from any local folder. It keeps settings in your Windows profile.

If Windows warns, open **Properties** of the file, then **Digital Signatures**. The signer must be Lance Strickland, who signs for Devotek. If it is somebody else, delete the file.

### Linux and Steam Deck

Download the **Linux** ZIP and unpack it. It holds a .deb and an AppImage, and you need only one of them. Both are also on [GitHub](https://github.com/UNN-Devotek/text-chat-overlay/releases).

- **Debian, Ubuntu and their relatives:** take the .deb and run `sudo apt install ./TextChatOverlay-*.deb` in its folder.
- **Every other Linux and Steam Deck:** take the AppImage, allow it to run in its properties and open it. On Steam Deck use Desktop Mode.
- Install `kdotool` on KDE Wayland or `xdotool` on X11, so that the overlay hides together with the game.
- Do not run the game inside gamescope.
- The overlay starts with Linux and waits in the tray until the game runs. **Start with Linux** in the settings or the tray menu turns this off.

### The setup of the overlay

1. **Account.** The overlay looks for your game and your account. If you have none yet, select **Quit**, go through part 2 and start the overlay again.
2. **Bridge mode.** Turn it on if you want Server, Party and Local in the overlay.
3. **Settings.** Pick a theme, colors, sounds and keys, then select **Finish**.

A notification tells you that the overlay opens together with the game.

## Part 2: The Text Chat mod

The [Text Chat](https://www.nexusmods.com/fallout76/mods/151) mod is by another author, who has a full [installation article](https://www.nexusmods.com/fallout76/articles/230). These are the steps in short.

Quit the overlay before installing the mod. In the down arrow menu at the top right, choose **Quit**.

1. Download **XScal**, not XScal SDK, from [its page](https://www.nexusmods.com/fallout76/mods/4183). Extract it into the folder of Fallout 76, beside `Fallout76.exe`.
2. Download Text Chat and extract it into the `Data` folder of Fallout 76. With Steam that is usually `C:\Program Files (x86)\Steam\steamapps\common\Fallout76\Data`.
3. Check the files: `ChatMod.ba2` must be in `Data`. `TextChat.dll` and `TextChat.dll.sig` must be in `Data\XSCAL\Plugins`.
4. Open `Documents\My Games\Fallout 76`. If there is no `Fallout76Custom.ini`, take the optional file "Fallout76Custom.ini For New Users" from the page of Text Chat, extract it there and go on with step 6.
5. If the file exists, open it and find the line that starts with `sResourceArchive2List`. Add `ChatMod.ba2` at its end, after a comma. There may be only one such line. Save the file.
6. Start the game. On the first start xScal asks "Do you want to install it now?". The question can hide behind the game, so press Alt+Tab. Select **Yes**, close the game and start it again. Without this step no chat appears.
7. Enter a world. In bridge mode, the overlay shows the code as soon as the mod provides it. Compatible mod builds also keep their in-game registration UI visible. If an older version hides the in-game chat and no code appears, turn bridge mode off, quit the overlay and restart the game.
8. Open [fo76.chat](https://www.fo76.chat/#reg), agree to the rules, enter the code and link your Discord account. Stay in the game until it says that you are registered.
9. Start the overlay if it is closed. It finds your account by itself.
10. For Server, Party and Local turn on bridge mode, either in the overlay (down arrow at the top right, **Settings**, **General**, **Use bridge mode**) or in the main menu of the game (**XSCAL PLUGINS**, **Text Chat**, **Bridge mode**). Once linked, fully close and reopen Fallout 76 to hide the in-game chat.

Good to know:

- Install the mod by hand. Many mod managers do not put its files where they belong.
- **ReShade and xScal** use the same file name. Rename the file of ReShade to `ReShade64.dll` in the game folder. If that does not work, try `d3d11.dll`, but then the Steam overlay stops working.
- **Linux:** the settings folder of the game is inside the Proton prefix, in your Steam library under `steamapps/compatdata/1151340/pfx/drive_c/users/steamuser/Documents/My Games/Fallout 76`.
- **Without bridge mode** you can remove the Text Chat mod and xScal after you linked your account. If your sign-in ever expires, you need them once more.

## Update

Download the new file of the same kind. Your settings stay.

- **Windows setup:** run it. It replaces the old version and opens the overlay again.
- **Windows portable:** run the new EXE from any folder. On the first update from a version that uses `TCOData`, leave the old overlay running while you open the new EXE, or run the new EXE beside `TCOData` once to import your settings.
- **Linux:** unpack the ZIP. Install the .deb as before, or put the new AppImage in the place of the old one and allow it to run.

## Remove

Turn off bridge mode first if you want the chat window of the Text Chat mod back.

- **Windows setup:** Settings, Apps, Installed apps, Text Chat Overlay, Uninstall.
- **Portable:** quit it from the tray and delete the EXE. To remove its settings too, delete the `text-chat-overlay.portable` folder under `%LOCALAPPDATA%`.
- **Linux:** turn off **Start with Linux** in the tray menu and quit. Then run `sudo apt remove text-chat-overlay`, or delete the AppImage.
