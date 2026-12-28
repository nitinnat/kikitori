# Implementation log

## State (2026-12-27)

The app installs and runs without a terminal on macOS: on first run it opens a Languages window, downloads the Japanese pack into its own data directory, and captions start without a restart. Played 30 s of anime through the speakers and the app showed the Japanese lines with readings, romaji and an English translation, from the installed pack with no `PACK` set.

Build and run it (building llama.cpp needs `cmake`; without a global install, `uv run --no-project --with cmake -- cargo ...` puts one on PATH for the build):

```sh
cd app/src-tauri
uv run --no-project --with cmake -- cargo run --release              # installed packs
uv run --no-project --with cmake -- cargo run --release -- /path/to/manifest.json   # or PACK=..., for development
```

Package it (Tauri CLI installed once into `target`, not globally):

```sh
cd app/src-tauri
cargo install tauri-cli --locked --root target/tauri-cli
uv run --no-project --with cmake -- target/tauri-cli/bin/cargo-tauri build --bundles app
open target/release/bundle/macos/Kikitori.app
```

Packs are installed in `<app data dir>/packs` (`~/Library/Application Support/com.nitinnat.kikitori/packs` on macOS). A manifest given as the first argument or in `PACK` overrides them; it is the `manifest` of a catalogue entry with absolute paths (`cargo run -p packs --example pack -- manifest ja-en <dir>` prints one). The app prints each finished line, its romaji and, when it arrives, its translation with the delay after the line, all prefixed with the line number.

Open problems, most important first:

- Line boundaries on continuous audio: speech under music or effects is missed, song lyrics come out garbled, and a short shout after a cut can be lost (issue #17).
- Character names not in the dictionary get wrong readings (issue #14).
- Rikai drops characters missing from its vocabulary (the name 杠), and long merged lines take up to 0.9 s to translate.
- The catalogue ships with the app; nothing fetches a newer one.
- Capture has never run on Windows, and on Linux only in a container (issue #19).

## Decisions

- **Shape:** desktop app for macOS, Windows and Linux that captures system audio and draws a click-through overlay. Stack: Tauri (Rust core, web overlay). Phones are out of scope: iOS does not allow capturing another app's audio.
- **Speech runtime:** sherpa-onnx (Apache-2.0). It runs on all three systems, has Rust bindings, and ships every model tested below.
- **Text source:** speech recognition only. The app produces script, readings, romanization and translation from the audio and never depends on a subtitle track (the user's decision; an earlier plan used Japanese subtitle files when available).
- **Speech engine:** parakeet-ja, an offline model decoded again every 0.3 s behind a voice detector, showing only text that two consecutive decodes agree on. Model licence CC-BY-4.0, so the app must credit it.
- **Languages:** Japanese first. A language is a pack (manifest, speech model, analyser, translation model); the core must not assume Japanese.
- **Pipeline:** capture (one small module per OS, 16 kHz mono) → local speech recognition, the only source of text → analysis into tokens with a reading, a romanization and a dictionary form → local translation, while the line is in progress and again when it ends → an always-on-top, click-through overlay. A language pack is a catalogue entry naming its speech model, analyser and translation model, downloaded on demand.
- **README:** written for users. Measurements, hardware, issue numbers and design notes belong here or in `docs/`.
- **Workflow:** one pull request per piece of work, merged without review. Test agents file GitHub issues.

## Benchmark

Run it with `cd bakeoff && uv sync && uv run python bakeoff.py --n 40`. The models and test audio are not in the repository; `bakeoff.py` expects them under `bakeoff/models` and `bakeoff/data`.

`bakeoff/bakeoff.py`, 40 FLEURS Japanese test utterances (537 s, read speech, 6-28 s each), M5 Pro, CPU only, 4 threads, int8 models. Audio is fed in 100 ms chunks against a virtual clock.

| Engine | Kind | Character errors | First text after speech starts | Final text after speech ends (median / p90) | Compute per second of audio |
|---|---|---|---|---|---|
| haas-ja | offline, re-decoded | 5.5% | 0.32 s | 0.46 / 0.58 s | 0.29 s |
| parakeet-ja | offline, re-decoded | 6.6% | 0.31 s | 0.43 / 0.56 s | 0.26 s |
| sensevoice | offline, re-decoded | 10.7% | 0.31 s | 0.04 / 0.42 s | 0.13 s |
| nemotron-560 | streaming | 15.3% | 0.95 s | 0.37 / 0.76 s | 0.07 s |
| moonshine-base-ja | offline, re-decoded | 15.7% | 0.31 s | 0.44 / 0.59 s | 0.23 s |
| nemotron-320 | streaming | 17.2% | 0.82 s | 0.26 / 0.80 s | 0.09 s |
| nemotron-160 | streaming | 17.4% | 0.78 s | 0.23 / 0.72 s | 0.15 s |
| zipformer-multi | streaming | 20.1% | 0.78 s | 0.63 / 0.83 s | 0.05 s |

"Offline, re-decoded" means the whole utterance so far is decoded again every 0.3 s to show partial text, and once more 0.3 s after speech ends.

Reading the table:

- The offline Japanese models are about three times more accurate than the streaming ones and no slower to finish a line. Leading candidate: haas-ja (Apache-2.0); parakeet-ja (CC-BY-4.0) is close.
- The offline "first text" figure is the first re-decode, not a sign the text is right at that point. How much partial text gets rewritten was not measured.
- Re-decoding costs more compute, and the cost grows with utterance length. Anime lines are much shorter than these.
- Error rates are inflated by spelling differences that are not mistakes (一 against 1), which penalises the streaming models more.
- sensevoice's model licence is custom, nemotron's is OpenMDW-1.1; neither was reviewed. TinyASR zapformer was dropped (GPL-3.0, and its output repeated tokens with the offline transducer loader).

### Anime audio

`make_clips.py` cuts an episode into one clip per subtitle line, after shifting the subtitle file to fit the audio (the shift is found by sliding subtitle timings against detected speech). Test set: Dr. STONE episode 1, 304 lines, 988 s, with music and effects, checked against a Japanese closed-caption file from Jimaku. The clips are local only.

| Engine | Character errors | Final text after speech ends (median / p90) | Compute per second of audio | Clips with no output |
|---|---|---|---|---|
| parakeet-ja | 20.0% | 0.33 / 0.38 s | 0.11 s | 0 |
| haas-ja | 20.7% | 0.33 / 0.39 s | 0.13 s | 0 |
| sensevoice | 28.5% | -0.13 / 0.33 s | 0.06 s | 0 |
| zipformer-multi | 32.0% | 0.26 / 0.87 s | 0.05 s | 1 |
| nemotron-320 | 33.4% | 0.24 / 0.58 s | 0.11 s | 55 |
| nemotron-560 | 33.6% | 0.30 / 0.73 s | 0.08 s | 61 |
| nemotron-160 | 34.3% | 0.19 / 0.50 s | 0.20 s | 59 |
| moonshine-base-ja | 39.5% | -0.10 / 0.33 s | 0.05 s | 0 |

- Same ranking as read speech: parakeet-ja and haas-ja lead, and a line is final about a third of a second after it ends.
- One in five characters differs from the captions. A visible share is character names written in kana (千空 as センク) and spelling variants (すげえ as すげー), which give the same romaji; the rate of errors that change the romaji was not measured.
- The streaming nemotron models returned nothing for about a fifth of these short clips. Not investigated.
- Clip boundaries come from the subtitle file, so this does not test finding line boundaries in continuous audio.

### Partial-text stability

Same anime clips. "Rewritten" is the number of characters that were on screen and then replaced, per character of the final line. "Agreed" shows only the prefix two consecutive decodes have in common, and the whole line once it ends.

| Engine | Rewritten, every decode shown | Rewritten, agreed | First text, agreed |
|---|---|---|---|
| parakeet-ja | 1.16 | 0.24 | 0.93 s |
| haas-ja | 1.78 | 0.39 | 0.93 s |
| sensevoice | 0.93 | 0.18 | 0.61 s |
| nemotron-320 | 0.00 | 0.00 | 0.97 s |
| zipformer-multi | 0.00 | 0.00 | 0.73 s |

- Showing every decode flickers badly: more characters are replaced than the line contains.
- Agreement cuts that by about four fifths and moves first text from 0.3 s to 0.9 s, the same as the streaming models. The end of the line is unaffected.
- parakeet-ja is as accurate as haas-ja and steadier, so it is the engine to build on.
- Timings in this run were taken while a build was running on the same machine.

## Capture

`crates/capture`: `Capture::start(callback)` delivers all system output as 16 kHz mono f32 chunks; dropping it or calling `stop` ends capture. Each OS module (`macos.rs`, `windows.rs`, `linux.rs`) only picks the host and device; `follow.rs` runs the stream (see CI and platforms).

- **Approach:** `cpal` 0.18. An input stream opened on the default output device makes cpal create a Core Audio process tap (all processes, unmuted, private) inside a private aggregate device, which is what Apple's "Capturing system audio with Core Audio taps" describes. Doing it directly with `objc2-core-audio` would be about 250 lines of unsafe code and remove only one dependency, since cpal is built on the same objc2 crates.
- **Resampling:** a windowed-sinc low-pass in `resample.rs` (about 40 lines, no dependency) instead of `rubato`, which brings 15 crates. Tests cover 44.1, 48 and 96 kHz input.
- **Verified on macOS 26.4, M5 Pro, built-in speakers:** `cargo run --example levels -- 7 out.wav` while `say` and `afplay` ran. Levels were non-zero, and the WAV matched a reference rendering of the same `say` phrase with a normalised correlation of 1.000 and gain 1.00, so the tap is taken before the volume control.
- **Latency:** chunks of 512 frames at 48 kHz (171 samples, 10.7 ms) arrive every 10.7 ms, longest gap 11.4 ms. The resampler adds 0.7 ms. Starting takes about 90 ms. Time from an app producing a sample to the callback was not measured.
- **Permission:** "System Audio Recording Only" under Privacy & Security > Screen & System Audio Recording, granted to the app that launched the process (the terminal, for a command-line binary). The first `start` blocks until the prompt is answered. The silent-zeros case after a refusal was not reproduced.
- **Idle:** macOS delivers nothing until some app starts playing. Delivery continued through 4 s of silence between two sounds.
- **Unverified:** DRM-protected playback (steps are on issue #4), changing the output device during capture (issue #7), Bluetooth and multichannel devices, a packaged app with its own `NSAudioCaptureUsageDescription`.

## CI and platforms

`.github/workflows/ci.yml` runs on every pull request and push to main, on macOS (Apple Silicon), Windows and Linux (x64): `cargo fmt --check` (workspace and app), clippy with warnings denied, `cargo test --workspace`, and clippy plus `cargo build` of `app/src-tauri`. Rust is pinned to 1.94. The `lang-ja` dictionary tests run against vibrato's UniDic compact build, downloaded once and cached; `translate`'s `short_lines` test is `#[ignore]` (needs a model) and shows as ignored. The six build jobs run in parallel; with a warm cargo cache a job takes 1 to 4 minutes (Windows slowest), from cold up to 18 minutes (Windows). sherpa-onnx's prebuilt library has its own cache step, because rust-cache's cleanup deletes it from `target/`.

Capture now goes through one loop for all three systems (`follow.rs`) that checks the default output every 0.5 s and reopens on the new device; the OS modules only pick the host and the device to record. Windows: WASAPI loopback of the default output. Linux: the default sink's `.monitor` source through cpal's PulseAudio host, a pure-Rust client that also talks to PipeWire's PulseAudio server; buffers are fixed at 10 ms because the server default is about 100 ms.

What is proven where:

- **macOS:** builds, tests and app build in CI. On the M5 Pro, capture still matches the earlier figures, and switching the default output (to a multi-output device made with a scratch Core Audio tool, then back) reopened capture on each device and sounds played after each switch arrived. There is only one physical output on that Mac, so capture missing audio after a switch was not reproduced with the old code, which still heard the multi-output device because it plays through the same speakers.
- **Linux:** builds, tests and app build in CI. In a Debian container on arm64, a test tone played to a null sink came back as 16 kHz mono at the right frequency and level, with PulseAudio 17 and with PipeWire 1.4 (pipewire-pulse, WirePlumber), and a switch of the default sink mid-capture was followed (40 ms gap on PipeWire). On the PulseAudio null sink a stream took 1.5 to 2 s to start, as `parec` did; on PipeWire 60 ms. Never run on a real desktop.
- **Windows:** builds, tests and app build in CI. Capture never run. Linking sherpa-onnx's static library with llama.cpp needs the static C runtime everywhere, set in `.cargo/config.toml` (#19).

## Overlay window

`app/`: Tauri 2.13 with static pages (`app/ui`, no bundler). How the caption window floats over other apps, checked on macOS 26.4 (M5 Pro, built-in display) with an early prototype:

- No native code is needed. The window options in `tauri.conf.json` (transparent, undecorated, always on top, visible on all workspaces, not focusable) plus `set_ignore_cursor_events(true)` are enough, on one condition: the accessory activation policy must be set before the app launches (`build()`, `set_activation_policy`, then `run()`). Set inside `setup`, the Dock icon still goes away but the window stays off other apps' full-screen Spaces, and raising the window level or setting `fullScreenAuxiliary` natively did not change that. An NSPanel was not needed.
- With that, the window server lists the overlay on screen and in front of a normal window, a native full-screen window of another app, and a full-screen Chrome window. A mouse-down at the caption resolves to the window underneath (`NSWindow.windowNumber(at:belowWindowWithWindowNumber:)`); with cursor events not ignored it resolves to the overlay.
- The window is non-opaque with a clear background and the webview does not draw one. The page was rendered in headless Chrome to check ruby and romaji layout.
- All of this is window-server state, not pixels, and no real click was sent.
- `macOSPrivateApi` and the `macos-private-api` feature are not needed for transparency since Tauri 2.12.1.
- `Cargo.lock` holds `cargo-platform` at 0.3.3 because 0.3.5 needs Rust 1.97 and the machine has 1.94.

## App

`app/`: menu-bar app, no Dock icon. The tray menu turns captions on and off (also `CmdOrCtrl+Alt+Shift+C`, `SHORTCUT` in `main.rs`), lists the installed packs and switches between them, opens Languages..., shows or hides readings, romanization and translation, sets the text size (`SIZES` in `settings.rs`), enters "Move caption" mode, opens History and quits. Settings, the chosen pack and the caption's frame are saved as JSON in the app config directory; a saved frame whose centre is on no screen is replaced by the default bottom-centre position, at startup and on entering move mode.

- **Packs:** `languages.rs` reads the catalogue from the bundle's resources (`catalogue.json`, copied from `packs/catalogue.json`) and installs into the app data directory with `crates/packs`. At startup the app runs the last chosen installed pack, or the first, or opens the Languages window if there is none.
- **Languages window** (`ui/languages.*`): what the app does and that it runs locally, then every catalogue or installed pack with download and installed size, Download / Resume / Try again / Update, Use, Remove (asks once more), and its licences and credits from the catalogue. While installing: overall and current-file progress, a time estimate from the last 20 s, and Cancel. Failures name the cause: no network (`packs::Error::Http`, which now also covers a connection lost mid-download), not enough disk space, a damaged download (deleted, retried from scratch), anything else with its error text. An unfinished install resumes from what is on disk, also after quitting.
- **Switching packs:** `pipeline::start` hands the pack to one switching thread, which stops the running pipeline, waits for it and its translation thread to end (llama.cpp allows one model per process), then starts the next. While models load, the tray shows "Loading..." next to its icon and the caption window and Languages window say so. Line numbers continue across packs so pages never mistake a new line for an old one. Every exit (Quit, logging out, an update, `NSRunningApplication.terminate`) stops the pipeline in the app's `Exit` event, because exiting with a model loaded trips an assertion in llama.cpp's Metal teardown; the tray title is set without waiting for the main thread so that the pipeline can stop while the main thread waits, and the wait ends after 5 s because starting capture blocks while the system-audio prompt cannot be answered (seen once with the screen locked). SIGTERM ends the process without running exit handlers, so it does not abort.
- **Analysers:** the manifest's `analyser` names one of the analysers built into the app; the list is `analyser` in `pipeline.rs`. The manifest's `spaced` says whether the script puts spaces between words; captions carry it and the pages put spaces between tokens when it is set (issue #34).
- **Off means off:** turning captions off drops the `Capture`, so the system's recording indicator goes away; models stay loaded.
- **Caption layout:** script rows are measured after wrapping and each is followed by the romanization of its own tokens. The translation row is reserved while it is on its way. If the caption would outgrow the window, the text shrinks to as little as half size. An empty partial does not clear the previous line.
- **Problems in the UI:** an unreadable pack, a model that fails to load, and 5 s of received audio that is all zeros (refused permission) show as a red box in the caption window.
- **Page text:** each page keeps its user-facing text in a `TEXT` object at the top of its script; elements with `data-text` are filled from it.
- **History:** the last 200 finished lines in memory, shared by the pipeline and the History window. Nothing is written to disk.
- **Packaging:** the name is `productName` in `tauri.conf.json` only; `Info.plist` adds `LSUIElement` and `NSAudioCaptureUsageDescription`. Icons come from `icons/icon.svg` (`cargo tauri icon`), the tray template from `icons/tray.svg` (`--png 44`). Minimum macOS is 14.2 (Core Audio taps); Tauri's default 10.13 fails to build llama.cpp. Not signed.
- **Debug hook:** debug builds read menu ids (`captions`, `languages`, `pack:ja-en`, `size-2`, ...), caption JSON, or `eval <window> <script>` from stdin. To keep release speed with the hook, build with `CARGO_TARGET_DIR=target/probe CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true`.
- **Verified (macOS 26.4, M5 Pro), clicks sent through the debug hook's `eval`, not a mouse:** first run with no packs opened the Languages window and the caption window said no language was installed; Download showed both progress bars and an estimate; Cancel at 1.2 GB, quit, relaunch showed "1.2 GB of 2.6 GB downloaded" and Resume; an unreachable proxy gave the network message; a corrupted finished download gave the damaged-file message; Try again finished the install, the pack became "In use" and the anime clip captioned with all three rows without a restart. Re-choosing the pack showed "Loading..." in the tray, caption and window, then translated again. Relaunching went straight to captions. Remove (with confirmation) stopped the pipeline and returned to the first-run state; reinstalling took 75 s. A spaced caption rendered with spaces. Quit exits 0. The packaged app holds `Contents/Resources/catalogue.json`, started with the installed pack without asking for Documents access (issue #32), and on reaching capture macOS showed its own system-audio prompt with the app's text; the prompt was not answered.
- **Not verified:** clicking the tray menu, the shortcut and dragging in move mode with a real mouse or keyboard; the not-enough-space message (only by reading the code); two packs installed at once (the catalogue has one); the all-zeros message; captions from the packaged app (its audio permission was not granted in the test session).

A finished line is hidden after 4 s of sound without a new line. While playback is paused (no audio arriving, or only zeros) it stays up. "Copy last line" in the menu puts the last finished line's script, romanization and translation on the clipboard, one per line.

## Speech recognition crate

`crates/asr`: `Transcriber::push(samples)` returns `Transcript` events. A Silero voice detector finds lines; the line so far is decoded about every 0.15 s; only the prefix two decodes agree on is shown, and never less than is already on screen (a shorter agreement waits); one last decode gives the final text. Three rules end a line: 0.15 s of silence; the detector's own long-line rule (after 3 s it ends the line at a 0.1 s pause); and, also after 3 s, a cut at the longest gap between recognized tokens if that gap is at least 0.48 s. A line is split at 15 s whatever happens.

The third rule exists because the detector's behaviour depends on how the audio happens to start: the same 30 s clip gave 8 lines or 3 depending on a few seconds of lead-in, and in the app it merged up to 14 s of dialogue into one caption. With all three rules, the first 400 s of the Dr. STONE episode (92 captions) gives 94 lines, 2 over 25 characters, longest 39, at 23.1% character errors (65 lines, 11 over 25, longest 50, 22.2% with the original 0.3 s and 5 s settings). Turning the detector's long-line rule off and relying on the token-gap cut alone was worse (35.6% errors): short leftovers after a cut often decode to nothing.

The gap after a line's first token is never a cut: that token is always timed at the start of the audio, so after a lead-in the cut ended the line after its first word and the rest, starting inside that word, decoded it again (この / この5年越し...). With 3, 5 or 7 s of silence before the same 400 s that took the errors from 24.5-25.9% to 21.8-22.5%; without a lead-in nothing changed. A short shout after a cut can still be lost (issue #17).

Uses the official `sherpa-onnx` crate, which downloads a prebuilt static library at build time.

On the whole Dr. STONE episode (326 caption lines) it found 238 lines: 147 matched one caption, 78 merged two to six captions, 43 captions got no line (mostly gasps and effects, some speech under music), and the ending song came out as 13 garbled lines. Final text arrived a median 0.59 s after speech ended, measured while other builds were running.

### Delay

Where the time goes, measured in the app on anime audio: a decode costs about 40 ms plus 60 ms per second of line with 4 threads (a third less with 8), text is shown only once two decodes agree, and the translation used to start only when the line had ended, so English arrived after a 3 s line was over.

- A line starts after 0.1 s of speech (was 0.25 s), is decoded every 0.15 s (was 0.3 s), and the app gives the recognizer up to 8 threads. First text went from 0.71 s to 0.62 s after a caption's start on the first 400 s of the test episode, at 21.8% character errors; rewritten characters rose from 0.09 to 0.27 per final character.
- The line in progress is translated again each time it grows by 5 characters, and shown dimmed until the finished line's translation replaces it. Early translations of a verb-final language are often incomplete or wrong.
- Tried and dropped: showing each decode minus its last 1 to 3 characters without waiting for agreement (first text 0.34 to 0.55 s, but 0.56 to 0.97 rewritten characters per final character); the Core ML provider (no faster, the int8 model runs on the CPU either way).
- The floor is structural: the detector needs to hear speech, a syllable has to be spoken before it can be recognized, and two decodes must agree. A faster recognizer would shorten each step but not remove them.

## Translation

`crates/translate`: `Llama` runs a GGUF model through llama.cpp, greedy, with the model path, prompt (special tokens written out, `{line}` for the line), `max_tokens` and `stop` strings from the pack. The pack uses Rikai 3.3B alpha (MIT, Q4_K_M), no context, 96 tokens, with the benchmark's prompt (#23) plus quotes around the line (see Language packs).

- **Binding:** `llama-cpp-2` (MIT or Apache-2.0), the maintained one; it builds llama.cpp from source with cmake on all three systems and uses Metal on macOS by default. No maintained binding ships prebuilt libraries. Default features are off (no OpenMP, no libcommon).
- **App:** a finished line is shown at once and sent to a translation thread; the caption is sent again with `translation` filled. `Caption.line` numbers lines so the page ignores a translation for a line it has moved past. If lines finish faster than they translate, only the newest waiting one is translated.
- **Context reuse:** the llama.cpp context is kept between lines (`self_cell`), which saves about 20 ms a line.
- **Rikai's tokenizer** turns "\n" into `<unk>`; when a model's tokenizer does that, the prompt is split at newlines and the vocabulary's newline token put back.
- **Measured (M5 Pro, Metal):** `cargo run --release -p translate --example lines -- rikai.json < lines.txt` on 8 lines: median 177 ms a line (113 to 289 ms), load 0.19 s from a warm cache. The very first load on this machine took 10.2 s, compiling Metal shaders; macOS caches them afterwards. In the app, 30 s of Dr. STONE: translations arrived 0.05 to 0.41 s after the line was final, 0.85 s for a merged 70-character line. Screenshot showed all three rows.
- **Not tested:** Windows and Linux builds, CPU-only speed, PLaMo (its GGUF uses a `plamo3` tokenizer this llama.cpp does not know, #25). LFM2-350M also loaded and translated with its own prompt, so the crate is not tied to Rikai.

## Japanese analyser

`crates/lang-ja`: vibrato with UniDic 3.1.1 (code MIT or Apache-2.0, dictionary BSD-3; the pack must ship the dictionary's `BSD` and `NOTICE` files). 24 MB download, 252 MB unpacked, loaded from a path. Verbs and adjectives are merged with their endings, particles stay separate, romaji is modified Hepburn with macrons, numbers and common counters are read by rule, a wave dash after kana (ち～っと) is read as ー. 0.1 ms per line. On the 304 anime lines, 15 had an error of ours, mostly the names 千空 and 大樹. Tests need `JA_DICT=path/to/system.dic`.

## Language packs

`packs/catalogue.json` lists the packs; `crates/packs` lists, installs, removes and loads them, and the app uses it. An entry has the languages, a version, the files (URL, size, SHA-256, licence, attribution to show, purpose; an archive names the members to keep) and the manifest the app loads, with paths relative to the pack. `packs::load` makes every string equal to an installed path absolute, so the crate knows nothing of the manifest's shape. The manifest is the app's `Pack` (`pipeline.rs`): `lang`, `spaced`, `speech_model`, `vad_model`, `analyser`, `dictionary`, `translation`.

- **Install:** downloads go to `<dir>/.partial/<id>/<sha256>` and resume with a range request; archives (`.tar.bz2`, `.tar.xz`, `.tar.zst`, `.zst` members) unpack in pure Rust; the finished pack is renamed to `<dir>/<id>`, so it is all there or absent. Free space is checked first; a lock file stops two installs or removals of one pack overlapping. `packs::downloaded` tells how much of an unfinished install is on disk.
- **Dependencies:** `ureq` 3 (blocking, no async runtime, rustls with aws-lc-rs, the same on all three systems; certificates are checked against the system's trust store through `rustls-platform-verifier`, so networks that inspect TLS with their own CA work), `bzip2` (pure-Rust backend), `lzma-rust2`, `ruzstd`, `tar`, `sha2`, `fs4` for free space. All permissive: MIT, Apache-2.0, ISC, BSD-3-Clause, the bzip2 licence (`libbz2-rs-sys`) and CDLA-Permissive-2.0 (`webpki-roots`, `webpki-root-certs`).
- **Japanese pack `ja-en`:** 2.58 GB download, 2.98 GB installed. Parakeet int8 (CC-BY-4.0, NVIDIA via sherpa-onnx), Silero VAD (MIT), vibrato UniDic 3.1.1 compact from vibrato v0.5.0 (BSD-3-Clause), Rikai 3.3B Q4_K_M at a pinned Hugging Face commit (MIT, from CAT-Translate-3.3b, MIT). Checksums are GitHub's release digests and Hugging Face's LFS hash, matched by the downloads.
- **Translation prompt:** the line goes in 「」 and the answer starts with an opening “, with ” as a stop string. Without the quotes, lines of one or two syllables (え, ん, わ, え、) got chat replies asking for the text (issue #33); with them they get "Huh?", "Hmm.", "Wa", and the 20 longer Dr. STONE lines tried translated as well or better. `crates/translate/tests/short_lines.rs` (ignored; needs `TRANSLATE_CONFIG`) checks it.
- **Verified (M5 Pro):** a full install took 82 s from the command line and 75 s from the app; cancel, quit and resume, a lost connection and a damaged download are covered under App.
- **Not done:** no catalogue updates beyond what ships with the app; replacing a pack while the app has its files open is untested and will likely fail on Windows.

## Releases

Free distribution in the style of nitinnat/jobbuffet; maintainer steps are in `docs/install.md`.

- **Version:** `version` in `app/src-tauri/tauri.conf.json` is the only one that counts (the crates' Cargo versions are not used); the `release` workflow refuses a tag that is not `v` plus it.
- **`desktop` workflow:** by hand, and on pushes to `main` touching `app/`, `crates/`, `scripts/`, `.cargo/`, `Cargo.lock` or the workflow. Builds with the Tauri CLI from npm, no cache, so a release is built from scratch: `.dmg` for Apple silicon (`macos-15`, about 7 min) and Intel (`macos-15-intel`, about 15 min; sherpa-onnx ships a static x64 library, so it cost nothing), NSIS per-user installer for Windows (`%LOCALAPPDATA%\Kikitori`), AppImage and `.deb` for Linux (Ubuntu 22.04, for an older glibc). Each job uploads its files, `SHA256SUMS` and its install script with the releases URL written in, then installs, updates, removes and removes-with-data using that script against the files served from the runner.
- **Signing:** ad-hoc only (`signingIdentity: "-"`), hardened runtime off since nothing is notarised. Binary renamed `kikitori` (`mainBinaryName`) so the deb does not install `/usr/bin/overlay`.
- **`release` workflow:** given a green `desktop` run id and a tag, checks the version, that all five files exist and match their checksums, joins the lists, drafts the release. A human publishes it. Run once from the PR branch: the checks passed on a real desktop run (all five files, checksums, both scripts identical across jobs), and drafting failed with 403, because GITHUB_TOKEN may not create a tag or ref on a commit whose workflow files differ from `main`'s; it has to be given a run of `main`.
- **Verified:** macOS arm64 by hand (install from a local server, no quarantine, ad-hoc signature verifies, launches, update while open, uninstall keeps the 2.8 GB data, `--delete-data` against a temporary HOME, refuses when another copy is open). Linux in an amd64 Ubuntu 22.04 container under emulation (download, bad checksum refused, unpack, menu entry, uninstall, delete-data; the app started under Xvfb once host libraries were installed). Windows only on the CI runner.
- **Not verified:** Gatekeeper's and SmartScreen's behaviour for a browser download, the Intel Mac build on a real Mac, the AppImage on a real Linux desktop. The AppImage leaves ALSA, fontconfig and GL to the host, as linuxdeploy does.

## Not tested

- More than one show.
- GPU providers for speech recognition; the app on Windows and Linux.
- Whether a macOS audio tap receives sound from DRM-protected playback.
- The overlay above full-screen Safari and VLC, above playing video (including DRM video), on a second display, and on Windows and Linux.
