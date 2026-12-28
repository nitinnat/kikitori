<p align="center"><img src="app/src-tauri/icons/icon.svg" width="112" alt=""></p>

<h1 align="center">Kikitori</h1>

<p align="center"><strong>Live captions for language learners, made from the sound your computer is playing: the original script with readings, how to say it, and what it means. Everything runs on your own machine.</strong></p>

<p align="center">
  <a href="https://github.com/nitinnat/kikitori/actions/workflows/ci.yml"><img src="https://github.com/nitinnat/kikitori/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-Apache--2.0-blue" alt="Licence: Apache-2.0"></a>
  <img src="https://img.shields.io/badge/Rust-2024-DEA584?logo=rust&logoColor=white" alt="Rust 2024">
  <img src="https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white" alt="Tauri 2">
</p>

<!-- Demo video with sound: replace this comment with the https://github.com/user-attachments/assets/... link on its own line once it is uploaded. -->

<p align="center">
  <img src="docs/screenshots/hero.gif" width="720" alt="Kikitori demo: installing with one line, downloading the Japanese pack, captions appearing under a Japanese video in three lines, and the menu-bar controls">
</p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="#what-it-is">What it is</a> ·
  <a href="#features">Features</a> ·
  <a href="#how-well-it-works">How well it works</a> ·
  <a href="#built-with">Built with</a> ·
  <a href="#reference">Reference</a>
</p>

The video in the demo is "Japanese daily life / Japanese listening practice through a day" by [peko peko vlog](https://www.youtube.com/watch?v=snA_bEKQxYQ), used under CC BY. Its own burned-in subtitles are the creator's; the dark box below the video is Kikitori.

## Install

**Mac or Linux:** open Terminal, paste this line and press Enter.

```sh
curl -fsSL https://github.com/nitinnat/kikitori/releases/latest/download/install.sh | sh
```

**Windows:** open PowerShell from the Start menu, paste this line and press Enter.

```powershell
irm https://github.com/nitinnat/kikitori/releases/latest/download/install.ps1 | iex
```

It installs for you alone, with no administrator password, and opens the app. On first run the app offers to download a language: Japanese to English is the only one so far, a 2.6 GB download. macOS asks you to allow it to record system audio.

- **Update it** by running the same line again. Your settings and language packs stay.
- **Remove it:** `curl -fsSL https://github.com/nitinnat/kikitori/releases/latest/download/install.sh | sh -s -- --uninstall`, or on Windows `& ([scriptblock]::Create((irm https://github.com/nitinnat/kikitori/releases/latest/download/install.ps1))) -Uninstall`. Language packs are kept; add `--delete-data` or `-DeleteData` to remove them too.

The app isn't signed with a paid Apple or Microsoft certificate. [docs/install.md](docs/install.md) explains why the one-line installers don't trigger warnings, and what to do if you download the file in a browser instead.

Only macOS (Apple silicon, macOS 14.2 or later) has been run by a person. The Windows and Linux builds pass CI, but their system-audio capture has not been tried on real machines ([#42](https://github.com/nitinnat/kikitori/issues/42)).

## What it is

You are learning a language and watching something in it. Kikitori listens to whatever your computer is playing, in any app, and shows each spoken line at the bottom of the screen three ways: as it is written, with small readings above the hard characters; in Latin letters, so you can say it; and translated. It works from the sound alone, so the video needs no subtitles of its own.

Speech recognition, analysis and translation all run on your computer. No audio or text is sent anywhere, and no audio or captions are saved.

Japanese is the first language. The name is a working title.

## Features

<table>
  <tr>
    <td width="33%" valign="top">
      <img src="docs/screenshots/captions.jpg" alt="A caption in three lines: Japanese with readings above the kanji, romaji, and English">
      <strong>Three lines per sentence.</strong> The script with readings above the kanji, the romaji, and the meaning. The English starts to appear, dimmed, while the line is still being spoken.
    </td>
    <td width="33%" valign="top">
      <img src="docs/screenshots/any-video.jpg" alt="A browser playing a video with a Kikitori caption below it">
      <strong>Any app, no subtitles needed.</strong> It hears what the computer plays, so it works with a browser, a media player or a call, windowed or full screen. Clicks pass through the caption.
    </td>
    <td width="33%" valign="top">
      <img src="docs/screenshots/permission.jpg" alt="The macOS prompt asking to let Kikitori record system audio">
      <strong>Private by design.</strong> It listens to the computer's output, never the microphone. Models run locally, and turning captions off stops the listening.
    </td>
  </tr>
  <tr>
    <td width="33%" valign="top">
      <img src="docs/screenshots/menu.jpg" alt="The menu-bar menu with Captions, Readings, Romanization, Translation, Text size, Move caption and History">
      <strong>Controls in the menu bar.</strong> Turn captions on and off (also Cmd/Ctrl+Alt+Shift+C), hide any of the lines, change the text size, and move or resize the caption.
    </td>
    <td width="33%" valign="top">
      <img src="docs/screenshots/history.jpg" alt="The History window listing recent lines with readings, romaji and translations">
      <strong>History.</strong> The last 200 lines, with readings, romaji and translations, for the sentence that went by too fast. Pause the video and the last line stays on screen; "Copy last line" puts it on the clipboard. Kept in memory only.
    </td>
    <td width="33%" valign="top">
      <img src="docs/screenshots/languages.jpg" alt="The Languages window downloading the Japanese pack with a progress bar">
      <strong>Language packs.</strong> The app downloads what a language needs, checks every file and resumes after an interruption. Each model's licence and credits are listed.
    </td>
  </tr>
</table>

## How well it works

Measured on this project's test material, on an Apple M5 Pro:

- **Delay:** text starts about 0.6 s after a line begins and settles about 0.2 s after it ends; the translation follows 0.1 to 0.3 s later.
- **Clear speech** (narration, vlogs, read sentences) comes out mostly right: about 7% of characters wrong on read Japanese.
- **Anime with music and effects** is much harder: about 22% of characters differ from the official captions on the test episode.
- **Names** of characters are often misheard, and the translation carries every recognition mistake with it.
- **Early translations** of a line in progress are provisional and sometimes wrong, because Japanese puts the verb last.
- **Not tested:** copy-protected video such as Netflix ([#4](https://github.com/nitinnat/kikitori/issues/4)).

## Built with

| Part | Choice |
|---|---|
| App | Tauri 2, a Rust core with plain HTML, CSS and JavaScript pages |
| Audio capture | cpal: Core Audio process taps on macOS, WASAPI loopback on Windows, PulseAudio or PipeWire on Linux |
| Speech recognition | sherpa-onnx running NVIDIA Parakeet TDT-CTC 0.6B (Japanese), with the Silero voice detector |
| Japanese analysis | vibrato with the UniDic dictionary, for readings and romaji |
| Translation | llama.cpp running Rikai 3.3B |

## Reference

- [Design](#design)
- [Building from source](#building-from-source)
- [Running the benchmarks](#running-the-benchmarks)
- [Licence](#licence)

### Design

- **Capture:** system audio through one small module per OS, delivered as 16 kHz mono.
- **Text:** local speech recognition, the only source of text. The app does not read subtitle tracks.
- **Analysis:** each line becomes tokens with a reading, a romanization and a dictionary form.
- **Translation:** each line is translated locally, first while it is in progress and again when it ends.
- **Overlay:** an always-on-top, click-through window.
- **Language packs:** a language is a catalogue entry naming its speech model, analyser and translation model, downloaded on demand. The core does not know which language it is running.

[IMPLEMENTATION_LOG.md](IMPLEMENTATION_LOG.md) has the measurements behind each choice and the open problems.

### Building from source

You need Rust and `cmake`.

```sh
cd app/src-tauri
cargo build --release
./target/release/overlay
```

[docs/install.md](docs/install.md) describes how releases are cut.

### Running the benchmarks

```sh
cd bakeoff
uv sync
uv run python bakeoff.py --n 40
```

The models and test audio are not in the repository; `bakeoff.py` expects them under `bakeoff/models` and `bakeoff/data`.

### Licence

Apache-2.0. See [LICENSE](LICENSE). Speech, dictionary and translation models are downloaded separately and carry their own licences, which the app lists under Languages.
