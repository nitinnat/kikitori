# Implementation log

## State (2026-12-27)

The pipeline runs end to end on macOS: system audio, speech recognition, Japanese analysis, translation, overlay. Played 30 s of anime through the speakers and the app showed the Japanese lines with readings, romaji and an English translation.

Run it (building llama.cpp needs `cmake`; without a global install, `uv run --no-project --with cmake -- cargo ...` puts one on PATH for the build):

```sh
cd app/src-tauri
uv run --no-project --with cmake -- cargo run --release -- /path/to/ja.json   # or PACK=/path/to/ja.json
```

Package it (Tauri CLI installed once into `target`, not globally):

```sh
cd app/src-tauri
cargo install tauri-cli --locked --root target/tauri-cli
uv run --no-project --with cmake -- target/tauri-cli/bin/cargo-tauri build --bundles app
open --env PACK=/path/to/ja.json target/release/bundle/macos/Kikitori.app
```

`ja.json` is a language-pack manifest (`Pack` in `app/src-tauri/src/pipeline.rs`): `lang`, `speech_model` (sherpa-onnx offline model config), `vad_model`, `dictionary`, and optionally `translation` (`translate::Config`: `model`, `prompt`, `max_tokens`, `stop`). Paths are absolute for now; a local one lives in `bakeoff/models/ja.json`, uncommitted. The dictionary must be vibrato's `unidic-cwj-3_1_1+compact` build; the `bccwj ... extracted` build has no readings and silently drops kanji words from the romaji. The app prints each finished line, its romaji and, when it arrives, its translation with the delay after the line, all prefixed with the line number. Quit from the menu-bar icon.

Open problems, most important first:

- Fast dialogue merges into one long line, which is too long for the overlay and slows decoding (issue #17).
- Character names not in the dictionary get wrong readings (issue #14).
- Rikai drops characters missing from its vocabulary (the name 杠), and long merged lines take up to 0.9 s to translate.
- Packs are hand-written manifests; nothing downloads models.
- Nothing has been built or run on Windows or Linux (issue #19).

## Decisions

- **Shape:** desktop app for macOS, Windows and Linux that captures system audio and draws a click-through overlay. Planned stack: Tauri (Rust core, web overlay). Phones are out of scope: iOS does not allow capturing another app's audio.
- **Speech runtime:** sherpa-onnx (Apache-2.0). It runs on all three systems, has Rust bindings, and ships every model tested below.
- **Text source:** speech recognition only. The app produces script, readings, romanization and translation from the audio and never depends on a subtitle track (the user's decision; an earlier plan used Japanese subtitle files when available).
- **Speech engine:** parakeet-ja, an offline model decoded again every 0.3 s behind a voice detector, showing only text that two consecutive decodes agree on. Model licence CC-BY-4.0, so the app must credit it.
- **Languages:** Japanese first. A language is a pack (manifest, speech model, analyser, translation model); the core must not assume Japanese.
- **Workflow:** one pull request per piece of work, merged without review. Test agents file GitHub issues.

## Benchmark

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

`crates/capture` (standalone crate, not yet in a workspace): `Capture::start(callback)` delivers all system output as 16 kHz mono f32 chunks; dropping it or calling `stop` ends capture. One module per OS behind that interface; only `macos.rs` exists.

- **Approach:** `cpal` 0.18. An input stream opened on the default output device makes cpal create a Core Audio process tap (all processes, unmuted, private) inside a private aggregate device, which is what Apple's "Capturing system audio with Core Audio taps" describes. Doing it directly with `objc2-core-audio` would be about 250 lines of unsafe code and remove only one dependency, since cpal is built on the same objc2 crates. cpal does the same for WASAPI loopback, so the Windows module may be this one again; untested.
- **Resampling:** a windowed-sinc low-pass in `resample.rs` (about 40 lines, no dependency) instead of `rubato`, which brings 15 crates. Tests cover 44.1, 48 and 96 kHz input.
- **Verified on macOS 26.4, M5 Pro, built-in speakers:** `cargo run --example levels -- 7 out.wav` while `say` and `afplay` ran. Levels were non-zero, and the WAV matched a reference rendering of the same `say` phrase with a normalised correlation of 1.000 and gain 1.00, so the tap is taken before the volume control.
- **Latency:** chunks of 512 frames at 48 kHz (171 samples, 10.7 ms) arrive every 10.7 ms, longest gap 11.4 ms. The resampler adds 0.7 ms. Starting takes about 90 ms. Time from an app producing a sample to the callback was not measured.
- **Permission:** "System Audio Recording Only" under Privacy & Security > Screen & System Audio Recording, granted to the app that launched the process (the terminal, for a command-line binary). The first `start` blocks until the prompt is answered. The silent-zeros case after a refusal was not reproduced.
- **Idle:** macOS delivers nothing until some app starts playing. Delivery continued through 4 s of silence between two sounds.
- **Unverified:** DRM-protected playback (steps are on issue #4), changing the output device during capture (issue #7), Bluetooth and multichannel devices, a packaged app with its own `NSAudioCaptureUsageDescription`.

## Overlay prototype

`app/`: Tauri 2.13 with a static page (`app/ui`, no bundler). Run with `cargo run` in `app/src-tauri`; quit with `pkill -x overlay` (no Dock icon, no menu). It shows one hard-coded caption from a list of `{surface, reading, roman}` tokens.

Checked on macOS 26.4 (M5 Pro, built-in display):

- No native code is needed. The window options in `tauri.conf.json` (transparent, undecorated, always on top, visible on all workspaces, not focusable) plus `set_ignore_cursor_events(true)` are enough, on one condition: the accessory activation policy must be set before the app launches (`build()`, `set_activation_policy`, then `run()`). Set inside `setup`, the Dock icon still goes away but the window stays off other apps' full-screen Spaces, and raising the window level or setting `fullScreenAuxiliary` natively did not change that. An NSPanel was not needed.
- With that, the window server lists the overlay on screen and in front of a normal window, a native full-screen window of another app, and a full-screen Chrome window. A mouse-down at the caption resolves to the window underneath (`NSWindow.windowNumber(at:belowWindowWithWindowNumber:)`); with cursor events not ignored it resolves to the overlay.
- The window is non-opaque with a clear background and the webview does not draw one. The page was rendered in headless Chrome to check ruby and romaji layout.
- All of this is window-server state, not pixels: the session had no Screen Recording or Accessibility permission, so there is no screenshot and no real click was sent.
- `macOSPrivateApi` and the `macos-private-api` feature are not needed for transparency since Tauri 2.12.1.
- `Cargo.lock` holds `cargo-platform` at 0.3.3 because 0.3.5 needs Rust 1.97 and the machine has 1.94.

## App

`app/`: menu-bar app, no Dock icon. The tray menu turns captions on and off (also `CmdOrCtrl+Alt+Shift+C`, `SHORTCUT` in `main.rs`), shows or hides readings, romanization and translation, sets the text size (`SIZES` in `settings.rs`), enters "Move caption" mode, opens History and quits. Settings and the caption's frame are saved as JSON in the app config directory; a saved frame whose centre is on no screen is replaced by the default bottom-centre position, at startup and on entering move mode.

- **Off means off:** turning captions off drops the `Capture`, so the system's recording indicator goes away (seen in the menu bar); models stay loaded.
- **Caption layout:** script rows are measured after wrapping and each is followed by the romanization of its own tokens. The translation row is reserved while it is on its way. If the caption would outgrow the window, the text shrinks to as little as half size. An empty partial does not clear the previous line.
- **Problems in the UI:** a missing or unreadable pack, a model that fails to load, and 5 s of received audio that is all zeros (refused permission) show as a red box in the caption window.
- **History:** the last 200 finished lines in memory, shared by the pipeline and the History window. Nothing is written to disk.
- **Packaging:** the name is `productName` in `tauri.conf.json` only; `Info.plist` adds `LSUIElement` and `NSAudioCaptureUsageDescription`. Icons come from `icons/icon.svg` (`cargo tauri icon`), the tray template from `icons/tray.svg` (`--png 44`). Minimum macOS is 14.2 (Core Audio taps); Tauri's default 10.13 fails to build llama.cpp. Not signed.
- **Debug hook:** debug builds read menu ids (`captions`, `readings`, `move`, `size-2`, ...) or caption JSON from stdin, which is how menus, move mode and long lines were tested without mouse access.
- **Verified (macOS 26.4):** with Dr. STONE audio, all three rows render; a 27-token line wraps into two script rows each with its romanization; each line toggles off and on; text size and toggles survive a restart; an off-screen saved frame is reset; History fills and updates translations; the packaged app launches with no Dock icon and shows the missing-pack message, and with `PACK` set it asks for access to the Documents folder where the pack lives.
- **Not verified:** clicking the tray menu, pressing the shortcut, and dragging or resizing in move mode with a real mouse or keyboard (no Accessibility access in the test session); the all-zeros message (permission was already granted); the packaged app's own system-audio prompt.

## Speech recognition crate

`crates/asr`: `Transcriber::push(samples)` returns `Transcript` events. A Silero voice detector finds lines; the line so far is decoded about every 0.3 s; only the prefix two decodes agree on is shown; one last decode gives the final text. Three rules end a line: 0.15 s of silence; the detector's own long-line rule (after 3 s it ends the line at a 0.1 s pause); and, also after 3 s, a cut at the longest gap between recognized tokens if that gap is at least 0.48 s. A line is split at 15 s whatever happens.

The third rule exists because the detector's behaviour depends on how the audio happens to start: the same 30 s clip gave 8 lines or 3 depending on a few seconds of lead-in, and in the app it merged up to 14 s of dialogue into one caption. With all three rules, the first 400 s of the Dr. STONE episode (92 captions) gives 94 lines, 2 over 25 characters, longest 39, at 23.1% character errors (65 lines, 11 over 25, longest 50, 22.2% with the original 0.3 s and 5 s settings). Turning the detector's long-line rule off and relying on the token-gap cut alone was worse (35.6% errors): short leftovers after a cut often decode to nothing.

Still wrong at line boundaries: a word is sometimes repeated at the start of the next line (この / この5年越し...) or a short shout after a cut is lost. Issue #17.

Uses the official `sherpa-onnx` crate, which downloads a prebuilt static library at build time.

On the whole Dr. STONE episode (326 caption lines) it found 238 lines: 147 matched one caption, 78 merged two to six captions, 43 captions got no line (mostly gasps and effects, some speech under music), and the ending song came out as 13 garbled lines. Final text arrived a median 0.59 s after speech ended, measured while other builds were running.

## Translation

`crates/translate`: `Llama` runs a GGUF model through llama.cpp, greedy, with the model path, prompt (special tokens written out, `{line}` for the line), `max_tokens` and `stop` strings from the pack. The pack uses Rikai 3.3B alpha (MIT, Q4_K_M), no context, prompt `<|user|>Translate the following Japanese text into English.\n\n{line}</s><|assistant|>`, 96 tokens, as in the benchmark (#23).

- **Binding:** `llama-cpp-2` (MIT or Apache-2.0), the maintained one; it builds llama.cpp from source with cmake on all three systems and uses Metal on macOS by default. No maintained binding ships prebuilt libraries. Default features are off (no OpenMP, no libcommon).
- **App:** a finished line is shown at once and sent to a translation thread; the caption is sent again with `translation` filled. `Caption.line` numbers lines so the page ignores a translation for a line it has moved past. If lines finish faster than they translate, only the newest waiting one is translated.
- **Context reuse:** the llama.cpp context is kept between lines (`self_cell`), which saves about 20 ms a line.
- **Rikai's tokenizer** turns "\n" into `<unk>`; when a model's tokenizer does that, the prompt is split at newlines and the vocabulary's newline token put back.
- **Measured (M5 Pro, Metal):** `cargo run --release -p translate --example lines -- rikai.json < lines.txt` on 8 lines: median 177 ms a line (113 to 289 ms), load 0.19 s from a warm cache. The very first load on this machine took 10.2 s, compiling Metal shaders; macOS caches them afterwards. In the app, 30 s of Dr. STONE: translations arrived 0.05 to 0.41 s after the line was final, 0.85 s for a merged 70-character line. Screenshot showed all three rows.
- **Not tested:** Windows and Linux builds, CPU-only speed, PLaMo (its GGUF uses a `plamo3` tokenizer this llama.cpp does not know, #25). LFM2-350M also loaded and translated with its own prompt, so the crate is not tied to Rikai.

## Japanese analyser

`crates/lang-ja`: vibrato with UniDic 3.1.1 (code MIT or Apache-2.0, dictionary BSD-3; the pack must ship the dictionary's `BSD` and `NOTICE` files). 24 MB download, 252 MB unpacked, loaded from a path. Verbs and adjectives are merged with their endings, particles stay separate, romaji is modified Hepburn with macrons, numbers and common counters are read by rule. 0.1 ms per line. On the 304 anime lines, 15 had an error of ours, mostly the names 千空 and 大樹. Tests need `JA_DICT=path/to/system.dic`.

## Language packs

`packs/catalogue.json` lists the packs; `crates/packs` lists, installs, removes and loads them. An entry has the languages, a version, the files (URL, size, SHA-256, licence, attribution to show, purpose; an archive names the members to keep) and the manifest the app loads, with paths relative to the pack. `packs::load` makes every string equal to an installed path absolute, so the crate knows nothing of the manifest's shape. The manifest is today's `Pack` shape plus `analyser`, which the app does not read yet.

- **Install:** downloads go to `<dir>/.partial/<id>/<sha256>` and resume with a range request; archives (`.tar.bz2`, `.tar.xz`, `.tar.zst`, `.zst` members) unpack in pure Rust; the finished pack is renamed to `<dir>/<id>`, so it is all there or absent. Free space is checked first; a lock file stops two installs or removals of one pack overlapping.
- **Dependencies:** `ureq` 3 (blocking, no async runtime, rustls with aws-lc-rs, the same on all three systems), `bzip2` (pure-Rust backend), `lzma-rust2`, `ruzstd`, `tar`, `sha2`, `fs4` for free space. All permissive: MIT, Apache-2.0, ISC, BSD-3-Clause, the bzip2 licence (`libbz2-rs-sys`) and CDLA-Permissive-2.0 (`webpki-roots`, the CA list).
- **Japanese pack `ja-en`:** 2.58 GB download, 2.98 GB installed. Parakeet int8 (CC-BY-4.0, NVIDIA via sherpa-onnx), Silero VAD (MIT), vibrato UniDic 3.1.1 compact from vibrato v0.5.0 (BSD-3-Clause), Rikai 3.3B Q4_K_M at a pinned Hugging Face commit (MIT, from CAT-Translate-3.3b, MIT). Checksums are GitHub's release digests and Hugging Face's LFS hash, matched by the downloads.
- **Verified (M5 Pro):** a full install took 82 s. A second install killed with SIGKILL halfway through the 2 GB model (33 s) resumed from 1.0 GB and finished in 39 s; every unpacked file matched the hand-downloaded copies byte for byte. With `pack manifest`'s output, the `asr` `wav` example transcribed the model's Japanese test clips, `lang-ja`'s `analyze` gave romaji and `translate`'s `lines` translated them.
- **Not done:** the app does not use the crate yet; no catalogue updates beyond what ships with the app; replacing a pack while the app has its files open is untested and will likely fail on Windows.

## Not tested

- Continuous anime audio, where the voice detector has to find the line boundaries itself, and more than one show.
- GPU providers, Windows and Linux.
- Whether a macOS audio tap receives sound from DRM-protected playback.
- The overlay seen by eye or screenshot, above full-screen Safari and VLC, above playing video (including DRM video), on a second display, and on Windows and Linux.
