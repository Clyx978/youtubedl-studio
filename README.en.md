# YoutubeDL Studio

[Français](README.md) · **English** · [Español](README.es.md) · [Deutsch](README.de.md) · [Português](README.pt.md)

Windows desktop app (Rust + Tauri) to download YouTube videos and audio to your PC, with **yt-dlp**.

> The code of this project is written by [Claude](https://claude.com), Anthropic's AI.

**[⬇ Download the latest version](https://github.com/Clyx978/youtubedl-studio/releases/latest)** · Windows 10 and 11, 64-bit

![The app with an analyzed video and a queue of downloads](captures/accueil-en.png)

| A playlist | Advanced options |
|---|---|
| ![List of the videos of a playlist with checkboxes](captures/playlist-en.png) | ![Advanced options: thumbnail, subtitles, clip…](captures/options-en.png) |

*Videos in the screenshots: [NASA](https://www.nasa.gov). NASA does not endorse this project or its author.*

## Install

Download the Setup of the latest version from the **[Releases](https://github.com/Clyx978/youtubedl-studio/releases/latest)** page and run it (Windows 10/11, 64-bit). It is not signed: if Windows shows “Windows protected your PC”, click “More info”, then “Run anyway”. There is nothing else to install by hand, and no administrator rights are needed: the app is installed for the current user.

- The installer adds the app to the Start menu and to “Installed apps” (clean uninstall).
- WebView2 is installed automatically if missing (Windows 11 already has it).
- **On first launch**, the app downloads its components (~190 MB, only once) to `%LOCALAPPDATA%\local.youtubedl.studio\bin`:
  - **yt-dlp**: the download engine
  - **FFmpeg**: audio/video merging, conversion, cutting
  - **Deno**: JavaScript runtime required by YouTube

You need internet, both for this first launch and to download. If a component is deleted, the app downloads it again at the next start. To remove everything, uninstall the app, then delete the folder `%LOCALAPPDATA%\local.youtubedl.studio`.

## Languages

French, English, Spanish, German and Portuguese. The app uses the Windows language, and you can change it with the menu at the top.

## Update

A red dot on the button means an update is available: the app checks at every start. Click **Update**: the app updates yt-dlp, FFmpeg and Deno, then itself. It downloads the latest version published here, checks the file, installs it and reopens. Also use this button if YouTube breaks something. Before version 1.4.0, run the new Setup: it replaces the app in place and restarts it. Your settings are kept.

## “Sign in to confirm you're not a bot”

YouTube shows this message when it distrusts your internet connection. By default (Advanced options > YouTube session > **Automatic**), the app tries in this order:

1. browsers on this PC already signed in to YouTube: Zen, Chrome, Edge, Brave, Firefox, Opera, Vivaldi, LibreWolf, Floorp, Waterfox;
2. the account signed in to the app;
3. no account. If nothing works, it offers **Sign in to YouTube**: Google's official page opens in a window of the app, which does not see the password.

Recent versions of Chrome, Edge and Brave encrypt their cookies for themselves only: the app skips them when it cannot read them. Zen and Firefox work well.

The app's session stays on this PC and is erased with **YouTube: sign out**. Google may still close it (password changed, security).

Downloads are then linked to this account, which YouTube may limit or suspend in case of abuse: a secondary account is better. Signing in solves most cases, but YouTube can always refuse a connection (VPN, too many requests).

## Features

- Link to a video, playlist or channel, or a YouTube search by words (15 results). Ctrl+V anywhere pastes and analyzes the link. A copied YouTube link is detected when you come back to the app.
- Preview: thumbnail, duration, channel, best available quality, and estimated total size based on your choices (video or playlist).
- Playlist: list with checkboxes, filter, All / None / Invert, separate folder and numbering (`001 - Title`). Videos you already downloaded are marked and unticked. “Only this video” for a link that holds both.
- **Video**: 360p to 4K, MP4 / MKV / WEBM, “Maximum compatibility” mode (H.264/AAC).
- **Audio**: MP3, M4A, OPUS, FLAC, WAV or original, 128 to 320 kb/s.
- Advanced options: embedded thumbnail and metadata, chapters, subtitles, sponsor removal (SponsorBlock, except in clips), original date, file name template, YouTube session (private or age-restricted videos), speed limit, parallel fragments, number of simultaneous downloads, precise clip (start → end).
- An existing file is never overwritten: the new one is named `Title (2)`.
- Page with several videos: only the ones you tick are downloaded.
- Queue: progress, speed and time left for each video; live countdown for the whole queue, which follows what you add or cancel; cancel, retry (one by one or all failures), open file or folder. Progress on the taskbar. What was not finished is offered at the next launch.
- The PC does not go to sleep on its own while a download is running (the screen can turn off).
- Settings are remembered.

## Build

You need Rust and tauri-cli (`cargo install tauri-cli --version "^2"`).

```powershell
cargo tauri build
```

The installer is created in `target\release\bundle\nsis\`. The code is in `src\` (Rust backend) and `ui\` (HTML/CSS/JS interface, translations in `ui\i18n.js`). Tests: `cargo test` (needs ffmpeg in the PATH).

## License and use

Code under the MIT license (see `LICENSE`). yt-dlp, FFmpeg and Deno are downloaded from their own sites and keep their own licenses.

This project is not affiliated with YouTube or Google. Only download what you have the right to download.
