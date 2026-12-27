"""Cut an episode into one clip per subtitle line, for bakeoff.py --clips.

    uv run python make_clips.py data/anime/ep.wav data/anime/ep.srt data/anime/ep-clips

The subtitle file is shifted to match the audio first, by sliding its timings
against detected speech.
"""

import re
import sys
from pathlib import Path

import numpy as np
import sherpa_onnx
import soundfile as sf

from bakeoff import MODELS, SR, read_audio

STEP = 0.05
MAX_SHIFT = 60.0
PAD_BEFORE, PAD_AFTER = 0.15, 0.3


def parse_srt(path):
    lines = []
    for block in re.split(r"\n\s*\n", Path(path).read_text(encoding="utf-8-sig")):
        m = re.search(r"(\d+):(\d+):(\d+)[,.](\d+) --> (\d+):(\d+):(\d+)[,.](\d+)\n(.*)", block, re.S)
        if not m:
            continue
        t = [int(x) for x in m.groups()[:8]]
        start = t[0] * 3600 + t[1] * 60 + t[2] + t[3] / 1000
        end = t[4] * 3600 + t[5] * 60 + t[6] + t[7] / 1000
        lines.append((start, end, clean(m.group(9))))
    return lines


def clean(text):
    text = re.sub(r"\{[^}]*\}", "", text)       # styling tags
    text = re.sub(r"（[^）]*）", "", text)        # speaker names and sound descriptions
    text = re.sub(r"\([^)]*\)", "", text)       # readings after kanji
    text = re.sub(r"<[^>]*>", "", text)
    if "♪" in text:
        return ""
    return re.sub(r"\s+", " ", text).strip()


def speech_mask(audio):
    config = sherpa_onnx.VadModelConfig()
    config.silero_vad.model = str(MODELS / "silero_vad.onnx")
    config.sample_rate = SR
    vad = sherpa_onnx.VoiceActivityDetector(config, buffer_size_in_seconds=60)
    window = config.silero_vad.window_size
    mask = np.zeros(int(len(audio) / SR / STEP) + 1)
    for i in range(0, len(audio) - window + 1, window):
        vad.accept_waveform(audio[i:i + window])
        while not vad.empty():
            a, n = vad.front.start, len(vad.front.samples)
            mask[int(a / SR / STEP): int((a + n) / SR / STEP) + 1] = 1
            vad.pop()
    return mask


def find_shift(mask, lines):
    """Seconds to add to subtitle times so they overlap detected speech best."""
    subs = np.zeros(len(mask))
    for start, end, text in lines:
        if text:
            subs[int(start / STEP): int(end / STEP) + 1] = 1
    best = max(range(int(-MAX_SHIFT / STEP), int(MAX_SHIFT / STEP) + 1),
               key=lambda k: float(np.dot(mask, np.roll(subs, k))))
    return best * STEP


def main():
    wav, srt, out = sys.argv[1], sys.argv[2], Path(sys.argv[3])
    audio = read_audio(wav)
    lines = parse_srt(srt)
    shift = find_shift(speech_mask(audio), lines)
    print(f"subtitle shift: {shift:+.2f} s")
    out.mkdir(parents=True, exist_ok=True)
    kept = 0
    for i, (start, end, text) in enumerate(lines):
        if not text or not 0.8 <= end - start <= 8:
            continue
        a = max(0, int((start + shift - PAD_BEFORE) * SR))
        b = int((end + shift + PAD_AFTER) * SR)
        if b > len(audio):
            continue
        sf.write(out / f"{i:04d}.wav", audio[a:b], SR)
        (out / f"{i:04d}.txt").write_text(text, encoding="utf-8")
        kept += 1
    print(f"{kept} clips from {len(lines)} subtitle lines")


if __name__ == "__main__":
    main()
