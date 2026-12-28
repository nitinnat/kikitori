"""Translation bake-off: speed and quality of local Japanese-to-English translators on caption lines.

Lines are translated one at a time, in episode order, as the app would when each line is final.
With context, the previous lines and the candidate's own translations of them are passed along
(Hy-MT3 gets only the Japanese, in its background-information prompt).
Models are downloaded on first use into MODELS/translate.

    uv run --group translate python translate.py --clips DIR --models DIR --candidates hymt3-1.8b opus-mt
    uv run --group translate python translate.py ... --source asr     # parakeet-ja output instead of captions
    uv run --group translate python translate.py ... --cpu             # no GPU offload for llama.cpp models
    uv run --group translate python translate.py --sheet 60            # blind judging sheet from all results
    uv run --group translate python translate.py --score               # tally a filled-in sheet
"""

import argparse
import concurrent.futures
import fnmatch
import json
import multiprocessing
import random
import resource
import sys
import time
from pathlib import Path

import numpy as np

HERE = Path(__file__).parent
RESULTS = HERE / "results" / "translate"
THREADS = 4
MAX_TOKENS = 96
SYSTEM = ("You translate Japanese anime dialogue into English subtitles. The lines come from speech recognition "
          "and may contain mistakes. Earlier lines of the scene come first. Reply with only the English translation "
          "of the latest line.")

# name: (kind, repo, files, prompt style)
CANDIDATES = {
    "opus-mt": ("ct2", "craftwise/ct2-opus-mt-ja-en-int8", ["model.bin", "config.json", "shared_vocabulary.json", "source.spm", "target.spm"], "opus"),
    "nllb-600m": ("ct2", "JustFrederik/nllb-200-distilled-600M-ct2-int8", ["model.bin", "config.json", "shared_vocabulary.txt", "sentencepiece.bpe.model"], "nllb"),
    "madlad-3b": ("ct2", "Nextcloud-AI/madlad400-3b-mt-ct2-int8", ["model.bin", "config.json", "shared_vocabulary.json", "spiece.model"], "madlad"),
    "lfm2-enjp-350m": ("gguf", "LiquidAI/LFM2-350M-ENJP-MT-GGUF", ["LFM2-350M-ENJP-MT-Q8_0.gguf"], "lfm2"),
    "rikai-0.8b": ("gguf", "rikai-translate/Rikai-Japanese-English-Translation-0.8B-GGUF", ["Rikai-Japanese-English-Translation-0.8B-Q8_0.gguf"], "rikai"),
    "rikai-1.4b": ("gguf", "rikai-translate/Rikai-Japanese-English-Translation-1.4B-GGUF", ["Rikai-Japanese-English-Translation-1.4B-Q4_K_M.gguf"], "rikai"),
    "rikai-3.3b": ("gguf", "rikai-translate/Rikai-Japanese-English-Translation-3.3B-alpha-GGUF", ["Rikai-Japanese-English-Translation-3.3B-alpha-Q4_K_M.gguf"], "rikai"),
    "plamo3-0.8b": ("gguf", "pfnet/plamo-3-translate-0.8b-GGUF", ["plamo-3-translate-0.8b-Q4_K_M.gguf"], "plamo"),
    "plamo3-2b": ("gguf", "pfnet/plamo-3-translate-2b-GGUF", ["plamo-3-translate-2b-Q4_K_M.gguf"], "plamo"),
    "hymt3-1.8b": ("gguf", "tencent/Hy-MT3-1.8B-GGUF", ["Hy-MT3-1.8B-Q4_K_M.gguf"], "hymt"),
    "translategemma-4b": ("gguf", "mradermacher/translategemma-4b-it-GGUF", ["translategemma-4b-it.Q4_K_M.gguf"], "translategemma"),
    "qwen3.5-2b": ("gguf", "unsloth/Qwen3.5-2B-GGUF", ["Qwen3.5-2B-Q4_K_M.gguf"], "chat"),
    "qwen3.5-4b": ("gguf", "unsloth/Qwen3.5-4B-GGUF", ["Qwen3.5-4B-Q4_K_M.gguf"], "chat"),
    "qwen3.5-9b": ("gguf", "unsloth/Qwen3.5-9B-GGUF", ["Qwen3.5-9B-Q4_K_M.gguf"], "chat"),
}


def download(name, models):
    from huggingface_hub import hf_hub_download
    _, repo, files, _ = CANDIDATES[name]
    folder = models / "translate" / name
    paths = [Path(hf_hub_download(repo, f, local_dir=folder)) for f in files]
    return folder, sum(p.stat().st_size for p in paths) / 1e6


def ct2_translator(folder, style):
    import ctranslate2
    import sentencepiece as spm
    tr = ctranslate2.Translator(str(folder), device="cpu", compute_type="int8", intra_threads=THREADS)
    src = spm.SentencePieceProcessor(str(next(folder.glob("*.spm" if style == "opus" else "*.model"))))
    tgt = spm.SentencePieceProcessor(str(folder / "target.spm")) if style == "opus" else src
    first, text, prefix = {"opus": ([], "", None), "nllb": (["jpn_Jpan"], "", [["eng_Latn"]]), "madlad": ([], "<2en> ", None)}[style]

    def translate(line, history):
        tokens = first + src.encode(text + line, out_type=str) + ["</s>"]
        hyp = tr.translate_batch([tokens], target_prefix=prefix, beam_size=4, max_decoding_length=MAX_TOKENS)[0].hypotheses[0]
        return tgt.decode(hyp[1:] if prefix else hyp)
    return translate


def plamo_prompt(line, history):
    turn = lambda ja: f"<|plamo:tag|>input<|plamo:msg|>{ja}<|plamo:tag|>output<|plamo:key|>lang<|plamo:val|>en<|plamo:msg|>"
    return "<|plamo:tag|>dataset<|plamo:msg|>translation" + "".join(turn(ja) + en for ja, en in history) + turn(line)


def chat_messages(style, line, history):
    if style == "hymt":
        ask = "Translate the following text into English. Note that you should only output the translated result without any additional explanation:\n\n" + line
        if history:
            ask = ("[Background Information]\n" + "\n".join(ja for ja, _ in history) + "\n\nPlease translate the following text "
                   "into English, taking the provided background information into consideration.\n\n[Source Text]\n" + line)
        return [{"role": "user", "content": ask}]
    user = {
        "lfm2": lambda ja: ja,
        "rikai": lambda ja: f"Translate the following Japanese text into English.\n\n{ja}",
        "translategemma": lambda ja: [{"type": "text", "source_lang_code": "ja", "target_lang_code": "en", "text": ja}],
        "chat": lambda ja: ja,
    }[style]
    system = {"lfm2": [{"role": "system", "content": "Translate to English."}],
              "chat": [{"role": "system", "content": SYSTEM}]}.get(style, [])
    turns = [m for ja, en in history for m in ({"role": "user", "content": user(ja)}, {"role": "assistant", "content": en})]
    return system + turns + [{"role": "user", "content": user(line)}]


def gguf_translator(folder, style, gpu):
    from jinja2.sandbox import ImmutableSandboxedEnvironment
    from llama_cpp import Llama
    llm = Llama(str(next(folder.glob("*.gguf"))), n_ctx=4096, n_gpu_layers=-1 if gpu else 0, n_threads=THREADS, verbose=False)
    env = ImmutableSandboxedEnvironment(trim_blocks=True, lstrip_blocks=True)
    env.globals["raise_exception"] = lambda msg: (_ for _ in ()).throw(ValueError(msg))
    template = env.from_string(llm.metadata.get("tokenizer.chat_template", ""))
    special = lambda t: llm.detokenize([t], special=True).decode()
    bos, eos = special(llm.token_bos()), special(llm.token_eos())
    # Rikai's llama.cpp tokenizer turns "\n" into <unk>; its vocabulary does have a newline token.
    newline = next((t for t in range(llm.n_vocab()) if special(t) == "\n"), None) if style == "rikai" else None

    def tokens(prompt):
        # Chat templates write the BOS token themselves; PLaMo's raw prompt relies on llama.cpp adding it.
        if newline is None:
            return llm.tokenize(prompt.encode(), add_bos=style == "plamo", special=True)
        parts = [llm.tokenize(p.encode(), add_bos=False, special=True) for p in prompt.split("\n")]
        return [t for p in parts for t in (p + [newline])][:-1]

    def translate(line, history):
        if style == "plamo":
            prompt = plamo_prompt(line, history)
        else:
            prompt = template.render(messages=chat_messages(style, line, history), add_generation_prompt=True,
                                     enable_thinking=False, bos_token=bos, eos_token=eos)
        text = llm(tokens(prompt), max_tokens=MAX_TOKENS, temperature=0, stop=["<|plamo:tag|>", "<|plamo:bos|>"])["choices"][0]["text"]
        return next((t.strip() for t in text.strip().splitlines() if t.strip()), "")
    return translate


def recognised(clips, models):
    """parakeet-ja's final text for each clip, cached."""
    cache = HERE / "results" / f"asr-{Path(clips).name}.json"
    if cache.exists():
        return json.loads(cache.read_text())
    import bakeoff
    bakeoff.MODELS = models
    _, rec, _ = bakeoff.ENGINES["parakeet-ja"]()
    out = []
    for wav in sorted(Path(clips).glob("*.wav")):
        audio = bakeoff.read_audio(wav)
        start, end = bakeoff.speech_bounds(audio)
        s = rec.create_stream()
        s.accept_waveform(bakeoff.SR, audio[int(start * bakeoff.SR): int(end * bakeoff.SR)])
        rec.decode_stream(s)
        out.append(s.result.text)
    cache.parent.mkdir(parents=True, exist_ok=True)
    cache.write_text(json.dumps(out, ensure_ascii=False, indent=0))
    return out


def run(name, lines_by_source, contexts, models, gpu):
    """One candidate, in its own process so peak memory is its own."""
    kind, _, _, style = CANDIDATES[name]
    folder, download_mb = download(name, models)
    base_rss = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
    t = time.perf_counter()
    translate = ct2_translator(folder, style) if kind == "ct2" else gguf_translator(folder, style, gpu)
    translate("おはよう。", [])
    load_s = time.perf_counter() - t
    out = {"download_mb": download_mb, "load_s": load_s, "gpu": gpu and kind == "gguf", "runs": {}}
    for source, lines in lines_by_source.items():
        for n in contexts if kind == "gguf" else [0]:
            translations, times = [], []
            for i, line in enumerate(lines):
                history = list(zip(lines[max(0, i - n):i], translations[max(0, i - n):i]))
                t = time.perf_counter()
                translations.append(translate(line, history))
                times.append(time.perf_counter() - t)
            out["runs"][f"{source}-ctx{n}"] = {"median_s": float(np.median(times)), "p90_s": float(np.percentile(times, 90)),
                                               "translations": translations}
            print(f"  {name} {source}-ctx{n}: median {np.median(times) * 1000:.0f} ms, p90 {np.percentile(times, 90) * 1000:.0f} ms", flush=True)
    scale = 1 if sys.platform == "darwin" else 1024  # ru_maxrss is bytes on macOS, KiB on Linux
    out["peak_rss_mb"] = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss * scale / 1e6
    out["model_rss_mb"] = (resource.getrusage(resource.RUSAGE_SELF).ru_maxrss - base_rss) * scale / 1e6
    return out


def sheet(n, seed, patterns):
    """Blind sheet: n lines, each with its context and every distinct output of the matching runs under a random label."""
    captions = json.loads((RESULTS / "captions.json").read_text())
    outputs = {}
    for f in sorted(RESULTS.glob("*.json")):
        if f.stem in ("captions", "sheet-key"):
            continue
        for run_name, r in json.loads(f.read_text())["runs"].items():
            if any(fnmatch.fnmatch(f"{f.stem}/{run_name}", p) for p in patterns):
                outputs[f"{f.stem}/{run_name}"] = r["translations"]
    asr = json.loads(next(HERE.glob("results/asr-*.json")).read_text())
    rng = random.Random(seed)
    picks = sorted(rng.sample(range(3, len(captions)), n))
    key, text = {}, []
    for i in picks:
        text.append(f"## line {i}\ncontext: {' / '.join(captions[i - 3:i])}\ncaption: {captions[i]}\nrecognised: {asr[i]}")
        distinct = {}
        for system, tr in outputs.items():
            distinct.setdefault(tr[i], []).append(system)
        items = list(distinct.items())
        rng.shuffle(items)
        for j, (translation, systems) in enumerate(items):
            key[f"{i}.{j}"] = systems
            text.append(f"{i}.{j}\t\t{translation}")
    (RESULTS / "sheet.tsv").write_text("\n".join(text) + "\n", encoding="utf-8")
    (RESULTS / "sheet-key.json").write_text(json.dumps(key, indent=0))
    print(f"wrote {RESULTS / 'sheet.tsv'}: fill the empty column with 0 (wrong), 1 (understandable but off) or 2 (good)")


def score():
    key = json.loads((RESULTS / "sheet-key.json").read_text())
    counts = {}
    for row in (RESULTS / "sheet.tsv").read_text(encoding="utf-8").splitlines():
        parts = row.split("\t")
        if len(parts) == 3 and parts[0] in key:
            for system in key[parts[0]]:
                counts.setdefault(system, [0, 0, 0])[int(parts[1])] += 1
    print(f"{'system':40} wrong  off  good")
    for system, (w, o, g) in sorted(counts.items(), key=lambda kv: -kv[1][2] - kv[1][1] / 2):
        print(f"{system:40} {w:5} {o:4} {g:5}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--candidates", nargs="+", default=list(CANDIDATES))
    ap.add_argument("--clips", help="folder of caption .txt files (and .wav for --source asr), in episode order")
    ap.add_argument("--models", type=Path, help="bakeoff models folder; translators go in its translate/ subfolder")
    ap.add_argument("--source", nargs="+", default=["captions"], choices=["captions", "asr"])
    ap.add_argument("--context", nargs="+", type=int, default=[0, 3], help="previous lines given to LLM candidates")
    ap.add_argument("--cpu", action="store_true")
    ap.add_argument("--limit", type=int, help="only the first this many lines")
    ap.add_argument("--sheet", type=int, help="lines to sample for a judging sheet")
    ap.add_argument("--runs", nargs="+", default=["*"], help="candidate/run patterns for the sheet, e.g. '*/captions-*'")
    ap.add_argument("--score", action="store_true")
    ap.add_argument("--seed", type=int, default=0)
    args = ap.parse_args()
    if args.sheet:
        return sheet(args.sheet, args.seed, args.runs)
    if args.score:
        return score()

    captions = [p.read_text(encoding="utf-8").strip() for p in sorted(Path(args.clips).glob("*.txt"))]
    RESULTS.mkdir(parents=True, exist_ok=True)
    (RESULTS / "captions.json").write_text(json.dumps(captions, ensure_ascii=False, indent=0))
    lines = {"captions": captions}
    if "asr" in args.source:
        lines["asr"] = recognised(args.clips, args.models)
    lines = {s: lines[s][:args.limit] for s in args.source}
    for name in args.candidates:
        with concurrent.futures.ProcessPoolExecutor(1, mp_context=multiprocessing.get_context("spawn")) as pool:
            r = pool.submit(run, name, lines, args.context, args.models, not args.cpu).result()
        path = RESULTS / f"{name}{'-cpu' if args.cpu else ''}.json"
        if path.exists():
            r["runs"] = json.loads(path.read_text())["runs"] | r["runs"]
        path.write_text(json.dumps(r, ensure_ascii=False, indent=1))
        print(f"{name}: download {r['download_mb']:.0f} MB, load {r['load_s']:.1f} s, peak RSS {r['peak_rss_mb']:.0f} MB "
              f"(model {r['model_rss_mb']:.0f} MB)", flush=True)


if __name__ == "__main__":
    main()
