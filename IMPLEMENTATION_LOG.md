# Implementation log

## State (2026-12-27)

Only the speech-recognition benchmark exists (`bakeoff/`). No app code yet.

## Decisions

- **Shape:** desktop app for macOS, Windows and Linux that captures system audio and draws a click-through overlay. Planned stack: Tauri (Rust core, web overlay). Phones are out of scope: iOS does not allow capturing another app's audio.
- **Speech runtime:** sherpa-onnx (Apache-2.0). It runs on all three systems, has Rust bindings, and ships every model tested below.
- **Languages:** Japanese first. A language is a pack (manifest, speech model, analyser); the core must not assume Japanese.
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

## Not tested

- Real anime audio (music, effects, shouting, short lines). Needs clips with Japanese reference text in `bakeoff/data/anime` (`*.wav` plus `*.txt`), run with `--clips`.
- Stability of partial text.
- GPU providers, Windows and Linux.
- Whether a macOS audio tap receives sound from DRM-protected playback.
- Overlay behaviour above full-screen video.
