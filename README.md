# Kikitori

Live, local subtitles for language learners. While a video plays in any app, Kikitori listens to the system audio and shows what is being said in the original script together with its romanization, next to the subtitles you already have.

Japanese is the first language. The name is a working title.

## Status

Early. The only code so far is a benchmark that compares local speech-recognition engines on Japanese audio; see [bakeoff/](bakeoff/).

## Design

- **Capture:** system audio through a small layer per OS (Core Audio taps on macOS, WASAPI loopback on Windows, PipeWire on Linux).
- **Text:** a real subtitle track in the spoken language when one exists, local streaming speech recognition otherwise.
- **Analysis:** each line becomes tokens with a reading, a romanization and a dictionary form.
- **Overlay:** an always-on-top, click-through window.
- **Language packs:** a language is a manifest naming its speech model and analyser, downloaded on demand. The core does not know which language it is running.

Everything runs on the user's machine.

## Running the benchmark

```sh
cd bakeoff
uv sync
uv run python bakeoff.py --n 40
```

The models and test audio are not in the repository; `bakeoff.py` expects them under `bakeoff/models` and `bakeoff/data`.
