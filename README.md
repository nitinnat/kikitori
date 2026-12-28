# Kikitori

Live, local subtitles for language learners. While a video plays in any app, Kikitori listens to the system audio and shows what is being said in three lines: the original script, its romanization, and a translation. It works from the sound alone, so the video needs no subtitles.

<!-- Demo video with sound: replace this comment with the https://github.com/user-attachments/assets/... link on its own line once it is uploaded. -->

<p align="center">
  <img src="docs/screenshots/hero.gif" width="760" alt="Kikitori captioning a spoken Japanese dialogue live: each line appears in Japanese with readings above the kanji, romaji below it, and an English translation">
</p>

The scene and its synthesized voice were made for this demo. Kikitori only hears the audio.

Japanese is the first language. The name is a working title.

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
