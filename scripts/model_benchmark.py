"""Run a reproducible Windows English, Hindi and Hinglish speech benchmark."""

import argparse
from array import array
from concurrent.futures import ThreadPoolExecutor
import json
import math
from pathlib import Path
import random
import re
import statistics
import struct
import subprocess
import unicodedata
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
PAIR = {"english": PARAKEET, "hindi": FLEX}
MODELS = {
    "parakeet": PARAKEET,
    "flex": FLEX,
    "nemotron": NEMOTRON,
    "pair": FLEX,
    "qwen": QWEN,
}
LANGUAGES = {
    "parakeet": {"en"},
    "flex": {"hi", "mixed"},
    "nemotron": {"en", "hi"},
    "pair": {"en", "hi", "mixed"},
    "qwen": {"en", "hi", "mixed"},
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


def load_mucs(work):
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
            recordings.setdefault(recording, row)
    return {
        row["id"]: (row["reference_text"], f"{MUCS}/{row['audio_path'].removeprefix('../')}")
        for row in list(recordings.values())[:12]
    }


def prepare(work):
    clips = {}
    audio = work / "audio"
    audio.mkdir(parents=True, exist_ok=True)
    for language, items in (
        ("en", load_fleurs(work, "en", "en_us")),
        ("hi", load_fleurs(work, "hi", "hi_in")),
        ("mixed", load_mucs(work)),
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


def words(text):
    # Preserve Indic combining marks with their letters. Ignore formatting
    # controls and apostrophes, and compare Unicode decimal digits uniformly.
    parts = []
    for char in unicodedata.normalize("NFC", text.casefold()):
        category = unicodedata.category(char)
        if category == "Nd":
            parts.append(str(unicodedata.decimal(char)))
        elif category[0] in "LMN":
            parts.append(char)
        elif char not in "'’" and category != "Cf":
            parts.append(" ")
    return "".join(parts).split()


def word_errors(reference, actual):
    expected, spoken = words(reference), words(actual)
    row = list(range(len(spoken) + 1))
    for i, word in enumerate(expected, 1):
        previous, row = row, [i]
        for j, other in enumerate(spoken, 1):
            row.append(
                min(previous[j] + 1, row[j - 1] + 1, previous[j - 1] + (word != other))
            )
    return row[-1], len(expected)


def write_json(path, data):
    path.write_text(
        json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )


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
        auto = args.model == "pair" or language == "mixed"
        settings = {
            "selected_model": MODELS[args.model],
            "selected_language": "auto" if auto else language,
            "spoken_languages": ["en", "hi"] if auto else [language],
            "bilingual_models": PAIR if args.model == "pair" else None,
            "romanize_hindi": False,
            "translate_to_english": False,
            "automatic_translation": "off",
        }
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
                completed = [row for row in group if row["text"].strip()]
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
    commands.add_parser("prepare")
    commands.add_parser("summarize")
    runner = commands.add_parser("run")
    runner.add_argument("exe", type=Path)
    runner.add_argument("model", choices=MODELS)
    runner.add_argument("device", type=int)
    runner.add_argument("mode", choices=["batch", "live"])
    arguments = parser.parse_args()
    if arguments.action == "prepare":
        prepare(arguments.work)
    elif arguments.action == "run":
        run(arguments)
    else:
        summarize(arguments.work)
