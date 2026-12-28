# ChatGameOverlay

[🇩🇪 Deutsch](README.md) · 🇬🇧 English

Shows a channel's Twitch chat as a **transparent, always-on-top window** – right over the game you're playing. Written in Rust, available as an installer or a single `.exe` that needs no installation, no Twitch login required.

## Features

- Read any channel's chat live – anonymously without login, or logged in with your Twitch account
- **Log in with Twitch** and write right from the overlay, even via hotkey in the middle of a game
- Copy and paste with Ctrl+C/V and a right-click menu; right-click messages to copy them
- **Channel points:** your viewers' redemptions and “Highlight my message” show up highlighted in color in the chat
- **YouTube and Kick chat** in the same window if you use [Simulat-Streamer](https://github.com/areadox/simulat-streamer)
- Borderless, transparent, always-on-top window
- **Lock mode:** mouse clicks go through the overlay into the game
- Global hotkeys that work while the game has focus
- Twitch name colors, `/me` messages in italics
- **Emotes as images** right in the text – from Twitch as well as **BetterTTV, FrankerFaceZ and 7TV** (global and the channel's own)
- **Real Twitch badges** (broadcaster, mod, VIP, the channel's sub tiers, Prime …) – with login; without login simple symbols
- Deleted messages, timeouts and bans also disappear from the overlay
- Adjustable font size, background opacity and automatic fade-out of old messages
- Settings in their own regular window – the chat window shows the chosen transparency live
- Tray icon with menu; settings also reachable via the taskbar
- Window position, size and settings are saved
- Installer with Start menu entry, optional desktop shortcut and autostart
- Built-in updater
- German or English interface (follows the Windows language on first start, can be changed in the settings)

## Installation

[Releases](https://github.com/areadox/ChatGameOverlay/releases) offer two variants:

- **`ChatGameOverlay-Setup.exe`** – installer (recommended). Installs without admin rights to `%LOCALAPPDATA%\Programs\ChatGameOverlay`, creates a Start menu entry and optionally a desktop shortcut and autostart with Windows. Uninstall via *Settings → Apps*.
- **`ChatGameOverlay-windows.exe`** – single program file without installation, e.g. for a USB stick.

The files are not digitally signed, so Windows SmartScreen warns on first start: *More info → Run anyway*.

## Usage

1. Start ChatGameOverlay.
2. On first start the settings window opens: enter the channel name (e.g. `areadox`) and click **Connect**.
3. Drag the chat window by its top bar to where you want it, resize it with the grip in the bottom-right corner. Background opacity and font size can be changed in the settings window meanwhile – the chat window shows the effect immediately.
4. Click **🔒** or press **Ctrl + Shift + F9** – the overlay is now locked and no longer catches clicks.

| Hotkey | Action |
|---|---|
| Ctrl + Shift + F9 | Lock ⇄ edit (move, settings) |
| Ctrl + Shift + F10 | Show / hide overlay |
| Ctrl + Shift + F11 | Write in chat (logged in only) |
| Ctrl + Shift + F12 | Bring chat window to front |

### Logging in with Twitch and writing

Reading needs no login. If you also want to write:

1. In the settings under **Twitch account**, click **Log in with Twitch**.
2. Your browser opens `twitch.tv/activate` with a code that is also shown in the settings window. Log in to Twitch there (if you aren't already) and click **Authorize**.
3. Done – the settings window shows "Logged in as …".

Your password is never entered in the program; it only gets permission from Twitch to read and write chat (`chat:read`, `chat:edit`) and to see channel point redemptions in your channel (`channel:read:redemptions`). The login is saved and renewed automatically. **Log out** in the settings also revokes the permission at Twitch.

**Writing:**

- In edit mode there's an input line at the bottom of the chat window. **Enter** sends.
- In the middle of a game: **Ctrl + Shift + F11** – the overlay takes the keyboard, type your message, **Enter** sends and focus goes back to the game automatically. **Esc** cancels.
- `/me text` is sent as an action. Other chat commands (`/ban`, `/timeout` …) aren't supported.

### Channel points

When a viewer redeems a channel points reward, it shows up as a colored box in the chat, e.g. *◆ Max redeemed “Hydrate!” · 500* – including the text for rewards with text input. Automatic rewards (emote unlocks) are shown too, and messages sent with **“Highlight my message”** get the same colored frame.

In the settings under **Channel points**: turn redemptions and highlights on or off separately, pick the **color**, and use **Preview** to put samples into the chat window.

- Twitch provides **all** redemptions only for your **own channel** – logged in with your Twitch account and your channel set. The settings then show “✔ Receiving redemptions”.
- Without logging in, or in other channels, only rewards with text input (they're in the chat anyway) and “Highlight my message” show up.
- If you logged in with version 0.0.7, **log in again once**, because channel points need an additional permission. The settings window offers a **Log in again** button for this.

### YouTube and Kick via Simulat-Streamer

If you run your own [Simulat-Streamer](https://github.com/areadox/simulat-streamer) server, the overlay also shows the YouTube and Kick chat the server collects. Without a server everything works as before: Twitch chat always comes straight from Twitch.

1. In the settings under **YouTube and Kick**, tick **Get chat from Simulat-Streamer**.
2. Enter the server's **address**, e.g. `192.168.0.49:8080` (port 8080 is used if you leave it out). If the server has several users, add the name: `192.168.0.49:8080/u/name`.
3. If the server has a WebSocket password, enter it and click **Connect to server**.

You can also change the program's settings on the server, under **Services → ChatGameOverlay** (0.0.13 and later). The Twitch login and the server connection stay in the program.

YouTube messages carry a red **▶**, Kick messages a green **K**. Super Chats and Kick channel points appear in the colored box. Each platform can be turned off separately. Writing from the overlay still goes to Twitch chat only.

### Copy and paste

All input fields support **Ctrl + C / X / V / A** and a **right-click menu** with *Cut*, *Copy*, *Paste* and *Select all*. Right-clicking a chat message (in edit mode) offers *Copy message*, *Copy name* and *Copy name and message*.

### Language

Use the **Deutsch / English** switch at the top of the settings window. The program, tray menu and update messages change immediately.

### Taskbar and tray

The chat window itself does not appear in the taskbar. Instead, **ChatGameOverlay** in the taskbar stands for the settings window: clicking it opens the settings, and the settings window's **✖** puts it back into the taskbar without quitting the program.

The tray icon sits in the notification area next to the clock:

- **Left click:** open settings
- **Right click:** menu with *Open settings*, *Bring to front*, *Locked*, *Hidden* and *Quit*

Quit the program via the tray menu, the **Quit program** button in the settings, or the **✖** in the chat window's top bar.

### Staying in front

Some games and programs push themselves to the very front and then cover the chat window. To counter that:

- **Automatically:** the setting *Keep chat window in front automatically* (on by default) brings the chat window back to the front every 3 seconds – without taking the keyboard away from the game.
- **Manually:** **📌** in the chat window's top bar, the button in the settings, *Bring to front* in the tray menu, or **Ctrl + Shift + F12**. A hidden overlay is shown again as well.

### Important: the game's display mode

The game must run in **borderless window** (windowed fullscreen) mode. In **exclusive fullscreen** the game draws directly to the screen and Windows won't show any other window on top of it. Most games have this setting under Graphics → Display mode.

### Note for streaming

If OBS captures the game with **Game Capture** or **Window Capture**, the overlay is not visible in the stream – only you see it. With **Display Capture** it is captured too.

## Updates

On start the program checks GitHub for a newer version (can be turned off in the settings). If there is one, a green **⬆** appears at the top of the window. In the settings under **Updates**, click **Update now** – the new version is downloaded and replaces the program file, and **Restart now** (or **⟳** at the top) starts it right away. Settings and window position are kept.

This requires write access to the program's own folder. With the installer that's automatic; don't put the single `.exe` under `C:\Program Files`, use e.g. your user folder.

## Where settings are stored

- Windows: `%APPDATA%\chat-game-overlay\data\app.ron`
- Linux: `~/.local/share/chat-game-overlay/app.ron`

The Twitch login (access token) and the Simulat-Streamer WebSocket password are stored there too, both unencrypted. Logging out of Twitch removes the token.

## Building

```bash
cargo build --release
```

The program file ends up in `target/release/`.

The Twitch login needs the Client ID of your own Twitch application ([dev.twitch.tv/console](https://dev.twitch.tv/console), type **Public**, redirect URL `http://localhost`). It lives in `src/auth.rs` (`CLIENT_ID`); if it's empty, login is disabled and the program only reads.

The installer is built with [Inno Setup](https://jrsoftware.org/isinfo.php) from `installer.iss` (expects the program file as `dist\ChatGameOverlay.exe`):

```bash
iscc /DMyAppVersion=0.0.5 installer.iss
```

GitHub Actions builds a Windows and a Linux version on every push (downloadable under "Actions").

### Creating a release

Releases are only created on explicit request, in one of these ways:

- **By commit:** bump the version in `Cargo.toml` and push a commit to `main` whose first line is `Release vX.Y.Z` (matching the version). The remaining lines of the commit message become the release text. The workflow builds, creates the tag and attaches the files.
- **By tag:** create a new tag such as `v0.0.5` in the browser under *Releases → Draft a new release*, or push it with `git push origin v0.0.5`.

## Support

If the program helps you, I'd appreciate a coffee: [ko-fi.com/areadox](https://ko-fi.com/areadox) – voluntary, no strings attached.

## License

Copyright (C) 2026 areadox

ChatGameOverlay is free software: you can redistribute and/or modify it under the terms of the **GNU General Public License, version 3** or (at your option) any later version. It comes without any warranty. See [LICENSE](LICENSE) for the full text.

## Known limitations

- Animated emotes appear as still images.
- The hotkeys can't be changed yet.
- Version 0.0.1 has no updater – switch to a newer version manually once, after that it's automatic.
- On Linux, always-on-top and click-through depend on the window manager; there is no tray icon there yet.

The full changelog (in German) is in the [German README](README.md#änderungen).
