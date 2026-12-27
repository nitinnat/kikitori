"""Speech-recognition bake-off: latency and accuracy of local engines on Japanese audio.

Audio is fed in 100 ms chunks against a virtual clock (audio time plus compute
time), so results match real-time playback without waiting for it.

    uv run python bakeoff.py                 # all engines, FLEURS sample
    uv run python bakeoff.py --engines nemotron-160 parakeet-ja --n 20
    uv run python bakeoff.py --clips data/anime   # *.wav with matching *.txt references
"""

import argparse
import csv
import glob
import json
import random
import re
import time
import unicodedata
from pathlib import Path

import jiwer
import numpy as np
import sherpa_onnx
import soundfile as sf

HERE = Path(__file__).parent
MODELS = HERE / "models"
SR = 16000
CHUNK = SR // 10
THREADS = 4
# Offline engines re-decode the growing utterance this often to show partial text,
# and finalise after this much trailing silence (what a voice detector would wait for).
PARTIAL_EVERY = 0.3
END_SILENCE = 0.3


def model_dir(pattern):
    return glob.glob(str(MODELS / pattern))[0]


def online_transducer(pattern, language=None):
    d = model_dir(pattern)
    pick = lambda part: sorted(glob.glob(f"{d}/{part}*.onnx"), key=lambda p: "int8" not in p)[0]
    rec = sherpa_onnx.OnlineRecognizer.from_transducer(
        tokens=f"{d}/tokens.txt", encoder=pick("encoder"), decoder=pick("decoder"),
        joiner=pick("joiner"), num_threads=THREADS,
    )
    return ("online", rec, language)


def offline(factory, pattern, **files):
    d = model_dir(pattern)
    kwargs = {k: (f"{d}/{v}" if isinstance(v, str) and (Path(d) / v).exists() else v) for k, v in files.items()}
    return ("offline", factory(num_threads=THREADS, **kwargs), None)


OFF = sherpa_onnx.OfflineRecognizer
ENGINES = {
    "nemotron-160": lambda: online_transducer("*nemotron*160ms*", "ja"),
    "nemotron-320": lambda: online_transducer("*nemotron*320ms*", "ja"),
    "nemotron-560": lambda: online_transducer("*nemotron*560ms*", "ja"),
    "zipformer-multi": lambda: online_transducer("*streaming-zipformer-ar_en*"),
    "parakeet-ja": lambda: offline(OFF.from_nemo_ctc, "*parakeet-tdt_ctc*ja*", model="model.int8.onnx", tokens="tokens.txt"),
    "haas-ja": lambda: offline(OFF.from_transducer, "*haas-ja*", encoder="encoder.int8.onnx", decoder="decoder.int8.onnx",
                               joiner="joiner.int8.onnx", tokens="tokens.txt", model_type="nemo_transducer"),
    "sensevoice": lambda: offline(OFF.from_sense_voice, "*sense-voice*", model="model.int8.onnx", tokens="tokens.txt", language="ja"),
    "moonshine-base-ja": lambda: offline(OFF.from_moonshine_v2, "*moonshine-base-ja*", encoder="encoder_model.ort",
                                         decoder="decoder_model_merged.ort", tokens="tokens.txt"),
}


def normalise(text):
    text = unicodedata.normalize("NFKC", text).lower()
    return "".join(c for c in text if unicodedata.category(c)[0] in "LN")


def run_online(rec, language, audio):
    """Returns [(clock, text)] for every decode."""
    stream = rec.create_stream()
    if language:
        stream.set_option("language", language)
    events, clock, compute = [], 0.0, 0.0
    padded = np.concatenate([audio, np.zeros(int(SR * 1.5), dtype=np.float32)])
    for i in range(0, len(padded), CHUNK):
        clock = max(clock, (i + CHUNK) / SR)
        t = time.perf_counter()
        stream.accept_waveform(SR, padded[i:i + CHUNK])
        while rec.is_ready(stream):
            rec.decode_stream(stream)
        text = rec.get_result(stream)
        dt = time.perf_counter() - t
        clock += dt
        compute += dt
        events.append((clock, text))
    return events, compute


def run_offline(rec, audio, start, end):
    """Decodes only from speech start, as a voice detector in front of the engine would."""
    def decode(samples):
        s = rec.create_stream()
        s.accept_waveform(SR, samples)
        rec.decode_stream(s)
        return s.result.text

    events, clock, compute = [], 0.0, 0.0
    points = list(np.arange(start + PARTIAL_EVERY, end, PARTIAL_EVERY)) + [end + END_SILENCE]
    for p in points:
        if clock > p and p < end:
            continue  # still busy with the previous decode; skip this partial
        clock = max(clock, p)
        t = time.perf_counter()
        text = decode(audio[int(start * SR): int(min(p, end) * SR)])
        dt = time.perf_counter() - t
        clock += dt
        compute += dt
        events.append((clock, text))
    return events, compute


def common_prefix(a, b):
    n = 0
    while n < min(len(a), len(b)) and a[n] == b[n]:
        n += 1
    return n


def shown_raw(decodes):
    """Display every decode as it arrives."""
    return changes(decodes)


def shown_agreed(decodes):
    """Display only the part two consecutive decodes agree on; the last decode is shown whole."""
    out, previous = [], ""
    for i, (clock, text) in enumerate(decodes):
        last = i == len(decodes) - 1
        out.append((clock, text if last else text[: common_prefix(previous, text)]))
        previous = text
    return changes(out)


def changes(events):
    out = []
    for clock, text in events:
        if text and (not out or out[-1][1] != text):
            out.append((clock, text))
    return out


def rewritten(events):
    """Characters that were on screen and then replaced."""
    return sum(len(a) - common_prefix(a, b) for (_, a), (_, b) in zip(events, events[1:]))


def speech_bounds(audio):
    """Start of the first and end of the last speech segment, in seconds."""
    config = sherpa_onnx.VadModelConfig()
    config.silero_vad.model = str(MODELS / "silero_vad.onnx")
    config.silero_vad.min_silence_duration = 0.25
    config.sample_rate = SR
    vad = sherpa_onnx.VoiceActivityDetector(config, buffer_size_in_seconds=120)
    window = config.silero_vad.window_size
    for i in range(0, len(audio) - window + 1, window):
        vad.accept_waveform(audio[i:i + window])
    vad.flush()
    segments = []
    while not vad.empty():
        segments.append((vad.front.start, len(vad.front.samples)))
        vad.pop()
    if not segments:
        return 0.0, len(audio) / SR
    return segments[0][0] / SR, (segments[-1][0] + segments[-1][1]) / SR


def load_fleurs(n, seed, max_seconds):
    rows = list(csv.reader(open(HERE / "data/test.tsv", encoding="utf-8"), delimiter="\t", quoting=csv.QUOTE_NONE))
    rows = [r for r in rows if int(r[5]) / SR <= max_seconds]
    random.Random(seed).shuffle(rows)
    return [(HERE / "data/test" / r[1], r[2]) for r in rows[:n]]


def load_clips(folder):
    return [(w, w.with_suffix(".txt").read_text(encoding="utf-8")) for w in sorted(Path(folder).glob("*.wav"))]


def read_audio(path):
    audio, sr = sf.read(path, dtype="float32", always_2d=True)
    audio = audio.mean(axis=1)
    if sr != SR:
        raise SystemExit(f"{path}: expected {SR} Hz, got {sr}")
    return audio


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--engines", nargs="+", default=list(ENGINES))
    ap.add_argument("--n", type=int, default=40)
    ap.add_argument("--seed", type=int, default=0)
    ap.add_argument("--max-seconds", type=float, default=1e9, help="only FLEURS utterances up to this length")
    ap.add_argument("--out", default="fleurs")
    ap.add_argument("--clips")
    ap.add_argument("--show", type=int, default=0, help="print this many transcripts per engine")
    args = ap.parse_args()

    items = load_clips(args.clips) if args.clips else load_fleurs(args.n, args.seed, args.max_seconds)
    audios = [(read_audio(p), ref) for p, ref in items]
    total_audio = sum(len(a) for a, _ in audios) / SR
    print(f"{len(audios)} utterances, {total_audio:.0f} s of audio, {THREADS} threads\n")

    results = {}
    for name in args.engines:
        kind, rec, language = ENGINES[name]()
        refs, hyps, first, final, compute = [], [], [], [], 0.0
        agreed_first, churn, agreed_churn, shown_chars = [], 0, 0, 0
        for audio, ref in audios:
            start, end = speech_bounds(audio)
            decodes, dt = run_online(rec, language, audio) if kind == "online" else run_offline(rec, audio, start, end)
            compute += dt
            events, agreed = shown_raw(decodes), shown_agreed(decodes)
            churn += rewritten(events)
            agreed_churn += rewritten(agreed)
            hyp = events[-1][1] if events else ""
            refs.append(normalise(ref))
            hyps.append(normalise(hyp))
            if events:
                first.append(events[0][0] - start)
                if agreed:
                    agreed_first.append(agreed[0][0] - start)
                shown_chars += len(events[-1][1])
                final.append(events[-1][0] - end)
            if len(refs) <= args.show:
                print(f"  ref: {ref}\n  hyp: {hyp}\n")
        results[name] = {
            "kind": kind,
            "cer": jiwer.cer(refs, hyps),
            "first_text_s": float(np.median(first)),
            "final_text_s": float(np.median(final)),
            "final_text_p90_s": float(np.percentile(final, 90)),
            "compute_per_audio_s": compute / total_audio,
            "rewritten_per_final_char": churn / shown_chars,
            "agreed_rewritten_per_final_char": agreed_churn / shown_chars,
            "agreed_first_text_s": float(np.median(agreed_first)),
            "empty": len(audios) - len(first),
        }
        r = results[name]
        print(f"{name:18} {kind:8} CER {r['cer']:6.1%}  first text {r['first_text_s']:5.2f}s  "
              f"final text {r['final_text_s']:+5.2f}s (p90 {r['final_text_p90_s']:+5.2f}s)  "
              f"compute/audio {r['compute_per_audio_s']:.2f}  empty {r['empty']}\n"
              f"{'':18} rewritten per final char: {r['rewritten_per_final_char']:.2f} raw, "
              f"{r['agreed_rewritten_per_final_char']:.2f} agreed (first text {r['agreed_first_text_s']:.2f}s)", flush=True)

    out = HERE / "results"
    out.mkdir(exist_ok=True)
    (out / f"{args.out}.json").write_text(json.dumps(results, indent=2))


if __name__ == "__main__":
    main()
