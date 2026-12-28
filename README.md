# Kikitori

[![CI](https://github.com/nitinnat/kikitori/actions/workflows/ci.yml/badge.svg)](https://github.com/nitinnat/kikitori/actions/workflows/ci.yml)
[![Licence: Apache-2.0](https://img.shields.io/badge/licence-Apache--2.0-blue.svg)](LICENSE)

Live, local subtitles for language learners. While a video plays in any app, Kikitori listens to the system audio and shows what is being said in three lines: the original script, its romanization, and a translation. It works from the sound alone, so the video needs no subtitles.

<!-- Demo video with sound: replace this comment with the https://github.com/user-attachments/assets/... link on its own line once it is uploaded. -->

<p align="center">
  <img src="docs/screenshots/hero.gif" width="760" alt="Kikitori captioning a spoken Japanese dialogue live: each line appears in Japanese with readings above the kanji, romaji below it, and an English translation">
</p>

The scene and its synthesized voice were made for this demo. Kikitori only hears the audio.

Japanese is the first language. The name is a working title.

## Install

**Mac or Linux:** open Terminal, paste this line and press Enter.

```sh
curl -fsSL https://github.com/nitinnat/kikitori/releases/latest/download/install.sh | sh
```

**Windows:** open PowerShell from the Start menu, paste this line and press Enter.

```powershell
irm https://github.com/nitinnat/kikitori/releases/latest/download/install.ps1 | iex
```

It installs for you alone, with no administrator password, and opens the app. On first run the app downloads a language pack. macOS asks you to allow it to record system audio.

- **Update it** by running the same line again. Your settings and language packs stay.
- **Remove it:** `curl -fsSL https://github.com/nitinnat/kikitori/releases/latest/download/install.sh | sh -s -- --uninstall`, or on Windows `& ([scriptblock]::Create((irm https://github.com/nitinnat/kikitori/releases/latest/download/install.ps1))) -Uninstall`. Language packs are kept; add `--delete-data` or `-DeleteData` to remove them too.

The app isn't signed with a paid Apple or Microsoft certificate. [docs/install.md](docs/install.md) explains why the one-line installers don't trigger warnings, and what to do if you download the file in a browser instead.

Only macOS (Apple silicon) has been run by a person. The Windows and Linux builds pass CI, but their system-audio capture has not been tried on real machines ([#42](https://github.com/nitinnat/kikitori/issues/42)).

## Status

Early. The only code so far is a benchmark that compares local speech-recognition engines on Japanese audio; see [bakeoff/](bakeoff/).

## Design

- **Capture:** system audio through a small layer per OS (Core Audio taps on macOS, WASAPI loopback on Windows, PipeWire on Linux).
- **Text:** local speech recognition, the only source of text. The app does not read subtitle tracks.
- **Analysis:** each line becomes tokens with a reading, a romanization and a dictionary form.
- **Translation:** each finished line is translated locally.
- **Overlay:** an always-on-top, click-through window.
- **Language packs:** a language is a manifest naming its speech model, analyser and translation model, downloaded on demand. The core does not know which language it is running.

Everything runs on the user's machine.

## Running the benchmark

```sh
cd bakeoff
uv sync
uv run python bakeoff.py --n 40
```

The models and test audio are not in the repository; `bakeoff.py` expects them under `bakeoff/models` and `bakeoff/data`.

## Licence

Apache-2.0. See [LICENSE](LICENSE). Speech, dictionary and translation models are downloaded separately and carry their own licences.
