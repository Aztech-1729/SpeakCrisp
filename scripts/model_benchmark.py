"""Run a reproducible Windows English, Hindi and Hinglish speech benchmark."""

import argparse
from array import array
from concurrent.futures import ThreadPoolExecutor
import json
import hashlib
import math
from pathlib import Path
import random
import re
import statistics
import struct
import subprocess
from benchmark_metrics import align, word_errors
from urllib.request import Request, urlopen
import wave


RATE = 16_000
FLEURS = "https://datasets-server.huggingface.co/first-rows?dataset=google%2Ffleurs"
MUCS = "https://huggingface.co/datasets/CooledNik/logatra-benchmark/resolve/main"
PARAKEET = (
    "handy-computer/parakeet-tdt-0.6b-v2-gguf/parakeet-tdt-0.6b-v2-Q8_0.gguf"
)
FLEX = "paribompally/indic-transcribe-flex-gguf/indic-transcribe-flex-Q8_0.gguf"
NEMOTRON = (
    "handy-computer/nemotron-3.5-asr-streaming-0.6b-gguf"
    "/nemotron-3.5-asr-streaming-0.6b-Q8_0.gguf"
)
QWEN = "handy-computer/Qwen3-ASR-0.6B-gguf/Qwen3-ASR-0.6B-Q8_0.gguf"
CORE = "adidsh/indic-transcribe-core-int8-onnx/indic_transcribe_core-q8_0.gguf"
QWEN_LARGE = "handy-computer/Qwen3-ASR-1.7B-gguf/Qwen3-ASR-1.7B-Q8_0.gguf"
WHISPER_TURBO = "handy-computer/whisper-large-v3-turbo-gguf/whisper-large-v3-turbo-Q8_0.gguf"
PAIR = {"english": PARAKEET, "hindi": FLEX}
TRIPLE = {**PAIR, "mixed": QWEN_LARGE}
MODELS = {
    "parakeet": PARAKEET,
    "flex": FLEX,
    "nemotron": NEMOTRON,
    "pair": FLEX,
    "qwen": QWEN,
    "core": CORE,
    "qwenlarge": QWEN_LARGE,
    "whisperturbo": WHISPER_TURBO,
    "flexhi": FLEX,
    "flexen": FLEX,
    "triple": FLEX,
}
LANGUAGES = {
    "parakeet": {"en"},
    "flex": {"hi", "mixed"},
    "nemotron": {"en", "hi"},
    "pair": {"en", "hi", "mixed"},
    "qwen": {"en", "hi", "mixed"},
    "core": {"hi", "mixed"},
    "qwenlarge": {"en", "hi", "mixed"},
    "whisperturbo": {"en", "hi", "mixed"},
    "flexhi": {"mixed"},
    "flexen": {"mixed"},
    "triple": {"en", "hi", "mixed"},
}
ROWS = (0, 8, 17, 25, 33, 42, 50, 58, 67, 75, 83, 92)
LIVE_CLIPS = {
    f"{language}-{index:03}"
    for language in ("en", "hi")
    for index in (0, 17, 33, 42, 58, 67, 83, 92)
}


def read_url(url):
    request = Request(url, headers={"User-Agent": "SpeakCrisp benchmark"})
    for attempt in range(3):
        try:
            with urlopen(request, timeout=25) as response:
                return response.read()
        except OSError:
            if attempt == 2:
                raise


def pcm_wav(data):
    """FLEURS serves float WAVs. MUCS serves signed 16-bit PCM."""
    if data[:4] != b"RIFF" or data[8:12] != b"WAVE":
        raise ValueError("expected RIFF WAV audio")
    offset = 12
    chunks = {}
    while offset + 8 <= len(data):
        kind, length = struct.unpack_from("<4sI", data, offset)
        offset += 8
        chunks[kind] = data[offset : offset + length]
        offset += length + length % 2
    encoding, channels, sample_rate, _, _, bits = struct.unpack_from(
        "<HHIIHH", chunks[b"fmt "]
    )
    if channels != 1 or sample_rate != RATE:
        raise ValueError("expected mono 16 kHz benchmark audio")
    payload = chunks[b"data"]
    if (encoding, bits) == (1, 16):
        return array("h", payload)
    if (encoding, bits) == (3, 32):
        floats = struct.iter_unpack("<f", payload)
        return array(
            "h", (max(-32768, min(32767, round(sample * 32768))) for (sample,) in floats)
        )
    raise ValueError(f"unsupported WAV format {(encoding, bits)}")


def save_wav(path, pcm):
    with wave.open(str(path), "wb") as wav:
        wav.setparams((1, 2, RATE, len(pcm), "NONE", "not compressed"))
        wav.writeframes(pcm.tobytes())


def add_noise(pcm, seed):
    rng = random.Random(seed)
    target_rms = math.sqrt(sum(s * s for s in pcm) / len(pcm)) / 10 ** (10 / 20)
    noisy = [s + rng.gauss(0, target_rms) for s in pcm]
    scale = min(1, 32767 / max(map(abs, noisy)))
    return array("h", (round(s * scale) for s in noisy))


def load_fleurs(work, language, config):
    cached = work / f"{language}-rows.json"
    if not cached.exists():
        cached.write_bytes(read_url(f"{FLEURS}&config={config}&split=validation"))
    rows = json.loads(cached.read_bytes())["rows"]
    if f"/{config}/" not in rows[0]["row"]["audio"][0]["src"]:
        raise ValueError(f"expected FLEURS {config} audio")
    return {
        f"{language}-{index:03}": (
            rows[index]["row"]["transcription"],
            rows[index]["row"]["audio"][0]["src"],
        )
        for index in ROWS
    }


def load_mucs(work, limit=12):
    cached = work / "mucs.jsonl"
    if not cached.exists():
        cached.write_bytes(read_url(f"{MUCS}/manifests/mucs2021_hi_en.jsonl"))
    recordings = {}
    for line in cached.read_bytes().splitlines():
        row = json.loads(line)
        recording = row["id"].rsplit("_", 1)[0]
        reference = row["reference_text"] or ""
        if (
            len(reference.split()) >= 8
            and re.search("[A-Za-z]", reference)
            and re.search("[\u0900-\u097f]", reference)
        ):
            recordings.setdefault(recording, []).append(row)
    # Round-robin across recordings before taking more from the same recording.
    chosen = []
    depth = 0
    while len(chosen) < limit:
        batch = [rows[depth] for rows in recordings.values() if len(rows) > depth]
        if not batch:
            raise ValueError(f"only {len(chosen)} eligible mixed clips; requested {limit}")
        chosen.extend(batch[:limit - len(chosen)])
        depth += 1
    return {
        row["id"]: (row["reference_text"], f"{MUCS}/{row['audio_path'].removeprefix('../')}")
        for row in chosen
    }


def prepare(work, mixed_limit=12):
    clips = {}
    audio = work / "audio"
    audio.mkdir(parents=True, exist_ok=True)
    for language, items in (
        ("en", load_fleurs(work, "en", "en_us")),
        ("hi", load_fleurs(work, "hi", "hi_in")),
        ("mixed", load_mucs(work, mixed_limit)),
    ):

        def prepare_clip(item):
            identifier, (reference, url) = item
            path = audio / f"{identifier}.wav"
            if not path.exists():
                save_wav(path, pcm_wav(read_url(url)))
            return identifier, {"language": language, "condition": "clean", "reference": reference}

        with ThreadPoolExecutor(max_workers=6) as pool:
            clips.update(pool.map(prepare_clip, items.items()))

        if language == "mixed":
            continue
        combined, reference = array("h"), []
        for index, identifier in enumerate(items):
            pcm = pcm_wav((audio / f"{identifier}.wav").read_bytes())
            if index < 4:
                noisy = f"{identifier}-noise"
                save_wav(audio / f"{noisy}.wav", add_noise(pcm, index))
                clips[noisy] = {**clips[identifier], "condition": "noise"}
            if len(combined) < RATE * 60:
                if combined:
                    combined.extend([0] * (RATE // 2))
                combined.extend(pcm)
                reference.append(clips[identifier]["reference"])
        long_clip = f"{language}-long"
        save_wav(audio / f"{long_clip}.wav", combined)
        clips[long_clip] = {"language": language, "condition": "long", "reference": " ".join(reference)}

    write_json(work / "clips.json", clips)


def write_json(path, data):
    path.write_text(
        json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )


def sha256_file(path):
    with path.open("rb") as source:
        digest = hashlib.sha256()
        for chunk in iter(lambda: source.read(1024 * 1024), b""):
            digest.update(chunk)
        return digest.hexdigest()


def settings_for(model, language):
    auto = model in ("pair", "triple") or language == "mixed"
    selection = {"flexhi": "hi", "flexen": "en"}.get(model, "auto" if auto else language)
    return {
        "selected_model": MODELS[model],
        "selected_language": selection,
        "spoken_languages": ["en", "hi"] if auto else [language],
        "bilingual_models": {"pair": PAIR, "triple": TRIPLE}.get(model),
        "romanize_hindi": False,
        "translate_to_english": False,
        "automatic_translation": "off",
        "filler_word_removal_enabled": False,
    }


def run_metadata(args, exe, clips):
    model_ids = {MODELS[args.model]}
    model_ids.update(({"pair": PAIR, "triple": TRIPLE}.get(args.model) or {}).values())
    artifacts = {}
    for item in args.artifact:
        model_id, sep, path = item.partition("=")
        if not sep or model_id not in model_ids or model_id in artifacts:
            raise ValueError("--artifact must be a unique selected MODEL_ID=PATH")
        file = Path(path).resolve(strict=True)
        artifacts[model_id] = {"path": str(file), "sha256": sha256_file(file)}
    return {
        "schema": 2, "executable_sha256": sha256_file(exe),
        "harness_sha256": sha256_file(Path(__file__)),
        "metrics_sha256": sha256_file(Path(__file__).with_name("benchmark_metrics.py")),
        "clips_sha256": sha256_file(args.work / "clips.json"),
        "audio_sha256": {key: sha256_file(args.work / "audio" / f"{key}.wav")
                         for key, clip in clips.items()
                         if clip["language"] in LANGUAGES[args.model]},
        "model": args.model, "model_ids": sorted(model_ids),
        "device": args.device, "mode": args.mode,
        "settings": {language: settings_for(args.model, language)
                     for language in sorted(LANGUAGES[args.model])},
        # Caller-attested files, not proof of the engine's actual loaded file.
        "supplied_model_artifacts": artifacts,
    }


def verify_resume(output, metadata):
    manifest = output.with_suffix(".manifest.json")
    if manifest.exists():
        if json.loads(manifest.read_bytes()) != metadata:
            raise ValueError("benchmark inputs changed; use a new work directory")
    elif output.exists():
        raise ValueError("legacy result has no provenance; use a new work directory")
    else:
        write_json(manifest, metadata)


def run(args):
    exe = args.exe.resolve(strict=True)
    profile = exe.parent
    if not (profile / "speakcrisp-benchmark").is_file() or not (
        profile / "portable"
    ).read_text(encoding="utf-8").startswith("Handy Portable Mode"):
        raise ValueError("run only against an isolated portable SpeakCrisp fixture")
    store = profile / "Data" / "settings_store.json"
    clips = json.loads((args.work / "clips.json").read_bytes())
    output = args.work / f"{args.model}-{args.device}-{args.mode}.jsonl"
    verify_resume(output, run_metadata(args, exe, clips))
    done = (
        {json.loads(line)["clip"] for line in output.read_bytes().splitlines()}
        if output.exists()
        else set()
    )
    for identifier, clip in clips.items():
        language = clip["language"]
        if identifier in done or language not in LANGUAGES[args.model]:
            continue
        if args.mode == "live" and clip["condition"] != "noise" and identifier not in LIVE_CLIPS:
            continue
        settings = settings_for(args.model, language)
        write_json(store, {"settings": settings})
        wav = args.work.resolve() / "audio" / f"{identifier}.wav"
        mode = ["--replay-live"] if args.mode == "live" else ["--repeat", "2"]
        invocation = [
            str(exe), "-f", str(wav), "--model", MODELS[args.model],
            "--device-index", str(args.device), "--json", *mode,
        ]
        result = subprocess.run(invocation, cwd=profile, capture_output=True, timeout=180)
        data = next(
            (json.loads(line) for line in result.stdout.splitlines() if line.startswith(b'{"')),
            None,
        )
        if result.returncode and not (data and data.get("transcribe_error")):
            error = result.stderr.decode("utf-8", errors="replace")[-3500:]
            raise RuntimeError(f"{identifier}: {error}")
        if data is None:
            raise RuntimeError(f"{identifier}: app returned no JSON")
        text = data["live"]["text"] if args.mode == "live" else data["text"]
        data["errors"], data["words"] = word_errors(clip["reference"], text)
        data["diagnostics"] = align(clip["reference"], text)
        data["reference"] = clip["reference"]
        data["benchmark_settings"] = settings
        data["decoder_stderr"] = result.stderr.decode("utf-8", errors="replace")[-16000:]
        if args.mode == "live":
            data["previewErrors"], _ = word_errors(clip["reference"], data["live"]["last_preview"])
        data.update(clip=identifier, language=language, condition=clip["condition"])
        with output.open("a", encoding="utf-8") as file:
            file.write(json.dumps(data, ensure_ascii=False) + "\n")
        print(
            f"{output.stem} {identifier} {data['bound_backend']} "
            f"{data['errors']}/{data['words']}"
            + (" (decode failed)" if data.get("transcribe_error") else ""),
            flush=True,
        )


def rescore(work, aliases_path=None):
    """Rescore raw JSONL without running the engine or rewriting the baseline."""
    clips = json.loads((work / "clips.json").read_bytes())
    aliases = json.loads(aliases_path.read_bytes()) if aliases_path else {}
    if not isinstance(aliases, dict) or not set(aliases).issubset(clips):
        raise ValueError("aliases must be keyed by known clip IDs")
    # Validate even aliases for clips not present in a given result file.
    from benchmark_metrics import reviewed_aliases
    for key, mapping in aliases.items():
        reviewed_aliases(clips[key]["reference"], mapping)
    report = {}
    for path in sorted(work.glob("*-*-*.jsonl")):
        model, device, mode = path.stem.split("-")
        rows = [json.loads(line) for line in path.read_bytes().splitlines()]
        if len({row["clip"] for row in rows}) != len(rows):
            raise ValueError(f"duplicate clips in {path}")
        groups = {}
        for row in rows:
            clip = clips[row["clip"]]
            if row.get("reference", clip["reference"]) != clip["reference"]:
                raise ValueError(f"reference changed for {row['clip']}")
            text = row["live"]["text"] if mode == "live" else row["text"]
            group_key = (clip["language"], clip["condition"], row["bound_backend"])
            group = groups.setdefault(group_key, [])
            strict = align(clip["reference"], text)
            aware = align(clip["reference"], text, aliases.get(row["clip"]))
            group.append(dict(clip=row["clip"], strict=strict, alias_aware=aware,
                              nonempty=bool(text.strip()),
                              decode_error=bool(row.get("transcribe_error"))))
        for (language, condition, backend), group in groups.items():
            totals = {}
            for metric in ("strict", "alias_aware"):
                total = {field: sum(item[metric][field] for item in group)
                         for field in ("errors", "words", "substitutions", "deletions",
                                       "insertions", "correct", "alias_reference_words")}
                total["wer"] = total["errors"] / total["words"] if total["words"] else None
                by_script = {}
                for item in group:
                    for bucket, counts in item[metric]["by_script"].items():
                        target = by_script.setdefault(bucket, {})
                        for field, count in counts.items():
                            target[field] = target.get(field, 0) + count
                total["by_script"] = by_script
                totals[metric] = total
            report.setdefault(model, []).append(dict(
                device=int(device), mode=mode, language=language, condition=condition,
                backend=backend, clips=len(group),
                nonempty=sum(item["nonempty"] for item in group),
                decode_errors=sum(item["decode_error"] for item in group),
                **totals, details=group))
    return report


def summarize(work):
    summary = {}
    for path in sorted(work.glob("*-*-*.jsonl")):
        model, device, mode = path.stem.split("-")
        rows = [json.loads(line) for line in path.read_bytes().splitlines()]
        groups = {}
        for row in rows:
            groups.setdefault((row["language"], row["condition"], row["bound_backend"]), []).append(row)
        for (language, condition, backend), group in groups.items():
            words = sum(row["words"] for row in group)
            errors = sum(row["errors"] for row in group)
            stats = {
                "clips": len(group),
                "seconds": round(sum(row["audio_secs"] for row in group), 2),
                "words": words,
                "errors": errors,
                "loadMs": median(row["load_ms"] for row in group),
            }
            if mode == "live":
                stats.update(
                    previewErrors=sum(row["previewErrors"] for row in group),
                    previewClips=sum(row["live"]["first_preview_ms"] is not None for row in group),
                    finalizedClips=sum(row["live"]["finalized"] for row in group),
                    firstPreviewMs=median(row["live"]["first_preview_ms"] for row in group),
                    afterStopMs=median(row["live"]["after_stop_ms"] for row in group),
                )
            else:
                completed = [row for row in group if row["text"].strip() and len(row["transcribe_ms"]) >= 2]
                warm_seconds = sum(row["transcribe_ms"][1] for row in completed) / 1000
                stats.update(
                    finalizedClips=len(completed),
                    firstMs=median(row["load_ms"] + row["transcribe_ms"][0] for row in completed),
                    warmMs=median(row["transcribe_ms"][1] for row in completed),
                    speed=round(sum(row["audio_secs"] for row in completed) / warm_seconds, 2)
                    if warm_seconds else None,
                )
            summary.setdefault(model, []).append(
                dict(language=language, condition=condition, backend=backend, device=int(device), mode=mode, **stats)
            )
    print(json.dumps(summary, indent=2))


def median(values):
    values = [value for value in values if value is not None]
    return round(statistics.median(values)) if values else None


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("work", type=Path)
    commands = parser.add_subparsers(dest="action", required=True)
    prep = commands.add_parser("prepare")
    prep.add_argument("--mixed-limit", type=int, default=12)
    scorer = commands.add_parser("rescore")
    scorer.add_argument("--aliases", type=Path)
    commands.add_parser("summarize")
    runner = commands.add_parser("run")
    runner.add_argument("exe", type=Path)
    runner.add_argument("model", choices=MODELS)
    runner.add_argument("device", type=int)
    runner.add_argument("mode", choices=["batch", "live"])
    runner.add_argument("--artifact", action="append", default=[], metavar="MODEL_ID=PATH")
    arguments = parser.parse_args()
    if arguments.action == "prepare":
        if arguments.mixed_limit < 1:
            parser.error("--mixed-limit must be positive")
        prepare(arguments.work, arguments.mixed_limit)
    elif arguments.action == "run":
        run(arguments)
    elif arguments.action == "rescore":
        print(json.dumps(rescore(arguments.work, arguments.aliases), ensure_ascii=False, indent=2))
    else:
        summarize(arguments.work)
