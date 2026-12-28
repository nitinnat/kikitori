<p align="center"><img src="app/src-tauri/icons/icon.svg" width="112" alt=""></p>

<h1 align="center">Kikitori</h1>

<p align="center"><strong>Live captions for learning a language from whatever your computer is playing: every line in its own script, with how to read it, how to say it in Latin letters, and what it means. No subtitles needed, and it runs offline on your own computer.</strong></p>

<p align="center">Japanese is available today, with furigana, romaji and English.</p>

<p align="center">
  <a href="https://github.com/nitinnat/kikitori/releases/latest"><img src="https://img.shields.io/github/v/release/nitinnat/kikitori" alt="Latest release"></a>
  <img src="https://img.shields.io/badge/macOS%20%C2%B7%20Windows%20%C2%B7%20Linux-lightgrey" alt="macOS, Windows, Linux">
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-Apache--2.0-blue" alt="Licence: Apache-2.0"></a>
</p>

https://github.com/user-attachments/assets/986fd884-c5a3-461a-b6a2-51c32d8e6b7f

<p align="center">
  <a href="#install">Install</a> ·
  <a href="#why-not-just-turn-on-subtitles">Why not just subtitles?</a> ·
  <a href="#features">Features</a> ·
  <a href="#using-it">Using it</a> ·
  <a href="#troubleshooting">Troubleshooting</a> ·
  <a href="#how-well-it-works">How well it works</a>
</p>

## Install

**Mac or Linux:** open Terminal, paste this line and press Enter.

```sh
curl -fsSL https://github.com/nitinnat/kikitori/releases/latest/download/install.sh | sh
```

**Windows:** open PowerShell from the Start menu, paste this line and press Enter.

```powershell
irm https://github.com/nitinnat/kikitori/releases/latest/download/install.ps1 | iex
```

It installs for you alone, with no administrator password, and opens the app. On first run the app offers to download a language. Japanese (with English translations) is the one available so far: a 2.6 GB download that takes 3.0 GB on disk. After that it needs no internet connection.

Runs on macOS 14.2 or later (Apple silicon or Intel), 64-bit Windows, and 64-bit Linux with PulseAudio or PipeWire. The Mac version is the one in real use; the Windows and Linux versions are new and have not been tried on a real machine yet. The app is not signed with a paid Apple or Microsoft certificate; [docs/install.md](docs/install.md) explains why the one-line installers don't trigger warnings, and what to do if you download a file from the [releases page](https://github.com/nitinnat/kikitori/releases/latest) instead.

## Why not just turn on subtitles?

Subtitles are made for watching: they give you the meaning in your own language, or the original text with no help reading it. Kikitori is made for learning to read and say the language while you watch.

| | A video's own subtitles | Kikitori |
|---|---|---|
| What you see | Usually one track at a time: the original language or a translation | The line as it is written, the reading above the hard characters, the romanization, and the translation, together for the same line |
| Where it works | Videos that come with subtitles | Anything your computer plays, in any app: videos with no subtitles in the language spoken, live streams, a browser, a media player |
| For study | Pause and rewind in the player | History of recent lines, the last line stays up while you pause, copy a line, hide the romanization or translation once you don't need it |
| Accuracy | Written by people, so more accurate | Speech recognition, so it mishears things, especially names and speech under music |

Everything runs on your computer, with no account. No audio or text is sent anywhere, and no audio or captions are saved.

## Features

<table>
  <tr>
    <td width="33%" valign="top">
      <img src="docs/screenshots/captions.jpg" alt="A caption in three lines: Japanese with furigana above the kanji, romaji, and English">
      <strong>Script, reading, meaning.</strong> Each line as it is written, with the reading above the hard characters, then the romanization, then the translation. For Japanese that is furigana above the kanji, romaji, and English. The translation starts to appear, dimmed, while the line is still being spoken.
    </td>
    <td width="33%" valign="top">
      <img src="docs/screenshots/any-video.jpg" alt="A browser playing a video with a Kikitori caption below it">
      <strong>Any app, no subtitles needed.</strong> It hears what the computer plays, so it works with a browser, a media player or a call, windowed or full screen. Clicks pass through the caption to the video underneath.
    </td>
    <td width="33%" valign="top">
      <img src="docs/screenshots/history.jpg" alt="The History window listing recent lines with furigana, romaji and translations">
      <strong>History.</strong> The last 200 lines, with readings, romanization and translations, for the sentence that went by too fast. Pause the video and the last line stays on screen. Kept in memory only.
    </td>
  </tr>
  <tr>
    <td width="33%" valign="top">
      <img src="docs/screenshots/menu.jpg" alt="The menu-bar menu with Captions, Japanese, Languages, Readings, Romanization, Translation, Text size, Move caption, History and Quit">
      <strong>Controls in the menu bar.</strong> Turn captions on and off from the menu or the keyboard, hide any of the three rows, change the text size, and move or resize the caption.
    </td>
    <td width="33%" valign="top">
      <img src="docs/screenshots/permission.jpg" alt="The macOS prompt asking to let Kikitori record system audio">
      <strong>Private.</strong> It listens to the computer's sound output, never the microphone. Turning captions off stops the listening.
    </td>
    <td width="33%" valign="top">
      <img src="docs/screenshots/languages.jpg" alt="The Languages window downloading the Japanese pack with a progress bar">
      <strong>Language packs.</strong> The app downloads what a language needs once, checks every file and resumes after an interruption. Each model's licence and credits are listed.
    </td>
  </tr>
</table>

## Using it

Kikitori lives in the menu bar on a Mac, with no Dock icon, and in the system tray on Windows and Linux.

1. **Start it** from Applications, the Start menu or your app launcher. The first time, choose **Download** in the Languages window and wait for the language to download. On a Mac, choose **Allow** when it asks to record system audio.
2. **Play something** in that language, in any app. Captions appear at the bottom of the screen while there is speech.
3. **Use the menu** (the Kikitori icon in the menu bar or tray):
   - **Captions** turns captions on and off. The keyboard shortcut is Cmd+Option+Shift+C on a Mac and Ctrl+Alt+Shift+C on Windows and Linux, and works from any app.
   - **Readings**, **Romanization** and **Translation** show or hide the readings above the script, the romanization and the translation.
   - **Text size**: Small, Medium, Large or Extra large.
   - **Move caption** lets you drag the caption anywhere and drag its edges to resize it. Choose **Done** when it is where you want it; the place is remembered.
   - **History** opens the recent lines.
   - **Copy last line** puts the last line's script, romanization and translation on the clipboard.
   - **Languages...** downloads, updates or removes language packs.
   - **Quit** closes the app.

**Turning it off:** turn off **Captions** and it stops listening at once, and on a Mac the recording indicator goes away. **Quit** closes it completely.

**Updating:** run the same install line again. It closes the running app, replaces it and opens the new one. Your settings and language packs stay.

**Removing it:**

```sh
curl -fsSL https://github.com/nitinnat/kikitori/releases/latest/download/install.sh | sh -s -- --uninstall
```

```powershell
& ([scriptblock]::Create((irm https://github.com/nitinnat/kikitori/releases/latest/download/install.ps1))) -Uninstall
```

This keeps your settings and language packs in case you come back. Add `--delete-data` (Mac and Linux) or `-DeleteData` (Windows) to the end to remove them too.

## Troubleshooting

- **macOS asks to record system audio.** Choose Allow; Kikitori needs the sound your computer plays to make captions. macOS may ask again after an update.
- **"Nothing has been heard yet."** The app has received only silence. If something is playing, macOS is probably withholding the sound: open System Settings, Privacy & Security, Screen & System Audio Recording, allow Kikitori, then quit and reopen it. On Windows and Linux, check that the app may record system audio.
- **Captions appear for other sounds.** Kikitori hears everything the computer plays, including other tabs, music, calls and notification sounds. Pause the other sound, or turn **Captions** off when you are not watching.
- **"No language is installed yet."** Choose **Languages...** in the menu and download one.
- **The download stopped.** Choose **Resume download** or **Try again** in the Languages window; it continues where it stopped, also after quitting.
- **Nothing shows during songs or loud music.** Speech under music or sound effects is often missed, and song lyrics come out garbled.
- **Windows refuses to start it.** Windows 11 with Smart App Control turned on blocks apps that are not signed, however they were installed. See [docs/install.md](docs/install.md).

## How well it works

These notes are for Japanese, the language available today. Clear speech such as narration, vlogs and read sentences comes out mostly right. Anime with music and effects is harder: expect roughly one character in five to be wrong, character names to be misheard, and the translation to carry every recognition mistake with it. The translation shown while a line is still being spoken is a first guess and can change, because Japanese puts the verb at the end. Treat it as a listening aid, not as a transcript. Copy-protected video, such as some streaming services, has not been tested.

## How it works

| Part | What it uses |
|---|---|
| App | Tauri 2, a Rust core with plain HTML pages |
| Capturing the sound | Core Audio on macOS, WASAPI on Windows, PulseAudio or PipeWire on Linux |
| Speech recognition | sherpa-onnx running NVIDIA Parakeet TDT-CTC 0.6B (Japanese), with the Silero voice detector |
| Readings and romanization (Japanese) | vibrato with the UniDic dictionary |
| Translation (Japanese to English) | llama.cpp running Rikai 3.3B |

All of it runs on your computer. To build it from source, see [docs/install.md](docs/install.md).

## Licence

Apache-2.0. See [LICENSE](LICENSE). The speech, dictionary and translation models are downloaded separately and carry their own licences, which the app lists in its Languages window.

The demo plays "Japanese daily life / Japanese listening practice through a day" by [peko peko vlog](https://www.youtube.com/watch?v=snA_bEKQxYQ), used under CC BY. The subtitles inside that video are its creator's; the dark box below it is Kikitori.
