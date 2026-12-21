# SpeakCrisp model benchmarks

Open **Models → Benchmarks** to compare recognition accuracy, cold and warm decode times, and native live streaming. The model list highlights measured language grades with an outline. These grades use the clean Vulkan sample for the exact model file. The remaining model list grades and recommendations come from the bundled catalog.

## Batch results

Each cell gives WER and grade for Vulkan / CPU.

| Model                       |            Clean English |               Clean Hindi |                Hinglish |
| --------------------------- | -----------------------: | ------------------------: | ----------------------: |
| Parakeet TDT 0.6B v2        |  5.04% (B+) / 4.65% (A−) |                         — |                       — |
| Indic-Transcribe Flex       |                        — | 12.21% (C+) / 12.54% (C+) | 53.44% (F) / 53.44% (F) |
| Nemotron Streaming 3.5 0.6B | 20.16% (D) / 19.77% (C−) |   14.19% (C) / 14.52% (C) |                       — |
| Qwen3-ASR 0.6B              |    3.88% (A) / 3.88% (A) |  20.46% (D) / 19.80% (C−) | 54.50% (F) / 52.91% (F) |
| Parakeet and Flex pair      |    7.36% (B) / 7.36% (B) |   21.78% (D) / 21.78% (D) | 54.50% (F) / 54.50% (F) |

Parakeet had the fastest warm decode on clean English, at 130 ms on Vulkan and 922 ms on CPU. Qwen took 341 ms on Vulkan and made three fewer errors on the 258-word clean English sample. One Hinglish clip hit Qwen’s generation limit on both devices.

### Nemotron live replay on clean speech

| Device | Language | Preview WER |   Final WER | First preview | After stop |
| ------ | -------- | ----------: | ----------: | ------------: | ---------: |
| Vulkan | English  |      23.44% |  22.92% (D) |        2.26 s |      76 ms |
| Vulkan | Hindi    |      18.46% |  15.38% (C) |        2.26 s |      69 ms |
| CPU    | English  |      22.92% |  22.40% (D) |        2.32 s |     154 ms |
| CPU    | Hindi    |      18.97% | 15.90% (C−) |        2.32 s |     142 ms |

## Test set

- **English and Hindi** use 12 validation clips per language from FLEURS (`en_us` and `hi_in`). The suite also includes the same first four clips per language with deterministic white noise at 10 dB SNR, plus a recording of at least 60 seconds assembled from whole clips with half-second gaps. [FLEURS dataset](https://huggingface.co/datasets/google/fleurs)
- **Hinglish** uses 12 naturally code-switched clips from 12 different MUCS 2021 test recordings. The references use Devanagari and Latin script. Tests use the original reference scripts with Roman Hindi formatting and translation turned off. [OpenSLR 104](https://www.openslr.org/104/) · [Audio and manifest mirror](https://huggingface.co/datasets/CooledNik/logatra-benchmark)

## Metrics

Word error rate (WER) is the total number of word substitutions, insertions, and deletions divided by the total number of reference words in the group. The scorer folds case, removes punctuation, preserves Indic combining marks, and normalizes decimal digits across scripts. Spoken numbers and digits count as different words. The app's grade bands are A up to 5%, B up to 10%, C up to 20%, D up to 30%, and F above 30%.

Each batch clip runs in a fresh SpeakCrisp Windows process. The first-result time is the median of model load plus first decode. The warm time and WER use each clip’s second run. A decode failure counts as an empty transcript, and timings summarize successful clips. The speed multiple divides total successful audio duration by total warm decode time. The GPU is the RTX 3050 A via Vulkan. The CPU is the Intel Core i5-12450H.

Single-model tests select the spoken language for the English and Hindi clips. Mixed speech and the paired configuration use Auto with English and Hindi enabled. In the paired configuration, the Hindi engine uses the selected test device and the English companion runs on CPU.

Live replay uses eight of the clean clips and all four noisy clips per language and device. It feeds the same app recording route in 20 ms frames at audio speed. A clip with no native final result is scored as an empty transcript. Preview WER uses the last displayed text before stop and the full reference, so the pending tail counts. First preview and after-stop medians include clips that produced the corresponding result. A fraction next to the time shows the number that produced a result. Live timings start with the model loaded.

The run covers file-based offline recognition in the reference scripts. Timings start with audio available to the app and end when the app returns text.

## Reproduce

Use Python 3.10 or newer and a separate portable Windows copy of the current app. Place an empty `speakcrisp-benchmark` marker beside the executable and install the exact Q8_0 models. The harness writes settings only to that fixture. Use `--list-devices` to find the CPU and GPU indices on your machine.

```powershell
python scripts/model_benchmark.py C:\bench prepare
python scripts/model_benchmark.py C:\bench run C:\bench-app\speakcrisp.exe parakeet 0 batch
python scripts/model_benchmark.py C:\bench run C:\bench-app\speakcrisp.exe nemotron 0 live
python scripts/model_benchmark.py C:\bench summarize
```

Run batch for `parakeet`, `flex`, `nemotron`, `pair`, and `qwen` on each device. Run live for `nemotron` on each device. The output includes per-clip JSON Lines and the grouped data used by the app. The shipped aggregate is in [benchmark-results.json](src/lib/models/benchmark-results.json).

## Hinglish diagnostic protocol

The published table above is the original 12-clip run; do not reinterpret it as a new accuracy result. New runs disable filler removal as well as translation and Roman Hindi formatting. Use a fresh work directory for new runs; a manifest fingerprints the executable, scorer, dataset, audio, and effective benchmark settings. Optional repeated `--artifact MODEL_ID=PATH` arguments record SHA-256 hashes of operator-supplied model files (not proof that the engine bound those paths). Capture the actual engine version and model path separately when reporting a run. Never combine old and new protocol results.

```powershell
python scripts/model_benchmark.py C:\bench-v2 prepare --mixed-limit 500
python scripts/model_benchmark.py C:\bench-v2 run C:\bench-app\speakcrisp.exe flex 0 batch
python scripts/model_benchmark.py C:\bench-v2 run C:\bench-app\speakcrisp.exe flexhi 0 batch
python scripts/model_benchmark.py C:\bench-v2 run C:\bench-app\speakcrisp.exe flexen 0 batch
python scripts/model_benchmark.py C:\bench-v2 run C:\bench-app\speakcrisp.exe triple 0 batch
python scripts/model_benchmark.py C:\bench-v2 rescore
```

If fewer than 500 eligible clips exist, prepare fails rather than silently shrinking the test. Mixed clips are selected round-robin across source recordings; this is an evaluation sample, not proof of training-set independence. Use recording-disjoint development and held-out manifests for tuning, and collect a separate consented developer-dictation corpus. The first 12 selections reproduce the original selection order. Run the same variants on CPU; `core`, `qwenlarge`, and `whisperturbo` are additional comparison configurations. Install their exact catalog files before running. The `triple` variant uses Qwen3-ASR 1.7B as the optional companion, not as a verified improvement.

`rescore` reports strict word substitutions, deletions, insertions, correct counts, per-script breakdown, nonempty/decode-failure counts, and per-clip alignments. Script buckets are not language IDs. An optional independently reviewed, clip-scoped alias file measures script-equivalent errors separately:

```json
{ "clip-id": { "code": ["कोड"], "fix": ["फिक्स"] } }
```

Pass `--aliases PATH` to rescore. The alias-aware metric is a conservative diagnostic, **not** the official MUCS T-WER implementation; publish strict WER beside it and report alias coverage. Review aliases without inspecting model hypotheses, reject ambiguous matches, and do not treat paraphrases or translated words as correct. Raw results remain unchanged.

### Native-engine validation gate

Compare the upstream Indic Flex reference implementation, an unquantized GGUF conversion, and Q8 on identical PCM and prompts. Log the actual language hint, prompt tokens, decoder stop reason and bound backend. Do not advertise native mixed-script support until the converter and C++ engine implement the model's actual prompt contract and CPU/Vulkan parity is established. Benchmark code-switch routing, single-word loanwords, short and long utterances, low-VRAM fallback, and generation-limit retries. Keep the current production behavior until a candidate demonstrates improved held-out WER without latency or monolingual accuracy regressions.

Run offline harness regressions with `python -m unittest discover -s scripts -p "test_benchmark_metrics.py"`.
