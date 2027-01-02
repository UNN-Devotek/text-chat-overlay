# Installation

This guide is for players. It covers the installation, first start, update and removal of every package. [Build and packaging](build-and-packaging.md) describes how the packages work.

The packages are on the [releases page](https://github.com/UNN-Devotek/text-chat-overlay/releases/latest).

## Requirements

| | Windows | Linux |
| --- | --- | --- |
| System | 64-bit (x64) Windows 10 version 1903 or later, or Windows 11 | 64-bit (x64) with glibc 2.35 or later, such as Ubuntu 22.04 or Debian 12 |
| Web component | Microsoft Edge WebView2. The setup downloads it if it is missing. The portable version does not | WebKitGTK 4.1. The AppImage contains it. The Debian package installs it |
| Desktop | No requirement | X11, or Wayland with XWayland. See [Linux desktops](../overlay/window-and-rendering.md#linux-desktops) |
| Helper program | None | `kdotool` on KDE Wayland, `xdotool` on X11. Hyprland needs neither |

- Set Fallout 76 to Borderless Windowed. No overlay can show over exclusive fullscreen.
- On Linux do not run the game inside gamescope. On Steam Deck use Desktop Mode.
- Without the helper program the overlay does not hide with the game, and its keys stay active in other programs.
- Chat needs the in-game Text Chat mod. See [First start](#first-start).

## Choose a file

Each release has one file per package. On Nexus Mods both Linux packages are in one ZIP. Unpack it first. `<version>` is `X.Y.Z` for a release and `X.Y.Z-dev.N` for a Dev build.

| File | Choose it for |
| --- | --- |
| `TextChatOverlay-<version>-Windows-Setup.exe` | Windows. It adds a Start menu entry and starts with Windows |
| `TextChatOverlay-<version>-Windows-Portable.exe` | Windows without an installation. Everything stays in one folder. It cannot start with Windows |
| `TextChatOverlay-<version>-Linux-x64.deb` | Debian, Ubuntu and distributions based on them |
| `TextChatOverlay-<version>-Linux-x64.AppImage` | Every other Linux distribution, and Steam Deck |

The notes of the release link the VirusTotal scan of each file.

The overlay carries a short offline version of this guide and all licenses. **Guide and licenses** at the end of the settings opens them.

## Install

### Windows setup

1. Run the Setup EXE. It needs no administrator rights. Stay online, because it may have to download WebView2.
2. Choose a folder. The default is `%LOCALAPPDATA%\Text Chat Overlay`.
3. Start **Text Chat Overlay** on the last page or from the Start menu.

The overlay then starts with Windows. **Start with Windows** in the settings or the tray menu turns this off.

### Windows portable

Run the EXE from any local folder. Windows 11 and most Windows 10 systems have WebView2. If a message says that it is not installed, select **Yes** to open the page of Microsoft, install the [Evergreen Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) and run the EXE again.

The portable edition keeps settings in your Windows profile. All portable EXEs of the same channel share that profile on your Windows account.

### Linux AppImage

1. Move the AppImage to a permanent folder.
2. Allow execution in its properties, or run `chmod +x` on it.
3. Open it. Without FUSE, run it in a terminal with the option `--appimage-extract-and-run`.

The overlay then starts with Linux. **Start with Linux** in the settings or the tray menu turns this off.

### Debian package

1. Open a terminal in the folder of the download and run `sudo apt install ./TextChatOverlay-*.deb`.
2. Start **Text Chat Overlay** from the applications menu.

apt also installs the recommended helper programs that your distribution has. The overlay then starts with Linux. **Start with Linux** in the settings or the tray menu turns this off.

### Install with a command

This works only on Linux. The command installs the latest release, or updates an installed one. It checks the size and SHA-256 of the download. It does not install Dev builds.

```sh
curl -fsSLO https://github.com/UNN-Devotek/text-chat-overlay/releases/latest/download/install.sh && sh install.sh
```

| Option of `install.sh` | Effect |
| --- | --- |
| `--format auto` | Default. On Debian and Ubuntu it asks whether to install the Debian package. Otherwise it installs the AppImage |
| `--format appimage` | Installs the AppImage for your user in `~/.local/share/TextChatOverlay`, with an entry in the applications menu. It starts with Linux |
| `--format deb` | Installs the Debian package. Needs `apt-get`, a terminal and `sudo` |
| `--print-plan` | Shows what the script detects and chooses. Downloads and changes nothing |

If the installed version is the latest or newer, the script asks before it installs it again.

### Warnings of the browser and of Windows

The Windows files of releases and of the `dev` branch are signed. SmartScreen also uses the reputation of a file, so it can warn about a signed file that is new. For the same reason a browser can say that a file is not commonly downloaded. Then keep the file, and check its signature before you open it.

1. Open **Properties** of the EXE, then **Digital Signatures**.
2. The signer must be **Lance Strickland**, who signs for Devotek.
3. Select **Details**. Windows must say that the signature is OK.
4. If both are right, select **More info** and **Run anyway** in the warning. Otherwise delete the file.

## First start

The setup of the overlay opens at the first start. You can go through it while the game is closed. Quit the overlay while you install the Text Chat mod. Select **Quit** in the setup or in the menu of the down arrow in the header. At the end a notification says that the overlay opens with the game.

1. **Account.** The overlay uses the account of the in-game Text Chat mod.
   1. Install [Text Chat](https://www.nexusmods.com/fallout76/mods/151) 7.0 or later and xScal 0.7.45 or later from Nexus Mods. Follow the instructions on their pages.
   2. Start the game. If the dialog “xScal Address Library” asks to install a file, select **Yes** and restart the game. The game window can cover the dialog, and Alt+Tab shows it. Then enter a world. In bridge mode, the overlay shows the code as soon as the mod provides it. Compatible mod builds also show their in-game registration UI. If an older version hides the in-game chat and no code appears, turn bridge mode off, quit the overlay and restart the game to get the code in-game.
   3. Open [fo76.chat](https://www.fo76.chat/#reg), agree to the rules, enter the code and select **Link Discord**. Stay in the game until you are registered.
   4. Start the overlay if it is closed. It finds the account by itself and goes on to the next step. If it does not find the game, select **Choose game folder**. If it asks for your in-game name, enter the exact name of the linked account.
2. **Bridge mode.** Local, Party and Server need it. Turn on **Use bridge mode**. After you link your account, fully close and reopen Fallout 76 to hide the in-game chat and use the overlay.
3. **Settings.** Change what you like under **General**, **Keybinds** and **Appearance**, then select **Finish**.

You can change bridge mode in the overlay, with the down arrow in the header, **Settings**, **General**, or in the main menu of the game under **XSCAL PLUGINS**, **Text Chat**. If you were already in a world, fully close and reopen the game.

After the setup the overlay waits in the tray and shows itself when the game runs. Insert opens the chat input, Delete hides or shows the overlay and Home opens the settings.

More details: [account states](../auth/auth-and-token-storage.md#account-and-session-states), [bridge mode](../bridge/server-bridge.md#bridge-mode), [setup steps](../settings/settings-reference.md#setup-gates), [keys](../settings/settings-reference.md#keybinds).

## Update

The overlay shows when a newer version exists, but does not install it. Download the new file of the same package, or run the [command](#install-with-a-command) again. You do not need to remove the old version. Settings, sign-in, position and size stay.

| Package | Update |
| --- | --- |
| Windows setup | Run the new Setup EXE. It closes the overlay, replaces it and opens it again without questions. It keeps the folder, the shortcuts and the choice for the start with Windows |
| Windows portable | Run the new EXE from any local folder. It closes the previous version and reuses your settings |
| AppImage | Replace the file and allow execution. If the new file has another name, open it, then delete the old one |
| Debian package | Install the new package in the same way |

On Linux a running overlay notices that its file was replaced and opens the new version. If it does not, start the overlay again. The new version closes the old one.

## Move the portable version

On the same Windows account, move and run the EXE on its own. On the first update from a release that uses `TCOData`, keep that old portable copy running when you open the new EXE. If the old copy is closed, run the new EXE beside its `TCOData` folder once to import the settings. Keep the original folder as a backup until you confirm the import.

## Settings and data

| Package | Settings and sign-in | Logs and web data |
| --- | --- | --- |
| Windows setup | `%APPDATA%\text-chat-overlay` | `%LOCALAPPDATA%\text-chat-overlay` |
| Windows portable | `%LOCALAPPDATA%\text-chat-overlay.portable` | The same folder |
| AppImage and Debian package | `~/.config/text-chat-overlay` | `~/.local/share/text-chat-overlay` and `~/.cache/text-chat-overlay` |

On Linux `XDG_CONFIG_HOME`, `XDG_DATA_HOME` and `XDG_CACHE_HOME` change these places. **Open log folder** in the tray menu opens the logs. The account of the Text Chat mod stays in its own file in the game folder.

## What the overlay changes

| Place | Change |
| --- | --- |
| Login of the system | An installed version and an AppImage start with the system until you turn it off in the settings, the tray menu or the system |
| `Data/configuration/chatmod.ini` in the game folder | One line, only when you switch bridge mode |
| `Data/hudmodloader.ini` in the game folder | Turning bridge mode on removes the line of an old bridge mod of this project |
| `Data/modsdata/textchat.json` in the game folder | The overlay reads your sign-in of the Text Chat mod and stores a renewed one there |
| Keys | It registers the keys that you see under **Keybinds**. It does not record other keys |
| Processes | It looks for the game by its name. It does not read the memory of the game, change its code or inject anything |
| Wayland on Linux | **Fix FO76 cursor lock (Wayland)** in the tray menu changes two values of the Proton prefix, only when you select it |

It connects to the chat service and asks GitHub whether a newer version exists. The [README](../../README.md) says what it sends. It never installs an update itself. The dot in the header turns red every second when there is one.

## Uninstall

Turn off bridge mode first if you want the in-game chat window back. No removal changes the files of the game or its mods.

| Installation | Removal |
| --- | --- |
| Windows setup | **Settings**, **Apps**, **Installed apps**, **Text Chat Overlay**, **Uninstall**, or run `uninstall.exe` in the folder of the app. **Delete the application data** also deletes the settings and the sign-in |
| Windows portable | Quit from the tray and delete the EXE. To remove settings and sign-in too, delete the portable profile listed above |
| Downloaded AppImage | Turn off **Start with Linux** in the tray menu, quit and delete the file |
| Debian package | Turn off **Start with Linux** in the tray menu, quit and run `sudo apt remove text-chat-overlay` |
| AppImage from the [install command](#install-with-a-command) | Quit from the tray and run the command below. `sh uninstall.sh --purge` also deletes the settings and the sign-in |

```sh
curl -fsSLO https://github.com/UNN-Devotek/text-chat-overlay/releases/latest/download/uninstall.sh && sh uninstall.sh
```

On Linux the settings and the sign-in stay. This command deletes them:

```sh
rm -r ~/.config/text-chat-overlay ~/.local/share/text-chat-overlay ~/.cache/text-chat-overlay
```

If you install the overlay again with the old settings, turn on **Start with Linux** again.

On KDE also remove a rule of the overlay, if there is one, in System Settings, Window Management, Window Rules.

## Dev builds

A Dev build is a test build. It installs beside a release and shares nothing with it.

| | Release | Dev build |
| --- | --- | --- |
| Name | Text Chat Overlay | Text Chat Overlay Dev |
| Debian package | `text-chat-overlay` | `text-chat-overlay-dev` |
| Settings and data folders | `text-chat-overlay` | `text-chat-overlay.dev` |
| Portable data | `%LOCALAPPDATA%\text-chat-overlay.portable` | `%LOCALAPPDATA%\text-chat-overlay.dev.portable` |
| Chat service | Release service | Dev service. Players of one do not see messages of the other |
| Account file of the mod | `textchat.json` | `textchat-dev.json` |

Use the names of the Dev build in the steps above. The sign-in needs more steps, which [DEV-BUILD.txt](../../packaging/guides/DEV-BUILD.txt) describes. The [commands](#install-with-a-command) and `uninstall.sh` manage releases only. For the settings of a Dev build use `text-chat-overlay.dev` in the folder names. The game has one bridge mode setting for both.

## Troubleshooting

| Problem | Solution |
| --- | --- |
| "Microsoft Edge WebView2 is not installed." | Select **Yes** and install the [Evergreen Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) |
| "The portable settings could not be opened or imported." | Check the portable profile permissions. If updating, run the new EXE beside the `TCOData` folder you want to import |
| "Choose an empty folder or the registered … folder." in the Windows setup | Quit the overlay from the tray and select Retry. If the folder holds another program, choose an empty one |
| "Quit Text Chat Overlay and retry." or "Quit Text Chat Overlay from the tray and retry." in a Linux script | Quit from the tray and run the script again |
| "An X11 or XWayland display is required." | Turn on XWayland in your desktop or use an X11 session |
| The AppImage does not open | Allow execution. Without FUSE use `--appimage-extract-and-run` |
| No window shows | The overlay shows itself when the game runs. To see it without the game or after you hid it, start it again |
| The game covers the overlay | Set the game to Borderless Windowed. On KWin before 6.5 import `text-chat-overlay-keepabove.kwinrule` in System Settings, Window Management, Window Rules. **Guide and licenses** at the end of the settings opens its folder |
| No tray icon on Windows | Select the arrow **^** beside the clock. Windows 11 puts new icons there. To quit without the icon, select the down arrow at the top right of the overlay, then **Quit** |
| No tray icon on GNOME | Install support for AppIndicator |
| The mouse leaves the game on Wayland | Close the game and select **Fix FO76 cursor lock (Wayland)** in the tray menu. It needs protontricks |
| No verification code | Check the overlay and the in-game chat after entering a world. If an older version hides the in-game chat, turn bridge mode off and restart the game. After a new installation of xScal answer its dialog as in [First start](#first-start) |
| "The chat service does not know this account." | Link the account as in [First start](#first-start), then start the overlay again. For a Dev build see `DEV-BUILD.txt` |
| A change of bridge mode does nothing | Restart the game. If the overlay offers **Get the Text Chat mod**, install it and start the game once. The overlay finds it by itself |
